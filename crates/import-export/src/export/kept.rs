//! Puts back what an imported file had that only Chummer needs, and tells the player what an
//! exported file can't say.

use std::collections::BTreeSet;

use base64::{Engine, engine::general_purpose::STANDARD};
use personafix_core::engine::effects::CUSTOM;
use personafix_core::model::{
    character::CharacterBase,
    details::{Extras, Portrait},
    edition::Edition,
    items::OwnedItem,
    qualities::GRANTED,
};
use personafix_data::catalog::xml_to_json;
use serde_json::{Value, json};

use super::magic::{element, leaf};
use super::people;
use crate::details::FIELDS;
use crate::error::ImportResult;
use crate::items::{each, text};
use crate::{made_up, own_notes};

/// A Chummer file, and what the player should know about it.
#[derive(Debug, Default)]
pub struct Exported {
    pub xml: String,
    pub notes: Vec<String>,
}

fn kept<'a>(extras: &'a Extras, part: &str) -> Option<&'a Value> {
    extras.chummer.as_ref().and_then(|c| c.get(part))
}

/// A part of the imported file.
pub(super) fn raw<'a>(extras: &'a Extras, name: &str) -> Option<&'a Value> {
    kept(extras, "fields").and_then(|f| f.get(name))
}

/// A field of the imported file; "" if there was none.
pub(super) fn field<'a>(extras: &'a Extras, name: &str) -> &'a str {
    kept(extras, "fields").map_or("", |f| text(f, name))
}

/// What the importer turned into something else, or the writers of this folder write anew.
const REWRITTEN: [&str; 10] = [
    "Attributelevel",
    "SkillBase",
    "SkillLevel",
    "SkillGroupBase",
    "SkillGroupLevel",
    "AddContact",
    "ContactForcedLoyalty",
    "ContactMakeFree",
    "ContactForceGroup",
    "Focus",
];

/// The bonuses of the imported file whose source is still there. `written` is the rest of the new
/// file.
pub(super) fn improvements<'a>(extras: &'a Extras, written: &str) -> Vec<&'a Value> {
    let fields = kept(extras, "fields");
    let all = fields.map(|f| each(f, "improvements", "improvement"));
    let mut all = all.unwrap_or_default();
    all.retain(|i| {
        let (kind, source) = (text(i, "improvementttype"), text(i, "sourcename"));
        if text(i, "custom") == "True" && made_up::is_read(kind) {
            return false;
        }
        let rewritten = REWRITTEN.contains(&kind)
            && !(kind == "SkillGroupLevel" && text(i, "improvementsource") == "MentorSpirit");
        // Some add a word to the id.
        let id = source
            .get(..36)
            .filter(|id| uuid::Uuid::parse_str(id).is_ok());
        !rewritten && id.is_none_or(|id| written.contains(id))
    });
    all
}

/// Which thing gives a power, for those that no improvement in `listed` says it of. They have no
/// value: only Chummer knows how many levels it makes them.
pub(super) fn power_ties(base: &CharacterBase, listed: &[&Value]) -> ImportResult<String> {
    let mut out = String::new();
    for p in &base.adept_powers {
        let Some(from) = p.id.strip_prefix(GRANTED) else {
            continue;
        };
        let source = from.split(':').next().unwrap_or("");
        let known = |i: &&Value| {
            text(i, "improvedname") == p.name && text(i, "sourcename").starts_with(source)
        };
        if source.is_empty() || listed.iter().any(known) {
            continue;
        }
        let tie = json!({
            "improvedname": p.name, "unique": p.choice, "sourcename": source,
            "improvementttype": "AdeptPowerFreeLevels", "improvementsource": "Quality",
            "enabled": "True",
        });
        out += &format!("    {}\n", element("improvement", &tie)?);
    }
    Ok(out)
}

fn guids<'a>(items: &'a [OwnedItem], out: &mut Vec<(&'a str, &'a str, &'a Value)>) {
    for item in items {
        if item.data["bonus"]["@unique"] != CUSTOM {
            out.push((&item.id, &item.name, &item.data["bonus"]));
        }
        guids(&item.children, out);
    }
}

/// What gives a bonus that the file doesn't list. Chummer only looks those up when told to.
fn unlisted(base: &CharacterBase, root: &Value) -> BTreeSet<String> {
    let mut listed = each(root, "improvements", "improvement");
    listed.retain(|i| i.get("val").is_some());
    let listed: BTreeSet<&str> = listed.iter().map(|i| text(i, "sourcename")).collect();
    let mut all = vec![];
    guids(&base.items, &mut all);
    let mut out = BTreeSet::new();
    let mut check = |id: &str, name: &str, bonus: &Value| {
        let gives = bonus.as_object().is_some_and(|b| !b.is_empty());
        if gives && !listed.iter().any(|l| l.starts_with(id)) {
            out.insert(name.to_string());
        }
    };
    for (id, name, bonus) in all {
        check(&people::uuid_of(id), name, bonus);
    }
    for q in &base.qualities {
        check(
            &people::guid(q),
            &q.name,
            &q.data.as_ref().unwrap_or(&Value::Null)["bonus"],
        );
    }
    for p in &base.adept_powers {
        check(
            &people::power_id(p),
            &p.name,
            &p.data.as_ref().unwrap_or(&Value::Null)["bonus"],
        );
    }
    out
}

/// Things with a state that Chummer has no field for.
fn unsaid(items: &[OwnedItem], out: &mut Vec<String>) {
    for item in items {
        if !item.stored.is_empty() {
            out.push(format!("{} was left at {}", item.name, item.stored));
        }
        unsaid(&item.children, out);
    }
}

fn picture(portrait: &Portrait) -> String {
    leaf("mugshot", &STANDARD.encode(&portrait.data))
}

pub(super) fn mugshots(extras: &Extras, contact: &str) -> String {
    let mine = extras.portraits.iter().filter(|p| p.contact_id == contact);
    let mine: String = mine.map(picture).collect();
    let main = if mine.is_empty() { "-1" } else { "0" };
    format!(
        "{}<mugshots>{mine}</mugshots>",
        leaf("mainmugshotindex", main)
    )
}

/// The rest of the file: `xml` has everything up to the end of the root element.
pub(super) fn finish(
    mut xml: String,
    base: &CharacterBase,
    extras: &Extras,
    mut notes: Vec<String>,
) -> ImportResult<Exported> {
    let mut details = extras.details.clone();
    for (field, of) in FIELDS {
        xml += &format!("  {}\n", leaf(field, of(&mut details)));
    }
    xml += &format!("  {}\n", leaf("notes", &own_notes(&base.notes)));
    let mine = || extras.portraits.iter().filter(|p| p.contact_id.is_empty());
    if base.edition == Edition::SR4 {
        // One picture is all it can hold.
        if let Some(first) = mine().next() {
            xml += &format!("  {}\n", picture(first));
        }
        if extras.portraits.len() > mine().count().min(1) {
            notes.push(
                "Chummer for SR4 holds one picture: the others aren't in the file".to_string(),
            );
        }
    } else {
        xml += &format!("  {}\n", mugshots(extras, ""));
    }
    let root = xml_to_json(&format!("{xml}</character>"))?;
    if let Some(Value::Object(fields)) = kept(extras, "fields") {
        for (name, value) in fields.iter().filter(|(name, _)| root.get(name).is_none()) {
            xml += &format!("  {}\n", element(name, value)?);
        }
    }
    xml += "</character>\n";
    let unlisted = unlisted(base, &root);
    if !unlisted.is_empty() {
        let names: Vec<String> = unlisted.into_iter().collect();
        notes.push(format!(
            "In Chummer, use Special > Re-apply Improvements once. Until then it doesn't count \
             the bonuses of {}",
            names.join(", ")
        ));
    }
    let mut left = vec![];
    unsaid(&base.items, &mut left);
    notes.extend(left);
    Ok(Exported { xml, notes })
}

/// The player's own notes on a thing, which the importer keeps apart.
pub(super) fn note(extras: &Extras, id: &str) -> Value {
    kept(extras, "notes").map_or(json!(""), |n| json!(text(n, id)))
}

/// The same for an item, which has them itself. Characters imported by older versions don't.
pub(super) fn note_of(extras: &Extras, item: &OwnedItem) -> Value {
    match item.by_hand.notes.as_str() {
        "" => note(extras, &item.id),
        own => json!(own),
    }
}
