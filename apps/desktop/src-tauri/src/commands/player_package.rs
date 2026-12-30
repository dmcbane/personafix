//! One file with what a player needs to begin in a campaign: its name, edition, house rules and build
//! method, the custom data that these use, and game data if the game master wants that.
//!
//! It is made of these things only, and never of a campaign's file, so whatever else is in a campaign
//! stays there. What is opened can come from anybody, so nothing in it is trusted.

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use personafix_core::model::{
    edition::Edition,
    house_rules::{CustomRef, HouseRules},
    said::Said,
};
use personafix_core::say;
use personafix_data::custom::{self, About, Bundle, Folder, Own};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteConnectOptions;
use tauri::State;
use zip::result::ZipError;
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::campaign::{Campaign, create_in, enter, open_campaign_db};
use super::custom_data::{self, CHANGING, CustomData, LIST, add, chosen, forget, own_folders};
use super::game_file::{self, Places};
use super::house_rules::{Start, campaign_start_db, own_file, read_list};
use super::metatypes::list_build_presets_db;
use super::paths::campaigns_dir;
use super::{get_pool, parse_edition};
use crate::error::AppError;
use crate::state::{AppState, OpenCampaign};

const KNOWN_AS: &str = "player package";
const FORMAT: u32 = 1;

// All there can be in it.
const MANIFEST: &str = "package.json";
const GAME_DATA: &str = "game_data.db";
fn custom_file(n: usize) -> String {
    format!("custom_data/{n}.json")
}

/// All texts together, unpacked, and how many entries and values they can have.
const BIGGEST_TEXTS: u64 = 32 << 20;
const MOST_PARTS: usize = 2_000_000;
const BIGGEST_GAME_DATA: u64 = 512 << 20;
const MOST_FOLDERS: usize = 100;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Manifest {
    /// How such files are known.
    personafix: String,
    format: u32,
    name: String,
    edition: Edition,
    #[serde(flatten)]
    start: Start,
}

fn refused(why: Said) -> AppError {
    AppError::validation(why)
}

// -- For the game master --

/// What goes along, without game data.
struct Parts {
    manifest: Manifest,
    custom: Vec<Bundle>,
    /// What the game master should know about the custom data.
    notes: Vec<Said>,
}

/// A folder as a file for others, and what couldn't be taken over. It keeps its id if the app can
/// have a folder of its own with that. If not, it gets another one.
fn bundled(folder: &Folder, edition: Edition) -> Result<(Bundle, Vec<Said>), AppError> {
    if let Ok(bundle) = Bundle::of(folder, edition) {
        return Ok((bundle, vec![]));
    }
    let elsewhere = tempfile::tempdir()?;
    let own = Own::new(elsewhere.path().to_path_buf());
    let about = About {
        name: folder.name.clone(),
        version: folder.version.clone(),
        description: folder.description.clone(),
    };
    let id = uuid::Uuid::new_v4().to_string();
    let (path, left) = own.copy(folder, &id, edition, &about)?;
    Ok((Bundle::of(&custom::read(&path)?, edition)?, left))
}

/// `list`: of the custom data on this computer. `method`: the build method if none was saved.
async fn gather(
    list: &Path,
    game: Option<&SqlitePool>,
    campaign: &SqlitePool,
    method: Option<String>,
) -> Result<Parts, AppError> {
    let about = open_campaign_db(campaign).await?;
    let edition = parse_edition(&about.edition)?;
    let mut start = campaign_start_db(campaign).await?;
    start.method = start.method.or(method);
    if start.house.is_none() {
        // The build method's own. Its custom data has to go along too.
        let presets = list_build_presets_db(game, edition).await?;
        let name = start.method.as_deref();
        let preset = presets.into_iter().map(|p| p.settings);
        let preset = preset.into_iter().find(|s| Some(&*s.name) == name);
        if let Some(mut house) = preset.map(|p| p.house).filter(|h| !h.data.is_empty()) {
            house.data = custom_data::found(list, edition, &house.data)?;
            start.house = Some(house);
        }
    }
    let (mut custom, mut notes) = (vec![], vec![]);
    if let Some(house) = &mut start.house {
        let wanted = chosen(list, edition, &house.data)?;
        let (folders, more) = custom_data::folders(&wanted.usable);
        notes = [wanted.notes, more].concat();
        for folder in &folders {
            let (mut bundle, left) = bundled(folder, edition)?;
            if bundle.for_players() {
                notes.push(say!(
                    "The opponents of {name} stay with you",
                    name = folder.name.clone()
                ));
            }
            for one in &mut house.data {
                if one.id == folder.id {
                    one.id.clone_from(&bundle.id);
                }
            }
            notes.extend(left);
            custom.push(bundle);
        }
    }
    Ok(Parts {
        manifest: Manifest {
            personafix: KNOWN_AS.to_string(),
            format: FORMAT,
            name: about.name,
            edition,
            start,
        },
        custom,
        notes,
    })
}

/// Tables that only have rows in a campaign.
const PRIVATE: [&str; 8] = [
    "campaigns",
    "characters",
    "character_base",
    "ledger",
    "fights",
    "opponents",
    "surroundings",
    "plugin_data",
];

/// Campaigns have the same tables as game data, so one can be loaded in its place by mistake.
async fn has_a_campaign(game: &SqlitePool) -> Result<bool, AppError> {
    for table in PRIVATE {
        let there = "SELECT COUNT(*) FROM sqlite_schema WHERE type = 'table' AND name = ?";
        let there: i64 = sqlx::query_scalar(there)
            .bind(table)
            .fetch_one(game)
            .await?;
        // The names are those above.
        let any = format!("SELECT COUNT(*) FROM {table}");
        if there > 0 && sqlx::query_scalar::<_, i64>(&any).fetch_one(game).await? > 0 {
            return Ok(true);
        }
    }
    Ok(false)
}

fn is_a_campaign() -> AppError {
    refused(say!(
        "The game data in use is a campaign's file, so it isn't given to anybody. Choose your \
         game_data.db first"
    ))
}

/// A copy of the game data for players: without the opponents, which are for the game master, and
/// without what was deleted in it earlier.
async fn copy_game_data(game: &SqlitePool, to: &Path) -> Result<(), AppError> {
    if has_a_campaign(game).await? {
        return Err(is_a_campaign());
    }
    let place = to.to_str().ok_or_else(|| {
        refused(say!(
            "The name of the folder for temporary files can't be used"
        ))
    })?;
    sqlx::query("VACUUM INTO ?")
        .bind(place)
        .execute(game)
        .await?;
    let copy = SqlitePool::connect_with(SqliteConnectOptions::new().filename(to)).await?;
    for sql in [
        "DELETE FROM catalog WHERE kind LIKE 'opponents/%'",
        "DELETE FROM names WHERE kind LIKE 'opponents/%'",
        // So that they are gone from the file as well.
        "VACUUM",
    ] {
        sqlx::query(sql).execute(&copy).await?;
    }
    copy.close().await;
    Ok(())
}

fn cant_write(e: impl std::fmt::Display) -> AppError {
    refused(say!(
        "The file can't be written: {why}",
        why = e.to_string()
    ))
}

async fn make(parts: &Parts, game: Option<&SqlitePool>, out: &Path) -> Result<(), AppError> {
    if out.exists() && Package::read(out).is_err() {
        return Err(refused(say!(
            "There is another file with this name already"
        )));
    }
    let folder = out.parent().filter(|f| !f.as_os_str().is_empty());
    let folder = folder.ok_or_else(|| refused(say!("Say in which folder the file is to be")))?;
    let mut new = tempfile::NamedTempFile::new_in(folder).map_err(cant_write)?;
    let mut zip = ZipWriter::new(new.as_file_mut());
    let packed = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    zip.start_file(MANIFEST, packed).map_err(cant_write)?;
    let manifest = serde_json::to_string_pretty(&parts.manifest)?;
    zip.write_all(manifest.as_bytes()).map_err(cant_write)?;
    for (n, bundle) in parts.custom.iter().enumerate() {
        zip.start_file(custom_file(n), packed).map_err(cant_write)?;
        zip.write_all(bundle.text()?.as_bytes())
            .map_err(cant_write)?;
    }
    if let Some(game) = game {
        let temporary = tempfile::tempdir()?;
        let copy = temporary.path().join(GAME_DATA);
        copy_game_data(game, &copy).await?;
        zip.start_file(GAME_DATA, packed).map_err(cant_write)?;
        std::io::copy(&mut File::open(&copy)?, &mut zip).map_err(cant_write)?;
    }
    zip.finish().map_err(cant_write)?;
    // Better to hear it now than from the players.
    Package::read(new.path())?;
    new.persist(out).map_err(cant_write)?;
    Ok(())
}

// -- For the player --

/// What somebody sent, checked but for the game data.
struct Package {
    manifest: Manifest,
    custom: Vec<Bundle>,
    /// How long it is when it is unpacked, as the file says.
    game_data: Option<u64>,
}

fn cant_read(e: impl std::fmt::Display) -> AppError {
    refused(say!("The file can't be read: {why}", why = e.to_string()))
}

fn archive(path: &Path) -> Result<ZipArchive<File>, AppError> {
    let file = File::open(path).map_err(cant_read)?;
    if !file.metadata().map_err(cant_read)?.is_file() {
        return Err(refused(say!("This isn't a file")));
    }
    ZipArchive::new(file).map_err(|_| refused(say!("This isn't a player package of this app")))
}

/// What the texts of a package may still take.
struct Left {
    bytes: u64,
    parts: usize,
}

fn text_of(zip: &mut ZipArchive<File>, name: &str, left: &mut Left) -> Result<Vec<u8>, AppError> {
    let entry = zip.by_name(name).map_err(|e| match e {
        ZipError::FileNotFound => refused(say!("This isn't a player package of this app")),
        e => cant_read(e),
    })?;
    let mut bytes = vec![];
    entry
        .take(left.bytes + 1)
        .read_to_end(&mut bytes)
        .map_err(cant_read)?;
    let opens = |b: &&u8| matches!(**b, b',' | b'[' | b'{');
    let parts = bytes.iter().filter(opens).count();
    let bytes_left = left.bytes.checked_sub(bytes.len() as u64);
    let (Some(b), Some(p)) = (bytes_left, left.parts.checked_sub(parts)) else {
        return Err(refused(say!("The file is too big")));
    };
    *left = Left { bytes: b, parts: p };
    Ok(bytes)
}

impl Package {
    fn read(path: &Path) -> Result<Self, AppError> {
        let mut zip = archive(path)?;
        let mut left = Left {
            bytes: BIGGEST_TEXTS,
            parts: MOST_PARTS,
        };
        let manifest: Manifest =
            serde_json::from_slice(&text_of(&mut zip, MANIFEST, &mut left)?)
                .map_err(|_| refused(say!("This isn't a player package of this app")))?;
        if manifest.personafix != KNOWN_AS {
            return Err(refused(say!("This isn't a player package of this app")));
        }
        if manifest.format > FORMAT {
            return Err(refused(say!("A newer version of the app made this file")));
        }
        let names = zip.file_names().map(|n| n.map(|n| n.to_string()));
        let names: Vec<String> = names.collect::<Result<_, _>>().map_err(cant_read)?;
        let folders = names.iter().filter(|n| *n != MANIFEST && *n != GAME_DATA);
        let folders = folders.count();
        let known = |name: &String| {
            name == MANIFEST
                || name == GAME_DATA
                || (0..folders.min(MOST_FOLDERS)).any(|n| *name == custom_file(n))
        };
        if let Some(other) = names.iter().find(|n| !known(n)) {
            return Err(refused(say!(
                "Something else is in the package: {file}",
                file = other.chars().take(100).collect::<String>()
            )));
        }
        let Manifest { name, start, .. } = &manifest;
        // A campaign can be called anything else, however long.
        let lines = |m: &String| m.chars().any(char::is_control);
        if name.trim().is_empty() || lines(name) || start.method.as_ref().is_some_and(lines) {
            return Err(refused(say!("A name in the package can't be used")));
        }
        if let Some(house) = &start.house
            && let Some(problem) = house.problems(manifest.edition).into_iter().next()
        {
            return Err(refused(problem));
        }
        let mut custom = vec![];
        for n in 0..folders {
            let bundle = Bundle::parse(&text_of(&mut zip, &custom_file(n), &mut left)?)?;
            if bundle.edition != manifest.edition {
                return Err(refused(say!(
                    "The custom data in the package is for another edition"
                )));
            }
            custom.push(bundle);
        }
        let game_data = match names.iter().any(|n| n == GAME_DATA) {
            true => Some(zip.by_name(GAME_DATA).map_err(cant_read)?.size()),
            false => None,
        };
        Ok(Package {
            manifest,
            custom,
            game_data,
        })
    }
}

/// Where a computer keeps things.
struct Here {
    /// Of the custom data.
    list: PathBuf,
    /// Game data that came with packages. Each file is named after its content.
    games: PathBuf,
    campaigns: PathBuf,
    places: Places,
}

impl Here {
    fn new() -> Result<Self, AppError> {
        Ok(Here {
            list: own_file(LIST)?,
            games: own_file("game_data")?,
            campaigns: campaigns_dir(),
            places: Places::here()?,
        })
    }

    /// The same folder with custom data, if it is here with the same content.
    fn same(&self, bundle: &Bundle) -> Result<Option<CustomData>, AppError> {
        let all: Vec<CustomData> = read_list(&self.list)?;
        let is = |c: &CustomData| {
            let here = || Bundle::of(&custom::read(&c.path)?, c.edition);
            c.edition == bundle.edition
                && c.data.id == bundle.id
                && here().is_ok_and(|b| b == *bundle)
        };
        Ok(all.into_iter().find(is))
    }

    fn knows(&self, id: &str) -> Result<bool, AppError> {
        let all: Vec<CustomData> = read_list(&self.list)?;
        Ok(own_folders(&self.list).has(id) || all.iter().any(|c| c.data.id == id))
    }
}

/// What was made so far. Unless it is kept, all of it is taken away again.
struct Made<'a> {
    here: &'a Here,
    edition: Edition,
    folders: Vec<String>,
    game: Option<PathBuf>,
}

impl Made<'_> {
    async fn undo(self) -> Result<(), AppError> {
        for id in &self.folders {
            let own = own_folders(&self.here.list);
            if own.has(id) {
                own.delete(id)?;
            }
            forget(&self.here.list, self.edition, id)?;
        }
        if let Some(file) = &self.game {
            patiently(|| std::fs::remove_file(file)).await?;
        }
        Ok(())
    }
}

/// Whether a file is in use, which can be over in a moment.
fn is_busy(e: &std::io::Error) -> bool {
    // What Windows says of a file that somebody else has open or locked.
    let says = cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33));
    says || e.kind() == std::io::ErrorKind::PermissionDenied
}

/// Moves or deletes a file. Windows does neither while it is open, and there another program, such as
/// a virus scanner, can look at a new file for a moment.
async fn patiently<T>(mut work: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    for _ in 0..40 {
        match work() {
            Err(e) if is_busy(&e) => tokio::time::sleep(Duration::from_millis(50)).await,
            done => return done,
        }
    }
    work()
}

/// Unpacks the game data, checks it and keeps it. Whether it is new here.
async fn keep_game_data(here: &Here, package: &Path) -> Result<(PathBuf, bool), AppError> {
    std::fs::create_dir_all(&here.games)?;
    let mut new = tempfile::NamedTempFile::new_in(&here.games)?;
    let unpacked = unpack_game_data(package, &mut new);
    let new = new.into_temp_path();
    let place = match unpacked {
        Ok(()) => checked_game_data(&new).await.map(|n| here.games.join(n)),
        Err(e) => Err(e),
    };
    match place {
        Ok(place) if !place.exists() => {
            let mut left = Some(new);
            let keep = || match left.take().map(|new| new.persist(&place)) {
                Some(Err(e)) => {
                    left = Some(e.path);
                    Err(e.error)
                }
                _ => Ok(()),
            };
            patiently(keep).await.map_err(cant_write)?;
            Ok((place, true))
        }
        other => {
            patiently(|| std::fs::remove_file(&new)).await?;
            Ok((other?, false))
        }
    }
}

fn unpack_game_data(package: &Path, new: &mut impl Write) -> Result<(), AppError> {
    {
        let mut zip = archive(package)?;
        let entry = zip.by_name(GAME_DATA).map_err(cant_read)?;
        let mut entry = entry.take(BIGGEST_GAME_DATA + 1);
        if std::io::copy(&mut entry, new).map_err(cant_read)? > BIGGEST_GAME_DATA {
            return Err(refused(say!("The file is too big")));
        }
    }
    Ok(new.flush()?)
}

/// The name to keep it under, if it can be used.
async fn checked_game_data(new: &Path) -> Result<String, AppError> {
    let (pool, ..) = game_file::open(new).await?;
    let odd = "SELECT COUNT(*) FROM sqlite_schema \
               WHERE type = 'view' OR (type = 'trigger' AND tbl_name <> 'ledger')";
    let odd = sqlx::query_scalar::<_, i64>(odd).fetch_one(&pool).await;
    let campaign = has_a_campaign(&pool).await;
    pool.close().await;
    if odd? > 0 || campaign? {
        return Err(refused(say!("The game data in the package can't be used")));
    }
    let mut print = Sha256::new();
    std::io::copy(&mut File::open(new)?, &mut print)?;
    let print: String = print
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok(format!("{}.db", &print[..32]))
}

/// Brings the custom data of a package, and has the rules name what is here now.
async fn bring_custom_data(
    made: &mut Made<'_>,
    game: &SqlitePool,
    all: Vec<Bundle>,
    house: &mut HouseRules,
) -> Result<(), AppError> {
    let here = made.here;
    for mut bundle in all {
        let was = bundle.id.clone();
        let data: CustomRef = match here.same(&bundle)? {
            Some(same) => same.data,
            None => {
                // One with other content stays as it is, for the characters that use it.
                if here.knows(&was)? {
                    bundle.id = uuid::Uuid::new_v4().to_string();
                }
                made.folders.push(bundle.id.clone());
                let path = own_folders(&here.list).import(&bundle, false)?;
                let listed = add(&here.list, game, bundle.edition, &path).await?;
                let new = listed.into_iter().find(|c| c.data.id == bundle.id);
                new.ok_or_else(|| refused(say!("This folder isn't on the list")))?
                    .data
            }
        };
        for one in house.data.iter_mut().filter(|d| d.id == was) {
            *one = data.clone();
        }
    }
    Ok(())
}

/// `game`: the game data loaded now, which is used if that of the package isn't wanted.
async fn unpack(
    here: &Here,
    file: &Path,
    with_game_data: bool,
    game: Option<SqlitePool>,
) -> Result<(Campaign, OpenCampaign), AppError> {
    let package = Package::read(file)?;
    let with_game_data = with_game_data && package.game_data.is_some();
    if !with_game_data && game.is_none() {
        return Err(refused(say!(
            "There is no game data on this computer yet, and this package brings none. Ask your \
             game master for one with game data, or make your own"
        )));
    }
    let edition = package.manifest.edition;
    let mut made = Made {
        here,
        edition,
        folders: vec![],
        game: None,
    };
    let mut new_pool = None;
    let done = async {
        let mut place = None;
        let pool = match game {
            Some(game) if !with_game_data => game,
            _ => {
                let (kept, is_new) = keep_game_data(here, file).await?;
                made.game = is_new.then(|| kept.clone());
                let pool = game_file::open(&kept).await?.0;
                place = Some(kept);
                new_pool = Some(pool.clone());
                pool
            }
        };
        let mut start = package.manifest.start;
        if let Some(house) = &mut start.house {
            bring_custom_data(&mut made, &pool, package.custom, house).await?;
        }
        let name = package.manifest.name.trim();
        let (campaign, open) = create_in(&here.campaigns, name, edition, &start).await?;
        let kept = || {
            let Some(place) = &place else { return Ok(()) };
            here.places.choose_for(&campaign.id, place)?;
            if !here.places.has_usual()? {
                here.places.choose(place)?;
            }
            Ok(())
        };
        if let Err(e) = kept() {
            open.pool.close().await;
            patiently(|| std::fs::remove_file(&open.path)).await?;
            return Err(e);
        }
        Ok((campaign, open))
    }
    .await;
    // Windows doesn't delete a file that is open.
    if let Some(pool) = new_pool {
        pool.close().await;
    }
    if done.is_err() {
        made.undo().await?;
    }
    done
}

// -- Commands --

/// What a package has or would have in it.
#[derive(Debug, Serialize)]
pub struct Contents {
    name: String,
    edition: Edition,
    /// What the house rules are called. None: those of the build method.
    rules: Option<String>,
    method: Option<String>,
    custom: Vec<String>,
    notes: Vec<Said>,
    /// Bytes.
    game_data: Option<u64>,
}

impl Contents {
    fn of(manifest: Manifest, custom: &[Bundle], notes: Vec<Said>, game_data: Option<u64>) -> Self {
        Contents {
            name: manifest.name,
            edition: manifest.edition,
            rules: manifest.start.house.map(|h| h.name),
            method: manifest.start.method,
            custom: custom.iter().map(|b| b.about.name.clone()).collect(),
            notes,
            game_data,
        }
    }
}

/// `method`: the build method to name if none was saved for the campaign.
#[tauri::command]
pub async fn describe_player_package(
    method: Option<String>,
    state: State<'_, AppState>,
) -> Result<Contents, AppError> {
    let game = state.original_data().await;
    let campaign = get_pool(&state).await?;
    let parts = gather(&own_file(LIST)?, game.as_ref(), &campaign, method).await?;
    let file = state.game_data_file().await;
    let size = file.map(std::fs::metadata).transpose()?.map(|m| m.len());
    Ok(Contents::of(
        parts.manifest,
        &parts.custom,
        parts.notes,
        size,
    ))
}

#[tauri::command]
pub async fn make_player_package(
    method: Option<String>,
    game_data: bool,
    path: PathBuf,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    let game = state.original_data().await;
    let campaign = get_pool(&state).await?;
    let parts = gather(&own_file(LIST)?, game.as_ref(), &campaign, method).await?;
    let game = match game_data {
        true => Some(game.ok_or_else(super::no_game_data)?),
        false => None,
    };
    make(&parts, game.as_ref(), &path).await
}

#[tauri::command]
pub async fn look_at_player_package(path: PathBuf) -> Result<Contents, AppError> {
    let package = Package::read(&path)?;
    let (custom, size) = (package.custom, package.game_data);
    Ok(Contents::of(package.manifest, &custom, vec![], size))
}

/// Makes a campaign of it and opens that. `game_data`: whether to use what the package brings.
#[tauri::command]
pub async fn open_player_package(
    path: PathBuf,
    game_data: bool,
    state: State<'_, AppState>,
) -> Result<Campaign, AppError> {
    let _changing = CHANGING.lock().await;
    let game = state.original_data().await;
    let (campaign, open) = unpack(&Here::new()?, &path, game_data, game).await?;
    enter(&state, &campaign, open).await;
    Ok(campaign)
}

#[cfg(test)]
mod tests;
