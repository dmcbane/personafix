//! SR6 entries extracted from the user's own books by `tools/sr6_book/extract.py`.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use personafix_data::catalog::{CatalogItem, SR6_BOOKS};
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::error::{MigrateError, MigrateResult};

/// Kinds the book describes completely. The Chummer fork's version of these has another shape.
const REPLACED_WHOLE: [&str; 1] = ["priorities/priorities"];

#[derive(Deserialize)]
struct KindFile {
    kind: String,
    items: Vec<Map<String, Value>>,
}

/// Load the extracted files, or `None` when nothing has been extracted.
pub fn load_dir(dir: &Path) -> MigrateResult<Option<Vec<CatalogItem>>> {
    if !dir.is_dir() {
        return Ok(None);
    }
    let mut paths = std::fs::read_dir(dir)?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<Vec<_>, _>>()?;
    paths.retain(|p| p.extension().is_some_and(|e| e == "json"));
    paths.sort();
    if paths.is_empty() {
        return Ok(None);
    }

    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for path in paths {
        let invalid = |e: String| MigrateError::Other(format!("{}: {e}", path.display()));
        let raw = std::fs::read_to_string(&path)?;
        let file: KindFile = serde_json::from_str(&raw).map_err(|e| invalid(e.to_string()))?;
        for entry in file.items {
            let item = catalog_item(&file.kind, entry).map_err(invalid)?;
            if !seen.insert((item.kind.clone(), item.id.clone())) {
                return Err(invalid(format!("the id {} is used twice", item.id)));
            }
            items.push(item);
        }
    }
    Ok(Some(items))
}

fn catalog_item(kind: &str, data: Map<String, Value>) -> Result<CatalogItem, String> {
    let text = |key: &str| {
        data.get(key)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| {
                format!(
                    "an entry without the text field {key}: {:?}",
                    data.get("id")
                )
            })
    };
    Ok(CatalogItem {
        kind: kind.to_string(),
        id: text("id")?,
        name: text("name")?,
        category: text("category")?,
        source: text("source")?,
        page: text("page")?,
        data: Value::Object(data.clone()),
    })
}

pub struct Merged {
    pub items: Vec<CatalogItem>,
    pub replaced: usize,
    /// Fork entries that cite one of the user's books, but that the book doesn't have.
    pub not_in_book: Vec<String>,
}

/// The book wins: it replaces every fork entry of the same kind and name.
pub fn merge(fork: Vec<CatalogItem>, book: Vec<CatalogItem>) -> Merged {
    let mut names: HashMap<&str, HashSet<String>> = HashMap::new();
    for item in &book {
        let of_kind = names.entry(&item.kind).or_default();
        of_kind.insert(plain(&item.name));
        of_kind.insert(plain(without_brackets(&item.name)));
        // Fork names for the same thing, set by hand where the spelling differs.
        for name in item.data["replaces"].as_array().into_iter().flatten() {
            of_kind.extend(name.as_str().map(plain));
        }
    }

    let mut kept = Vec::new();
    let mut not_in_book = Vec::new();
    let mut replaced = 0;
    for mut item in fork {
        let known = names.get(item.kind.as_str()).is_some_and(|n| {
            n.contains(&plain(&item.name)) || n.contains(&plain(without_brackets(&item.name)))
        });
        if known || (REPLACED_WHOLE.contains(&item.kind.as_str()) && !book.is_empty()) {
            replaced += 1;
            continue;
        }
        if SR6_BOOKS.contains(&item.source.as_str()) {
            not_in_book.push(format!("{} {}", item.kind, item.name));
            if let Value::Object(data) = &mut item.data {
                data.insert("notInBook".to_string(), Value::Bool(true));
            }
        }
        kept.push(item);
    }
    kept.extend(book);
    Merged {
        items: kept,
        replaced,
        not_in_book,
    }
}

fn without_brackets(name: &str) -> &str {
    name.split(['(', '[']).next().unwrap_or(name)
}

fn plain(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(kind: &str, name: &str, source: &str) -> CatalogItem {
        let data = json!({"id": format!("{source}-{name}"), "name": name, "category": "",
            "source": source, "page": "1"});
        let Value::Object(data) = data else {
            unreachable!()
        };
        catalog_item(kind, data).unwrap()
    }

    fn dir_with(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in files {
            std::fs::write(dir.path().join(name), text).unwrap();
        }
        dir
    }

    #[test]
    fn missing_or_empty_folder_is_not_an_error() {
        let dir = dir_with(&[]);
        assert!(load_dir(&dir.path().join("absent")).unwrap().is_none());
        assert!(load_dir(dir.path()).unwrap().is_none());
    }

    #[test]
    fn loads_entries_with_their_fields() {
        let dir = dir_with(&[(
            "a.json",
            r#"{"kind":"gear/gears","items":[{"id":"x","name":"Hum","category":"Toys",
               "source":"SR6","page":"9","deviceRating":3}]}"#,
        )]);
        let items = load_dir(dir.path()).unwrap().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].kind, "gear/gears");
        assert_eq!(items[0].data["deviceRating"], 3);
    }

    #[test]
    fn unusable_files_are_errors() {
        let entry = r#"{"id":"x","name":"Hum","category":"","source":"SR6","page":"9"}"#;
        for text in [
            "nonsense".to_string(),
            r#"{"kind":"k","items":[{"id":"x"}]}"#.to_string(),
            r#"{"kind":"k","items":[{"id":"x","name":"Hum","category":"","source":"SR6","page":9}]}"#
                .to_string(),
            format!(r#"{{"kind":"k","items":[{entry},{entry}]}}"#),
        ] {
            let dir = dir_with(&[("a.json", text.as_str())]);
            assert!(load_dir(dir.path()).is_err(), "{text}");
        }
    }

    #[test]
    fn a_book_entry_can_name_what_it_replaces() {
        let mut entry = item("q", "Colour Blind", "SR6");
        entry.data["replaces"] = json!(["Color Sight"]);
        let merged = merge(vec![item("q", "Color Sight", "SR6")], vec![entry]);
        assert_eq!((merged.replaced, merged.items.len()), (1, 1));
    }

    #[test]
    fn the_book_replaces_entries_of_the_same_name_only() {
        let fork = vec![
            item("q", "Loud hum (Soft)", "SR6"),
            item("q", "Invented", "SR6"),
            item("q", "Elsewhere", "BTB"),
            item("other", "Loud Hum", "SR6"),
            item("q", "Bang", "FS"),
            item("priorities/priorities", "A - 1", "SR5"),
        ];
        let merged = merge(fork, vec![item("q", "Loud Hum", "SR6")]);
        let names: Vec<_> = merged.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(
            names,
            ["Invented", "Elsewhere", "Loud Hum", "Bang", "Loud Hum"]
        );
        assert_eq!(merged.replaced, 2);
        assert_eq!(
            merged.not_in_book,
            ["q Invented", "other Loud Hum", "q Bang"]
        );
        assert_eq!(merged.items[0].data["notInBook"], true);
        assert!(merged.items[1].data.get("notInBook").is_none());
    }

    /// Reads the user's own data, so it names no entry in the code.
    #[test]
    #[ignore = "requires vendor/sr6-book: run `make extract-sr6-book` first"]
    fn every_extracted_formula_can_be_evaluated() {
        use personafix_core::engine::expr;

        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/sr6-book");
        let items = load_dir(&dir).unwrap().expect("no extracted files");
        let rating: &[(&str, f64)] = &[("Rating", 1.0)];
        let mut read = 0;
        let mut failed = Vec::new();
        for item in &items {
            for (field, value) in item.data.as_object().unwrap() {
                let formula = match value {
                    Value::String(text) => text.clone(),
                    Value::Number(number) => number.to_string(),
                    _ => continue,
                };
                let result = match field.as_str() {
                    "cost" => expr::cost(&formula, rating).map(drop),
                    "capacity" => expr::capacity(&formula, rating).map(drop),
                    "availability" => expr::availability(&formula, rating).map(drop),
                    "ess" if item.kind != "traditions/spirits" => {
                        expr::evaluate(&formula, rating).map(drop)
                    }
                    _ => continue,
                };
                read += 1;
                if let Err(e) = result {
                    failed.push(format!("{} {field}: {e}", item.id));
                }
            }
        }
        assert!(read > items.len() / 2, "only {read} formulas found");
        assert!(failed.is_empty(), "{failed:#?}");
    }
}
