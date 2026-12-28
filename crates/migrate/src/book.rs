//! SR6 entries extracted from the user's own books by `tools/sr6_book/extract.py`.

use std::collections::{BTreeSet, HashSet};
use std::path::Path;

use personafix_data::catalog::CatalogItem;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::error::{MigrateError, MigrateResult};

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

/// Books that entries cite, but that aren't in the list of books. A table can't choose those, as
/// happens with files read by an older extractor.
pub fn unlisted(items: &[CatalogItem]) -> BTreeSet<&str> {
    let books = items.iter().filter(|i| i.kind == "books/books");
    let listed: HashSet<_> = books.filter_map(|i| i.data["code"].as_str()).collect();
    let cited = items.iter().map(|i| i.source.as_str());
    cited
        .filter(|s| !s.is_empty() && !listed.contains(s))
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
    fn books_missing_from_the_list_are_named() {
        let mut listed = item("books/books", "Hum Rules", "");
        listed.data["code"] = json!("HUM");
        let items = [listed, item("q", "Loud", "HUM"), item("q", "Bang", "BNG")];
        assert_eq!(unlisted(&items), BTreeSet::from(["BNG"]));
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
