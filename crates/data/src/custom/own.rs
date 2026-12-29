//! Folders with custom data that the app makes and writes. Each is in the app's own place under
//! its id, and has a mark, without which nothing is ever written or deleted. Files are replaced at
//! once, and folders are finished before they get their name, so that a crash leaves what was there.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use personafix_core::model::{edition::Edition, said::Said};
use personafix_core::say;
use quick_xml::escape::escape;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use tempfile::{NamedTempFile, TempDir};

use super::{
    entries,
    folder::{BIGGEST_FOLDER, Content, Does, Folder, LONGEST_NAME, Other, decode, purpose, read},
};
use crate::{DataError, DataResult, catalog::identify, xml::parse_xml};

const MARK: &str = "personafix.own";
const MANIFEST: &str = "manifest.xml";
/// Of the mark and of an exported file.
const FORMAT: u32 = 1;
const MOST_FILES: usize = 300;

fn invalid(text: String) -> DataError {
    DataError::Invalid(text)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Mark {
    format: u32,
    edition: Edition,
}

/// What a folder says of itself.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct About {
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
}

impl About {
    fn check(&self) -> DataResult<()> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err(DataError::from(say!("Give the folder a name")));
        }
        let odd = |text: &str| {
            text.chars()
                .any(|c| c.is_control() && c != '\n' && c != '\t')
        };
        if name.chars().count() > LONGEST_NAME || self.version.chars().count() > 30 {
            return Err(DataError::from(say!("The name or the version is too long")));
        }
        if self.description.chars().count() > 2000 {
            return Err(DataError::from(say!(
                "The description is longer than 2000 characters"
            )));
        }
        if odd(name) || odd(&self.version) || odd(&self.description) {
            return Err(DataError::from(say!(
                "There are characters in the text that can't be kept"
            )));
        }
        Ok(())
    }
}

/// An entry as a file of an own folder has it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// "": not in a file yet.
    #[serde(default)]
    pub file: String,
    pub kind: String,
    /// It is a new one. Otherwise it takes the place of one of the game data.
    pub adds: bool,
    pub data: Value,
}

/// One file with everything of a folder, for others.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bundle {
    /// How such files are known.
    personafix: String,
    format: u32,
    pub edition: Edition,
    pub id: String,
    #[serde(flatten)]
    pub about: About,
    #[serde(default)]
    needs: Vec<Link>,
    #[serde(default)]
    not_with: Vec<Link>,
    /// JSON files as they are, XML files as text.
    files: BTreeMap<String, Value>,
}

const KNOWN_AS: &str = "custom data";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Link {
    id: String,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    least: Option<Vec<u32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    most: Option<Vec<u32>>,
}

impl From<&Other> for Link {
    fn from(o: &Other) -> Link {
        Link {
            id: o.id.clone(),
            name: o.name.clone(),
            least: o.least.clone(),
            most: o.most.clone(),
        }
    }
}

/// `<manifest>` in the form that other apps read too.
fn manifest(id: &str, about: &About, needs: &[Link], not_with: &[Link]) -> String {
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<manifest>\n  <name>{}</name>\n  \
         <guid>{id}</guid>\n  <version>{}</version>\n  <descriptions>\n    <description>\n      \
         <text>{}</text>\n      <lang>en-us</lang>\n    </description>\n  </descriptions>\n",
        escape(about.name.trim()),
        escape(about.version.trim()),
        escape(about.description.trim()),
    );
    for (list, tag, all) in [
        ("dependencies", "dependency", needs),
        ("incompatibilities", "incompatibility", not_with),
    ] {
        out.push_str(&format!("  <{list}>\n"));
        for one in all {
            let version = |tag: &str, v: &Option<Vec<u32>>| match v {
                None => String::new(),
                Some(v) => {
                    let v: Vec<String> = v.iter().map(u32::to_string).collect();
                    format!("<{tag}>{}</{tag}>", v.join("."))
                }
            };
            out.push_str(&format!(
                "    <{tag}><name>{}</name><guid>{}</guid>{}{}</{tag}>\n",
                escape(&one.name),
                escape(&one.id),
                version("minversion", &one.least),
                version("maxversion", &one.most),
            ));
        }
        out.push_str(&format!("  </{list}>\n"));
    }
    out + "</manifest>\n"
}

/// Replaces a file, or makes it.
fn write(folder: &Path, name: &str, content: &[u8]) -> DataResult<()> {
    let mut file = NamedTempFile::new_in(folder)?;
    file.write_all(content)?;
    file.as_file().sync_all()?;
    file.persist(folder.join(name)).map_err(|e| e.error)?;
    Ok(())
}

/// Whether it can be the name of a folder everywhere: like 01234567-89ab-cdef-0123-456789abcdef.
fn is_id(id: &str) -> bool {
    let parts: Vec<&str> = id.split('-').collect();
    let hex = |p: &&str| p.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    parts.iter().map(|p| p.len()).eq([8, 4, 4, 4, 12]) && parts.iter().all(hex)
}

/// Whether a file of this name is one that own folders have.
fn is_file(name: &str) -> bool {
    let plain = |b: u8| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.');
    let ending = match purpose(name) {
        Some((Does::Amend, _)) => ".xml",
        Some(_) => ".json",
        None => return false,
    };
    name.len() <= 100 && name.bytes().all(plain) && name.ends_with(ending)
}

fn pretty(value: &Value) -> DataResult<Vec<u8>> {
    serde_json::to_vec_pretty(value).map_err(|e| invalid(e.to_string()))
}

/// The content of a file for its entries.
fn grouped(all: Vec<(String, Value)>) -> Value {
    let mut out = Map::new();
    for (container, entry) in all {
        let list = out.entry(container).or_insert_with(|| json!([]));
        if let Value::Array(list) = list {
            list.push(entry);
        }
    }
    Value::Object(out)
}

/// The place where the app keeps its own folders.
#[derive(Debug, Clone)]
pub struct Own {
    root: PathBuf,
}

impl Own {
    pub fn new(root: PathBuf) -> Own {
        Own { root }
    }

    /// Puts back or clears away what a crash left. Call it once, before anything else.
    pub fn tidy(&self) -> DataResult<()> {
        let all = match std::fs::read_dir(&self.root) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            all => all?,
        };
        for entry in all {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_string();
            if let Some(id) = name.strip_prefix(GONE).filter(|id| is_id(id)) {
                let place = self.root.join(id);
                if !place.exists() && !entry.path().join(DELETED).exists() {
                    std::fs::rename(entry.path(), place)?;
                    continue;
                }
                std::fs::remove_dir_all(entry.path())?;
            } else if name.starts_with(NEW) {
                std::fs::remove_dir_all(entry.path())?;
            }
        }
        Ok(())
    }

    fn mark(folder: &Path) -> DataResult<Mark> {
        let not_ours =
            || DataError::from(say!("The app only writes into folders that it made itself"));
        if std::fs::symlink_metadata(folder).map_or(true, |m| !m.is_dir()) {
            return Err(not_ours());
        }
        let text = std::fs::read_to_string(folder.join(MARK)).map_err(|_| not_ours())?;
        let mark: Mark = serde_json::from_str(&text).map_err(|_| not_ours())?;
        if mark.format > FORMAT {
            return Err(DataError::from(say!(
                "A newer version of the app made this folder"
            )));
        }
        Ok(mark)
    }

    pub fn place(&self, id: &str) -> DataResult<PathBuf> {
        if !is_id(id) {
            return Err(DataError::from(say!(
                "This isn't one of the app's own folders"
            )));
        }
        let place = self.root.join(id);
        Own::mark(&place)?;
        Ok(place)
    }

    /// Whether this is the path of one of them.
    pub fn contains(&self, path: &Path) -> bool {
        let id = path.file_name().unwrap_or_default().to_string_lossy();
        let place = self.place(&id).and_then(|p| Ok(p.canonicalize()?));
        place.is_ok_and(|p| p == path)
    }

    pub fn has(&self, id: &str) -> bool {
        self.place(id).is_ok()
    }

    /// The ids of all there are.
    pub fn all(&self, edition: Edition) -> DataResult<Vec<String>> {
        let found = match std::fs::read_dir(&self.root) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            found => found?,
        };
        let mut out = vec![];
        for entry in found {
            let id = entry?.file_name().to_string_lossy().to_string();
            if self.edition(&id).is_ok_and(|e| e == edition) {
                out.push(id);
            }
        }
        out.sort();
        Ok(out)
    }

    pub fn edition(&self, id: &str) -> DataResult<Edition> {
        Ok(Own::mark(&self.place(id)?)?.edition)
    }

    /// A finished folder takes its place. `replace`: that of the one with its id.
    fn settle(
        &self,
        id: &str,
        edition: Edition,
        files: Vec<(String, Vec<u8>)>,
        replace: bool,
    ) -> DataResult<PathBuf> {
        if !is_id(id) {
            return Err(DataError::from(say!(
                "The id of a folder has to be like a GUID"
            )));
        }
        let place = self.root.join(id);
        let there = std::fs::symlink_metadata(&place).is_ok();
        if there {
            if !replace {
                return Err(DataError::from(say!(
                    "There is a folder with this id already"
                )));
            }
            Own::mark(&place)?;
        }
        std::fs::create_dir_all(&self.root)?;
        let new = tempfile::Builder::new()
            .prefix(NEW)
            .tempdir_in(&self.root)?;
        let mark = Mark {
            format: FORMAT,
            edition,
        };
        write(new.path(), MARK, &pretty(&json!(mark))?)?;
        for (name, content) in &files {
            write(new.path(), name, content)?;
        }
        if let Some(problem) = read(new.path())?.problems.first() {
            return Err(DataError::from(problem.clone()));
        }
        let gone = self.root.join(format!("{GONE}{id}"));
        if there {
            std::fs::rename(&place, &gone)?;
        }
        std::fs::rename(new.keep(), &place)?;
        if there {
            std::fs::remove_dir_all(gone)?;
        }
        Ok(place)
    }

    pub fn make(&self, id: &str, edition: Edition, about: &About) -> DataResult<PathBuf> {
        about.check()?;
        let manifest = manifest(id, about, &[], &[]).into_bytes();
        self.settle(id, edition, vec![(MANIFEST.to_string(), manifest)], false)
    }

    /// Renames and describes it. Its place stays the same.
    pub fn describe(&self, id: &str, about: &About) -> DataResult<()> {
        about.check()?;
        let place = self.place(id)?;
        let folder = read(&place)?;
        let links = |all: &[Other]| all.iter().map(Link::from).collect::<Vec<_>>();
        let text = manifest(id, about, &links(&folder.needs), &links(&folder.not_with));
        write(&place, MANIFEST, text.as_bytes())
    }

    pub fn delete(&self, id: &str) -> DataResult<()> {
        let place = self.place(id)?;
        let gone = self.root.join(format!("{GONE}{id}"));
        write(&place, DELETED, b"")?;
        std::fs::rename(&place, &gone)?;
        std::fs::remove_dir_all(gone)?;
        Ok(())
    }

    /// The entries of its files, and the names of files that only change parts of others.
    pub fn entries(&self, id: &str) -> DataResult<(Vec<Entry>, Vec<String>)> {
        entries_of(&read(&self.place(id)?)?)
    }

    /// A copy of the folder with a change, to see what comes of it. The folder stays as it is.
    /// `was`: the entry that the new one takes the place of. `new`: None to delete it.
    pub fn draft(&self, id: &str, was: Option<&Entry>, new: Option<&Entry>) -> DataResult<Draft> {
        let place = self.place(id)?;
        let dir = tempfile::Builder::new().prefix("personafix-").tempdir()?;
        for entry in std::fs::read_dir(&place)? {
            let entry = entry?;
            let name = entry.file_name();
            let known = name == MANIFEST || is_file(&name.to_string_lossy());
            if known && entry.file_type()?.is_file() {
                std::fs::copy(entry.path(), dir.path().join(name))?;
            }
        }
        let changed = change(dir.path(), was, new)?;
        let folder = read(dir.path())?;
        if let Some(problem) = folder.problems.first() {
            return Err(DataError::from(problem.clone()));
        }
        Ok(Draft {
            place,
            folder,
            changed,
            _dir: dir,
        })
    }

    /// An own copy of a folder, with what couldn't be taken over. The two can't be used together.
    pub fn copy(
        &self,
        from: &Folder,
        id: &str,
        edition: Edition,
        about: &About,
    ) -> DataResult<(PathBuf, Vec<Said>)> {
        about.check()?;
        let (mut files, mut left) = (vec![], from.problems.clone());
        let mut count: BTreeMap<(Does, &str), usize> = BTreeMap::new();
        for file in &from.files {
            *count.entry((file.does, &file.about)).or_default() += 1;
        }
        let mut at: BTreeMap<(Does, &str), usize> = BTreeMap::new();
        for file in &from.files {
            if edition == Edition::SR6 && matches!(file.content, Content::Xml(_)) {
                left.push(say!("{file}: SR6 only takes JSON files", file = &file.name));
                continue;
            }
            let (start, ending) = match file.does {
                Does::Replace => ("override", "json"),
                Does::Add => ("custom", "json"),
                Does::Amend => ("amend", "xml"),
            };
            let same = (file.does, file.about.as_str());
            let n = at.entry(same).or_default();
            *n += 1;
            // They are used in the order of their names.
            let number = match count[&same] {
                1 => String::new(),
                _ => format!("_{n:03}"),
            };
            let name = format!("{start}{number}_{}.{ending}", file.about);
            if !is_file(&name) {
                left.push(say!("{file}: its name can't be kept", file = &file.name));
                continue;
            }
            let content = match file.does {
                Does::Amend => {
                    let bytes = std::fs::read(from.path.join(&file.name))?;
                    decode(&bytes).map_err(invalid)?.into_bytes()
                }
                _ => match entries(file) {
                    Ok(all) => pretty(&grouped(all))?,
                    Err(e) => {
                        left.push(say!("{file}: {what}", file = &file.name, what = e));
                        continue;
                    }
                },
            };
            files.push((name, content));
        }
        let links = |all: &[Other]| all.iter().map(Link::from).collect::<Vec<_>>();
        let mut not_with = links(&from.not_with);
        not_with.push(Link {
            id: from.id.clone(),
            name: from.name.clone(),
            least: None,
            most: None,
        });
        let text = manifest(id, about, &links(&from.needs), &not_with);
        files.push((MANIFEST.to_string(), text.into_bytes()));
        Ok((self.settle(id, edition, files, false)?, left))
    }

    // -- One file for others --

    pub fn export(&self, id: &str) -> DataResult<String> {
        let place = self.place(id)?;
        Bundle::of(&read(&place)?, Own::mark(&place)?.edition)?.text()
    }

    /// Writes the file. One that is something else than an earlier export stays.
    pub fn export_to(&self, id: &str, path: &Path) -> DataResult<()> {
        let text = self.export(id)?;
        if path.exists() && Bundle::read(path).is_err() {
            return Err(DataError::from(say!(
                "There is another file with this name already"
            )));
        }
        let name = path.file_name().and_then(|n| n.to_str());
        let name = name.ok_or_else(|| DataError::from(say!("Say how the file is to be called")))?;
        let folder = match path.parent() {
            Some(folder) if !folder.as_os_str().is_empty() => folder,
            _ => {
                return Err(DataError::from(say!(
                    "Say in which folder the file is to be"
                )));
            }
        };
        write(folder, name, text.as_bytes())
    }

    /// `replace`: the folder with its id is thrown away.
    pub fn import(&self, bundle: &Bundle, replace: bool) -> DataResult<PathBuf> {
        let mut files = vec![];
        for (name, content) in &bundle.files {
            let bytes = match content {
                Value::String(text) => text.clone().into_bytes(),
                json => pretty(json)?,
            };
            files.push((name.clone(), bytes));
        }
        let text = manifest(&bundle.id, &bundle.about, &bundle.needs, &bundle.not_with);
        files.push((MANIFEST.to_string(), text.into_bytes()));
        self.settle(&bundle.id, bundle.edition, files, replace)
    }
}

/// Start the names of folders that are made, or on their way out.
const NEW: &str = ".new-";
const GONE: &str = ".gone-";
/// In a folder that is to go, also after a crash.
const DELETED: &str = "deleted";

impl Bundle {
    /// Everything of a folder, which can also be one that the app hasn't made. An error if the app
    /// couldn't keep it as one of its own under the same id.
    pub fn of(folder: &Folder, edition: Edition) -> DataResult<Bundle> {
        if let Some(problem) = folder.problems.first() {
            return Err(DataError::from(problem.clone()));
        }
        let mut files = BTreeMap::new();
        for file in &folder.files {
            let content = match &file.content {
                Content::Json(json) => json.clone(),
                Content::Xml(_) => {
                    let bytes = std::fs::read(folder.path.join(&file.name))?;
                    decode(&bytes).map_err(invalid)?.into()
                }
            };
            files.insert(file.name.clone(), content);
        }
        let bundle = Bundle {
            personafix: KNOWN_AS.to_string(),
            format: FORMAT,
            edition,
            id: folder.id.clone(),
            needs: folder.needs.iter().map(Link::from).collect(),
            not_with: folder.not_with.iter().map(Link::from).collect(),
            about: About {
                name: folder.name.clone(),
                version: folder.version.clone(),
                description: folder.description.clone(),
            },
            files,
        };
        Bundle::parse(bundle.text()?.as_bytes())
    }

    /// Takes out what is for the game master, which is the opponents. Whether there were any.
    pub fn for_players(&mut self) -> bool {
        let before = self.files.len();
        self.files.retain(|name, _| {
            let about = purpose(name).map(|(_, about)| about);
            about.as_deref() != Some("opponents")
        });
        self.files.len() < before
    }

    pub fn text(&self) -> DataResult<String> {
        String::from_utf8(pretty(&json!(self))?).map_err(|e| invalid(e.to_string()))
    }

    /// Reads what somebody sent. Nothing in it is trusted.
    pub fn read(path: &Path) -> DataResult<Bundle> {
        use std::io::Read;
        let mut bytes = vec![];
        let file = std::fs::File::open(path)?;
        if !file.metadata()?.is_file() {
            return Err(DataError::from(say!("This isn't a file")));
        }
        file.take(BIGGEST_FOLDER + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > BIGGEST_FOLDER {
            return Err(DataError::from(say!("The file is too big")));
        }
        Bundle::parse(&bytes)
    }

    pub fn parse(bytes: &[u8]) -> DataResult<Bundle> {
        let bundle: Bundle = serde_json::from_slice(bytes).map_err(|e| {
            say!(
                "This isn't custom data exported by this app: {why}",
                why = e.to_string()
            )
        })?;
        if bundle.personafix != KNOWN_AS {
            return Err(DataError::from(say!(
                "This isn't custom data exported by this app"
            )));
        }
        if bundle.format > FORMAT {
            return Err(DataError::from(say!(
                "A newer version of the app made this file"
            )));
        }
        if !is_id(&bundle.id) {
            return Err(DataError::from(say!(
                "The id in the file has to be like a GUID"
            )));
        }
        bundle.about.check()?;
        if bundle.files.len() > MOST_FILES {
            return Err(DataError::from(say!("There are too many files in it")));
        }
        for (name, content) in &bundle.files {
            if !is_file(name) {
                return Err(say!("{name} isn't the name of a file with entries", name).into());
            }
            let fits = match content {
                Value::String(text) => name.ends_with(".xml") && parse_xml(text).is_ok(),
                Value::Object(_) => name.ends_with(".json"),
                _ => false,
            };
            if !fits {
                return Err(say!("{name} can't be read", name).into());
            }
        }
        Ok(bundle)
    }
}

/// A folder with a change that isn't made yet.
#[derive(Debug)]
pub struct Draft {
    pub folder: Folder,
    place: PathBuf,
    /// The file that is another one, and its content.
    changed: (String, Vec<u8>),
    _dir: TempDir,
}

impl Draft {
    /// Makes the change.
    pub fn keep(self) -> DataResult<()> {
        Own::mark(&self.place)?;
        write(&self.place, &self.changed.0, &self.changed.1)
    }
}

fn entries_of(folder: &Folder) -> DataResult<(Vec<Entry>, Vec<String>)> {
    let (mut out, mut rules) = (vec![], vec![]);
    for file in &folder.files {
        if file.does == Does::Amend {
            rules.push(file.name.clone());
            continue;
        }
        for (container, data) in entries(file).map_err(invalid)? {
            out.push(Entry {
                file: file.name.clone(),
                kind: format!("{}/{container}", file.about),
                adds: file.does == Does::Add,
                data,
            });
        }
    }
    Ok((out, rules))
}

/// Changes one file, whose name and new content it gives back.
fn change(
    folder: &Path,
    was: Option<&Entry>,
    new: Option<&Entry>,
) -> DataResult<(String, Vec<u8>)> {
    let one = was
        .or(new)
        .ok_or_else(|| DataError::from(say!("There is nothing to do")))?;
    let word = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_alphanumeric());
    let (about, container) = one
        .kind
        .split_once('/')
        .filter(|(about, container)| word(about) && word(container))
        .ok_or_else(|| DataError::from(say!("An entry needs a kind")))?;
    if new.is_some_and(|n| n.kind != one.kind || n.adds != one.adds) {
        return Err(DataError::from(say!("An entry stays of its kind")));
    }
    if let Some(new) = new
        && identify(&new.kind, &new.data).is_none()
    {
        return Err(DataError::from(say!("Give it a name")));
    }
    let name = match (was, one.adds) {
        (Some(was), _) => was.file.clone(),
        (None, true) => format!("custom_{about}.json"),
        (None, false) => format!("override_{about}.json"),
    };
    if !is_file(&name) || !name.ends_with(".json") {
        return Err(say!("{name} can't be a file with entries", name).into());
    }
    let path = folder.join(&name);
    let mut content = match std::fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| invalid(format!("{name}: {e}")))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => json!({}),
        Err(e) => return Err(e.into()),
    };
    let Value::Object(containers) = &mut content else {
        return Err(say!("{name} can't be read", name).into());
    };
    let list = containers
        .entry(container)
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or_else(|| invalid(format!("{name}: {container} has to be a list")))?;
    match (was, new) {
        (Some(was), new) => {
            let at = list.iter().position(|e| *e == was.data);
            let at = at.ok_or_else(|| {
                DataError::from(say!(
                    "The entry isn't as it was when you opened it. Open it again."
                ))
            })?;
            match new {
                Some(new) => list[at] = new.data.clone(),
                None => drop(list.remove(at)),
            }
        }
        (None, Some(new)) => list.push(new.data.clone()),
        (None, None) => {}
    }
    let bytes = pretty(&content)?;
    std::fs::write(&path, &bytes)?;
    Ok((name, bytes))
}

#[cfg(test)]
mod tests;
