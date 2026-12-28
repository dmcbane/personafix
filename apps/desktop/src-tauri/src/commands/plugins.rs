//! Installing plugins, switching them on, showing their panels, and making the changes they
//! propose once the player has said yes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use personafix_core::engine::{learning, may_take};
use personafix_core::ledger::{accounts, events::LedgerEvent, projection::project};
use personafix_core::model::character::{CharacterDraft, ComputedCharacter};
use personafix_core::model::{build::Budget, edition::Edition, said::Said};
use personafix_core::say;
use personafix_core::sheets::plain::plain;
use personafix_data::custom;
use serde::Serialize;
use serde_json::Value;
use sqlx::SqlitePool;
use tauri::State;

use super::character::{get_character_base_db, get_character_db, with_pools};
use super::custom_data::{self, CustomData};
use super::house_rules::{game_of, own_file, read_list, write_list};
use super::ledger::{add_with_grants, get_ledger_db, write_events};
use super::plugin_data::{self, PluginData};
use super::sheets::{self, OwnSheet, own_sheets};
use super::{get_campaign, get_pool, rules_for_edition};
use crate::error::AppError;
use crate::plugins::answer::{Answer, Event, Part, Shown, ask, tidy};
use crate::plugins::changes::{Change, Told};
use crate::plugins::folder::{Plugins, State as Switched};
use crate::plugins::manifest::{Manifest, Want};
use crate::plugins::package::{self, CUSTOM_DATA, MODULE, Package, SHEETS};
use crate::plugins::run::Limits;
use crate::state::{AppState, OpenCampaign};

mod creation;

/// All plugins together, whenever the character is shown anew.
const TIME_FOR_ALL: Duration = Duration::from_secs(8);

// -- Installing --

/// What a plugin is made of, for the player to decide.
#[derive(Debug, Serialize)]
pub struct Offer {
    manifest: Manifest,
    print: String,
    has_module: bool,
    sheets: usize,
    /// Editions it has custom data for.
    custom_data: Vec<Edition>,
    notes: Vec<Said>,
    /// The version it takes the place of.
    replaces: Option<String>,
}

fn editions(package: &Package) -> Vec<Edition> {
    let folders = package.files.keys().filter_map(|path| {
        let (edition, _) = path.strip_prefix(CUSTOM_DATA)?[1..].split_once('/')?;
        edition.parse().ok()
    });
    let mut all: Vec<Edition> = folders.collect();
    all.dedup();
    all
}

fn offer(package: Package, replaces: Option<String>) -> Offer {
    let sheets = package.files.keys().filter(|p| p.starts_with(SHEETS));
    Offer {
        has_module: package.files.contains_key(MODULE),
        sheets: sheets.count(),
        custom_data: editions(&package),
        manifest: package.manifest,
        print: package.print,
        notes: package.notes,
        replaces,
    }
}

fn look(plugins: &Plugins, path: &Path) -> Result<Offer, AppError> {
    let package = package::read(path).map_err(AppError::validation)?;
    let id = &package.manifest.id;
    let replaces = match plugins.ids()?.contains(id) {
        // Another one can take the place of one that is broken.
        true => Some(plugins.get(id).map_or("?".to_string(), |old| {
            format!("{} {}", old.manifest.name, old.manifest.version)
        })),
        false => None,
    };
    Ok(offer(package, replaces))
}

/// For what may repeat texts of the plugin's.
fn tidied(said: Said) -> Said {
    match tidy(&said) {
        fine if said == fine.as_str() => said,
        fine => Said::untranslated(fine),
    }
}

/// Puts the plugin's custom data among the folders the player can choose from in house rules, and
/// takes out what it had there before. Returns what the player should know.
async fn offer_data(
    list: &Path,
    folder: &Path,
    package: Option<&Package>,
    game: Option<&SqlitePool>,
) -> Result<Vec<Said>, AppError> {
    let mut all: Vec<CustomData> = read_list(list)?;
    let before = all.len();
    all.retain(|c| !c.path.starts_with(folder));
    if all.len() != before {
        write_list(list, &all)?;
    }
    let mut notes = vec![];
    let Some(package) = package else {
        return Ok(notes);
    };
    for edition in editions(package) {
        let Some(game) = game else {
            notes.push(say!(
                "Its custom data needs the game data. Load that, then install it again"
            ));
            break;
        };
        let place = folder.join(CUSTOM_DATA).join(edition.to_string());
        let found = match custom::find(&place) {
            Ok(found) => found,
            Err(e) => {
                notes.push(say!(
                    "Its custom data for {edition} can't be used: {why}",
                    edition = edition.to_string(),
                    why = tidied(AppError::from(e).told())
                ));
                continue;
            }
        };
        for one in found {
            // Entries are told apart by their id, so this would replace what the player has.
            if all
                .iter()
                .any(|c| c.edition == edition && c.data.id == one.id)
            {
                notes.push(say!(
                    "Its custom data \"{name}\" has the same id as some you have already, so it \
                     isn't offered",
                    name = tidy(&one.name)
                ));
                continue;
            }
            // The plugin is there by now, and the rest of it can still be used.
            if let Err(e) = custom_data::add(list, game, edition, &one.path).await {
                notes.push(say!(
                    "Its custom data \"{name}\" can't be used: {why}",
                    name = tidy(&one.name),
                    why = tidied(e.told())
                ));
            }
            all = read_list(list)?;
        }
    }
    Ok(notes)
}

async fn install(
    plugins: &Plugins,
    list: &Path,
    path: &Path,
    print: &str,
    game: Option<&SqlitePool>,
) -> Result<Vec<Said>, AppError> {
    let package = package::read(path).map_err(AppError::validation)?;
    if package.print != print {
        return Err(AppError::validation(say!(
            "The plugin has changed since you looked at it. Look at it again"
        )));
    }
    plugins.install(&package)?;
    let folder = plugins.folder(&package.manifest.id)?.canonicalize()?;
    offer_data(list, &folder, Some(&package), game).await
}

async fn remove(plugins: &Plugins, list: &Path, id: &str) -> Result<(), AppError> {
    let folder = plugins.folder(id)?.canonicalize()?;
    plugins.remove(id)?;
    offer_data(list, &folder, None, None).await?;
    Ok(())
}

/// A plugin on this computer.
#[derive(Debug, Serialize)]
pub struct Installed {
    id: String,
    plugin: Option<Offer>,
    /// Why it can't be used at all.
    broken: Option<Said>,
    /// In the open campaign.
    state: Switched,
}

fn installed(plugins: &Plugins, campaign: &str) -> Result<Vec<Installed>, AppError> {
    let one = |id: String| {
        Ok(match plugins.get(&id) {
            Ok(package) => Installed {
                id,
                state: plugins.state(campaign, &package)?,
                plugin: Some(offer(package, None)),
                broken: None,
            },
            Err(e) => Installed {
                id,
                state: Switched::Off,
                plugin: None,
                broken: Some(e.told()),
            },
        })
    };
    plugins.ids()?.into_iter().map(one).collect()
}

/// Sheets of the plugins that are on.
fn plugin_sheets(plugins: &Plugins, campaign: &str) -> Result<Vec<OwnSheet>, AppError> {
    let mut out = vec![];
    for id in plugins.switches(campaign)? {
        // The character's own page says what is wrong with it.
        let Ok(package) = plugins.get(&id) else {
            continue;
        };
        let state = plugins.state(campaign, &package)?;
        let folder = plugins.folder(&package.manifest.id)?.join(SHEETS);
        if state == Switched::On && folder.is_dir() {
            let named = own_sheets(&folder)?.into_iter();
            out.extend(named.map(|s| s.of(&package.manifest.name)));
        }
    }
    Ok(out)
}

// -- Running --

/// What a plugin shows of a character.
#[derive(Debug, Default, Serialize)]
pub struct Panel {
    id: String,
    name: String,
    panel: Vec<Part>,
    problems: Vec<String>,
    /// Why it is off now, or can't be used.
    stopped: Option<Said>,
    /// Why nothing came of a click, or something else the player should know.
    message: Option<Said>,
    proposal: Option<Proposed>,
}

/// What a plugin wants to change, for the player to say yes or no.
#[derive(Debug, Clone, Serialize)]
pub struct Proposed {
    token: String,
    changes: Vec<Told>,
    /// In play, before and after.
    karma: [i32; 2],
    nuyen: [i64; 2],
    /// While a character is being made. There is no karma or nuyen then.
    draft: Option<creation::Drafted>,
}

/// The last thing proposed, as it will happen.
#[derive(Debug, Clone)]
pub struct Waiting {
    token: String,
    /// A copy of a campaign has characters with the same ids.
    campaign: Option<PathBuf>,
    character: String,
    /// How many events the character had then.
    known: usize,
    events: Vec<LedgerEvent>,
    data: Option<PluginData>,
}

/// Reading and checking plugins can take a while, so it doesn't hold up anything else.
async fn beside<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    let done = tokio::task::spawn_blocking(work).await;
    done.map_err(|e| AppError::validation(format!("Reading plugins failed: {e}")))?
}

/// Whom plugins are asked about.
#[derive(Clone, Copy)]
enum Who<'a> {
    /// A character of the open campaign, by its id.
    Saved(&'a str),
    /// One that is being made. It has no id yet, so nothing can be kept about it.
    Draft(&'a CharacterDraft),
}

/// All that plugins are told of someone.
struct Known {
    sheet: sheets::Loaded,
    /// Of a draft.
    budget: Option<Vec<Budget>>,
}

impl Known {
    fn shown(&self) -> Shown<'_> {
        let plain = plain(&self.sheet.subject());
        match &self.budget {
            Some(budget) => Shown::draft(plain, budget),
            None => Shown::new(&self.sheet.character, plain),
        }
    }
}

/// The open campaign, somebody at the table, and what can be done to them.
struct Table<'a> {
    plugins: &'a Plugins,
    pool: &'a SqlitePool,
    game: Option<&'a SqlitePool>,
    who: Who<'a>,
    limits: Limits,
}

async fn campaign_id(pool: &SqlitePool) -> Result<String, AppError> {
    let (id,) = sqlx::query_as("SELECT id FROM campaigns LIMIT 1")
        .fetch_one(pool)
        .await?;
    Ok(id)
}

impl Table<'_> {
    async fn get(&self, campaign: &str, id: &str) -> Result<(Package, Switched), AppError> {
        let (plugins, campaign, id) = (self.plugins.clone(), campaign.to_string(), id.to_string());
        beside(move || {
            let package = plugins.get(&id)?;
            let state = plugins.state(&campaign, &package)?;
            Ok((package, state))
        })
        .await
    }

    async fn load(&self) -> Result<Arc<Known>, AppError> {
        Ok(Arc::new(match self.who {
            Who::Saved(id) => {
                let character = get_character_db(self.pool, id).await?;
                Known {
                    sheet: sheets::load(self.pool, self.game, id, character).await?,
                    budget: None,
                }
            }
            Who::Draft(draft) => Box::pin(creation::load(self.game, draft)).await?,
        }))
    }

    /// Whether the plugin has anything to say about them.
    fn is_for(&self, package: &Package, edition: Edition) -> bool {
        let there = matches!(self.who, Who::Saved(_));
        package.files.contains_key(MODULE)
            && package.manifest.is_for(edition)
            && (there || package.manifest.wants(Want::DuringCreation))
    }

    /// Asks the module, beside everything else and one at a time.
    async fn ask(
        &self,
        package: &Package,
        module: Vec<u8>,
        loaded: &Arc<Known>,
        event: &Event,
        data: Option<Value>,
    ) -> Result<Result<Answer, String>, AppError> {
        static RUNNING: Mutex<()> = Mutex::new(());
        let (manifest, known, event) = (package.manifest.clone(), loaded.clone(), event.clone());
        let limits = self.limits;
        let asked = tokio::task::spawn_blocking(move || {
            let _one = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
            let edition = known.sheet.character.base.edition;
            let data = data.as_ref();
            ask(
                &manifest,
                &module,
                &event,
                edition,
                &known.shown(),
                data,
                limits,
            )
        });
        // It can only have panicked.
        let broke = |_| Ok(Err("it broke the part of the app that runs it".to_string()));
        asked.await.unwrap_or_else(broke)
    }

    async fn run(
        &self,
        campaign: &str,
        mut package: Package,
        loaded: &Arc<Known>,
        event: &Event,
    ) -> Result<(Panel, Option<(Vec<Change>, Option<PluginData>)>), AppError> {
        let mut out = Panel {
            id: package.manifest.id.clone(),
            name: package.manifest.name.clone(),
            ..Default::default()
        };
        let Some(module) = package.files.remove(MODULE) else {
            return Ok((out, None));
        };
        let data = match self.who {
            Who::Saved(id) => plugin_data::of_plugin_db(self.pool, id, &out.id).await?,
            Who::Draft(_) => None,
        };
        match self.ask(&package, module, loaded, event, data).await? {
            Err(why) => {
                let stopped = Some(why.clone());
                self.plugins.switch_on(campaign, &package, stopped)?;
                out.stopped = Some(Said::untranslated(why));
                Ok((out, None))
            }
            Ok(answer) => {
                let data = answer.data.map(|data| PluginData {
                    plugin: out.id.clone(),
                    name: out.name.clone(),
                    data,
                });
                (out.panel, out.problems) = (answer.panel, answer.problems);
                Ok((out, Some((answer.changes, data))))
            }
        }
    }

    /// The panels of all plugins that are on and for this edition.
    async fn show(&self) -> Result<Vec<Panel>, AppError> {
        let campaign = campaign_id(self.pool).await?;
        let (ids, mut out) = (self.plugins.switches(&campaign)?, vec![]);
        if ids.is_empty() {
            return Ok(out);
        }
        let loaded = self.load().await?;
        let edition = loaded.sheet.character.base.edition;
        let until = Instant::now() + TIME_FOR_ALL;
        for id in ids {
            let mut panel = Panel {
                id: id.clone(),
                name: id.clone(),
                ..Default::default()
            };
            if Instant::now() >= until {
                panel.message = Some(say!(
                    "The other plugins took too long, so this one didn't run"
                ));
                out.push(panel);
                continue;
            }
            let (package, state) = match self.get(&campaign, &id).await {
                Ok(found) => found,
                Err(e) => {
                    panel.stopped = Some(e.told());
                    out.push(panel);
                    continue;
                }
            };
            if !self.is_for(&package, edition) {
                continue;
            }
            panel.name = package.manifest.name.clone();
            match state {
                Switched::On => {
                    let asked = self.run(&campaign, package, &loaded, &Event::Open).await;
                    match asked {
                        Ok((shown, _)) => panel = shown,
                        // What is wrong with one shouldn't hide the others.
                        Err(e) => panel.message = Some(e.told()),
                    }
                }
                Switched::Changed => {
                    panel.stopped = Some(say!("it isn't the one that you switched on"));
                }
                Switched::Stopped(why) => panel.stopped = Some(why),
                Switched::Off => continue,
            }
            out.push(panel);
        }
        Ok(out)
    }

    async fn press(
        &self,
        id: &str,
        button: String,
        fields: BTreeMap<String, String>,
    ) -> Result<(Panel, Option<Waiting>), AppError> {
        let campaign = campaign_id(self.pool).await?;
        let (package, state) = self.get(&campaign, id).await?;
        if state != Switched::On {
            return Err(AppError::validation(say!("The plugin isn't switched on")));
        }
        let loaded = self.load().await?;
        if !self.is_for(&package, loaded.sheet.character.base.edition) {
            return Err(AppError::validation(match self.who {
                Who::Draft(_) => say!("The plugin doesn't run while a character is made"),
                Who::Saved(_) => say!("The plugin isn't for this edition"),
            }));
        }
        let event = Event::Press { button, fields };
        let (mut out, asked) = self.run(&campaign, package, &loaded, &event).await?;
        let Some((changes, data)) = asked else {
            return Ok((out, None));
        };
        let character = match self.who {
            Who::Saved(id) => id,
            Who::Draft(draft) => {
                if data.is_some() {
                    out.message = Some(say!(
                        "It can only keep data about a character that has been saved"
                    ));
                }
                if !changes.is_empty() {
                    match Box::pin(creation::propose(self.game, draft, &changes)).await? {
                        Ok(proposed) => out.proposal = Some(proposed),
                        Err(why) => out.message = Some(say!("It can't be done: {why}", why)),
                    }
                }
                return Ok((out, None));
            }
        };
        if let Some(data) = &data {
            let mut db = self.pool.acquire().await?;
            if let Err(e) = plugin_data::check_db(&mut db, character, data).await {
                out.message = Some(e.told());
                return Ok((out, None));
            }
        }
        if changes.is_empty() {
            if let Some(data) = data {
                let mut db = self.pool.acquire().await?;
                plugin_data::save_db(&mut db, character, &data).await?;
            }
            return Ok((out, None));
        }
        match self.propose(character, &changes).await? {
            Err(why) => {
                out.message = Some(say!("It can't be done: {why}", why));
                Ok((out, None))
            }
            Ok((proposed, events, known)) => {
                let waiting = Waiting {
                    token: proposed.token.clone(),
                    campaign: None,
                    character: character.to_string(),
                    known,
                    events,
                    data,
                };
                out.proposal = Some(proposed);
                Ok((out, Some(waiting)))
            }
        }
    }

    /// The changes as events that the rules allow, each after the one before, or why not.
    #[allow(clippy::type_complexity)]
    async fn propose(
        &self,
        character: &str,
        changes: &[Change],
    ) -> Result<Result<(Proposed, Vec<LedgerEvent>, usize), Said>, AppError> {
        let base = get_character_base_db(self.pool, character).await?;
        let rules = rules_for_edition(&base.edition)?;
        let mut events = get_ledger_db(self.pool, character).await?;
        let known = events.len();
        let mut now = with_pools(project(&base, &events, rules.as_ref()), self.game).await?;
        let has = |c: &ComputedCharacter| (c.total_karma_earned - c.total_karma_spent, c.nuyen);
        let before = has(&now);
        let mut told = vec![];
        // What the player says yes to. What comes with it is written down with it, and only counted
        // here.
        let mut asked = vec![];
        for change in changes {
            let (new, words) = match change.events(self.game, &now).await {
                Ok(made) => made,
                Err(e) => return Ok(Err(e.problem()?)),
            };
            told.push(words.clone());
            for event in new {
                let checked = learning::check(&now, &event)
                    .and_then(|()| may_take::check(&now.base, &event))
                    .and_then(|()| accounts::check(&events, &event));
                if let Err(why) = checked {
                    return Ok(Err(why));
                }
                let (karma, nuyen) = has(&now);
                let by = accounts::change(&event);
                let before = events.len();
                events.push(event.clone());
                now = with_pools(project(&base, &events, rules.as_ref()), self.game).await?;
                // The history can read some texts as something else.
                if has(&now) != (karma + by.karma, nuyen + by.nuyen) {
                    return Ok(Err(say!("\"{what}\" doesn't add up", what = words.what)));
                }
                if let Some(game) = self.game {
                    events.truncate(before);
                    let one = std::slice::from_ref(&event);
                    let notes = add_with_grants(game, &base, &mut events, one).await?;
                    let more = events[before + 1..].iter();
                    told.extend(more.map(|e| Told::with_it(accounts::reason(e))));
                    told.extend(notes.into_iter().map(Told::with_it));
                    now = with_pools(project(&base, &events, rules.as_ref()), self.game).await?;
                }
                asked.push(event);
            }
        }
        let after = has(&now);
        let proposed = Proposed {
            token: uuid::Uuid::new_v4().to_string(),
            changes: told,
            karma: [before.0, after.0],
            nuyen: [before.1, after.1],
            draft: None,
        };
        Ok(Ok((proposed, asked, known)))
    }
}

/// Takes what was shown to the player, once, if the character is still as it was then.
async fn take(
    waiting: &tokio::sync::Mutex<Option<Waiting>>,
    pool: &SqlitePool,
    campaign: &Option<PathBuf>,
    token: &str,
) -> Result<Waiting, AppError> {
    let taken = waiting.lock().await.take();
    let gone = || {
        AppError::validation(say!(
            "That was proposed before something else changed. Try again"
        ))
    };
    let taken = taken.filter(|w| w.token == token && w.campaign == *campaign);
    let taken = taken.ok_or_else(gone)?;
    match get_ledger_db(pool, &taken.character).await?.len() == taken.known {
        true => Ok(taken),
        false => Err(gone()),
    }
}

// -- Commands --

fn here() -> Result<Plugins, AppError> {
    let file = own_file(custom_data::LIST)?;
    Ok(Plugins::at(file.parent().unwrap_or(&file).to_path_buf()))
}

#[tauri::command]
pub async fn list_plugins(state: State<'_, AppState>) -> Result<Vec<Installed>, AppError> {
    let campaign = campaign_id(&get_pool(&state).await?).await?;
    let plugins = here()?;
    beside(move || installed(&plugins, &campaign)).await
}

/// What is in a folder or zip file. Nothing is written or run.
#[tauri::command]
pub async fn look_at_plugin(path: PathBuf) -> Result<Offer, AppError> {
    let plugins = here()?;
    beside(move || look(&plugins, &path)).await
}

/// `print`: of what the player has looked at.
#[tauri::command]
pub async fn install_plugin(
    path: PathBuf,
    print: String,
    state: State<'_, AppState>,
) -> Result<Vec<Said>, AppError> {
    let game = state.original_data().await;
    let list = own_file(custom_data::LIST)?;
    install(&here()?, &list, &path, &print, game.as_ref()).await
}

#[tauri::command]
pub async fn remove_plugin(id: String) -> Result<(), AppError> {
    remove(&here()?, &own_file(custom_data::LIST)?, &id).await
}

/// `print`: of the plugin the player sees.
#[tauri::command]
pub async fn switch_plugin(
    id: String,
    print: String,
    on: bool,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    let campaign = campaign_id(&get_pool(&state).await?).await?;
    let plugins = here()?;
    if !on {
        return plugins.switch_off(&campaign, &id);
    }
    let package = plugins.get(&id)?;
    match package.print == print {
        true => plugins.switch_on(&campaign, &package, None),
        false => Err(AppError::validation(say!(
            "The plugin has changed. Look at it again"
        ))),
    }
}

#[tauri::command]
pub async fn list_plugin_sheets(state: State<'_, AppState>) -> Result<Vec<OwnSheet>, AppError> {
    let campaign = campaign_id(&get_pool(&state).await?).await?;
    let plugins = here()?;
    beside(move || plugin_sheets(&plugins, &campaign)).await
}

async fn game_for(
    state: &AppState,
    pool: &SqlitePool,
    id: &str,
) -> Result<Option<SqlitePool>, AppError> {
    let base = get_character_db(pool, id).await?.base;
    game_of(state, base.edition, base.build.as_ref()).await
}

#[tauri::command]
pub async fn show_plugins(
    character_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<Panel>, AppError> {
    let pool = get_pool(&state).await?;
    let game = game_for(&state, &pool, &character_id).await?;
    let table = Table {
        plugins: &here()?,
        pool: &pool,
        game: game.as_ref(),
        who: Who::Saved(&character_id),
        limits: Limits::default(),
    };
    table.show().await
}

#[tauri::command]
pub async fn press_plugin(
    character_id: String,
    id: String,
    button: String,
    fields: BTreeMap<String, String>,
    state: State<'_, AppState>,
) -> Result<Panel, AppError> {
    let OpenCampaign { pool, path } = get_campaign(&state).await?;
    let campaign = Some(path);
    let game = game_for(&state, &pool, &character_id).await?;
    let table = Table {
        plugins: &here()?,
        pool: &pool,
        game: game.as_ref(),
        who: Who::Saved(&character_id),
        limits: Limits::default(),
    };
    let (panel, waiting) = table.press(&id, button, fields).await?;
    *state.proposed.lock().await = waiting.map(|w| Waiting { campaign, ..w });
    Ok(panel)
}

/// The panels of the plugins that also want to run while a character is made.
#[tauri::command]
pub async fn show_draft_plugins(
    draft: CharacterDraft,
    state: State<'_, AppState>,
) -> Result<Vec<Panel>, AppError> {
    let pool = get_pool(&state).await?;
    let game = game_of(&state, draft.edition, draft.build.as_ref()).await?;
    let table = Table {
        plugins: &here()?,
        pool: &pool,
        game: game.as_ref(),
        who: Who::Draft(&draft),
        limits: Limits::default(),
    };
    table.show().await
}

/// What is proposed has the new draft with it, as only the page has the old one.
#[tauri::command]
pub async fn press_draft_plugin(
    draft: CharacterDraft,
    id: String,
    button: String,
    fields: BTreeMap<String, String>,
    state: State<'_, AppState>,
) -> Result<Panel, AppError> {
    let pool = get_pool(&state).await?;
    let game = game_of(&state, draft.edition, draft.build.as_ref()).await?;
    let table = Table {
        plugins: &here()?,
        pool: &pool,
        game: game.as_ref(),
        who: Who::Draft(&draft),
        limits: Limits::default(),
    };
    Ok(table.press(&id, button, fields).await?.0)
}

#[derive(Debug, Serialize)]
pub struct Accepted {
    character: ComputedCharacter,
    /// The changes are made, but this went wrong.
    problem: Option<Said>,
}

/// Makes the changes that were shown to the player, after a click.
#[tauri::command]
pub async fn accept_plugin_changes(
    token: String,
    state: State<'_, AppState>,
) -> Result<Accepted, AppError> {
    let OpenCampaign { pool, path } = get_campaign(&state).await?;
    let campaign = Some(path);
    let taken = take(&state.proposed, &pool, &campaign, &token).await?;
    let character = write_events(&state, &pool, &taken.character, &taken.events).await?;
    let mut problem = None;
    if let Some(data) = &taken.data {
        let saved = async {
            let mut db = pool.acquire().await?;
            plugin_data::save_db(&mut db, &taken.character, data).await
        };
        if let Err(e) = saved.await {
            problem = Some(say!(
                "The changes are made, but the plugin's own data couldn't be kept: {why}",
                why = e.told()
            ));
        }
    }
    Ok(Accepted { character, problem })
}

/// Whose data the character has, by the plugins' ids and names.
#[tauri::command]
pub async fn list_plugin_data(
    character_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<(String, String)>, AppError> {
    let all = plugin_data::list_db(&get_pool(&state).await?, &character_id).await?;
    Ok(all)
}

#[tauri::command]
pub async fn delete_plugin_data(
    character_id: String,
    id: String,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    plugin_data::delete_db(&get_pool(&state).await?, &character_id, &id).await
}

#[cfg(test)]
mod tests;
