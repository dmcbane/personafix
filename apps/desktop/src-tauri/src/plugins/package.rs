//! Reads a plugin from a folder or a zip file, before anything of it is written anywhere.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs::File;
use std::io::Read;
use std::path::Path;

use personafix_core::model::edition::Edition;
use personafix_core::model::said::{Arg, IntoArg, Joint, Said, k, list, word};
use personafix_core::say;
use personafix_core::sheets::template;
use sha2::{Digest, Sha256};

use super::manifest::Manifest;
use super::run;

pub const MANIFEST: &str = "plugin.json";
pub const MODULE: &str = "module.wasm";
pub const SHEETS: &str = "sheets";
pub const CUSTOM_DATA: &str = "custom_data";
const KEPT: [&str; 6] = [
    MANIFEST,
    MODULE,
    "README.md",
    "README.txt",
    "LICENSE.md",
    "LICENSE.txt",
];

const BIGGEST_FILE: u64 = 8 << 20;
/// Of all files together, unpacked, and of a zip file.
const BIGGEST: u64 = 24 << 20;
/// Files and folders that are looked at.
const MOST_FILES: usize = 1000;
const DEEPEST: usize = 8;
const MOST_TOLD: usize = 20;

#[derive(Debug, Clone)]
pub struct Package {
    pub manifest: Manifest,
    /// By their path, with `/`.
    pub files: BTreeMap<String, Vec<u8>>,
    /// The same only for the same files.
    pub print: String,
    /// What the player should know.
    pub notes: Vec<Said>,
}

/// Names that Windows keeps for devices, whatever comes after a dot.
pub fn is_reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name);
    let stem = stem.trim().to_lowercase();
    let port = |start| {
        stem.strip_prefix(start)
            .is_some_and(|n: &str| n.chars().count() == 1)
    };
    ["con", "prn", "aux", "nul", "conin$", "conout$"].contains(&stem.as_str())
        || port("com")
        || port("lpt")
}

/// Whether a file or folder can have this name on every kind of computer, and stay where it is.
fn is_name(name: &str) -> bool {
    let fine = |c: char| c.is_alphanumeric() || " -_.,()[]'&+!".contains(c);
    !name.is_empty()
        && name.len() <= 100
        && name.chars().all(fine)
        && !name.starts_with([' ', '.'])
        && !name.ends_with([' ', '.'])
        && !is_reserved(name)
}

fn shown(name: &str) -> String {
    format!("{:?}", name.chars().take(80).collect::<String>())
}

fn cant_read(file: String, why: std::io::Error) -> Said {
    say!("{file} can't be read: {why}", file, why = why.to_string())
}

/// Whether a plugin has files here. All others stay behind.
fn belongs(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    match parts[..] {
        [name] => KEPT.contains(&name),
        [SHEETS, name] => name.ends_with(".sheet"),
        [CUSTOM_DATA, edition, _, .., name] => {
            let name = name.to_lowercase();
            edition.parse::<Edition>().is_ok()
                && (name.ends_with(".xml") || name.ends_with(".json"))
        }
        _ => false,
    }
}

struct Reading {
    files: BTreeMap<String, Vec<u8>>,
    /// In small letters, as some computers don't tell them apart.
    names: HashSet<String>,
    seen: usize,
    left: u64,
    behind: Vec<String>,
}

impl Reading {
    fn new() -> Self {
        Reading {
            files: BTreeMap::new(),
            names: HashSet::new(),
            seen: 0,
            left: BIGGEST,
            behind: vec![],
        }
    }

    fn count(&mut self) -> Result<(), Said> {
        self.seen += 1;
        match self.seen > MOST_FILES {
            true => Err(say!("It has more than {n} files", n = MOST_FILES)),
            false => Ok(()),
        }
    }

    /// Whether the file at this path is one to read.
    fn wants(&mut self, path: &str) -> Result<bool, Said> {
        self.count()?;
        if !belongs(path) {
            self.behind.push(shown(path));
            return Ok(false);
        }
        if path.split('/').count() > DEEPEST || !path.split('/').all(is_name) {
            return Err(say!(
                "A file has a name that can't be used: {file}",
                file = shown(path)
            ));
        }
        if !self.names.insert(path.to_lowercase()) {
            return Err(say!(
                "Two files have the same name: {file}",
                file = shown(path)
            ));
        }
        Ok(true)
    }

    fn read(&mut self, path: &str, from: impl Read) -> Result<(), Said> {
        let limit = BIGGEST_FILE.min(self.left);
        let mut bytes = vec![];
        // Sizes that are stated anywhere may be wrong.
        from.take(limit + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| cant_read(shown(path), e))?;
        if bytes.len() as u64 > limit {
            return Err(say!("{file} is too big", file = shown(path)));
        }
        self.left -= bytes.len() as u64;
        self.files.insert(path.to_string(), bytes);
        Ok(())
    }

    fn folder(&mut self, folder: &Path, inside: &str, depth: usize) -> Result<(), Said> {
        let wrong = |e: std::io::Error| cant_read(folder.display().to_string(), e);
        for entry in std::fs::read_dir(folder).map_err(wrong)? {
            let entry = entry.map_err(wrong)?;
            let kind = entry.file_type().map_err(wrong)?;
            let name = entry.file_name().to_string_lossy().to_string();
            let path = format!("{inside}{name}");
            // A plugin's folder may have its source beside what is used.
            let ours = depth > 0 || [SHEETS, CUSTOM_DATA].contains(&name.as_str());
            if kind.is_symlink() && (ours || belongs(&path)) {
                return Err(say!("{file} is a link", file = shown(&path)));
            }
            if kind.is_dir() && ours {
                self.count()?;
                if depth >= DEEPEST {
                    return Err(say!("{file} is too deep inside", file = shown(&path)));
                }
                self.folder(&entry.path(), &format!("{path}/"), depth + 1)?;
            } else if !kind.is_file() {
                self.count()?;
                self.behind.push(shown(&path));
            } else if self.wants(&path)? {
                self.read(&path, File::open(entry.path()).map_err(wrong)?)?;
            }
        }
        Ok(())
    }

    fn zip(&mut self, file: File) -> Result<(), Said> {
        let wrong = |e: zip::result::ZipError| {
            say!("The zip file can't be read: {why}", why = e.to_string())
        };
        let mut zip = zip::ZipArchive::new(file).map_err(wrong)?;
        if zip.len() > MOST_FILES {
            return Err(say!("It has more than {n} files", n = MOST_FILES));
        }
        let names = zip.file_names().map(|n| n.map(|n| n.to_string()));
        let names: Vec<String> = names.collect::<Result<_, _>>().map_err(wrong)?;
        // Zip files often have everything in one folder.
        let tops: BTreeSet<&str> = names.iter().filter_map(|n| n.split('/').next()).collect();
        let top = match tops.first() {
            Some(top) if tops.len() == 1 && !names.iter().any(|n| n == MANIFEST) => {
                format!("{top}/")
            }
            _ => String::new(),
        };
        for i in 0..zip.len() {
            let file = zip.by_index(i).map_err(wrong)?;
            let whole = file.name().map_err(wrong)?.to_string();
            // Those that would leave the folder tell what kind of file this is.
            let leaves = |part: &str| part == ".." || part.contains(['\\', ':', '\0']);
            if whole.starts_with('/') || whole.split('/').any(leaves) {
                return Err(say!(
                    "A file would land outside the plugin's folder: {file}",
                    file = shown(&whole)
                ));
            }
            let path = whole.strip_prefix(&top).unwrap_or(&whole).to_string();
            if file.is_symlink() {
                return Err(say!("{file} is a link", file = shown(&path)));
            }
            if file.is_dir() || path.is_empty() {
                self.count()?;
            } else if self.wants(&path)? {
                self.read(&path, file)?;
            }
        }
        Ok(())
    }
}

/// The plugin in a folder or a zip file, or why it can't be used.
pub fn read(path: &Path) -> Result<Package, Said> {
    let wrong = |e: std::io::Error| cant_read(path.display().to_string(), e);
    let about = std::fs::metadata(path).map_err(wrong)?;
    let mut reading = Reading::new();
    if about.is_dir() {
        reading.folder(path, "", 0)?;
    } else if !about.is_file() {
        return Err(say!(
            "{file} is neither a folder nor a file",
            file = path.display().to_string()
        ));
    } else if about.len() > BIGGEST {
        return Err(say!(
            "The file is larger than {n} MB",
            n = (BIGGEST >> 20) as i64
        ));
    } else {
        reading.zip(File::open(path).map_err(wrong)?)?;
    }
    finish(reading)
}

fn finish(reading: Reading) -> Result<Package, Said> {
    let Reading { files, behind, .. } = reading;
    let manifest = files.get(MANIFEST);
    let manifest =
        Manifest::read(manifest.ok_or_else(|| say!("There is no {file} in it", file = MANIFEST))?)?;
    let mut notes = vec![];
    match files.get(MODULE) {
        Some(module) => run::check(module)
            .map_err(|why| say!("{name} can't be used: {why}", name = &manifest.name, why))?,
        None if !manifest.wants.is_empty() => {
            return Err(say!("It wants something, but has no {file}", file = MODULE));
        }
        None => {}
    }
    for (path, bytes) in files.iter().filter(|(p, _)| p.starts_with(SHEETS)) {
        let text = std::str::from_utf8(bytes).map_err(|_| vec!["It isn't UTF-8".to_string()]);
        if let Err(problems) = text.and_then(template::parse) {
            let first = problems.first().cloned().unwrap_or_default();
            notes.push(say!(
                "{name} can't be used: {why}",
                name = shown(path),
                why = first
            ));
        }
    }
    if !behind.is_empty() {
        let mut told: Vec<Arg> = behind
            .iter()
            .take(MOST_TOLD)
            .map(IntoArg::into_arg)
            .collect();
        if behind.len() > MOST_TOLD {
            told.push(word(k("and more")));
        }
        let files = list(told, Joint::Comma);
        notes.push(say!("Not used, and left behind: {files}", files));
    }
    let mut print = Sha256::new();
    for (path, bytes) in &files {
        for part in [path.as_bytes(), bytes] {
            print.update((part.len() as u64).to_le_bytes());
            print.update(part);
        }
    }
    let print = print.finalize();
    Ok(Package {
        manifest,
        files,
        print: print.iter().map(|b| format!("{b:02x}")).collect(),
        notes,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::plugins::run::tests::module;
    use std::io::Write;
    use tempfile::TempDir;
    use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

    pub(crate) const PLAIN: &str = r#"{"interface": 1, "id": "my-plugin", "name": "Mine"}"#;

    pub(crate) fn folder(files: &[(&str, &[u8])]) -> TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, content) in files {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        }
        dir
    }

    fn zipped(files: &[(&str, &[u8])]) -> tempfile::NamedTempFile {
        let file = tempfile::NamedTempFile::new().unwrap();
        let mut zip = ZipWriter::new(file.reopen().unwrap());
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, content) in files {
            zip.start_file(*name, options).unwrap();
            zip.write_all(content).unwrap();
        }
        zip.finish().unwrap();
        file
    }

    #[test]
    fn a_folder_and_its_zip_give_the_same_plugin() {
        let files: &[(&str, &[u8])] = &[
            ("plugin.json", PLAIN.as_bytes()),
            ("sheets/mine.sheet", b"name: Mine\n\n{name}\n"),
            ("sheets/bad.sheet", b"name: Bad\n\n@section wepons\n"),
            ("custom_data/SR5/Toys/custom_gear.xml", b"<c/>"),
            ("src/lib.rs", b"code"),
            ("setup.exe", b"MZ"),
        ];
        let one = read(folder(files).path()).unwrap();
        assert_eq!(one.files.len(), 4);
        assert!(one.notes[0].contains("bad.sheet") && one.notes[1].contains("setup.exe"));
        let two = read(zipped(files).path()).unwrap();
        assert_eq!((&two.print, &two.files), (&one.print, &one.files));
        // With a folder around it.
        let inside: Vec<_> = files
            .iter()
            .map(|(n, c)| (format!("Mine-1.0/{n}"), *c))
            .collect();
        let inside: Vec<(&str, &[u8])> = inside.iter().map(|(n, c)| (n.as_str(), *c)).collect();
        assert_eq!(read(zipped(&inside).path()).unwrap().print, one.print);
        let changed = read(folder(&files[..1]).path()).unwrap();
        assert_ne!(changed.print, one.print);
    }

    #[test]
    fn files_do_not_leave_the_folder() {
        for name in [
            "../evil.sheet",
            "sheets/../../evil.sheet",
            "/etc/evil.sheet",
            "C:/evil.sheet",
            "sheets\\..\\..\\evil.sheet",
            "sheets/a.sheet:stream",
        ] {
            let all = zipped(&[("plugin.json", PLAIN.as_bytes()), (name, b"x")]);
            let error = read(all.path()).unwrap_err();
            assert!(error.contains("outside"), "{name}: {error}");
        }
        for name in [
            "sheets/con.sheet",
            "sheets/.sheet",
            "sheets/a\u{202E}b.sheet",
            "custom_data/SR5/x./custom_gear.xml",
            "custom_data/SR5//custom_gear.xml",
            "custom_data/SR5/a/a/a/a/a/a/custom_gear.xml",
        ] {
            let all = zipped(&[("plugin.json", PLAIN.as_bytes()), (name, b"x")]);
            let error = read(all.path()).unwrap_err();
            assert!(error.contains("name that can't be used"), "{name}: {error}");
        }
        let twice = zipped(&[
            ("plugin.json", PLAIN.as_bytes()),
            ("sheets/a.sheet", b"x"),
            ("sheets/A.sheet", b"y"),
        ]);
        assert!(read(twice.path()).unwrap_err().contains("same name"));
    }

    #[test]
    fn small_files_do_not_become_huge() {
        let large = vec![0; BIGGEST_FILE as usize + 1];
        let bomb = zipped(&[
            ("plugin.json", PLAIN.as_bytes()),
            ("sheets/a.sheet", &large),
        ]);
        assert!(bomb.path().metadata().unwrap().len() < 100_000);
        assert!(read(bomb.path()).unwrap_err().contains("too big"));
        let part = &large[..BIGGEST_FILE as usize];
        let names: Vec<String> = (0..4).map(|i| format!("sheets/{i}.sheet")).collect();
        let mut all = vec![("plugin.json", PLAIN.as_bytes())];
        all.extend(names.iter().map(|n| (n.as_str(), part)));
        assert!(read(zipped(&all).path()).unwrap_err().contains("too big"));
        // What isn't used isn't unpacked.
        let beside = zipped(&[("plugin.json", PLAIN.as_bytes()), ("a.bin", &large)]);
        assert_eq!(read(beside.path()).unwrap().files.len(), 1);

        let names: Vec<String> = (0..=MOST_FILES).map(|i| format!("{i}.txt")).collect();
        let many: Vec<_> = names.iter().map(|n| (n.as_str(), &b""[..])).collect();
        assert!(
            read(zipped(&many).path())
                .unwrap_err()
                .contains("more than")
        );
        assert!(
            read(folder(&many).path())
                .unwrap_err()
                .contains("more than")
        );
        let huge = tempfile::NamedTempFile::new().unwrap();
        huge.as_file().set_len(BIGGEST + 1).unwrap();
        assert!(read(huge.path()).unwrap_err().contains("larger than"));
        std::fs::write(huge.path(), "text").unwrap();
        assert!(read(huge.path()).unwrap_err().contains("zip file"));
    }

    #[cfg(unix)]
    #[test]
    fn links_are_refused() {
        let outside = folder(&[("a.sheet", b"x")]);
        for (target, link) in [("", "sheets"), ("a.sheet", "module.wasm")] {
            let dir = folder(&[("plugin.json", PLAIN.as_bytes())]);
            let target = outside.path().join(target);
            std::os::unix::fs::symlink(target, dir.path().join(link)).unwrap();
            assert!(read(dir.path()).unwrap_err().contains("is a link"));
        }
        let file = tempfile::NamedTempFile::new().unwrap();
        let mut zip = ZipWriter::new(file.reopen().unwrap());
        let options = SimpleFileOptions::default();
        zip.start_file("plugin.json", options).unwrap();
        zip.write_all(PLAIN.as_bytes()).unwrap();
        zip.add_symlink("sheets/a.sheet", "/etc/passwd", options)
            .unwrap();
        zip.finish().unwrap();
        assert!(read(file.path()).unwrap_err().contains("is a link"));
    }

    #[test]
    fn a_plugin_needs_a_manifest_and_a_module_that_can_run() {
        assert!(
            read(folder(&[]).path())
                .unwrap_err()
                .contains("no plugin.json")
        );
        assert!(read(Path::new("/nowhere/at/all")).is_err());
        let with = |manifest: &str, wasm: &[u8]| {
            let files = [("plugin.json", manifest.as_bytes()), ("module.wasm", wasm)];
            read(folder(&files).path())
        };
        assert!(with(PLAIN, b"MZ").unwrap_err().contains("can't be used"));
        let fine = module("1", "i32.const 0", "i64.const 0", "");
        with(PLAIN, &fine).unwrap();
        let wants = PLAIN.replace('}', r#", "wants": ["keep_data"]}"#);
        with(&wants, &fine).unwrap();
        let none = folder(&[("plugin.json", wants.as_bytes())]);
        assert!(read(none.path()).unwrap_err().contains("no module.wasm"));
    }
}
