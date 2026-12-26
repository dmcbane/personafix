//! Reads what the entries of the game data are called in other languages, from the `*_data.xml`
//! files beside Chummer's data. Its files with interface texts are never opened.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use personafix_data::catalog::{CatalogItem, xml_to_json};
use serde_json::Value;

use crate::error::{MigrateError, MigrateResult};

/// What the files are called, and the language's code.
const FILES: [(&str, &str); 8] = [
    ("de-de_data.xml", "de"),
    ("fr-fr_data.xml", "fr"),
    ("ja-jp_data.xml", "ja"),
    ("pt-br_data.xml", "pt-BR"),
    ("zh-cn_data.xml", "zh-CN"),
    ("de_data.xml", "de"),
    ("fr_data.xml", "fr"),
    ("jp_data.xml", "ja"),
];

#[derive(Debug, PartialEq)]
pub struct Name {
    pub kind: String,
    pub english: String,
    pub shown: String,
}

/// What became of a language's entries.
#[derive(Debug, Default)]
pub struct Read {
    pub names: Vec<Name>,
    /// Entries of the catalogue that have another name in this language.
    pub named: usize,
    /// Those the file has, but by their English name.
    pub same: usize,
    /// Those it doesn't have.
    pub missing: usize,
    /// Entries of the file that the catalogue doesn't have, by kind.
    pub strangers: BTreeMap<String, usize>,
    /// Their id belongs to something of another name by now.
    pub renamed: usize,
    /// Repeated English names within a kind that are translated in more than one way. The first
    /// one counts.
    pub unclear: usize,
}

/// The files with names that belong to a data directory.
pub fn files(data: &Path) -> MigrateResult<Vec<(PathBuf, &'static str)>> {
    let Some(folder) = data.canonicalize()?.parent().map(|p| p.join("lang")) else {
        return Ok(vec![]);
    };
    let all = FILES.into_iter();
    let all = all.map(|(file, language)| (folder.join(file), language));
    Ok(all.filter(|(file, _)| file.is_file()).collect())
}

pub fn read_file(path: &Path, catalog: &[CatalogItem]) -> MigrateResult<Read> {
    let xml = std::fs::read_to_string(path)?;
    let root =
        xml_to_json(&xml).map_err(|e| MigrateError::Other(format!("{}: {e}", path.display())))?;
    Ok(read(&root, catalog))
}

fn each(node: Option<&Value>) -> &[Value] {
    match node {
        None => &[],
        Some(Value::Array(all)) => all,
        Some(one) => std::slice::from_ref(one),
    }
}

/// The elements in a node, whatever they are called.
fn inside(node: &Value) -> impl Iterator<Item = &Value> {
    let fields = node.as_object().into_iter().flatten();
    let fields = fields.filter(|(tag, _)| !tag.starts_with(['@', '$']));
    fields.flat_map(|(_, all)| each(Some(all)))
}

fn text<'a>(node: &'a Value, field: &str) -> &'a str {
    let found = match &node[field] {
        Value::Object(o) => o.get("$text").and_then(Value::as_str),
        other => other.as_str(),
    };
    found.unwrap_or_default().trim()
}

/// The English name and the translation of an entry.
fn pair(entry: &Value) -> (&str, &str) {
    match text(entry, "name") {
        "" => (text(entry, "$text"), text(entry, "@translate")),
        name => (name, text(entry, "translate")),
    }
}

/// Entries that are kept within others: where, and the kind for them.
const WITHIN: [(&str, &str); 3] = [
    ("metavariants", "metavariants"),
    ("specs", "specs"),
    // What SR5 calls techniques.
    ("advantages", "techniques"),
];

#[derive(Default)]
struct Reader {
    read: Read,
    known: HashMap<(String, String), String>,
}

impl Reader {
    fn add(&mut self, kind: &str, (english, shown): (&str, &str)) {
        if english.is_empty() || shown.is_empty() || english == shown {
            return;
        }
        let place = (kind.to_string(), english.to_string());
        match self.known.get(&place) {
            Some(first) => self.read.unclear += usize::from(first != shown),
            None => {
                self.known.insert(place, shown.to_string());
                self.read.names.push(Name {
                    kind: kind.to_string(),
                    english: english.to_string(),
                    shown: shown.to_string(),
                });
            }
        }
    }
}

fn read(root: &Value, catalog: &[CatalogItem]) -> Read {
    let mut by_id = HashMap::new();
    let mut by_name = BTreeSet::new();
    for item in catalog {
        by_id.insert((item.kind.as_str(), item.id.as_str()), item.name.as_str());
        by_name.insert((item.kind.as_str(), item.name.trim()));
    }
    let mut reader = Reader::default();
    let mut there = BTreeSet::new();
    for block in each(root.get("chummer")) {
        let stem = text(block, "@file").trim_end_matches(".xml");
        for (container, node) in block.as_object().into_iter().flatten() {
            let kind = format!("{stem}/{container}");
            for entry in inside(node) {
                let (english, shown) = pair(entry);
                if english.is_empty() {
                    continue;
                }
                for (field, name) in WITHIN {
                    for one in each(entry.get(field)).iter().flat_map(inside) {
                        reader.add(&format!("{stem}/{name}"), pair(one));
                    }
                }
                if by_name.contains(&(kind.as_str(), english)) {
                    there.insert((kind.clone(), english.to_string()));
                    reader.add(&kind, (english, shown));
                    continue;
                }
                let id = text(entry, "id").to_lowercase();
                match by_id.contains_key(&(kind.as_str(), id.as_str())) {
                    true => reader.read.renamed += 1,
                    false => *reader.read.strangers.entry(kind.clone()).or_default() += 1,
                }
            }
        }
    }
    let Reader { mut read, known } = reader;
    for (kind, name) in by_name {
        let place = (kind.to_string(), name.to_string());
        match (known.contains_key(&place), there.contains(&place)) {
            (true, _) => read.named += 1,
            (false, true) => read.same += 1,
            (false, false) => read.missing += 1,
        }
    }
    read
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(kind: &str, id: &str, name: &str) -> CatalogItem {
        CatalogItem {
            kind: kind.to_string(),
            id: id.to_string(),
            name: name.to_string(),
            category: String::new(),
            source: String::new(),
            page: String::new(),
            data: Value::Null,
        }
    }

    // All of it is invented.
    const FILE: &str = r#"<chummer><version>1</version>
        <chummer file="gear.xml">
          <categories><category translate="Küchengerät">Kitchen Things</category></categories>
          <gears>
            <gear><id>AB</id><name>Kettle</name><translate>Kessel</translate></gear>
            <gear><id>AC</id><name>Kettle</name><translate>Topf</translate></gear>
            <gear><id>AD</id><name>Radio</name><translate>Radio</translate></gear>
            <gear><id>AE</id><name>Old Spoon</name><translate>Löffel</translate></gear>
            <gear><id>FF</id><name>Unknown</name><translate>Unbekannt</translate></gear>
          </gears>
        </chummer>
        <chummer file="skills.xml">
          <skills><skill><id>1</id><name>Baking</name><translate>Backen</translate>
            <specs><spec translate="Brot">Bread</spec></specs></skill></skills>
        </chummer></chummer>"#;

    #[test]
    fn names_are_taken_for_what_the_catalogue_has() {
        let catalog = [
            item("gear/categories", "kitchen-things", "Kitchen Things"),
            item("gear/gears", "ab", "Kettle"),
            item("gear/gears", "ad", "Radio"),
            item("gear/gears", "ae", "Spoon"),
            item("gear/gears", "b0", "Fork"),
            item("skills/skills", "1", "Baking"),
        ];
        let read = read(&xml_to_json(FILE).unwrap(), &catalog);
        let names = read.names.iter();
        let names: Vec<_> = names
            .map(|n| (n.kind.as_str(), n.english.as_str(), n.shown.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                ("gear/categories", "Kitchen Things", "Küchengerät"),
                ("gear/gears", "Kettle", "Kessel"),
                ("skills/specs", "Bread", "Brot"),
                ("skills/skills", "Baking", "Backen"),
            ]
        );
        assert_eq!((read.named, read.same, read.missing), (3, 1, 2));
        assert_eq!((read.renamed, read.unclear), (1, 1));
        assert_eq!(read.strangers, [("gear/gears".to_string(), 1)].into());
    }

    #[test]
    fn only_the_files_with_names_are_opened() {
        let folder = std::env::temp_dir().join(format!("personafix-names-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("lang")).unwrap();
        std::fs::create_dir_all(folder.join("data")).unwrap();
        for file in ["de-de.xml", "de-de_data.xml", "en-us.xml", "notes_data.xml"] {
            std::fs::write(folder.join("lang").join(file), FILE).unwrap();
        }
        let found = files(&folder.join("data")).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        let found: Vec<_> = found
            .iter()
            .map(|(p, l)| (p.file_name().unwrap(), *l))
            .collect();
        assert_eq!(found, [(std::ffi::OsStr::new("de-de_data.xml"), "de")]);
    }
}
