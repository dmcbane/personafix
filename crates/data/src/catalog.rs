//! Generic catalogue: every named item in a Chummer data file, with all of its fields.
//!
//! Data files share one shape: a root element holding *containers* (`<armors>`, `<mods>`), each
//! holding items. Items are stored as JSON under the kind `"<file>/<container>"`, so no field is
//! lost and new kinds need no schema change.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use serde_json::{Map, Value};

use crate::{DataError, DataResult};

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

/// Which items to keep from an edition's data directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    Everything,
    /// The 6e repository is a Chummer5a fork: only entries citing a 6e book are 6e content.
    /// Its priority table cites no book, but was rewritten for 6e, so it is kept whole.
    SixthEditionOnly,
}

const SR6_BOOKS: [&str; 2] = ["SR6", "SWC"];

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
            let name = match &data {
                Value::String(s) => s.clone(),
                Value::Object(o) if o.contains_key("name") => text(&data, "name"),
                // Lists such as <category type="..">Name</category>
                Value::Object(o) if o.contains_key("$text") => text(&data, "$text"),
                // SR4's weapon ranges only say which weapons they are for.
                Value::Object(_) if kind == "ranges/ranges" => text(&data, "category"),
                // SR4: what so many lifestyle points cost.
                Value::Object(_) if kind.starts_with("lifestyles/") => text(&data, "lp"),
                _ => continue,
            };
            if name.is_empty() {
                continue;
            }
            let given = text(&data, "id");
            let base_id = if given.is_empty() {
                slug(&name)
            } else {
                given.to_lowercase()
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
            items.push(CatalogItem {
                kind: kind.clone(),
                id,
                name,
                category: text(&data, "category"),
                source: text(&data, "source"),
                page: text(&data, "page"),
                data,
            });
        }
    }
    Ok(items)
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
fn text(data: &Value, field: &str) -> String {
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

// -- Minimal XML tree --

#[derive(Debug, Default)]
struct Node {
    attrs: Vec<(String, String)>,
    text: String,
    children: Vec<(String, Node)>,
}

impl Node {
    /// Plain elements become strings. Others become objects with `@attribute` and `$text` keys;
    /// repeated children become an array.
    fn to_json(&self) -> Value {
        let text = self.text.trim();
        if self.attrs.is_empty() && self.children.is_empty() {
            return Value::String(text.to_string());
        }
        let mut map = Map::new();
        for (k, v) in &self.attrs {
            map.insert(format!("@{k}"), Value::String(v.clone()));
        }
        if !text.is_empty() {
            map.insert("$text".to_string(), Value::String(text.to_string()));
        }
        let mut groups: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
        for (tag, child) in &self.children {
            groups.entry(tag).or_default().push(child.to_json());
        }
        for (tag, mut values) in groups {
            let value = if values.len() == 1 {
                values.remove(0)
            } else {
                Value::Array(values)
            };
            map.insert(tag.to_string(), value);
        }
        Value::Object(map)
    }
}

fn parse_xml(xml: &str) -> Result<Node, String> {
    fn open(e: &BytesStart) -> Result<(String, Node), String> {
        let tag = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
        let mut node = Node::default();
        for a in e.attributes() {
            let a = a.map_err(|e| e.to_string())?;
            let key = String::from_utf8_lossy(a.key.as_ref()).to_string();
            if key.starts_with("xmlns") || key.starts_with("xsi:") {
                continue;
            }
            node.attrs.push((
                key,
                a.unescape_value().map_err(|e| e.to_string())?.to_string(),
            ));
        }
        Ok((tag, node))
    }

    let mut reader = Reader::from_str(xml.trim_start_matches('\u{feff}'));
    let mut stack: Vec<(String, Node)> = vec![(String::new(), Node::default())];
    loop {
        let event = reader
            .read_event()
            .map_err(|e| format!("at byte {}: {e}", reader.error_position()))?;
        // The stack always holds the document node; quick-xml rejects unmatched end tags.
        let top = stack.len() - 1;
        match event {
            Event::Start(e) => stack.push(open(&e)?),
            Event::Empty(e) => stack[top].1.children.push(open(&e)?),
            Event::End(_) => {
                let done = stack.pop().ok_or("unexpected end tag")?;
                stack
                    .last_mut()
                    .ok_or("unexpected end tag")?
                    .1
                    .children
                    .push(done);
            }
            Event::Text(t) => stack[top]
                .1
                .text
                .push_str(&t.decode().map_err(|e| e.to_string())?),
            Event::CData(t) => stack[top]
                .1
                .text
                .push_str(&t.decode().map_err(|e| e.to_string())?),
            Event::GeneralRef(r) => {
                let name = r.decode().map_err(|e| e.to_string())?;
                let resolved = match r.resolve_char_ref().map_err(|e| e.to_string())? {
                    Some(c) => c.to_string(),
                    None => quick_xml::escape::resolve_predefined_entity(&name)
                        .ok_or_else(|| format!("unknown entity &{name};"))?
                        .to_string(),
                };
                stack[top].1.text.push_str(&resolved);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if stack.len() != 1 {
        return Err(format!("<{}> is never closed", stack[stack.len() - 1].0));
    }
    let mut document = stack.remove(0).1;
    if document.children.len() != 1 {
        return Err("expected exactly one root element".to_string());
    }
    Ok(document.children.remove(0).1)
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
        let mut failures = BTreeMap::new();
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
