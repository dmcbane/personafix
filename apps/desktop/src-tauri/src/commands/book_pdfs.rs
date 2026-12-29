//! The user's own books as PDFs, for reading in the app. Where they are is known on this computer
//! only, and what is in them only goes on the screen.

use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use personafix_core::model::edition::Edition;
use personafix_core::say;
use personafix_data::book_files::{Found, Title, find};
use personafix_data::layer;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tauri::State;
use tauri::ipc::Response;

use super::house_rules::{own_file, read_list, write_list};
use super::{get_game_pool, original_data, parse_edition};
use crate::error::AppError;
use crate::state::AppState;

const KEPT: &str = "own_books.json";
/// A folder with more isn't one of books, but perhaps the whole disk.
const MOST_ENTRIES: usize = 20_000;
const DEEPEST: usize = 6;
const BIGGEST_PART: u64 = 8 << 20;

/// What the user has said about their books.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    folder: Option<PathBuf>,
    /// By edition and code, such as "SR5 RG". Empty: none of the files is it.
    files: BTreeMap<String, String>,
    /// How far the count of pages of a file is ahead of the printed numbers.
    ahead: BTreeMap<String, i32>,
    /// The same as the app has worked it out, and for which version of the file.
    worked_out: BTreeMap<String, (u64, i32)>,
}

/// One change at a time, or one of two could get lost.
static CHANGING: Mutex<()> = Mutex::new(());

impl Kept {
    fn read(at: &Path) -> Result<Self, AppError> {
        Ok(read_list(at)?.pop().unwrap_or_default())
    }

    fn write(&self, at: &Path) -> Result<(), AppError> {
        write_list(at, std::slice::from_ref(self))
    }

    fn change(
        at: &Path,
        change: impl FnOnce(&mut Self) -> Result<(), AppError>,
    ) -> Result<Self, AppError> {
        // Whoever failed while holding it has left the file whole.
        let _turn = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
        let mut kept = Self::read(at)?;
        change(&mut kept)?;
        kept.write(at)?;
        Ok(kept)
    }

    /// `ahead`: none lets the app work it out anew.
    fn say_pages(&mut self, file: String, ahead: Option<i32>) -> Result<(), AppError> {
        path_of(self, &file)?;
        self.worked_out.remove(&file);
        match ahead {
            Some(ahead) => self.ahead.insert(file, ahead),
            None => self.ahead.remove(&file),
        };
        Ok(())
    }

    fn folder(&self) -> Result<&Path, AppError> {
        let folder = self.folder.as_deref();
        folder.ok_or_else(|| AppError::validation(say!("No folder with your books is chosen")))
    }
}

fn of(title: &Title) -> String {
    format!("{} {}", title.edition, title.code)
}

fn cant_read(path: &Path, e: std::io::Error) -> AppError {
    AppError {
        said: None,
        kind: "io".to_string(),
        message: format!("Can't read {}: {e}", path.display()),
    }
}

/// All PDFs below a folder, by what comes after it, and the folders in it that can't be read.
fn pdfs(folder: &Path) -> Result<(Vec<String>, Vec<String>), AppError> {
    let (mut files, mut closed) = (vec![], vec![]);
    let mut left = MOST_ENTRIES;
    let mut open = vec![(folder.to_path_buf(), String::new(), 0)];
    while let Some((path, name, depth)) = open.pop() {
        let entries = match std::fs::read_dir(&path) {
            Ok(entries) => entries,
            Err(e) if depth == 0 => return Err(cant_read(&path, e)),
            Err(_) => {
                closed.push(name);
                continue;
            }
        };
        for entry in entries {
            let entry = entry.map_err(|e| cant_read(&path, e))?;
            left = left.checked_sub(1).ok_or_else(|| {
                AppError::validation(say!(
                    "There are too many files in this folder. Choose one that only has your books"
                ))
            })?;
            // One whose name isn't text can't be asked for by it.
            let Ok(own) = entry.file_name().into_string() else {
                continue;
            };
            if own.starts_with('.') {
                continue;
            }
            let inside = match name.is_empty() {
                true => own,
                false => format!("{name}/{own}"),
            };
            // Links to folders aren't followed, as they can lead in a circle.
            let is_folder = entry.file_type().is_ok_and(|t| t.is_dir());
            if is_folder && depth < DEEPEST {
                open.push((entry.path(), inside, depth + 1));
            } else if !is_folder && inside.to_lowercase().ends_with(".pdf") {
                files.push(inside);
            }
        }
    }
    files.sort();
    closed.sort();
    Ok((files, closed))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shelved {
    pub edition: Edition,
    pub code: String,
    pub name: String,
    pub file: Option<String>,
    /// The user has said which.
    pub chosen: bool,
    /// Their names don't say of which edition they are.
    pub unclear: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Shelf {
    pub folder: Option<String>,
    pub books: Vec<Shelved>,
    pub files: Vec<String>,
    /// Folders in it that can't be read.
    pub closed: Vec<String>,
}

fn shelf(kept: &Kept, titles: Vec<Title>) -> Result<Shelf, AppError> {
    let (files, closed) = match &kept.folder {
        Some(folder) => pdfs(folder)?,
        None => Default::default(),
    };
    let found = find(&titles, &files);
    let shelved = |(title, found): (Title, Found)| {
        let said = kept.files.get(&of(&title));
        // One that is gone doesn't count any more.
        let said = said.filter(|f| f.is_empty() || files.contains(f));
        let (file, unclear) = match (said, found) {
            (Some(file), _) => (Some(file.clone()).filter(|f| !f.is_empty()), vec![]),
            (None, Found::One(file)) => (Some(file), vec![]),
            (None, Found::Unclear(all)) => (None, all),
            (None, Found::None) => (None, vec![]),
        };
        Shelved {
            edition: title.edition,
            code: title.code,
            name: title.name,
            file,
            chosen: said.is_some(),
            unclear,
        }
    };
    Ok(Shelf {
        books: titles.into_iter().zip(found).map(shelved).collect(),
        folder: kept.folder.as_ref().map(|f| f.display().to_string()),
        files,
        closed,
    })
}

/// The books of all editions. `view`: the game data as the table uses them, which can have more.
async fn titles(game: &SqlitePool, view: &SqlitePool) -> Result<Vec<Title>, AppError> {
    let mut all: Vec<Title> = vec![];
    for edition in [Edition::SR4, Edition::SR5, Edition::SR6] {
        for pool in [game, view] {
            for book in layer::books(pool, edition).await? {
                if !all
                    .iter()
                    .any(|t| t.edition == edition && t.code == book.code)
                {
                    all.push(Title {
                        edition,
                        code: book.code,
                        name: book.name,
                    });
                }
            }
        }
    }
    Ok(all)
}

/// What is needed for reading in a file.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Opened {
    pub file: String,
    pub size: u64,
    /// When it was changed, so that parts of two versions aren't mixed.
    pub changed: u64,
    /// Said by the user or worked out before, see [`Kept`].
    pub ahead: Option<i32>,
}

/// Only a name below the folder, and only a PDF.
fn path_of(kept: &Kept, file: &str) -> Result<PathBuf, AppError> {
    let name = Path::new(file);
    let plain = name.components().all(|c| matches!(c, Component::Normal(_)));
    if !plain || !file.to_lowercase().ends_with(".pdf") {
        return Err(AppError::validation(say!("This isn't one of your books")));
    }
    Ok(kept.folder()?.join(name))
}

fn state_of(path: &Path) -> Result<(std::fs::File, u64, u64), AppError> {
    let wrong = |e| cant_read(path, e);
    let file = std::fs::File::open(path).map_err(wrong)?;
    let about = file.metadata().map_err(wrong)?;
    if !about.is_file() {
        return Err(AppError::validation(say!("This isn't one of your books")));
    }
    let changed = about.modified().map_err(wrong)?;
    let since = changed.duration_since(UNIX_EPOCH).unwrap_or_default();
    Ok((file, about.len(), since.as_millis() as u64))
}

fn open(kept: &Kept, file: &str) -> Result<Opened, AppError> {
    let (_, size, changed) = state_of(&path_of(kept, file)?)?;
    let worked_out = kept.worked_out.get(file).filter(|(of, _)| *of == changed);
    let said = kept.ahead.get(file).copied();
    Ok(Opened {
        file: file.to_string(),
        size,
        changed,
        ahead: said.or(worked_out.map(|(_, ahead)| *ahead)),
    })
}

/// A part of a file that is open.
#[derive(Debug, Deserialize)]
pub struct Part {
    file: String,
    size: u64,
    changed: u64,
    start: u64,
    length: u64,
}

fn part_of(kept: &Kept, part: &Part) -> Result<Vec<u8>, AppError> {
    let path = path_of(kept, &part.file)?;
    let (mut file, size, changed) = state_of(&path)?;
    if (size, changed) != (part.size, part.changed) {
        return Err(AppError::validation(say!(
            "The file has changed. Open the book again"
        )));
    }
    let length = part.length.min(BIGGEST_PART);
    let mut bytes = Vec::with_capacity(length as usize);
    let read = file
        .seek(SeekFrom::Start(part.start))
        .and_then(|_| file.take(length).read_to_end(&mut bytes));
    read.map_err(|e| cant_read(&path, e))?;
    Ok(bytes)
}

/// Files can be on a slow disk or in the network.
async fn aside<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    let done = tokio::task::spawn_blocking(work).await;
    done.map_err(|e| AppError {
        said: None,
        kind: "io".to_string(),
        message: e.to_string(),
    })?
}

async fn all_titles(state: &State<'_, AppState>) -> Result<Vec<Title>, AppError> {
    let game = original_data(state).await?;
    titles(&game, &get_game_pool(state).await?).await
}

#[tauri::command]
pub async fn book_shelf(state: State<'_, AppState>) -> Result<Shelf, AppError> {
    let titles = all_titles(&state).await?;
    aside(move || shelf(&Kept::read(&own_file(KEPT)?)?, titles)).await
}

/// `folder`: null takes it away. What was said about files stays.
#[tauri::command]
pub async fn set_book_folder(
    folder: Option<String>,
    state: State<'_, AppState>,
) -> Result<Shelf, AppError> {
    let titles = all_titles(&state).await?;
    aside(move || {
        let mut now = Shelf::default();
        Kept::change(&own_file(KEPT)?, |kept| {
            kept.folder = folder.map(PathBuf::from);
            // One that can't be read isn't kept.
            now = shelf(kept, titles)?;
            Ok(())
        })?;
        Ok(now)
    })
    .await
}

/// `file`: null lets the app look for it, and an empty one says that it isn't there.
#[tauri::command]
pub async fn set_book_file(
    edition: String,
    code: String,
    file: Option<String>,
    state: State<'_, AppState>,
) -> Result<Shelf, AppError> {
    let name = format!("{} {code}", parse_edition(&edition)?);
    let titles = all_titles(&state).await?;
    aside(move || {
        let kept = Kept::change(&own_file(KEPT)?, |kept| {
            match file {
                Some(file) => {
                    if !file.is_empty() {
                        path_of(kept, &file)?;
                    }
                    kept.files.insert(name, file);
                }
                None => {
                    kept.files.remove(&name);
                }
            }
            Ok(())
        })?;
        shelf(&kept, titles)
    })
    .await
}

/// `ahead`: null lets the app work it out.
#[tauri::command]
pub async fn set_book_pages(file: String, ahead: Option<i32>) -> Result<(), AppError> {
    aside(move || Kept::change(&own_file(KEPT)?, |kept| kept.say_pages(file, ahead)).map(drop))
        .await
}

/// What the app has worked out, as that can take a while. `changed`: of which version of the file.
#[tauri::command]
pub async fn keep_book_pages(file: String, changed: u64, ahead: i32) -> Result<(), AppError> {
    aside(move || {
        let keep = |kept: &mut Kept| {
            path_of(kept, &file)?;
            kept.worked_out.insert(file, (changed, ahead));
            Ok(())
        };
        Kept::change(&own_file(KEPT)?, keep).map(drop)
    })
    .await
}

#[tauri::command]
pub async fn open_book(file: String) -> Result<Opened, AppError> {
    aside(move || open(&Kept::read(&own_file(KEPT)?)?, &file)).await
}

/// The bytes as they are.
#[tauri::command]
pub async fn read_book(part: Part) -> Result<Response, AppError> {
    let read = move || part_of(&Kept::read(&own_file(KEPT)?)?, &part);
    aside(read).await.map(Response::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title(edition: Edition, code: &str, name: &str) -> Title {
        Title {
            edition,
            code: code.to_string(),
            name: name.to_string(),
        }
    }

    fn write(folder: &Path, file: &str, text: &str) {
        let path = folder.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn kept(folder: &Path) -> Kept {
        Kept {
            folder: Some(folder.to_path_buf()),
            ..Default::default()
        }
    }

    #[test]
    fn books_are_shelved_and_the_user_has_the_last_word() {
        let dir = tempfile::tempdir().unwrap();
        for file in [
            "5e/Honk & Run.pdf",
            "SR4 Pond.PDF",
            "Twice.pdf",
            ".hidden.pdf",
            "notes.txt",
        ] {
            write(dir.path(), file, "x");
        }
        let titles = || {
            vec![
                title(Edition::SR4, "P", "Pond"),
                title(Edition::SR4, "T", "Twice"),
                title(Edition::SR5, "HR", "Honk & Run"),
                title(Edition::SR5, "T", "Twice"),
            ]
        };
        let mut kept = kept(dir.path());
        let now = |kept: &Kept| {
            let shelf = shelf(kept, titles()).unwrap();
            let files = shelf
                .books
                .iter()
                .map(|b| b.file.clone().unwrap_or_default());
            (files.collect::<Vec<_>>(), shelf)
        };
        let (files, all) = now(&kept);
        assert_eq!(files, ["SR4 Pond.PDF", "", "5e/Honk & Run.pdf", ""]);
        assert_eq!(
            all.files,
            ["5e/Honk & Run.pdf", "SR4 Pond.PDF", "Twice.pdf"]
        );
        assert_eq!(all.books[1].unclear, ["Twice.pdf"]);

        for (book, file) in [
            ("SR4 T", "Twice.pdf"),
            ("SR4 P", ""),
            ("SR5 HR", "gone.pdf"),
        ] {
            kept.files.insert(book.to_string(), file.to_string());
        }
        let (files, all) = now(&kept);
        assert_eq!(files, ["", "Twice.pdf", "5e/Honk & Run.pdf", ""]);
        let chosen: Vec<_> = all.books.iter().map(|b| b.chosen).collect();
        assert_eq!(chosen, [true, true, false, false]);

        kept.folder = None;
        assert_eq!(now(&kept).1.files, Vec::<String>::new());
        kept.folder = Some(dir.path().join("nowhere"));
        assert!(shelf(&kept, titles()).is_err());
    }

    #[test]
    fn what_was_said_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join("own/own_books.json");
        assert_eq!(Kept::read(&at).unwrap(), Kept::default());
        let mut kept = kept(dir.path());
        kept.ahead.insert("a.pdf".to_string(), -2);
        kept.write(&at).unwrap();
        assert_eq!(Kept::read(&at).unwrap(), kept);
    }

    #[test]
    fn only_books_in_the_folder_can_be_read() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("books");
        write(&folder, "a/One.pdf", "0123456789");
        write(&folder, "notes.txt", "Mine");
        write(dir.path(), "secret.pdf", "Mine");
        std::fs::create_dir(folder.join("folder.pdf")).unwrap();
        let mut kept = kept(&folder);
        kept.ahead.insert("a/One.pdf".to_string(), 2);
        let book = open(&kept, "a/One.pdf").unwrap();
        assert_eq!((book.size, book.ahead), (10, Some(2)));
        let part = |file: &str, start, length| Part {
            file: file.to_string(),
            size: book.size,
            changed: book.changed,
            start,
            length,
        };
        let read = |part: Part| part_of(&kept, &part);
        assert_eq!(read(part("a/One.pdf", 2, 3)).unwrap(), b"234");
        assert_eq!(read(part("a/One.pdf", 8, u64::MAX)).unwrap(), b"89");
        assert_eq!(read(part("a/One.pdf", 99, 3)).unwrap(), b"");
        let outside = dir.path().join("secret.pdf");
        for file in [
            "../secret.pdf",
            "a/../../secret.pdf",
            outside.to_str().unwrap(),
            "notes.txt",
            "folder.pdf",
            "",
        ] {
            assert!(open(&kept, file).is_err(), "{file}");
            assert!(read(part(file, 0, 3)).is_err(), "{file}");
        }
        // What the user says counts more than what was worked out, which is only for this version.
        let file = "a/One.pdf".to_string();
        let ahead = |kept: &Kept| open(kept, "a/One.pdf").unwrap().ahead;
        let mut other = kept.clone();
        other.worked_out.insert(file.clone(), (book.changed, 5));
        assert_eq!(ahead(&other), Some(2));
        other.ahead.clear();
        assert_eq!(ahead(&other), Some(5));
        let mut older = other.clone();
        older.worked_out.insert(file.clone(), (book.changed + 1, 5));
        assert_eq!(ahead(&older), None);
        other.say_pages(file.clone(), None).unwrap();
        assert_eq!(ahead(&other), None);
        other.say_pages(file, Some(-1)).unwrap();
        assert_eq!(ahead(&other), Some(-1));

        write(&folder, "a/One.pdf", "Another version");
        assert!(read(part("a/One.pdf", 2, 3)).is_err());
        assert!(open(&Kept::default(), "a/One.pdf").is_err());
    }

    /// The folder and what was said about it are in one file of this computer. Whoever reads it
    /// elsewhere must first make sure that it doesn't get into anything that is saved or sent.
    #[test]
    fn nothing_else_knows_where_the_books_are() {
        fn all(folder: PathBuf, out: &mut Vec<PathBuf>) {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                match path.is_dir() {
                    true => all(path, out),
                    false => out.push(path),
                }
            }
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let mut files = vec![];
        for folder in ["apps/desktop/src-tauri/src", "crates"] {
            all(root.join(folder), &mut files);
        }
        let knows = |path: &&PathBuf| {
            let text = std::fs::read(path).unwrap();
            let text = String::from_utf8_lossy(&text);
            [KEPT, "book_pdfs::Kept"]
                .iter()
                .any(|word| text.contains(word))
        };
        let names: Vec<_> = files.iter().filter(knows).map(|p| p.file_name()).collect();
        assert_eq!(names, [Some("book_pdfs.rs".as_ref())]);
    }
}
