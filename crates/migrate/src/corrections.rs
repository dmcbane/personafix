//! What the user's own books say and Chummer's data leaves out, from files kept beside them.
//!
//! Each file is a list. A change names an entry by `kind` and `id`, and what it replaces:
//! `{"kind", "id", "field", "from", "to"}`; `from` is null for a field that isn't there. An entry
//! with choices becomes several: `{"kind", "copy", "id", "name", "set": {field: value}}`. What the
//! data doesn't have at all is added: `{"kind", "add", "name", "source", "page", "set"}`, where `add`
//! is its id.

use std::path::Path;

use personafix_data::catalog::CatalogItem;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::error::{MigrateError, MigrateResult};

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Correction {
    Change(Change),
    Copy(Copied),
    Add(Added),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    kind: String,
    id: String,
    field: String,
    from: Value,
    to: Value,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Copied {
    kind: String,
    copy: String,
    id: String,
    name: String,
    set: Map<String, Value>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Added {
    kind: String,
    add: String,
    name: String,
    source: String,
    page: String,
    set: Map<String, Value>,
}

/// Applies every file of the folder. Returns how many corrections there were, or `None` when
/// there are no files. One that doesn't fit the data any more is an error.
pub fn apply_dir(dir: &Path, items: &mut Vec<CatalogItem>) -> MigrateResult<Option<usize>> {
    if !dir.is_dir() {
        return Ok(None);
    }
    let mut paths = std::fs::read_dir(dir)?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<Vec<_>, _>>()?;
    paths.retain(|p| p.extension().is_some_and(|e| e == "json"));
    paths.sort();
    let mut done = 0;
    for path in &paths {
        let invalid = |e: String| MigrateError::Other(format!("{}: {e}", path.display()));
        let raw = std::fs::read_to_string(path)?;
        let all: Vec<Correction> =
            serde_json::from_str(&raw).map_err(|e| invalid(e.to_string()))?;
        for correction in all {
            apply(correction, items).map_err(invalid)?;
            done += 1;
        }
    }
    Ok((!paths.is_empty()).then_some(done))
}

fn position(items: &[CatalogItem], kind: &str, id: &str) -> Result<usize, String> {
    let mut found = items.iter().enumerate();
    let mut found = found
        .by_ref()
        .filter(|(_, i)| i.kind == kind && i.id == id)
        .map(|(at, _)| at);
    match (found.next(), found.next()) {
        (Some(at), None) => Ok(at),
        (None, _) => Err(format!("there is no {kind} with the id {id}")),
        _ => Err(format!("{kind} has the id {id} more than once")),
    }
}

fn is_new(items: &[CatalogItem], kind: &str, id: &str, name: &str) -> Result<(), String> {
    let same = |i: &&CatalogItem| i.kind == kind && (i.id == id || i.name == name);
    match items.iter().find(same) {
        None => Ok(()),
        Some(old) => Err(format!(
            "{kind} {id} is there already, as {} ({})",
            old.name, old.id
        )),
    }
}

fn apply(correction: Correction, items: &mut Vec<CatalogItem>) -> Result<(), String> {
    match correction {
        Correction::Change(c) => {
            let at = position(items, &c.kind, &c.id)?;
            let what = format!("{} {}: {}", c.kind, c.id, c.field);
            let data = items[at].data.as_object_mut();
            let data = data.ok_or_else(|| format!("{what}: the entry has no fields"))?;
            let now = data.get(&c.field).unwrap_or(&Value::Null);
            if *now != c.from {
                return Err(format!("{what} is {now}, not {}", c.from));
            }
            if c.from == c.to {
                return Err(format!("{what} doesn't change"));
            }
            data.insert(c.field, c.to);
        }
        Correction::Copy(c) => {
            let at = position(items, &c.kind, &c.copy)?;
            is_new(items, &c.kind, &c.id, &c.name)?;
            let mut new = items[at].clone();
            let data = new.data.as_object_mut();
            let data = data.ok_or_else(|| format!("{} {} has no fields", c.kind, c.copy))?;
            data.extend(c.set);
            data.insert("name".to_string(), c.name.clone().into());
            (new.id, new.name) = (c.id, c.name);
            items.insert(at + 1, new);
        }
        Correction::Add(c) => {
            is_new(items, &c.kind, &c.add, &c.name)?;
            let mut data = c.set;
            let own = [("name", &c.name), ("source", &c.source), ("page", &c.page)];
            for (field, value) in own {
                if data.contains_key(field) {
                    return Err(format!("{} {} sets its {field} twice", c.kind, c.add));
                }
                data.insert(field.to_string(), value.clone().into());
            }
            let category = data.get("category").and_then(Value::as_str);
            items.push(CatalogItem {
                category: category.unwrap_or_default().to_string(),
                data: Value::Object(data),
                kind: c.kind,
                id: c.add,
                name: c.name,
                source: c.source,
                page: c.page,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn items() -> Vec<CatalogItem> {
        let item = |id: &str, name: &str, data: Value| CatalogItem {
            kind: "gear/gears".to_string(),
            id: id.to_string(),
            name: name.to_string(),
            category: String::new(),
            source: "XX".to_string(),
            page: "1".to_string(),
            data,
        };
        vec![
            item("hum", "Hum", json!({"name": "Hum", "bonus": ""})),
            item("buzz", "Buzz", json!({"name": "Buzz"})),
        ]
    }

    fn run(corrections: Value) -> (MigrateResult<Option<usize>>, Vec<CatalogItem>) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.json"), corrections.to_string()).unwrap();
        let mut all = items();
        (apply_dir(dir.path(), &mut all), all)
    }

    #[test]
    fn a_missing_or_empty_folder_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut all = items();
        assert!(apply_dir(dir.path(), &mut all).unwrap().is_none());
        assert!(
            apply_dir(&dir.path().join("absent"), &mut all)
                .unwrap()
                .is_none()
        );
        assert_eq!(all[0].data, items()[0].data);
    }

    #[test]
    fn fields_are_changed_and_added() {
        let (done, all) = run(json!([
            {"kind": "gear/gears", "id": "hum", "field": "bonus", "from": "", "to": {"reach": "7"}},
            {"kind": "gear/gears", "id": "buzz", "field": "hide", "from": null, "to": ""},
        ]));
        assert_eq!(done.unwrap(), Some(2));
        assert_eq!(all[0].data["bonus"], json!({"reach": "7"}));
        assert_eq!(all[1].data["hide"], "");
    }

    #[test]
    fn an_entry_with_choices_becomes_several() {
        let (done, all) = run(json!([
            {"kind": "gear/gears", "copy": "hum", "id": "hum-low", "name": "Hum (Low)",
                "set": {"bonus": {"reach": "3"}}},
        ]));
        assert_eq!(done.unwrap(), Some(1));
        let names: Vec<_> = all.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["Hum", "Hum (Low)", "Buzz"]);
        assert_eq!(all[1].id, "hum-low");
        assert_eq!(
            all[1].data,
            json!({"name": "Hum (Low)", "bonus": {"reach": "3"}})
        );
        assert_eq!(all[0].data["bonus"], "");
    }

    #[test]
    fn what_the_data_lacks_is_added() {
        let add = |id: &str, name: &str, set: Value| {
            json!([{"kind": "gear/gears", "add": id, "name": name, "source": "YY", "page": "7",
                "set": set}])
        };
        let (done, all) = run(add(
            "ding",
            "Ding",
            json!({"cost": "3", "category": "Bells"}),
        ));
        assert_eq!(done.unwrap(), Some(1));
        let new = all.last().unwrap();
        assert_eq!((new.id.as_str(), new.category.as_str()), ("ding", "Bells"));
        assert_eq!((new.source.as_str(), new.page.as_str()), ("YY", "7"));
        assert_eq!(
            new.data,
            json!({"name": "Ding", "cost": "3", "category": "Bells", "source": "YY", "page": "7"})
        );
        for (odd, why) in [
            (add("hum", "Ding", json!({})), "is there already"),
            (add("ding", "Hum", json!({})), "is there already"),
            (add("ding", "Ding", json!({"page": "8"})), "twice"),
        ] {
            let error = run(odd).0.unwrap_err().to_string();
            assert!(error.contains(why), "{error}");
        }
    }

    #[test]
    fn what_no_longer_fits_is_an_error() {
        let change = |id: &str, from: Value, to: Value| json!([{"kind": "gear/gears", "id": id, "field": "bonus", "from": from, "to": to}]);
        for (odd, why) in [
            (change("hum", json!("9"), json!("1")), "not \"9\""),
            (change("buzz", json!(""), json!("1")), "is null"),
            (change("hum", json!(""), json!("")), "doesn't change"),
            (change("hiss", json!(""), json!("1")), "there is no"),
            (
                json!([{"kind": "gear/gears", "copy": "hum", "id": "new", "name": "Buzz", "set": {}}]),
                "is there already",
            ),
            (
                json!([{"kind": "gear/gears", "id": "hum", "field": "bonus", "to": "1"}]),
                "a.json",
            ),
        ] {
            let error = run(odd).0.unwrap_err().to_string();
            assert!(error.contains(why), "{error}");
        }
    }
}
