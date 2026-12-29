//! Character sheets for reading, printing and saving.

use personafix_core::say;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use personafix_core::language::{Language, Names};
use personafix_core::ledger::accounts::{self, Accounts};
use personafix_core::model::{
    character::CharacterBase, character::ComputedCharacter, details::Extras, details::Portrait,
    edition::Edition, said::Said,
};
use personafix_core::sheets::{self, Document, Options, Subject, template, text};
use personafix_data::names;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tauri::State;

use super::character::{get_character_db, with_pools};
use super::details::load_extras_db;
use super::ledger::{get_ledger_db, written_db};
use super::{game_master_only, get_pool};
use crate::error::AppError;
use crate::lang;
use crate::pages::{self, Paper, html};
use crate::state::AppState;

/// More pages aren't previewed.
const MOST_PAGES: usize = 40;
/// With several portraits it can be much.
const MOST_PAGE_BYTES: usize = 100 << 20;
const MOST_CHARACTERS: usize = 100;
/// The player's own sheets are files that end like this.
const ENDING: &str = "sheet";
const MOST_TEMPLATES: usize = 200;

/// All a sheet needs of one character.
pub struct Loaded {
    pub character: ComputedCharacter,
    pub extras: Extras,
    pub accounts: Accounts,
    pub language: Arc<Language>,
}

impl Loaded {
    pub fn subject(&self) -> Subject<'_> {
        Subject {
            character: &self.character,
            extras: &self.extras,
            accounts: &self.accounts,
            language: &self.language,
        }
    }
}

pub(crate) async fn load(
    pool: &SqlitePool,
    game: Option<&SqlitePool>,
    id: &str,
    character: ComputedCharacter,
) -> Result<Loaded, AppError> {
    let events = get_ledger_db(pool, id).await?;
    Ok(Loaded {
        character: with_pools(character, game).await?,
        extras: load_extras_db(pool, id).await?,
        accounts: accounts::of(&events, &written_db(pool, id).await?),
        language: Default::default(),
    })
}

/// What the player wants on paper.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Wanted {
    characters: Vec<String>,
    options: Options,
    paper: Paper,
    /// "": English.
    language: String,
    /// Path of the player's own sheet, instead of one of ours.
    template: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    Pdf,
    Html,
    Text,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Preview {
    /// What there is to choose from: ids and titles.
    sections: Vec<(String, String)>,
    /// Pictures of the pages, as SVG.
    pages: Vec<String>,
    /// How many there are, also those that aren't shown.
    count: usize,
    problems: Vec<Said>,
}

impl Preview {
    pub(crate) fn of(
        sheets: &pages::Sheets,
        paper: Paper,
        language: &str,
    ) -> Result<Self, AppError> {
        let laid_out = pages::lay_out(sheets, paper, language)?;
        Ok(Preview {
            pages: laid_out.svg(MOST_PAGES, MOST_PAGE_BYTES),
            count: laid_out.count(),
            sections: vec![],
            problems: laid_out.problems,
        })
    }
}

/// What was asked for, read from the campaign.
struct Asked {
    wanted: Wanted,
    people: Vec<Loaded>,
    own: Option<template::Template>,
}

struct Made<'a> {
    sheets: Vec<(Document, &'a [Portrait])>,
    sections: Vec<(String, String)>,
    problems: Vec<Said>,
}

/// Where the game data comes from.
#[derive(Clone, Copy)]
pub(crate) enum Data<'a> {
    #[cfg(test)]
    Same(Option<&'a SqlitePool>),
    /// As each character's own house rules leave it.
    Own(&'a AppState),
}

impl Data<'_> {
    pub(crate) async fn of(self, base: &CharacterBase) -> Result<Option<SqlitePool>, AppError> {
        match self {
            #[cfg(test)]
            Data::Same(pool) => Ok(pool.cloned()),
            Data::Own(state) => {
                let house = base.build.as_ref().map(|b| b.house.clone());
                let house = house.unwrap_or_default();
                state.data_for(base.edition, &house).await
            }
        }
    }
}

pub(crate) async fn in_language(
    code: &str,
    game: Option<&SqlitePool>,
    edition: Edition,
) -> Result<Language, AppError> {
    let names = match game {
        Some(game) => names::load(game, edition, code).await?,
        None => Names::new(),
    };
    lang::language(code, names)
}

async fn read(pool: &SqlitePool, game: Data<'_>, wanted: Wanted) -> Result<Asked, AppError> {
    match wanted.characters.len() {
        0 => return Err(AppError::validation(say!("Choose a character"))),
        n if n > MOST_CHARACTERS => {
            let message = say!("Choose {most} characters at most", most = MOST_CHARACTERS);
            return Err(AppError::validation(message));
        }
        _ => {}
    }
    // Pages for the players and those that they shouldn't see aren't one file.
    let marked = game_master_only::marked(pool).await?;
    let some = wanted.characters.iter().any(|id| marked.contains(id));
    if some
        && wanted.options.kind != sheets::Kind::GameMaster
        && !wanted.characters.iter().all(|id| marked.contains(id))
    {
        return Err(AppError::validation(say!(
            "Some of these characters are for the game master only. Print them on their own, or \
             choose the summary for the game master"
        )));
    }
    let own = match &wanted.template {
        Some(path) => Some(read_template(path)?.map_err(|p| AppError::validation(p.join("\n")))?),
        None => None,
    };
    let mut people = vec![];
    for id in &wanted.characters {
        let character = get_character_db(pool, id).await?;
        let game = game.of(&character.base).await?;
        let edition = character.base.edition;
        let mut loaded = load(pool, game.as_ref(), id, character).await?;
        let known = people
            .iter()
            .find(|p: &&Loaded| p.character.base.edition == edition);
        loaded.language = match known {
            Some(other) => other.language.clone(),
            None => Arc::new(in_language(&wanted.language, game.as_ref(), edition).await?),
        };
        people.push(loaded);
    }
    Ok(Asked {
        wanted,
        people,
        own,
    })
}

impl Asked {
    fn language(&self) -> &str {
        self.people.first().map_or("en", |p| p.language.code())
    }

    fn make(&self) -> Made<'_> {
        let mut made = Made {
            sheets: vec![],
            sections: vec![],
            problems: vec![],
        };
        let options = &self.wanted.options;
        for loaded in &self.people {
            let subject = loaded.subject();
            let document = match &self.own {
                Some(own) => {
                    let (document, problems) = template::document(&subject, own, options);
                    for problem in problems.into_iter().map(Said::untranslated) {
                        if !made.problems.contains(&problem) {
                            made.problems.push(problem);
                        }
                    }
                    document
                }
                None => {
                    for choice in sheets::choices(&subject, options.kind) {
                        if !made.sections.contains(&choice) {
                            made.sections.push(choice);
                        }
                    }
                    sheets::document(&subject, options)
                }
            };
            made.sheets.push((document, &loaded.extras.portraits));
        }
        made
    }

    fn preview(&self) -> Result<Preview, AppError> {
        let made = self.make();
        let mut preview = Preview::of(&made.sheets, self.wanted.paper, self.language())?;
        preview.sections = made.sections;
        preview.problems = [made.problems, preview.problems].concat();
        Ok(preview)
    }

    fn file(&self, format: Format) -> Result<Vec<u8>, AppError> {
        let sheets = self.make().sheets;
        match format {
            Format::Pdf => pages::lay_out(&sheets, self.wanted.paper, self.language())?.pdf(),
            Format::Html => Ok(html::render(&sheets, self.language()).into_bytes()),
            Format::Text => {
                let documents: Vec<Document> = sheets.into_iter().map(|(d, _)| d).collect();
                Ok(text::render(&documents).into_bytes())
            }
        }
    }
}

/// The template, or what is wrong with its text.
fn read_template(path: &Path) -> Result<Result<template::Template, Vec<String>>, AppError> {
    let mut text = vec![];
    // One byte more than allowed shows that it is too large.
    let most = template::MOST_BYTES as u64 + 1;
    std::fs::File::open(path)?
        .take(most)
        .read_to_end(&mut text)?;
    Ok(match String::from_utf8(text) {
        Ok(text) => template::parse(&text),
        Err(_) => Err(vec!["It isn't a text in UTF-8, or too large".to_string()]),
    })
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct OwnSheet {
    path: PathBuf,
    /// Its file's name while it can't be read.
    name: String,
    editions: Vec<Edition>,
    problems: Vec<String>,
}

impl OwnSheet {
    /// With the name of the plugin it comes with.
    pub(super) fn of(self, plugin: &str) -> Self {
        let name = format!("{plugin}: {}", self.name);
        OwnSheet { name, ..self }
    }
}

pub(super) fn own_sheets(folder: &Path) -> Result<Vec<OwnSheet>, AppError> {
    let mut paths = vec![];
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        // A pipe or the like would never end.
        if path.extension().is_some_and(|e| e == ENDING) && path.is_file() {
            paths.push(path);
        }
    }
    if paths.len() > MOST_TEMPLATES {
        let message = format!("The folder has more than {MOST_TEMPLATES} sheets");
        return Err(AppError::validation(message));
    }
    paths.sort();
    let read = |path: PathBuf| {
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        let bad = |problems| OwnSheet {
            name: file.to_string(),
            problems,
            ..Default::default()
        };
        let sheet = match read_template(&path) {
            Ok(Ok(template)) => OwnSheet {
                name: template.name,
                editions: template.editions,
                ..Default::default()
            },
            Ok(Err(problems)) => bad(problems),
            Err(error) => bad(vec![error.message]),
        };
        OwnSheet { path, ..sheet }
    };
    Ok(paths.into_iter().map(read).collect())
}

/// The player's own sheets in a folder.
#[tauri::command]
pub async fn list_own_sheets(folder: PathBuf) -> Result<Vec<OwnSheet>, AppError> {
    own_sheets(&folder)
}

/// Puts one to start from into the folder. Never replaces a file.
#[tauri::command]
pub async fn write_example_sheet(folder: PathBuf) -> Result<(), AppError> {
    let path = folder.join(format!("example.{ENDING}"));
    let mut file = std::fs::File::create_new(path)?;
    Ok(std::io::Write::write_all(
        &mut file,
        template::EXAMPLE.as_bytes(),
    )?)
}

/// Sheets take a moment to make, so that is done beside everything else.
pub(crate) async fn beside<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    let work = || {
        let done = work();
        // Typst keeps what it worked out for the next time. This forgets what is older.
        comemo::evict(2);
        done
    };
    let done = tokio::task::spawn_blocking(work).await;
    done.map_err(|e| AppError::validation(format!("The sheet couldn't be laid out: {e}")))?
}

async fn preview_db(
    pool: &SqlitePool,
    game: Data<'_>,
    wanted: Wanted,
) -> Result<Preview, AppError> {
    let asked = read(pool, game, wanted).await?;
    beside(move || asked.preview()).await
}

/// The sheet as a file's content. The preview has told what is wrong with it.
pub(super) async fn file_db(
    pool: &SqlitePool,
    game: Data<'_>,
    wanted: Wanted,
    format: Format,
) -> Result<Vec<u8>, AppError> {
    let asked = read(pool, game, wanted).await?;
    beside(move || asked.file(format)).await
}

#[tauri::command]
pub async fn preview_sheet(
    state: State<'_, AppState>,
    wanted: Wanted,
) -> Result<Preview, AppError> {
    let pool = get_pool(&state).await?;
    preview_db(&pool, Data::Own(&state), wanted).await
}

#[tauri::command]
pub async fn save_sheet(
    state: State<'_, AppState>,
    wanted: Wanted,
    format: Format,
    path: String,
) -> Result<(), AppError> {
    let pool = get_pool(&state).await?;
    let content = file_db(&pool, Data::Own(&state), wanted, format).await?;
    tokio::fs::write(&path, content).await?;
    Ok(())
}

/// Opens the PDF in the computer's own program for them, which can print it. The windows that the
/// app has on Linux, macOS and Windows each print pages in another way.
#[tauri::command]
pub async fn print_sheet(state: State<'_, AppState>, wanted: Wanted) -> Result<(), AppError> {
    let pool = get_pool(&state).await?;
    let content = file_db(&pool, Data::Own(&state), wanted, Format::Pdf).await?;
    let mut file = tempfile::Builder::new()
        .prefix("personafix-")
        .suffix(".pdf")
        .tempfile()?;
    std::io::Write::write_all(&mut file, &content)?;
    // The other program reads it after this one is done with it.
    let (_, path) = file.keep().map_err(|e| e.error)?;
    open::that_detached(&path)?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::commands::campaign::create_campaign_db;
    use crate::commands::character::create_character_db;
    use crate::commands::import_export::import_chummer_character_db;
    use crate::commands::test_support::setup_test_db;
    use personafix_core::model::attributes::Metatype;
    use personafix_core::model::items::OwnedItem;
    use personafix_core::sheets::Kind;

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    pub(crate) async fn game() -> SqlitePool {
        let url = format!("sqlite:{}?mode=ro", root().join("game_data.db").display());
        SqlitePool::connect(&url).await.unwrap()
    }

    fn find(folder: &Path, extension: &str, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                find(&path, extension, out);
            } else if path.extension().is_some_and(|e| e == extension) {
                out.push(path);
            }
        }
        out.sort();
    }

    /// Every character that comes with Chummer, as if just imported.
    pub(crate) async fn saves(edition: &str, game: &SqlitePool) -> Vec<(String, Loaded)> {
        let (folder, extension) = match edition {
            "SR4" => ("vendor/ChummerGenSR4/bin/saves", "chum"),
            _ => ("vendor/chummer5a/Chummer.Tests/TestFiles", "chum5"),
        };
        let mut files = vec![];
        find(&root().join(folder), extension, &mut files);
        let pool = setup_test_db().await;
        let made = create_campaign_db(&pool, "c1", "Campaign", edition).await;
        made.unwrap();
        let mut out = vec![];
        for file in files {
            let path = file.to_str().unwrap();
            let id = import_chummer_character_db(&pool, game, "c1", path).await;
            let id = id.unwrap_or_else(|e| panic!("{path}: {e}"));
            let name = file.file_stem().unwrap().to_str().unwrap().to_string();
            let character = get_character_db(&pool, &id).await.unwrap();
            let loaded = load(&pool, Some(game), &id, character).await;
            out.push((name, loaded.unwrap()));
        }
        out
    }

    fn names(items: &[OwnedItem], out: &mut Vec<String>) {
        for i in items {
            // Empty places for weapons have things called this in them.
            if i.name != "None" {
                out.push(i.name.clone());
            }
            // Some powers have a formula there, which the sheet works out.
            if i.kind != "critterpowers/powers" {
                out.push(i.choice.clone());
            }
            names(&i.children, out);
        }
    }

    /// All the words a player would miss.
    fn wanted(loaded: &Loaded) -> Vec<String> {
        let base = &loaded.character.base;
        let mut out = vec![base.name.clone(), base.metatype.name().to_string()];
        names(&base.items, &mut out);
        out.extend(
            base.qualities
                .iter()
                .flat_map(|q| [q.name.clone(), q.choice.clone()]),
        );
        out.extend(base.skills.iter().map(|s| s.name.clone()));
        let special = base.skills.iter().flat_map(|s| &s.specializations);
        out.extend(special.map(|s| s.name.clone()));
        out.extend(base.skill_groups.iter().map(|g| g.name.clone()));
        out.extend(base.knowledge_skills.iter().map(|k| k.name.clone()));
        out.extend(
            base.spells
                .iter()
                .flat_map(|s| [s.name.clone(), s.choice.clone()]),
        );
        out.extend(
            base.adept_powers
                .iter()
                .flat_map(|p| [p.name.clone(), p.choice.clone()]),
        );
        out.extend(base.complex_forms.iter().map(|f| f.name.clone()));
        for c in &base.contacts {
            out.extend([&c.name, &c.archetype, &c.location, &c.notes].map(String::clone));
        }
        let d = &loaded.extras.details;
        out.extend(
            [&d.alias, &d.eyes, &d.background, &d.description, &d.concept].map(String::clone),
        );
        out.push(base.notes.clone());
        out.extend(loaded.accounts.lines.iter().map(|l| l.reason.to_string()));
        // Tags in the middle are left out.
        for line in &loaded.character.unapplied {
            let parts = [line.split(": ").next(), line.split(": ").last()];
            out.extend(parts.into_iter().flatten().map(str::to_string));
        }
        out
    }

    fn squeezed(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// Two invented characters in a campaign.
    async fn two() -> SqlitePool {
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR5")
            .await
            .unwrap();
        for (id, name) in [("a", "Testa"), ("b", "Testb")] {
            create_character_db(&pool, id, "c1", &Edition::SR5, name, &Metatype::Human, None)
                .await
                .unwrap();
        }
        pool
    }

    fn both(kind: Kind) -> Wanted {
        Wanted {
            characters: vec!["a".to_string(), "b".to_string()],
            options: Options {
                kind,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn several_characters_are_shown_and_saved_together() {
        let pool = two().await;
        let preview = preview_db(&pool, Data::Same(None), both(Kind::Short))
            .await
            .unwrap();
        assert_eq!((preview.count, preview.pages.len()), (2, 2));
        assert!(preview.pages[0].starts_with("<svg"));
        assert!(preview.sections.iter().any(|(id, _)| id == "attributes"));

        let file = |format| file_db(&pool, Data::Same(None), both(Kind::Short), format);
        assert!(file(Format::Pdf).await.unwrap().starts_with(b"%PDF"));
        for format in [Format::Html, Format::Text] {
            let text = String::from_utf8(file(format).await.unwrap()).unwrap();
            assert!(text.contains("Testa") && text.contains("Testb"));
        }
    }

    #[tokio::test]
    async fn own_sheets_come_from_a_folder() {
        let folder = tempfile::tempdir().unwrap();
        let at = folder.path();
        write_example_sheet(at.to_path_buf()).await.unwrap();
        assert!(write_example_sheet(at.to_path_buf()).await.is_err());
        std::fs::write(at.join("bad.sheet"), "name: Bad\n\n@run\n").unwrap();
        std::fs::write(at.join("raw.sheet"), [0xff, 0xfe, 0x00]).unwrap();
        std::fs::write(at.join("other.txt"), "name: Other").unwrap();
        let found = own_sheets(at).unwrap();
        let names: Vec<_> = found.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["bad.sheet", "Example", "raw.sheet"]);
        assert_eq!(found[0].problems, ["Line 3: \"@run\" isn't known"]);
        assert!(found[1].problems.is_empty() && !found[2].problems.is_empty());

        let pool = two().await;
        let mut wanted = both(Kind::Full);
        wanted.template = Some(at.join("example.sheet"));
        let text = file_db(&pool, Data::Same(None), wanted.clone(), Format::Text)
            .await
            .unwrap();
        assert!(String::from_utf8(text).unwrap().contains("SR5 · Human"));
        assert_eq!(
            preview_db(&pool, Data::Same(None), wanted.clone())
                .await
                .unwrap()
                .count,
            2
        );
        wanted.template = Some(at.join("bad.sheet"));
        let refused = preview_db(&pool, Data::Same(None), wanted)
            .await
            .unwrap_err();
        assert!(refused.message.contains("Line 3"));
    }

    /// Whatever a template asks for, there is an end to it.
    #[tokio::test]
    async fn greedy_templates_have_an_end() {
        let pool = two().await;
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("greedy.sheet");
        let columns = "|".repeat(21);
        for line in [
            &format!("{columns}\n"),
            "## a\na\n",
            "@section attributes\n",
        ] {
            let most = template::MOST_BYTES - 20;
            let text = format!("name: Greedy\n\n{}", line.repeat(most / line.len()));
            std::fs::write(&path, text).unwrap();
            let mut wanted = both(Kind::Full);
            wanted.characters.pop();
            wanted.template = Some(path.clone());
            let preview = preview_db(&pool, Data::Same(None), wanted.clone())
                .await
                .unwrap();
            let size: usize = preview.pages.iter().map(String::len).sum();
            assert_eq!(preview.pages.len(), MOST_PAGES.min(preview.count));
            assert!(preview.count < 500 && size < 20_000_000, "{line}: {size}");
            let page = file_db(&pool, Data::Same(None), wanted, Format::Html)
                .await
                .unwrap();
            assert!(page.len() < 2_000_000, "{line}: {}", page.len());
        }
    }

    #[tokio::test]
    async fn a_sheet_needs_a_known_character() {
        let pool = two().await;
        let none = preview_db(&pool, Data::Same(None), Wanted::default()).await;
        assert_eq!(none.unwrap_err().message, "Choose a character");
        let mut unknown = both(Kind::Full);
        unknown.characters.push("nobody".to_string());
        assert!(preview_db(&pool, Data::Same(None), unknown).await.is_err());
        let mut many = both(Kind::Full);
        many.characters = vec!["a".to_string(); MOST_CHARACTERS + 1];
        assert!(preview_db(&pool, Data::Same(None), many).await.is_err());
    }

    #[tokio::test]
    #[ignore = "needs vendor/ and game_data.db"]
    async fn the_full_sheet_has_everything() {
        let game = game().await;
        let (mut looked_for, mut missing) = (0, vec![]);
        for (edition, least) in [("SR4", 398), ("SR5", 34)] {
            let saves = saves(edition, &game).await;
            assert!(saves.len() >= least);
            for (name, loaded) in &saves {
                let made = sheets::document(&loaded.subject(), &Options::default());
                let sheet = squeezed(&text::render(&[made]));
                for word in wanted(loaded).iter().map(|w| squeezed(w)) {
                    looked_for += 1;
                    if !sheet.contains(&word) {
                        missing.push(format!("{name}: {word:.80}"));
                    }
                }
            }
        }
        println!("{looked_for} words");
        assert!(looked_for > 20_000, "{looked_for}");
        let shown = missing.iter().take(40).cloned().collect::<Vec<_>>();
        assert!(
            missing.is_empty(),
            "{}\n{}",
            missing.len(),
            shown.join("\n")
        );
    }

    /// The titles and labels in it, and short names of attributes.
    fn labels(value: &serde_json::Value, out: &mut Vec<String>) {
        match value {
            serde_json::Value::String(text) => {
                let codes = ["BOD", "AGI", "STR", "MAG", "RES", "WIL + CHA", "RES + WIL"];
                out.extend(codes.contains(&text.as_str()).then(|| text.clone()));
            }
            serde_json::Value::Array(all) => all.iter().for_each(|v| labels(v, out)),
            serde_json::Value::Object(all) => {
                for (key, value) in all {
                    match value.as_str() {
                        Some(text) if key == "label" || key == "title" => out.push(text.into()),
                        _ => labels(value, out),
                    }
                }
            }
            _ => {}
        }
    }

    #[tokio::test]
    #[ignore = "needs vendor/ and game_data.db"]
    async fn german_has_every_title_and_label() {
        let mut left = std::collections::BTreeSet::new();
        let game = game().await;
        for edition in ["SR4", "SR5"] {
            for (_, mut loaded) in saves(edition, &game).await {
                let german = lang::language("de", Names::new()).unwrap();
                loaded.language = Arc::new(german.with_marks());
                let document = sheets::document(&loaded.subject(), &Options::default());
                let mut all = vec![];
                labels(&serde_json::to_value(&document.sections).unwrap(), &mut all);
                assert!(all.len() > 50);
                left.extend(
                    all.into_iter()
                        .filter(|l| !l.is_empty() && !l.contains('⟦')),
                );
            }
        }
        assert!(left.is_empty(), "{left:?}");
    }
}
