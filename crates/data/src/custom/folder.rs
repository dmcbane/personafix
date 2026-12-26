//! A folder with a table's own data, as it is on the disk. Nothing in it is trusted.

use std::path::{Path, PathBuf};

use personafix_core::model::said::Said;
use personafix_core::say;
use serde_json::Value;

use crate::{
    DataError, DataResult,
    xml::{Node, parse_xml},
};

pub(crate) const BIGGEST_FILE: u64 = 8 << 20;
pub(super) const BIGGEST_FOLDER: u64 = 32 << 20;
/// Files and folders that are looked at.
const MOST_FILES: usize = 1000;
const DEEPEST: usize = 6;
/// Elements and values in all files of a folder. Each takes much more memory than on the disk.
const MOST_PARTS: usize = 500_000;
/// Attributes of one element. Each is compared with those before it.
const MOST_ATTRIBUTES: usize = 1_000;
pub(super) const LONGEST_NAME: usize = 100;
/// Folders that are added together. Each is checked against all game data.
const MOST_FOLDERS: usize = 100;

/// What may still be read.
struct Left {
    files: usize,
    bytes: u64,
    parts: usize,
    /// Something wasn't read because of these.
    over: bool,
}

impl Left {
    fn new() -> Left {
        Left {
            files: MOST_FILES,
            bytes: BIGGEST_FOLDER,
            parts: MOST_PARTS,
            over: false,
        }
    }

    fn file(&mut self, folder: &Path) -> DataResult<()> {
        let left = self.files.checked_sub(1).ok_or_else(|| {
            let folder = folder.display();
            say!(
                "{folder} has more than {n} files",
                folder = folder.to_string(),
                n = MOST_FILES
            )
        })?;
        self.files = left;
        Ok(())
    }

    fn bytes(&mut self, path: &Path) -> Result<Vec<u8>, String> {
        let few = self.bytes < BIGGEST_FILE;
        let read = read_limited(path, &mut self.bytes);
        self.over |= few && read.is_err();
        read
    }

    fn parts(&mut self, text: &str, json: bool) -> Result<(), String> {
        let opens = |b: &&u8| matches!((json, **b), (false, b'<') | (true, b',' | b'[' | b'{'));
        let more = text.as_bytes().iter().filter(opens).count();
        let left = self.parts.checked_sub(more);
        self.over |= left.is_none();
        self.parts = left.ok_or("the folder has too many elements")?;
        Ok(())
    }
}

/// What a file does, in the order in which files are used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Does {
    Replace,
    Add,
    Amend,
}

#[derive(Debug, Clone)]
pub(super) enum Content {
    Xml(Node),
    Json(Value),
}

#[derive(Debug, Clone)]
pub(super) struct File {
    pub name: String,
    pub does: Does,
    /// The data file it is about, such as `gear`.
    pub about: String,
    pub content: Content,
}

/// Another folder that this one needs, or can't be used with.
#[derive(Debug, Clone, PartialEq)]
pub struct Other {
    pub id: String,
    pub name: String,
    pub(super) least: Option<Vec<u32>>,
    pub(super) most: Option<Vec<u32>>,
}

impl Other {
    fn read(node: &Node) -> Other {
        let text = |tag| field(node, tag);
        let version = |tag| Some(numbers(&text(tag))).filter(|v| !v.is_empty());
        Other {
            id: text("guid").to_lowercase(),
            name: text("name"),
            least: version("minversion"),
            most: version("maxversion"),
        }
    }

    pub fn is(&self, folder: &Folder) -> bool {
        let version = numbers(&folder.version);
        self.id == folder.id
            && self.least.as_ref().is_none_or(|v| *v <= version)
            && self.most.as_ref().is_none_or(|v| *v >= version)
    }
}

/// The parts of a version, without zeros at the end.
fn numbers(version: &str) -> Vec<u32> {
    let mut all: Vec<u32> = version
        .split('.')
        .filter_map(|p| p.trim().parse().ok())
        .collect();
    while all.last() == Some(&0) {
        all.pop();
    }
    all
}

#[derive(Debug, Clone)]
pub struct Folder {
    pub path: PathBuf,
    /// Its own, or made from its name when it has none.
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub needs: Vec<Other>,
    pub not_with: Vec<Other>,
    /// The same for the same files.
    pub print: String,
    pub(super) files: Vec<File>,
    pub problems: Vec<Said>,
}

fn field(node: &Node, tag: &str) -> String {
    let text = node.child(tag).map(|n| n.text.trim().to_string());
    text.unwrap_or_default()
}

pub(crate) fn decode(bytes: &[u8]) -> Result<String, String> {
    let wide = |rest: &[u8], from: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|b| from(*b)).collect();
        String::from_utf16(&units).map_err(|e| e.to_string())
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => wide(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => wide(rest, u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, rest @ ..] | rest => {
            String::from_utf8(rest.to_vec()).map_err(|_| "it isn't UTF-8 or UTF-16".to_string())
        }
    }
}

/// What a file does by its name, and the data file it is about.
pub(super) fn purpose(name: &str) -> Option<(Does, String)> {
    let (stem, _) = name.rsplit_once('.')?;
    let (first, about) = stem.rsplit_once('_')?;
    let does = [
        ("override", Does::Replace),
        ("custom", Does::Add),
        ("amend", Does::Amend),
    ];
    let (_, does) = does.into_iter().find(|(word, _)| first.starts_with(word))?;
    Some((does, about.to_string()))
}

/// The files inside, without following links. Told are those that can't be looked at.
fn files_in(path: &Path, left: &mut Left, problems: &mut Vec<Said>) -> DataResult<Vec<PathBuf>> {
    let (mut open, mut found) = (vec![(path.to_path_buf(), 0)], vec![]);
    while let Some((folder, depth)) = open.pop() {
        for entry in std::fs::read_dir(&folder)? {
            let entry = entry?;
            left.file(path)?;
            let kind = entry.file_type()?;
            let name = entry.file_name().to_string_lossy().to_string();
            if kind.is_symlink() {
                problems.push(say!("{name} is a link, which isn't followed", name));
            } else if kind.is_dir() && depth < DEEPEST {
                open.push((entry.path(), depth + 1));
            } else if kind.is_dir() {
                problems.push(say!("{name} is too deep inside", name));
            } else if kind.is_file() {
                found.push(entry.path());
            }
        }
    }
    found.sort();
    Ok(found)
}

fn is_moderate(xml: &str) -> Result<(), String> {
    use quick_xml::{Reader, events::Event};
    let mut reader = Reader::from_str(xml);
    loop {
        let element = match reader.read_event() {
            Ok(Event::Start(element) | Event::Empty(element)) => element,
            // What is wrong with it is told when it is parsed.
            Ok(Event::Eof) | Err(_) => return Ok(()),
            Ok(_) => continue,
        };
        if element.name().as_ref().len() > LONGEST_NAME {
            return Err("the name of an element is too long".to_string());
        }
        let mut attributes = element.attributes();
        if attributes.with_checks(false).nth(MOST_ATTRIBUTES).is_some() {
            return Err("an element has too many attributes".to_string());
        }
    }
}

pub(crate) fn read_limited(path: &Path, left: &mut u64) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut bytes = vec![];
    let limit = BIGGEST_FILE.min(*left);
    // The size a file system states may be wrong.
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit {
        return Err("it is too big".to_string());
    }
    *left -= bytes.len() as u64;
    Ok(bytes)
}

/// FNV-1a: it only has to notice changes.
fn mix(print: &mut u64, bytes: &[u8]) {
    for byte in bytes.iter().chain(&[0]) {
        *print = (*print ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01B3);
    }
}

pub fn read(path: &Path) -> DataResult<Folder> {
    read_within(path, &mut Left::new())
}

fn read_within(path: &Path, left: &mut Left) -> DataResult<Folder> {
    let path = path.canonicalize()?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let mut problems = vec![];
    let mut folder = Folder {
        id: name.to_lowercase(),
        name: name.to_string(),
        version: String::new(),
        description: String::new(),
        needs: vec![],
        not_with: vec![],
        print: String::new(),
        files: vec![],
        problems: vec![],
        path: path.clone(),
    };
    let mut print = 0xcbf2_9ce4_8422_2325;
    for file in files_in(&path, left, &mut problems)? {
        let shown = file.strip_prefix(&path).unwrap_or(&file);
        let shown = shown.to_string_lossy().replace('\\', "/");
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let name = name.to_lowercase();
        let json = name.ends_with(".json");
        if !json && !name.ends_with(".xml") {
            continue;
        }
        let manifest = name == "manifest.xml";
        let purpose = purpose(&name);
        if purpose.is_none() && !manifest {
            problems.push(say!(
                "{file} isn't used: its name has to be like custom_gear.xml, override_gear.xml \
                 or amend_gear.xml",
                file = shown
            ));
            continue;
        }
        let content = left.bytes(&file).and_then(|bytes| {
            if !manifest {
                mix(&mut print, shown.as_bytes());
                mix(&mut print, &bytes);
            }
            let text = decode(&bytes)?;
            left.parts(&text, json)?;
            Ok(match json {
                true => Content::Json(serde_json::from_str(&text).map_err(|e| e.to_string())?),
                false => {
                    is_moderate(&text)?;
                    Content::Xml(parse_xml(&text)?)
                }
            })
        });
        match (content, purpose) {
            (Err(e), _) => {
                problems.push(say!("{file} can't be read: {why}", file = shown, why = e))
            }
            (Ok(Content::Json(_)), Some((Does::Amend, _))) => {
                problems.push(say!(
                    "{file} isn't used: amend_ files have to be XML",
                    file = shown
                ));
            }
            (Ok(content), Some((does, about))) => folder.files.push(File {
                name: shown,
                does,
                about,
                content,
            }),
            (Ok(Content::Xml(node)), None) => folder.manifest(&node),
            (Ok(Content::Json(_)), None) => {}
        }
    }
    folder.files.sort_by_key(|f| f.does);
    folder.print = format!("{print:016x}");
    folder.problems = problems;
    Ok(folder)
}

impl Folder {
    fn manifest(&mut self, node: &Node) {
        let id = field(node, "guid").to_lowercase();
        if !id.is_empty() {
            self.id = id;
        }
        let name = field(node, "name");
        if !name.is_empty() {
            self.name = name.chars().take(LONGEST_NAME).collect();
        }
        self.version = field(node, "version");
        let all = |list: &str, tag: &str| -> Vec<Node> {
            let children = node.child(list).into_iter().flat_map(|n| &n.children);
            let named = children.filter(|(t, _)| t == tag);
            named.map(|(_, n)| n.clone()).collect()
        };
        let texts = all("descriptions", "description");
        let english = texts.iter().find(|d| field(d, "lang").starts_with("en"));
        let text = english.or(texts.first()).map(|d| field(d, "text"));
        let text = text.unwrap_or_default();
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        self.description = lines.join("\n").chars().take(2000).collect();
        let others = |list, tag| all(list, tag).iter().map(Other::read).collect();
        self.needs = others("dependencies", "dependency");
        self.not_with = others("incompatibilities", "incompatibility");
    }
}

pub(super) fn too_much() -> DataError {
    say!("these folders are too much together: add them one by one").into()
}

/// The folders with custom data at a path: it, or those directly inside it.
pub fn find(path: &Path) -> DataResult<Vec<Folder>> {
    let mut looked = Left::new();
    let mut is_one = |path: &Path| -> DataResult<bool> {
        for entry in std::fs::read_dir(path)? {
            looked.file(path)?;
            let name = entry?.file_name().to_string_lossy().to_lowercase();
            let used = name.ends_with(".xml") || name.ends_with(".json");
            if name == "manifest.xml" || (used && purpose(&name).is_some()) {
                return Ok(true);
            }
        }
        Ok(false)
    };
    if is_one(path)? {
        return Ok(vec![read(path)?]);
    }
    let mut inside = vec![];
    for entry in std::fs::read_dir(path)?.take(MOST_FILES) {
        let entry = entry?;
        if entry.file_type()?.is_dir() && is_one(&entry.path())? {
            inside.push(entry.path());
        }
    }
    inside.sort();
    if inside.is_empty() {
        let folder = path.display().to_string();
        return Err(say!("there is no custom data in {folder}", folder).into());
    }
    if inside.len() > MOST_FOLDERS {
        return Err(too_much());
    }
    let mut left = Left::new();
    let mut all = vec![];
    for one in &inside {
        all.push(read_within(one, &mut left)?);
        if left.over {
            return Err(too_much());
        }
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(files: &[(&str, &[u8])]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, content) in files {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        }
        dir
    }

    #[test]
    fn a_folder_is_read_with_what_it_says_of_itself() {
        let manifest = b"<manifest><guid>AB-1</guid><version>1.2</version><descriptions>\
            <description><text>Deutsch</text><lang>de</lang></description>\
            <description><text> A\n   B </text><lang>en-us</lang></description></descriptions>\
            <incompatibilities><incompatibility><name>Old</name><guid>X</guid>\
            <maxversion>1.10</maxversion></incompatibility></incompatibilities></manifest>";
        let utf16: Vec<u8> = "\u{feff}<c/>"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        let dir = folder(&[
            ("Manifest.xml", manifest),
            ("amend_gear.xml", b"<c/>"),
            ("sub/Custom_Mine_Gear.xml", &utf16),
            ("notes.txt", b"\xff"),
            ("gear.xml", b"<c/>"),
        ]);
        let read = read(dir.path()).unwrap();
        assert_eq!((read.id.as_str(), read.version.as_str()), ("ab-1", "1.2"));
        assert_eq!(read.description, "A\nB");
        let files: Vec<_> = read
            .files
            .iter()
            .map(|f| (f.does, f.about.as_str()))
            .collect();
        assert_eq!(files, [(Does::Add, "gear"), (Does::Amend, "gear")]);
        assert_eq!(read.problems.len(), 1);
        assert!(read.problems[0].starts_with("gear.xml isn't used"));

        let mut old = read.clone();
        old.id = "x".to_string();
        for (version, is) in [("1", true), ("1.10.0", true), ("1.11", false), ("2", false)] {
            old.version = version.to_string();
            assert_eq!(read.not_with[0].is(&old), is, "{version}");
        }
    }

    #[test]
    fn what_cannot_be_read_is_told() {
        let entity = b"<!DOCTYPE c [<!ENTITY a \"aaaa\"><!ENTITY b \"&a;&a;\">]><c><d>&b;</d></c>";
        let external = b"<!DOCTYPE c [<!ENTITY a SYSTEM \"file:///etc/passwd\">]><c><d>&a;</d></c>";
        let deep = "<a>".repeat(500) + &"</a>".repeat(500);
        let dir = folder(&[
            ("custom_a.xml", entity),
            ("custom_b.xml", external),
            ("custom_c.xml", deep.as_bytes()),
            ("custom_d.xml", b"<c>"),
            ("custom_e.xml", b"\xc3("),
            ("custom_f.xml", &vec![b' '; BIGGEST_FILE as usize + 1]),
            ("custom_g.json", b"{"),
            ("amend_h.json", b"{}"),
        ]);
        let read = read(dir.path()).unwrap();
        assert!(read.files.is_empty());
        let told = [
            "unknown entity",
            "unknown entity",
            "inside each other",
            "never closed",
            "UTF-8",
            "too big",
            "EOF",
            "have to be XML",
        ];
        for word in told {
            assert!(
                read.problems.iter().any(|p| p.contains(word)),
                "{word}: {:?}",
                read.problems
            );
        }
        assert_eq!(read.problems.len(), told.len());
    }

    #[cfg(unix)]
    #[test]
    fn links_are_not_followed() {
        let outside = folder(&[("custom_gear.xml", b"<c/>")]);
        let dir = folder(&[("custom_armor.xml", b"<c/>")]);
        std::os::unix::fs::symlink(outside.path(), dir.path().join("sub")).unwrap();
        let file = outside.path().join("custom_gear.xml");
        std::os::unix::fs::symlink(file, dir.path().join("custom_gear.xml")).unwrap();
        let read = read(dir.path()).unwrap();
        assert_eq!((read.files.len(), read.problems.len()), (1, 2));
    }

    #[test]
    fn a_folder_of_folders_gives_them_all() {
        let dir = folder(&[
            ("one/custom_gear.xml", b"<c/>"),
            ("two/manifest.xml", b"<manifest/>"),
            ("three/readme.txt", b""),
        ]);
        let found = find(dir.path()).unwrap();
        let names: Vec<_> = found.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["one", "two"]);
        assert_ne!(found[0].print, found[1].print);
        assert!(find(&dir.path().join("three")).is_err());
    }
}
