//! Generic catalogue: every named item in a Chummer data file, with all of its fields.
//!
//! Data files share one shape: a root element holding *containers* (`<armors>`, `<mods>`), each
//! holding items. Items are stored as JSON under the kind `"<file>/<container>"`, so no field is
//! lost and new kinds need no schema change.

use std::collections::HashMap;
use std::path::Path;

use personafix_core::model::edition::Edition;
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{DataError, DataResult, xml::parse_xml};

#[derive(Debug, Clone, PartialEq)]
pub struct CatalogItem {
    pub kind: String,
    pub id: String,
    pub name: String,
    pub category: String,
    pub source: String,
    pub page: String,
    pub data: Value,
}

/// Marks an entry of a book that isn't in use (see [`crate::layer`]). Lists leave it out; what is
/// owned already can still be looked up.
pub const UNSELECTED: &str = "@unselected";

pub(crate) fn is_offered(data: &Value) -> bool {
    data.get(UNSELECTED).is_none()
}

/// The entries of one kind that can be chosen, in the order of the data files.
pub async fn listed(
    pool: &SqlitePool,
    edition: Edition,
    kind: &str,
) -> DataResult<Vec<CatalogItem>> {
    let mut all = everything(pool, edition, kind).await?;
    all.retain(|item| is_offered(&item.data));
    Ok(all)
}

/// The same with those of books that aren't in use.
pub async fn everything(
    pool: &SqlitePool,
    edition: Edition,
    kind: &str,
) -> DataResult<Vec<CatalogItem>> {
    let rows: Vec<(String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT id, name, category, source, page, data_json FROM catalog \
         WHERE edition = ? AND kind = ? ORDER BY rowid",
    )
    .bind(edition.to_string())
    .bind(kind)
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(|(id, name, category, source, page, json)| {
            Ok(CatalogItem {
                kind: kind.to_string(),
                data: read(&name, &json)?,
                id,
                name,
                category,
                source,
                page,
            })
        })
        .collect()
}

/// An entry on its own, however it was found.
pub(crate) fn unmarked(mut data: Value) -> Value {
    if let Some(fields) = data.as_object_mut() {
        fields.remove(UNSELECTED);
    }
    data
}

pub(crate) fn read(name: &str, json: &str) -> DataResult<Value> {
    serde_json::from_str(json).map_err(|e| DataError::Invalid(format!("{name}: {e}")))
}

/// Which items to keep from an edition's data directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    Everything,
    /// The 6e repository is a Chummer5a fork: only entries citing a 6e book are 6e content.
    /// Its priority table cites no book, but was rewritten for 6e, so it is kept whole.
    SixthEditionOnly,
}

/// The 6e books that the app can read: the core rules, Companion, Firing Squad and the
/// chapters that single printings of the core rules have about their city.
pub const SR6_BOOKS: [&str; 6] = ["SR6", "SWC", "FS", "HKG", "BER", "SEA"];

impl Filter {
    fn keeps(self, item: &CatalogItem) -> bool {
        match self {
            Filter::Everything => true,
            Filter::SixthEditionOnly => {
                SR6_BOOKS.contains(&item.source.as_str())
                    || item.kind == "priorities/priorities"
                    || (item.kind == "books/books"
                        && SR6_BOOKS.contains(&text(&item.data, "code").as_str()))
                    || (item.kind == "settings/settings" && item.name.contains("6th Edition"))
            }
        }
    }
}

#[derive(Debug, Default)]
pub struct Catalog {
    pub items: Vec<CatalogItem>,
    /// Things the user should know about, e.g. merge conflicts found in a file.
    pub warnings: Vec<String>,
}

/// Load every `*.xml` file in a data directory.
pub fn load_dir(dir: &Path, filter: Filter) -> DataResult<Catalog> {
    let mut paths: Vec<_> = std::fs::read_dir(dir)?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    paths.retain(|p| p.extension().is_some_and(|e| e == "xml"));
    paths.sort();
    if paths.is_empty() {
        return Err(DataError::Invalid(format!(
            "no XML files in {}",
            dir.display()
        )));
    }

    let mut catalog = Catalog::default();
    for path in paths {
        let stem = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let raw = std::fs::read_to_string(&path)?;
        let (xml, conflicts) = resolve_conflicts(&raw)
            .map_err(|e| DataError::Invalid(format!("{}: {e}", path.display())))?;
        if conflicts > 0 {
            catalog.warnings.push(format!(
                "{}: {conflicts} unresolved merge conflict(s); used the repository's own side",
                path.display()
            ));
        }
        let items = parse_items(&stem, &xml)
            .map_err(|e| DataError::Invalid(format!("{}: {e}", path.display())))?;
        catalog
            .items
            .extend(items.into_iter().filter(|i| filter.keeps(i)));
    }
    Ok(catalog)
}

/// Resolve git conflict markers in favour of the first ("ours") side.
fn resolve_conflicts(raw: &str) -> Result<(String, usize), String> {
    #[derive(PartialEq)]
    enum Side {
        None,
        Ours,
        Theirs,
    }
    let mut side = Side::None;
    let mut count = 0;
    let mut out = String::with_capacity(raw.len());
    for line in raw.lines() {
        if line.starts_with("<<<<<<< ") && side == Side::None {
            side = Side::Ours;
            count += 1;
        } else if line.starts_with("=======") && side == Side::Ours {
            side = Side::Theirs;
        } else if line.starts_with(">>>>>>> ") && side == Side::Theirs {
            side = Side::None;
        } else if side != Side::Theirs {
            out.push_str(line);
            out.push('\n');
        }
    }
    if side != Side::None {
        return Err("merge conflict marker without an end".to_string());
    }
    Ok((out, count))
}

fn parse_items(stem: &str, xml: &str) -> Result<Vec<CatalogItem>, String> {
    let root = parse_xml(xml)?;
    let mut items = Vec::new();
    let mut used: HashMap<(String, String), usize> = HashMap::new();
    for (container, node) in &root.children {
        let kind = format!("{stem}/{container}");
        for (_, child) in &node.children {
            let data = child.to_json();
            let Some((name, base_id)) = identify(&kind, &data) else {
                continue;
            };
            // SR4 files have no ids and repeat some names; number repeats in file order.
            let n = used
                .entry((kind.clone(), base_id.clone()))
                .and_modify(|n| *n += 1)
                .or_insert(1);
            let id = if *n == 1 {
                base_id
            } else {
                format!("{base_id}~{n}")
            };
            items.push(entry(&kind, id, name, data));
        }
    }
    Ok(items)
}

/// Name and id of an entry of a data file. None: it has no name, so it isn't kept.
pub(crate) fn identify(kind: &str, data: &Value) -> Option<(String, String)> {
    let name = match data {
        Value::String(s) => s.clone(),
        Value::Object(o) if o.contains_key("name") => text(data, "name"),
        // Lists such as <category type="..">Name</category>
        Value::Object(o) if o.contains_key("$text") => text(data, "$text"),
        // SR4's weapon ranges only say which weapons they are for.
        Value::Object(_) if kind == "ranges/ranges" => text(data, "category"),
        // SR4: what so many lifestyle points cost.
        Value::Object(_) if kind.starts_with("lifestyles/") => text(data, "lp"),
        _ => return None,
    };
    let given = text(data, "id");
    let id = match given.is_empty() {
        true => slug(&name),
        false => given.to_lowercase(),
    };
    (!name.is_empty()).then_some((name, id))
}

pub(crate) fn entry(kind: &str, id: String, name: String, data: Value) -> CatalogItem {
    CatalogItem {
        kind: kind.to_string(),
        id,
        name,
        category: text(&data, "category"),
        source: text(&data, "source"),
        page: text(&data, "page"),
        data,
    }
}

fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars() {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

/// Text of a direct field, or "" when it is absent or not plain text.
pub(crate) fn text(data: &Value, field: &str) -> String {
    match data.get(field) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Object(o)) => o
            .get("$text")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        _ => String::new(),
    }
}

/// Convert one XML document to JSON using the catalogue's conventions (see [`Node::to_json`]).
/// Returns the content of the root element.
pub fn xml_to_json(xml: &str) -> DataResult<Value> {
    parse_xml(xml)
        .map(|root| root.to_json())
        .map_err(DataError::Invalid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;

    #[test]
    fn keeps_every_field_attribute_and_repeat() {
        let items = parse_items(
            "armor",
            r#"<chummer><!-- c --><armors><armor><id>ABC</id><name>Coat &amp; Tails</name>
               <category>Clothing</category><source>SR5</source><page>4</page>
               <cost>Rating * 5</cost><hide />
               <bonus unique="x"><armor>1</armor><armor>2</armor></bonus></armor></armors>
               <mods><mod><name>Fire Resistance</name></mod></mods></chummer>"#,
        )
        .unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].kind, "armor/armors");
        assert_eq!(
            (items[0].id.as_str(), items[0].name.as_str()),
            ("abc", "Coat & Tails")
        );
        assert_eq!(items[0].data["hide"], json!(""));
        assert_eq!(
            items[0].data["bonus"],
            json!({"@unique": "x", "armor": ["1", "2"]})
        );
        assert_eq!(
            (items[1].kind.as_str(), items[1].id.as_str()),
            ("armor/mods", "fire-resistance")
        );
    }

    #[test]
    fn sr4_ranges_are_named_by_their_category() {
        let xml = "<c><ranges><range><category>Tasers</category><min>0</min></range></ranges></c>";
        let items = parse_items("ranges", xml).unwrap();
        assert_eq!(items[0].name, "Tasers");
        assert_eq!(items[0].data["min"], json!("0"));
        // Elsewhere something without a name isn't an item.
        assert!(parse_items("gear", xml).unwrap().is_empty());
    }

    #[test]
    fn repeated_names_without_ids_stay_distinct() {
        let items = parse_items(
            "gear",
            "<c><gears><gear><name>Ammo</name></gear><gear><name>Ammo</name></gear></gears></c>",
        )
        .unwrap();
        assert_eq!(items[0].id, "ammo");
        assert_eq!(items[1].id, "ammo~2");
    }

    #[test]
    fn broken_xml_is_an_error() {
        assert!(parse_items("x", "<c><a><name>b</name></c>").is_err());
        assert!(parse_items("x", "<c><a>").is_err());
        assert!(resolve_conflicts("<<<<<<< HEAD\na\n").is_err());
    }

    #[test]
    fn conflict_markers_resolve_to_our_side() {
        let (out, n) =
            resolve_conflicts("a\n<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> up\nb").unwrap();
        assert_eq!((out.as_str(), n), ("a\nours\nb\n", 1));
    }

    fn vendor(path: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../vendor")
            .join(path)
    }

    fn count(c: &Catalog, kind: &str) -> usize {
        c.items.iter().filter(|i| i.kind == kind).count()
    }

    #[test]
    #[ignore = "requires vendor/ Chummer data — run with: cargo test -- --ignored"]
    fn loads_all_sr4_and_sr5_data() {
        let sr4 = load_dir(&vendor("ChummerGenSR4/bin/data"), Filter::Everything).unwrap();
        let sr5 = load_dir(&vendor("chummer5a/Chummer/data"), Filter::Everything).unwrap();
        assert!(sr4.warnings.is_empty() && sr5.warnings.is_empty());
        for (c, kind, at_least) in [
            (&sr4, "gear/gears", 1000),
            (&sr4, "critters/metatypes", 300),
            (&sr4, "martialarts/martialarts", 10),
            (&sr5, "gear/gears", 1000),
            (&sr5, "qualities/qualities", 800),
            (&sr5, "lifemodules/modules", 100),
            (&sr5, "priorities/priorities", 20),
        ] {
            assert!(count(c, kind) >= at_least, "{kind}: {}", count(c, kind));
        }
    }

    #[test]
    #[ignore = "requires vendor/ Chummer data — run with: cargo test -- --ignored"]
    fn sixth_edition_holds_only_sixth_edition_content() {
        let sr6 = load_dir(&vendor("chummer6e/Chummer/data"), Filter::SixthEditionOnly).unwrap();
        assert_eq!(count(&sr6, "skills/skills"), 3);
        assert!(count(&sr6, "qualities/qualities") >= 40);
        assert!(count(&sr6, "priorities/priorities") >= 20);
        assert!(
            !sr6.warnings.is_empty(),
            "known merge conflicts are reported"
        );
        assert!(sr6.items.iter().all(|i| i.source != "SR5"));
    }

    /// Every price, availability, essence and capacity formula in the real data must evaluate.
    #[test]
    #[ignore = "requires vendor/ Chummer data — run with: cargo test -- --ignored"]
    fn every_item_formula_evaluates() {
        use personafix_core::engine::expr;

        struct AnyKnown;
        impl expr::Variables for AnyKnown {
            fn get(&self, name: &str) -> Option<f64> {
                expr::KNOWN_NAMES.contains(&name).then_some(1.0)
            }
        }
        // Oddities in the published data. The app reports these on the item itself.
        const ODDITIES: [&str; 4] = [
            "12F or Gear",
            "12R or Gear",
            "24FF",
            "FixedValues([1000],[2000],[3000],[8000],[10000],[12000])",
        ];

        let mut checked = 0;
        let mut failures = std::collections::BTreeMap::new();
        for dir in ["ChummerGenSR4/bin/data", "chummer5a/Chummer/data"] {
            for item in load_dir(&vendor(dir), Filter::Everything).unwrap().items {
                for field in ["cost", "avail", "ess", "capacity"] {
                    let formula = text(&item.data, field);
                    // A spirit's "ess" is its Essence attribute, not a price in Essence.
                    let is_spirit = item.kind == "traditions/spirits";
                    if formula.is_empty() || is_spirit || ODDITIES.contains(&formula.trim()) {
                        continue;
                    }
                    checked += 1;
                    let result = match field {
                        "cost" => expr::cost(&formula, &AnyKnown).map(|_| ()),
                        "avail" => expr::availability(&formula, &AnyKnown).map(|_| ()),
                        "capacity" => expr::capacity(&formula, &AnyKnown).map(|_| ()),
                        _ => expr::evaluate(&formula, &AnyKnown).map(|_| ()),
                    };
                    if let Err(e) = result {
                        failures.insert(
                            format!("{field}: {e}"),
                            format!("{} {}", item.kind, item.name),
                        );
                    }
                }
            }
        }
        assert!(checked > 10_000, "only {checked} formulas checked");
        assert!(
            failures.is_empty(),
            "{} of {checked}: {failures:#?}",
            failures.len()
        );
    }
}
