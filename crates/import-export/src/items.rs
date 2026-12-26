//! Reads a Chummer file's belongings, with everything fitted in them. SR4 and SR5 files nest items
//! the same way.

use std::collections::HashMap;

use personafix_core::engine::{
    ai,
    effects::CUSTOM,
    resonance::{ECHO, PARAGON},
};
use personafix_core::model::edition::Edition;
use personafix_core::model::items::{Grade, Grades, OwnedItem};
use personafix_core::model::qualities::Quality;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::error::{ImportError, ImportResult};

/// List element, item element and catalogue kind.
pub(crate) const LISTS: [(&str, &str, &str); 28] = [
    ("cyberwares", "cyberware", "cyberware/cyberwares"),
    ("children", "cyberware", "cyberware/cyberwares"),
    ("children", "gear", "gear/gears"),
    ("gears", "gear", "gear/gears"),
    ("armors", "armor", "armor/armors"),
    ("armormods", "armormod", "armor/mods"),
    ("weapons", "weapon", "weapons/weapons"),
    ("underbarrel", "weapon", "weapons/weapons"),
    ("accessories", "accessory", "weapons/accessories"),
    ("weaponmods", "weaponmod", "weapons/mods"),
    ("drugs", "drug", "drugs/drugs"),
    ("vehicles", "vehicle", "vehicles/vehicles"),
    ("mods", "mod", "vehicles/mods"),
    ("weaponmounts", "weaponmount", "vehicles/weaponmounts"),
    (
        "weaponmountoptions",
        "weaponmountoption",
        "vehicles/weaponmounts",
    ),
    ("lifestyles", "lifestyle", "lifestyles/lifestyles"),
    (
        "lifestylequalities",
        "lifestylequality",
        "lifestyles/qualities",
    ),
    // Grids that come with a lifestyle, in files from before they were with its other qualities.
    ("freegrids", "lifestylequality", "lifestyles/qualities"),
    ("martialarts", "martialart", "martialarts/martialarts"),
    (
        "martialarttechniques",
        "martialarttechnique",
        "martialarts/techniques",
    ),
    (
        "martialartadvantages",
        "martialartadvantage",
        "martialarts/techniques",
    ),
    (
        "martialartmaneuvers",
        "martialartmaneuver",
        "martialarts/maneuvers",
    ),
    ("metamagics", "metamagic", "metamagic/metamagics"),
    ("arts", "art", "metamagic/arts"),
    ("enhancements", "enhancement", "powers/enhancements"),
    ("critterpowers", "critterpower", "critterpowers/powers"),
    ("aiprograms", "aiprogram", ai::PROGRAM),
    ("mentorspirits", "mentorspirit", "mentors/mentors"),
];

pub(crate) fn text<'a>(node: &'a Value, field: &str) -> &'a str {
    node.get(field).and_then(Value::as_str).unwrap_or("").trim()
}

/// The entries of a list such as `<skills><skill/>…</skills>`.
pub(crate) fn each<'a>(root: &'a Value, list: &str, item: &str) -> Vec<&'a Value> {
    match root.get(list).and_then(|l| l.get(item)) {
        None => vec![],
        Some(Value::Array(items)) => items.iter().collect(),
        Some(one) => vec![one],
    }
}

/// Everything listed in `node`: the character itself, or an item with things in it.
/// What can't be read is added to `notes`.
pub fn read(node: &Value, grades: &Grades, notes: &mut Vec<String>) -> Vec<OwnedItem> {
    let mut out = vec![];
    for (list, element, kind) in LISTS {
        for entry in each(node, list, element) {
            // The quality it came with has it as its choice.
            if kind == ai::PROGRAM && text(entry, "candelete").eq_ignore_ascii_case("false") {
                continue;
            }
            if !text(entry, "name").is_empty() || list == "lifestyles" {
                let mut item = item(entry, kind, grades, notes);
                if list == "freegrids" {
                    item.included = true;
                    item.data["lifestylequalitysource"] = json!("BuiltIn");
                }
                out.push(item);
            }
        }
    }
    out
}

/// Bonuses the player made up, as items of their own.
pub fn custom(root: &Value, notes: &mut Vec<String>) -> Vec<OwnedItem> {
    let mut out = vec![];
    for i in each(root, "improvements", "improvement") {
        // Levels of an attribute are part of its value already.
        let kind = text(i, "improvementttype");
        if text(i, "custom") != "True" || kind == "Attributelevel" {
            continue;
        }
        let name = match text(i, "customname") {
            "" => "Custom bonus",
            name => name,
        };
        if kind != "Attribute" {
            notes.push(format!("{name}: a custom bonus to {kind}"));
            continue;
        }
        let bonus = json!({"@unique": CUSTOM, "specificattribute": {
            "name": text(i, "improvedname"),
            "val": text(i, "aug"),
            "min": text(i, "min"),
            "max": text(i, "max"),
            "aug": text(i, "augmax"),
        }});
        out.push(OwnedItem {
            id: uuid::Uuid::new_v4().to_string(),
            kind: "custom/bonuses".to_string(),
            name: name.to_string(),
            equipped: text(i, "enabled") == "True",
            data: json!({ "name": name, "bonus": bonus }),
            ..Default::default()
        });
    }
    out
}

/// Id of the ammunition in a weapon. SR4 has a field for it, SR5 a list of clips.
pub(crate) fn loaded(node: &Value) -> String {
    let slot = text(node, "activeammoslot").parse().unwrap_or(1).max(1);
    let clips = each(node, "clips", "clip");
    let clip = clips.get(slot - 1).map(|c| text(c, "id"));
    let id = clip.unwrap_or(text(node, "ammoloaded"));
    // An id of zeros stands for none.
    match id.chars().all(|c| matches!(c, '0' | '-')) {
        true => String::new(),
        false => id.to_string(),
    }
}

/// What the files leave out because Chummer looks it up again.
const LOOKED_UP: [(&str, &[&str]); 4] = [
    ("martialarts/techniques", &["bonus"]),
    (
        "weapons/weapons",
        &[
            "accessorymounts",
            "allowaccessory",
            "allowmod",
            "weapontype",
            "alternaterange",
        ],
    ),
    ("weapons/accessories", &["dicepool", "addmount"]),
    ("weapons/mods", &["dicepool"]),
];

/// Takes those from the catalogue.
pub(crate) async fn fill_arms(
    items: &mut [OwnedItem],
    edition: Edition,
    pool: &SqlitePool,
) -> ImportResult<()> {
    let rows: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT kind, id, name, data_json FROM catalog
         WHERE edition = ? AND (kind LIKE 'weapons/%' OR kind LIKE 'martialarts/%')
         ORDER BY rowid DESC",
    )
    .bind(edition.to_string())
    .fetch_all(pool)
    .await?;
    let mut known = HashMap::new();
    for (kind, id, name, json) in rows {
        let entry: Value = serde_json::from_str(&json)
            .map_err(|e| ImportError::Invalid(format!("{name} in the game data: {e}")))?;
        known.insert((kind.clone(), name), entry.clone());
        known.insert((kind, id), entry);
    }
    fill_all(items, &known);
    Ok(())
}

fn fill_all(items: &mut [OwnedItem], known: &HashMap<(String, String), Value>) {
    for item in items {
        fill_all(&mut item.children, known);
        let fields = LOOKED_UP.iter().find(|(kind, _)| *kind == item.kind);
        let find = |key: &str| known.get(&(item.kind.clone(), key.to_string()));
        let entry = find(&item.catalog_id.to_lowercase()).or_else(|| find(&item.name));
        if let Some(art) = entry.filter(|_| item.kind == "martialarts/martialarts") {
            // SR4 files only name what was learned of it.
            let taught = each(art, "advantages", "advantage");
            for learned in &mut item.children {
                let named = |a: &&&Value| text(a, "name") == learned.name;
                let known = taught.iter().find(named);
                if let (Some(bonus), Value::Object(data)) =
                    (known.and_then(|a| a.get("bonus")), &mut learned.data)
                {
                    data.entry("bonus").or_insert_with(|| bonus.clone());
                }
            }
        }
        let (Some((_, fields)), Some(entry), Value::Object(data)) = (fields, entry, &mut item.data)
        else {
            continue;
        };
        for field in *fields {
            if let Some(value) = entry.get(*field) {
                data.entry(*field).or_insert_with(|| value.clone());
            } else if *field == "accessorymounts" {
                // Known to have none, instead of not known.
                data.entry(*field).or_insert_with(|| json!(""));
            }
        }
    }
}

fn item(node: &Value, kind: &str, grades: &Grades, notes: &mut Vec<String>) -> OwnedItem {
    let name = text(node, "name").to_string();
    let flag = |field: &str| text(node, field) == "True";
    let kind = match (kind, text(node, "improvementsource")) {
        ("cyberware/cyberwares", "Bioware") => "bioware/biowares",
        ("metamagic/metamagics", "Echo") => ECHO,
        ("mentors/mentors", _) if text(node, "mentortype") == "Paragon" => PARAGON,
        _ => kind,
    };
    let mut number = |field: &str, default: f64| match text(node, field) {
        "" => default,
        value => value.parse().unwrap_or_else(|_| {
            notes.push(format!("{field} of {name} is '{value}'"));
            default
        }),
    };
    let rating = number("rating", 0.0) as i32;
    let quantity = match kind {
        "drugs/drugs" => number("quantity", 1.0),
        _ => number("qty", 1.0),
    };
    let ware = matches!(kind, "cyberware/cyberwares" | "bioware/biowares");
    let grade = match text(node, "grade") {
        _ if !ware => None,
        "None" => None,
        given => {
            let file = kind.split('/').next().unwrap_or("").to_string();
            let known = grades.get(&(file, given.to_string())).cloned();
            Some(known.unwrap_or_else(|| {
                if !matches!(given, "" | "Standard") {
                    notes.push(format!("{name}: the grade {given}, counted as Standard"));
                }
                Grade {
                    name: "Standard".to_string(),
                    cost: 1.0,
                    essence: 1.0,
                    ..Default::default()
                }
            }))
        }
    };
    let mut children = read(node, grades, notes);
    if kind == "lifestyles/lifestyles" {
        children.extend(named_qualities(node, notes));
    }
    let mut data = node.clone();
    if let Value::Object(fields) = &mut data {
        for (list, ..) in LISTS {
            fields.remove(list);
        }
        // The player's own text belongs to the character, not to the catalogue entry.
        if kind == "lifestyles/lifestyles" {
            fields.remove("qualities");
            // Some files say it twice.
            if let Some(Value::Array(all)) = fields.get_mut("baselifestyle") {
                let last = all.pop().unwrap_or_default();
                fields.insert("baselifestyle".to_string(), last);
            }
        } else {
            fields.remove("notes");
        }
    }
    OwnedItem {
        id: match text(node, "guid") {
            "" => uuid::Uuid::new_v4().to_string(),
            id => id.to_string(),
        },
        kind: kind.to_string(),
        catalog_id: text(node, "sourceid").to_string(),
        name,
        rating,
        grade,
        quantity,
        rounds: 0,
        choice: match text(node, "extra") {
            // A weapon mount is its size, with its other options as parts.
            "" if kind == "vehicles/weaponmounts" => {
                let options = children
                    .iter()
                    .filter(|c| c.kind == kind && c.name != "None");
                options
                    .map(|c| c.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            }
            // SR4 files keep what was chosen for an implant with the side it's on.
            "" if ware => text(node, "location").to_string(),
            extra => extra.to_string(),
        },
        // SR5 names what brought it instead.
        included: flag("included")
            || flag("includedinparent")
            || !text(node, "parentid").is_empty(),
        // SR4 vehicle mods are "installed", and older SR5 weapon mounts have a slip in the name.
        equipped: ["equipped", "installed", "equuipped"]
            .iter()
            .all(|field| text(node, field) != "False"),
        wireless: match text(node, "wirelesson") {
            // Weapons are wireless in files from before this was recorded; their parts aren't.
            "" => kind == "weapons/weapons",
            value => value == "True",
        },
        bonded: flag("bonded"),
        loaded: loaded(node),
        active: flag("active"),
        stored: String::new(),
        array: vec![],
        overclocked: match text(node, "overclocked") {
            "None" => String::new(),
            attribute => attribute.to_string(),
        },
        prototype: match text(node, "prototypetranshuman") {
            "" => None,
            value => Some(value == "True"),
        },
        discounted: flag("discountedcost"),
        data,
        children,
    }
}

/// SR4 lists those of a lifestyle as "Name [2LP]".
fn named_qualities(lifestyle: &Value, notes: &mut Vec<String>) -> Vec<OwnedItem> {
    let mut out = vec![];
    for entry in each(lifestyle, "qualities", "quality") {
        let entry = entry.as_str().unwrap_or("").trim();
        let parts = entry.strip_suffix("LP]").and_then(|e| e.rsplit_once('['));
        let Some((name, lp)) = parts else {
            notes.push(format!("a lifestyle's quality is '{entry}'"));
            continue;
        };
        out.push(OwnedItem {
            id: uuid::Uuid::new_v4().to_string(),
            kind: "lifestyles/qualities".to_string(),
            name: name.trim().to_string(),
            equipped: true,
            // Paid for with the lifestyle.
            data: json!({"lp": lp.trim(), "cost": "0"}),
            ..Default::default()
        });
    }
    out
}

/// The game data saved with a quality or power, without what the player added.
pub(crate) fn snapshot(node: &Value) -> Option<Value> {
    let mut data = node.clone();
    if let Value::Object(fields) = &mut data {
        fields.remove("notes");
    }
    data.is_object().then_some(data)
}

/// Takes the bonus from the catalogue where the file has none. SR4 files never have a quality's,
/// and older SR5 files miss ones that were added later.
pub(crate) async fn fill_bonus(
    data: &mut Option<Value>,
    kind: &str,
    name: &str,
    edition: Edition,
    pool: &SqlitePool,
) -> ImportResult<()> {
    let Some(data) = data.as_mut().filter(|d| !d["bonus"].is_object()) else {
        return Ok(());
    };
    let found: Option<String> = sqlx::query_scalar(
        "SELECT data_json FROM catalog WHERE edition = ? AND kind = ? AND name = ? \
         ORDER BY source = ? DESC, rowid",
    )
    .bind(edition.to_string())
    .bind(kind)
    .bind(name)
    // Two books can have one of the same name.
    .bind(text(data, "source"))
    .fetch_optional(pool)
    .await?;
    if let Some(json) = found {
        let mut entry: Value = serde_json::from_str(&json)
            .map_err(|e| ImportError::Invalid(format!("{name} in the game data: {e}")))?;
        data["bonus"] = entry["bonus"].take();
    }
    Ok(())
}

/// Gives further copies of a quality ids of their own, so one of them can be bought off.
pub fn number_copies(qualities: &mut [Quality]) {
    let mut seen: HashMap<String, usize> = HashMap::new();
    for quality in qualities {
        let copies = seen.entry(quality.id.clone()).or_default();
        *copies += 1;
        if *copies > 1 {
            quality.id = format!("{}#{copies}", quality.id);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn lifestyles_keep_what_was_said_about_them() {
        let home = json!({"lifestyles": {"lifestyle": {
            "name": "Loft", "type": "Advanced", "notes": "Third floor",
            "qualities": {"quality": ["Moat [2LP]", "Draught [-1LP]", "odd"]},
        }}});
        let mut notes = vec![];
        let found = read(&home, &Default::default(), &mut notes).remove(0);
        assert_eq!(found.field("notes"), "Third floor");
        let of = |i: &OwnedItem| (i.name.clone(), i.field("lp").to_string());
        let known = [("Moat", "2"), ("Draught", "-1")].map(|(n, p)| (n.into(), p.into()));
        assert_eq!(found.children.iter().map(of).collect::<Vec<_>>(), known);
        assert_eq!(notes, ["a lifestyle's quality is 'odd'"]);
    }

    use super::*;

    #[test]
    fn copies_of_a_quality_get_ids_of_their_own() {
        let named = |id: &str| Quality {
            id: id.to_string(),
            ..Default::default()
        };
        let mut all = ["a", "b", "a", "a"].map(named);
        number_copies(&mut all);
        assert_eq!(all, ["a", "b", "a#2", "a#3"].map(named));
    }
    use personafix_data::catalog::xml_to_json;

    #[test]
    fn nested_items_keep_their_place_and_data() {
        let root = xml_to_json(
            "<character><cyberwares><cyberware><guid>g1</guid><name>Arm</name>\
             <grade>Alphaware</grade><limbslot>arm</limbslot><notes>mine</notes><children>\
             <cyberware><name>Enhanced Agility</name><rating>2</rating></cyberware></children>\
             </cyberware><cyberware><name>Gene</name><grade>None</grade>\
             <improvementsource>Bioware</improvementsource></cyberware></cyberwares>\
             <gears><gear><name>Ammo</name><qty>30</qty></gear></gears></character>",
        )
        .unwrap();
        let alpha = Grade {
            name: "Alphaware".to_string(),
            cost: 1.2,
            essence: 0.8,
            ..Default::default()
        };
        let grades = Grades::from([(
            ("cyberware".to_string(), "Alphaware".to_string()),
            alpha.clone(),
        )]);
        let mut notes = vec![];
        let items = read(&root, &grades, &mut notes);
        assert!(notes.is_empty(), "{notes:?}");
        let [arm, gene, ammo] = items.as_slice() else {
            panic!("{items:?}")
        };
        assert_eq!((arm.id.as_str(), arm.grade.as_ref()), ("g1", Some(&alpha)));
        assert_eq!(arm.children[0].rating, 2);
        assert_eq!(arm.field("limbslot"), "arm");
        assert!(arm.data.get("children").is_none() && arm.data.get("notes").is_none());
        assert_eq!(
            (gene.kind.as_str(), &gene.grade),
            ("bioware/biowares", &None)
        );
        assert_eq!(ammo.quantity, 30.0);
    }

    #[test]
    fn weapons_keep_what_is_in_them_and_what_was_taken_off() {
        let root = xml_to_json(
            "<character><weapons><weapon><name>SR4</name><ammoloaded>a1</ammoloaded>\
             <accessories><accessory><name>Sling</name><installed>False</installed></accessory>\
             </accessories></weapon>\
             <weapon><name>SR5</name><activeammoslot>2</activeammoslot><clips>\
             <clip><id>a2</id></clip><clip><id>a3</id></clip></clips></weapon>\
             <weapon><name>Empty</name><wirelesson>False</wirelesson>\
             <ammoloaded>00000000-0000-0000-0000-000000000000</ammoloaded></weapon></weapons>\
             </character>",
        )
        .unwrap();
        let mut items = read(&root, &Grades::new(), &mut vec![]);
        let loaded = |i: &OwnedItem| (i.loaded.clone(), i.wireless);
        let all: Vec<_> = items.iter().map(loaded).collect();
        let expected = [("a1", true), ("a3", true), ("", false)];
        assert_eq!(all, expected.map(|(id, on)| (id.to_string(), on)));
        assert!(!items[0].children[0].equipped);

        let mounts = json!({"accessorymounts": {"mount": "Top"}, "damage": "9P"});
        let key = |name: &str| ("weapons/weapons".to_string(), name.to_string());
        let known = HashMap::from([(key("SR4"), mounts), (key("SR5"), json!({}))]);
        fill_all(&mut items, &known);
        assert_eq!(items[0].data["accessorymounts"]["mount"], "Top");
        assert_eq!(items[1].data["accessorymounts"], "");
        assert!(
            items[0].data.get("damage").is_none() && items[2].data.get("accessorymounts").is_none()
        );
    }

    #[test]
    fn vehicle_parts_that_arent_fitted_are_known() {
        let root = xml_to_json(
            "<character><vehicles><vehicle><name>Van</name><mods><mod><name>Winch</name>\
             <installed>False</installed></mod></mods><weaponmounts><weaponmount>\
             <name>Heavy</name><equuipped>False</equuipped></weaponmount></weaponmounts>\
             </vehicle></vehicles></character>",
        )
        .unwrap();
        let van = &read(&root, &Grades::new(), &mut vec![])[0];
        assert!(van.equipped && van.children.iter().all(|c| !c.equipped));
        assert_eq!(van.children.len(), 2);
    }

    #[test]
    fn unknown_grades_and_numbers_are_noted() {
        let root = xml_to_json(
            "<character><cyberwares><cyberware><name>Eye</name><grade>Odd</grade>\
             <rating>x</rating></cyberware></cyberwares></character>",
        )
        .unwrap();
        let mut notes = vec![];
        read(&root, &Grades::new(), &mut notes);
        assert_eq!(notes.len(), 2, "{notes:?}");
    }
}
