//! What Chummer files say about the Awakened, in both editions.

use personafix_core::engine::{
    effects::{Context, EffectKind, compile},
    magic::{FETTER, MENTOR, SPIRIT, TRADITION},
    resonance::{ECHO, PARAGON, SPRITE},
};
use personafix_core::model::{
    edition::Edition,
    items::OwnedItem,
    magic::{AdeptPower, CHOICE, GradeStep, Spell, SpellCategory, SpellType},
    qualities::{GRANTED, Quality},
};
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::critter;
use crate::error::{ImportError, ImportResult};
use crate::items::{each, snapshot, text};

/// Fields for the spirit each category of spells goes with.
pub(crate) const SPIRITS: [&str; 5] = [
    "spiritcombat",
    "spiritdetection",
    "spirithealth",
    "spiritillusion",
    "spiritmanipulation",
];

/// An entry of the game data. None: it has none of that name.
pub(crate) async fn catalogue(
    pool: &SqlitePool,
    edition: Edition,
    kind: &str,
    name: &str,
) -> ImportResult<Option<Value>> {
    let found: Option<String> = sqlx::query_scalar(
        "SELECT data_json FROM catalog WHERE edition = ? AND kind = ? AND name = ?",
    )
    .bind(edition.to_string())
    .bind(kind)
    .bind(name)
    .fetch_optional(pool)
    .await?;
    let read = |json: String| {
        serde_json::from_str(&json)
            .map_err(|e| ImportError::Invalid(format!("{name} in the game data: {e}")))
    };
    found.map(read).transpose()
}

pub(crate) fn new_item(kind: &str, name: &str, data: Value) -> OwnedItem {
    OwnedItem {
        id: uuid::Uuid::new_v4().to_string(),
        kind: kind.to_string(),
        name: name.to_string(),
        catalog_id: text(&data, "id").to_string(),
        data,
        ..Default::default()
    }
}

/// One of the bonuses a mentor lets its follower pick from.
pub(crate) fn mentor_choice(choice: &Value) -> OwnedItem {
    let name = text(choice, "name");
    let data = json!({"name": name, "bonus": choice["bonus"]});
    new_item(CHOICE, name, data)
}

/// SR4 files, and old SR5 ones, have a mentor spirit or paragon as the text of a quality. They don't say which
/// of its bonuses was picked, but do list what the quality gives.
pub(crate) async fn mentors_of_qualities(
    root: &Value,
    pool: &SqlitePool,
    edition: Edition,
    notes: &mut Vec<String>,
) -> ImportResult<Vec<OwnedItem>> {
    let mut out = vec![];
    for q in each(root, "qualities", "quality") {
        let name = text(q, "extra");
        let (kind, what) = match text(q, "name") {
            _ if name.is_empty() => continue,
            "Mentor Spirit" => (MENTOR, "mentor spirit"),
            "Paragon" => (PARAGON, "paragon"),
            _ => continue,
        };
        let Some(data) = catalogue(pool, edition, kind, name).await? else {
            notes.push(format!(
                "bonuses of the {what} {name}: not in the game data"
            ));
            out.push(new_item(kind, name, json!({ "name": name })));
            continue;
        };
        let given: Vec<&Value> = each(root, "improvements", "improvement")
            .into_iter()
            .filter(|i| text(i, "sourcename") == text(q, "guid"))
            .collect();
        let mut mentor = new_item(kind, name, data);
        let choices = each(&mentor.data, "choices", "choice");
        let mut sets: Vec<&str> = choices.iter().map(|c| text(c, "@set")).collect();
        sets.dedup();
        let mut picked = vec![];
        for set in sets {
            let of_set = choices.iter().filter(|c| text(c, "@set") == set);
            let fitting = of_set.filter(|c| was_given(c, &given, edition));
            let fitting: Vec<_> = fitting.collect();
            match fitting.as_slice() {
                [one] => picked.push(mentor_choice(one)),
                _ => notes.push(format!(
                    "which bonus of the {what} {name} was picked: choose it again"
                )),
            }
        }
        mentor.children = picked;
        out.push(mentor);
    }
    Ok(out)
}

fn was_given(choice: &Value, given: &[&Value], edition: Edition) -> bool {
    let context = Context {
        edition,
        vars: &[] as &[(&str, f64)],
        choice: None,
    };
    let effects = compile(&choice["bonus"], &context).effects;
    let saved = |kind: &str, name: &str, value: f64| {
        given.iter().any(|i| {
            text(i, "improvementttype") == kind
                && text(i, "improvedname") == name
                && text(i, "val").parse() == Ok(value)
        })
    };
    !effects.is_empty()
        && effects.iter().all(|e| match e.kind {
            EffectKind::Skill => saved("Skill", &e.name, e.value),
            EffectKind::SpellCategory => saved("SpellCategory", &e.name, e.value),
            _ => false,
        })
}

/// SR5 files keep the picked bonuses of a mentor without their names.
pub(crate) async fn finish_mentor(mentor: &mut OwnedItem, pool: &SqlitePool) -> ImportResult<()> {
    let entry = catalogue(pool, Edition::SR5, &mentor.kind, &mentor.name).await?;
    let choices = entry.as_ref().map(|e| each(e, "choices", "choice"));
    let choices = choices.unwrap_or_default();
    for field in ["choice1", "choice2"] {
        let bonus = mentor.data[field].clone();
        if !bonus.is_object() {
            continue;
        }
        let known = choices.iter().find(|c| c["bonus"] == bonus);
        let name = known.map_or("Chosen bonus", |c| text(c, "name"));
        let mut picked = mentor_choice(&json!({"name": name, "bonus": bonus}));
        picked.choice = mentor.choice.clone();
        mentor.children.push(picked);
    }
    if text(&mentor.data, "mentormask") == "True" {
        let mask = json!({
            "name": "Mentor's Mask",
            "bonus": {"adeptpowerpoints": "1", "drainvalue": "-1"},
        });
        mentor.children.push(mentor_choice(&mask));
    }
    if let Some(entry) = entry {
        mentor.data["choices"] = entry["choices"].clone();
    }
    Ok(())
}

/// The tradition, with its data from the file where it has any. Older files only name it.
pub(crate) async fn tradition(
    root: &Value,
    pool: &SqlitePool,
    edition: Edition,
    notes: &mut Vec<String>,
) -> ImportResult<Option<OwnedItem>> {
    let node = &root["tradition"];
    let name = match node {
        Value::String(name) => name.trim(),
        // Technomancers have their stream here.
        _ if text(node, "traditiontype") == "RES" => "",
        Value::Object(_) => match text(node, "name") {
            "" => "Custom",
            name => name,
        },
        _ => "",
    };
    if name.is_empty() {
        return Ok(None);
    }
    let mut data = catalogue(pool, edition, TRADITION, name).await?;
    if node.is_object() {
        let own = data.get_or_insert_with(|| json!({ "name": name }));
        for field in ["id", "drain", "spiritform", "source", "page", "bonus"] {
            if node.get(field).is_some_and(|v| *v != json!("")) {
                own[field] = node[field].clone();
            }
        }
        let given = SPIRITS.iter().filter(|s| !text(node, s).is_empty());
        let given: Vec<_> = given.map(|s| (s.to_string(), node[*s].clone())).collect();
        if !given.is_empty() {
            own["spirits"] = Value::Object(given.into_iter().collect());
        }
    }
    let data = data.unwrap_or_else(|| {
        let drain = text(root, "traditiondrain");
        if drain.is_empty() {
            notes.push(format!(
                "what resists drain in the tradition {name}: not in the game data"
            ));
        }
        json!({ "name": name, "drain": drain })
    });
    let mut item = new_item(TRADITION, name, data);
    item.choice = text(node, "extra").to_string();
    item.id = own_id(node).unwrap_or(item.id);
    Ok(Some(item))
}

/// The id a file gives it, unless it is the empty one.
fn own_id(node: &Value) -> Option<String> {
    let id = uuid::Uuid::parse_str(text(node, "guid")).ok();
    id.filter(|id| !id.is_nil()).map(|id| id.to_string())
}

/// Spirits and sprites that owe something.
pub(crate) fn spirits(root: &Value, notes: &mut Vec<String>) -> Vec<OwnedItem> {
    let mut out = vec![];
    for s in each(root, "spirits", "spirit") {
        let name = text(s, "name");
        let kind = match text(s, "type") {
            "Sprite" => SPRITE,
            _ => SPIRIT,
        };
        let mut number = |field: &str| {
            text(s, field).parse().unwrap_or_else(|_| {
                notes.push(format!("{field} of {name} is '{}'", text(s, field)));
                0
            })
        };
        let mut spirit = new_item(kind, name, json!({ "name": name }));
        spirit.id = own_id(s).unwrap_or(spirit.id);
        spirit.rating = number("force");
        spirit.quantity = number("services").into();
        spirit.choice = text(s, "crittername").to_string();
        spirit.bonded = text(s, "bound") == "True";
        if text(s, "fettered") == "True" {
            let name = "Fettered";
            let fetter = new_item(FETTER, name, json!({ "name": name }));
            spirit.children.push(fetter);
        }
        out.push(spirit);
    }
    out
}

/// Grades of initiation and of submersion, lowest first.
pub(crate) fn grades(root: &Value) -> (Vec<GradeStep>, Vec<GradeStep>) {
    let mut all = each(root, "initiationgrades", "initiationgrade");
    all.sort_by_key(|g| text(g, "grade").parse().unwrap_or(0));
    let step = |g: &Value| GradeStep {
        group: text(g, "group") == "True",
        ordeal: text(g, "ordeal") == "True",
        schooling: text(g, "schooling") == "True",
    };
    let of = |res: bool| {
        let mine = all.iter().filter(|g| (text(g, "res") == "True") == res);
        mine.map(|g| step(g)).collect()
    };
    (of(false), of(true))
}

/// What was learned at each grade says so with its rating.
pub(crate) fn number_grades(items: &mut [OwnedItem]) {
    critter::settle(items);
    let learned = [
        "metamagic/metamagics",
        "metamagic/arts",
        "powers/enhancements",
        ECHO,
    ];
    for item in items.iter_mut().filter(|i| learned.contains(&&*i.kind)) {
        let grade: i32 = item.field("grade").parse().unwrap_or(0);
        if grade < 0 && item.kind == ECHO {
            // It came with a quality.
            item.id = format!("{GRANTED}import:{}", item.id);
        }
        item.rating = grade.max(0);
    }
}

/// The parts of a spell that are the same in both editions.
pub(crate) fn spell(node: &Value) -> Option<Spell> {
    let flag = |field: &str| text(node, field) == "True";
    let own = |field: &str| text(node, field).to_string();
    let extended = match node.get("customextended") {
        Some(_) => flag("customextended"),
        // The ones the game data has are described as such, and their drain is right.
        None => flag("extended") && !text(node, "descriptors").contains("Extended Area"),
    };
    Some(Spell {
        id: own("guid"),
        name: own("name"),
        category: SpellCategory::named(text(node, "category"))?,
        spell_type: match text(node, "type") {
            "M" => SpellType::Mana,
            _ => SpellType::Physical,
        },
        range: own("range"),
        damage: own("damage"),
        duration: own("duration"),
        drain: own("dv"),
        source: own("source"),
        page: own("page"),
        descriptors: own("descriptors"),
        limited: flag("limited"),
        extended,
        alchemical: flag("alchemical"),
        barehanded: flag("barehandedadept") || flag("usesunarmed"),
        free: flag("freebonus") || !matches!(text(node, "grade"), "" | "0"),
        data: snapshot(node),
        choice: own("extra"),
    })
}

/// Qualities that came with an item get the ids of ones it was given here, so they go with it.
pub(crate) fn tie_granted(root: &Value, items: &[OwnedItem], qualities: &mut [Quality]) {
    let improvements = each(root, "improvements", "improvement");
    let mut count = 0;
    for q in qualities {
        let guid = q.data.as_ref().map_or("", |d| text(d, "guid"));
        let of = |i: &&&Value| {
            text(i, "improvementttype") == "SpecificQuality" && text(i, "improvedname") == guid
        };
        let Some(source) = improvements.iter().find(of).map(|i| text(i, "sourcename")) else {
            continue;
        };
        if !guid.is_empty() && items.iter().any(|i| i.id == source) {
            count += 1;
            q.id = format!("{GRANTED}{source}:{count}");
            q.free = true;
        }
    }
}

/// SR4 files say of every power that levels above an attribute's maximum cost double, also of
/// those the game data excepts.
pub(crate) async fn correct_power(power: &mut AdeptPower, pool: &SqlitePool) -> ImportResult<()> {
    let entry = catalogue(pool, Edition::SR4, "powers/powers", &power.name).await?;
    if let (Some(entry), Some(data)) = (entry, &mut power.data)
        && let Some(rule) = entry.get("doublecost")
    {
        data["doublecost"] = rule.clone();
    }
    Ok(())
}

/// Powers without levels of their own came with something, and go with it.
pub(crate) fn tie_powers(root: &Value, powers: &mut [AdeptPower]) {
    let improvements = each(root, "improvements", "improvement");
    for power in powers.iter_mut().filter(|p| p.granted) {
        let gives = |i: &&&Value| {
            matches!(
                text(i, "improvementttype"),
                "AdeptPowerFreeLevels" | "AdeptPowerFreePoints"
            ) && text(i, "improvedname") == power.name
                && text(i, "unique") == power.choice
        };
        if let Some(source) = improvements.iter().find(gives) {
            power.id = format!("{GRANTED}{}:{}", text(source, "sourcename"), power.name);
        }
    }
}
