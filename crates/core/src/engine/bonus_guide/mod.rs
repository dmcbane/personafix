//! Which bonuses the engine applies, the fields each has, and what a bonus does in words. For
//! whoever looks at game data or writes some.

use serde::Serialize;
use serde_json::{Value, json};

pub mod needs;
pub mod sr6;
mod table;
pub mod words;

pub use table::{Field, Holds, On};

use self::table::{In, Row, TABLE};
use super::{
    drugs::is_drug,
    effects::{Compiled, Context, Support, compile, support},
    vehicles,
};
use crate::model::{
    attributes::Metatype,
    character::CharacterBase,
    edition::Edition,
    items::OwnedItem,
    said::{Arg, IntoArg, Joint, Said, k, list as listed, name, word, word_in},
};
use crate::say;

/// A bonus to choose from.
#[derive(Debug, Clone, Serialize)]
pub struct Bonus {
    pub tag: &'static str,
    pub group: &'static str,
    pub label: &'static str,
    /// What the player picks when taking the thing. Empty: nothing.
    pub asks: &'static str,
    pub on: On,
    pub fields: &'static [Field],
}

impl Row {
    fn called(&self) -> Arg {
        match (self.on, self.tag) {
            (On::Vehicle, "body") => word_in("vehicle", "Body"),
            _ => word(self.label),
        }
    }
}

impl In {
    fn includes(self, edition: Edition) -> bool {
        match edition {
            Edition::SR4 => self != In::Sr5,
            Edition::SR5 => self != In::Sr4,
            Edition::SR6 => false,
        }
    }
}

fn rows(edition: Edition) -> impl Iterator<Item = &'static Row> {
    TABLE.iter().filter(move |r| r.within.includes(edition))
}

/// Somebody without anything, to try things on.
pub fn average(edition: Edition) -> CharacterBase {
    let json = json!({
        "id": "", "campaign_id": "", "name": k("An ordinary person"), "edition": edition,
        "metatype": Metatype::Human,
        "attributes": {
            "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 3, "logic": 3,
            "intuition": 3, "charisma": 3, "edge": 2, "essence": 600,
            "magic": null, "resonance": null,
        },
        "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "priority_selection": null,
    });
    serde_json::from_value(json).expect("these are the fields of a character")
}

/// Tags that the engine applies and that are left to the raw view.
pub fn raw_only(edition: Edition) -> impl Iterator<Item = &'static str> {
    let all = table::RAW_ONLY.iter();
    all.filter(move |(within, _)| within.includes(edition))
        .map(|(_, tag)| *tag)
}

/// Those of SR4 or SR5; SR6 has [`sr6::parts`].
pub fn list(edition: Edition) -> Vec<Bonus> {
    let bonus = |r: &Row| Bonus {
        tag: r.tag,
        group: r.group,
        label: r.label,
        asks: r.asks,
        on: r.on,
        fields: r.fields,
    };
    rows(edition).map(bonus).collect()
}

/// What an entry does, and what of it the app doesn't apply.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Meaning {
    pub does: Vec<Said>,
    pub not: Vec<Said>,
}

/// Stands for what the player will pick.
const PICKED: &str = "what is picked";
/// Attributes that are picked have to look like the code of one.
const PICKED_CODE: &str = "???";

fn compile_one(tag: &str, node: &Value, edition: Edition, rating: f64, choice: &str) -> Compiled {
    let mut vars = vec![("Rating", rating)];
    let attributes = [
        "BOD", "AGI", "REA", "STR", "CHA", "INT", "LOG", "WIL", "EDG", "MAG", "RES", "ESS",
    ];
    vars.extend(attributes.map(|a| (a, 3.0)));
    let context = Context {
        edition,
        vars: vars.as_slice(),
        choice: Some(choice).filter(|c| !c.is_empty()),
    };
    compile(&json!({ tag: node }), &context)
}

/// What bonuses of an entry count for. The category tells drugs that are sold as gear.
pub fn place(kind: &str, category: &str) -> On {
    let item = OwnedItem {
        kind: kind.to_string(),
        data: json!({ "category": category }),
        ..Default::default()
    };
    match kind.split('/').next().unwrap_or_default() {
        _ if is_drug(&item) => On::Drug,
        "vehicles" => On::Vehicle,
        "weapons" | "lifestyles" => On::Nothing,
        "lifemodules" => On::Module,
        "qualities" => On::Quality,
        _ => On::Character,
    }
}

/// What a `<bonus>` block does to someone who has the thing at this rating.
pub fn meaning(bonus: &Value, edition: Edition, rating: i32, on: On) -> Meaning {
    let mut out = Meaning::default();
    let Value::Object(tags) = bonus else {
        return out;
    };
    for (tag, payload) in tags {
        if tag.starts_with(['@', '$']) {
            continue;
        }
        let nodes = match payload {
            Value::Array(all) => all.iter().collect(),
            one => vec![one],
        };
        for node in nodes {
            one(tag, node, edition, rating.max(1).into(), on, &mut out);
        }
    }
    out
}

fn one(tag: &str, node: &Value, edition: Edition, rating: f64, on: On, out: &mut Meaning) {
    let row = rows(edition).find(|r| r.tag == tag);
    let label = row.map_or_else(|| tag.into_arg(), Row::called);
    let told = |label: Arg| match details(node) {
        what if what.to_string().is_empty() => Said::of(label),
        what => say!("{label}: {what}", label, what),
    };
    match on {
        On::Vehicle if vehicles::applies(tag, edition) => {
            out.does
                .push(say!("{label}: {what}", label, what = details(node)));
            return;
        }
        On::Module => {
            // Read by the list of life modules, all of it.
            let label = row.map_or_else(|| module(tag), |_| label);
            out.does.push(told(label));
            return;
        }
        On::Drug if tag == "quality" => {
            out.does
                .push(say!("{label}: {what}", label, what = details(node)));
            return;
        }
        On::Vehicle | On::Nothing if tag != "selecttext" => {
            out.not
                .push(say!("{label}: not from a thing of this kind", label));
            return;
        }
        _ => {}
    }
    if support(tag, edition) == Support::Unsupported {
        out.not
            .push(say!("{label}: the app doesn't know this", label));
        return;
    }
    let mut compiled = compile_one(tag, node, edition, rating, "");
    if !compiled.choices_needed.is_empty() {
        let picks = node.get("selectattribute").map_or(1, |all| match all {
            Value::Array(all) => all.len(),
            _ => 1,
        });
        let sample = match tag {
            "selectattribute" => PICKED_CODE.to_string(),
            "selectattributes" => format!("{PICKED_CODE} ({picks})"),
            _ => PICKED.to_string(),
        };
        let with = compile_one(tag, node, edition, rating, &sample);
        match with.problems.is_empty() {
            true => compiled = with,
            // It wants something it knows, such as a limit.
            false => compiled.problems.clear(),
        }
    }
    out.not.extend(compiled.problems);
    let said = compiled.effects.iter().map(|e| words::sentence(e, edition));
    let mut said: Vec<Said> = said.collect();
    if said.is_empty() && out.not.is_empty() {
        said.push(told(label));
    }
    match support(tag, edition) {
        Support::Recorded if tag != "selecttext" => {
            let said = said.into_iter();
            let noted = said.map(|effect| say!("{effect} (only noted)", effect));
            out.not.extend(noted);
        }
        _ => out.does.append(&mut said),
    }
}

/// Bonuses that only life modules have.
fn module(tag: &str) -> Arg {
    word(match tag {
        "attributelevel" => k("An attribute"),
        "skilllevel" | "pushtext" => k("A skill"),
        "knowledgeskilllevel" => k("A knowledge skill"),
        "freenegativequalities" => k("Karma of negative qualities that isn't counted"),
        "freepositivequalities" => k("Karma of positive qualities that isn't counted"),
        other => return other.into_arg(),
    })
}

/// The values inside, one after the other.
pub fn details(node: &Value) -> Arg {
    let all = |parts: Vec<Arg>| match <[Arg; 1]>::try_from(parts) {
        Ok([one]) => one,
        Err(parts) => listed(parts, Joint::Comma),
    };
    match node {
        Value::Null => "".into_arg(),
        Value::String(text) => name("", text),
        Value::Array(nodes) => all(nodes.iter().map(details).collect()),
        Value::Object(fields) => {
            // "Allergy (Dust, Mild)"
            if let Some(Value::String(text)) = fields.get("$text") {
                let more = fields.iter().filter(|(name, _)| *name != "$text");
                let more: Vec<Arg> = more.map(|(_, v)| details(v)).collect();
                let text = name("", text);
                return match more.is_empty() {
                    true => text,
                    false => say!("{text} ({more})", text, more = all(more)).into_arg(),
                };
            }
            let only = fields.len() == 1;
            let parts = fields.iter().map(|(name, value)| {
                let inner = details(value);
                let label = words::spaced(name.trim_start_matches('@'));
                match value {
                    Value::Bool(false) => say!("not {label}", label).into_arg(),
                    Value::Bool(true) => label.into_arg(),
                    _ if inner.to_string().is_empty() => label.into_arg(),
                    _ if only || name == "name" => inner,
                    _ => listed([label.into_arg(), inner], Joint::Space),
                }
            });
            all(parts.collect())
        }
        other => other.to_string().into_arg(),
    }
}

#[cfg(test)]
mod tests;
