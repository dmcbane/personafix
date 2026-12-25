//! What makes a character Awakened, for a Chummer5a file.

use personafix_core::engine::{
    critter::POWER,
    magic::{FETTER, MENTOR, SPIRIT, TRADITION},
    resonance::{ECHO, PARAGON, SPRITE, STREAM},
};
use personafix_core::model::{
    character::CharacterBase,
    items::OwnedItem,
    magic::{AdeptPower, GradeStep, Spell, SpellType},
    qualities::GRANTED,
};
use serde_json::Value;

use super::sr5::{escape_xml, flag};
use crate::critter;
use crate::error::{ImportError, ImportResult};
use crate::magic::SPIRITS;

/// An element holding game data, as it was read: "@" marks an attribute, "$text" the text.
pub(crate) fn element(tag: &str, data: &Value) -> ImportResult<String> {
    let tag = plain(tag)?;
    Ok(match data {
        Value::Null => format!("<{tag} />"),
        Value::Array(all) => {
            let all: ImportResult<Vec<_>> = all.iter().map(|one| element(tag, one)).collect();
            all?.concat()
        }
        Value::Object(fields) => {
            let (mut attributes, mut inside) = (String::new(), String::new());
            for (name, value) in fields {
                match (name.strip_prefix('@'), value.as_str()) {
                    (Some(name), Some(text)) => {
                        let (name, text) = (plain(name)?, escape_xml(text));
                        attributes.push_str(&format!(" {name}=\"{text}\""));
                    }
                    (None, Some(text)) if name == "$text" => inside.push_str(&escape_xml(text)),
                    _ => inside.push_str(&element(name, value)?),
                }
            }
            format!("<{tag}{attributes}>{inside}</{tag}>")
        }
        Value::String(text) => leaf(tag, text),
        other => leaf(tag, &other.to_string()),
    })
}

/// Names come from the character's data, which may be someone else's work, and can't be escaped.
fn plain(name: &str) -> ImportResult<&str> {
    let first = |c: char| c.is_ascii_alphabetic() || c == '_';
    let rest = |c: char| c.is_ascii_alphanumeric() || "_-.".contains(c);
    match name.starts_with(first) && name.chars().all(rest) {
        true => Ok(name),
        false => Err(ImportError::Invalid(format!(
            "'{name}' can't be the name of an entry in a Chummer file"
        ))),
    }
}

pub(crate) fn leaf(tag: &str, text: &str) -> String {
    format!("<{tag}>{}</{tag}>", escape_xml(text))
}

/// A list with a line for each entry.
fn list(tag: &str, entries: impl Iterator<Item = ImportResult<String>>) -> ImportResult<String> {
    let entries = entries.map(|e| Ok(format!("    {}\n", e?)));
    let entries: String = entries.collect::<ImportResult<_>>()?;
    Ok(format!("  <{tag}>\n{entries}  </{tag}>\n"))
}

fn tradition(item: &OwnedItem) -> ImportResult<String> {
    let mut out = leaf("guid", &item.id) + &leaf("traditiontype", "MAG");
    out += &leaf("id", item.field("id"));
    out += &leaf("name", &item.name);
    out += &leaf("extra", &item.choice);
    for field in ["drain", "spiritform", "source", "page"] {
        out += &leaf(field, item.field(field));
    }
    if let Value::Object(spirits) = &item.data["spirits"] {
        for (category, name) in spirits {
            if !SPIRITS.contains(&category.as_str()) {
                return Err(ImportError::Invalid(format!(
                    "{} has spirits for '{category}', which isn't a kind of spell",
                    item.name
                )));
            }
            out += &element(category, name)?;
        }
    }
    out += &element("bonus", &item.data["bonus"])?;
    Ok(format!("  <tradition>{out}</tradition>\n"))
}

/// A technomancer has a stream where others have their tradition.
fn stream(item: &OwnedItem) -> ImportResult<String> {
    let mut out = leaf("guid", &item.id) + &leaf("traditiontype", "RES");
    out += &leaf("id", item.field("id"));
    out += &leaf("name", &item.name);
    for field in ["drain", "source", "page"] {
        out += &leaf(field, item.field(field));
    }
    out += &leaf("spiritform", "Materialization");
    let sprites = match &item.data["spirits"]["spirit"] {
        Value::Null => String::new(),
        sprites => element("spirit", sprites)?,
    };
    out += &format!("<spirits>{sprites}</spirits>");
    Ok(format!("  <tradition>{out}</tradition>\n"))
}

fn mentor(item: &OwnedItem) -> ImportResult<String> {
    // The importer adds the mask by itself.
    let masked = |c: &&OwnedItem| c.name == "Mentor's Mask";
    let mut out = leaf("guid", &item.id) + &leaf("name", &item.name);
    out += &leaf("extra", &item.choice);
    for field in ["source", "page"] {
        out += &leaf(field, item.field(field));
    }
    let kind = match item.kind.as_str() {
        PARAGON => "Paragon",
        _ => "MentorSpirit",
    };
    out += &leaf("mentortype", kind);
    out += &leaf("mentormask", flag(item.children.iter().any(|c| masked(&c))));
    out += &element("bonus", &item.data["bonus"])?;
    let picked = item.children.iter().filter(|c| !masked(c));
    for (tag, choice) in ["choice1", "choice2"].iter().zip(picked) {
        out += &element(tag, &choice.data["bonus"])?;
    }
    Ok(format!("<mentorspirit>{out}</mentorspirit>"))
}

fn spirit(item: &OwnedItem) -> String {
    let fettered = item.children.iter().any(|c| c.kind == FETTER);
    let mut out = leaf("name", &item.name) + &leaf("crittername", &item.choice);
    out += &leaf("services", &item.quantity.to_string());
    out += &leaf("force", &item.rating.to_string());
    out += &leaf("bound", flag(item.bonded));
    out += &leaf("fettered", flag(fettered));
    let kind = match item.kind.as_str() {
        SPRITE => "Sprite",
        _ => "Spirit",
    };
    format!("<spirit>{out}<type>{kind}</type></spirit>")
}

/// Something learned at a grade of initiation or submersion.
fn learned(tag: &str, item: &OwnedItem) -> ImportResult<String> {
    let mut out = leaf("guid", &item.id) + &leaf("name", &item.name);
    let grade = match item.id.starts_with(GRANTED) {
        true => -1,
        false => item.rating,
    };
    out += &leaf("grade", &grade.to_string());
    out += &leaf("extra", &item.choice);
    if item.kind == ECHO {
        out += &leaf("improvementsource", "Echo");
    }
    for field in ["source", "page"] {
        out += &leaf(field, item.field(field));
    }
    out += &element("bonus", &item.data["bonus"])?;
    Ok(format!("<{tag}>{out}</{tag}>"))
}

fn spell(s: &Spell) -> String {
    let kind = match s.spell_type {
        SpellType::Mana => "M",
        SpellType::Physical => "P",
    };
    let mut out = String::new();
    for (tag, text) in [
        ("guid", s.id.as_str()),
        ("name", &s.name),
        ("descriptors", &s.descriptors),
        ("category", s.category.name()),
        ("type", kind),
        ("range", &s.range),
        ("damage", &s.damage),
        ("duration", &s.duration),
        ("dv", &s.drain),
        ("limited", flag(s.limited)),
        ("extended", flag(s.extended)),
        ("customextended", flag(s.extended)),
        ("alchemical", flag(s.alchemical)),
        ("barehandedadept", flag(s.barehanded)),
        ("freebonus", flag(s.free)),
        ("extra", &s.choice),
        ("source", &s.source),
        ("page", &s.page),
    ] {
        out += &leaf(tag, text);
    }
    format!("<spell>{out}</spell>")
}

fn power(p: &AdeptPower) -> ImportResult<String> {
    let points = |hundredths: i32| format!("{:.2}", f64::from(hundredths) / 100.0);
    let mut out = String::new();
    for (tag, text) in [
        ("guid", p.id.as_str()),
        ("name", &p.name),
        ("extra", &p.choice),
        ("pointsperlevel", &points(p.cost)),
        ("extrapointcost", &points(p.extra_cost)),
        ("levels", flag(p.levels)),
        ("rating", &p.bought().to_string()),
        ("discounted", flag(p.way)),
        ("adeptway", p.field("adeptway")),
        ("source", &p.source),
        ("page", &p.page),
    ] {
        out += &leaf(tag, text);
    }
    if let Some(data) = &p.data {
        out += &element("bonus", &data["bonus"])?;
    }
    Ok(format!("<power>{out}</power>"))
}

pub(super) fn xml(base: &CharacterBase) -> ImportResult<String> {
    let of = |kind: &'static str| base.items.iter().filter(move |i| i.kind == kind);
    let mut out: String = of(TRADITION)
        .take(1)
        .map(tradition)
        .chain(of(STREAM).take(1).map(stream))
        .collect::<ImportResult<_>>()?;
    out += &list("mentorspirits", of(MENTOR).chain(of(PARAGON)).map(mentor))?;
    // Characters imported by older versions have sprites as karma spent.
    let other = base.purchases.other.iter().filter(|o| o.kind == "Spirit");
    let sprites = other.map(|o| {
        let mut out = leaf("name", &o.name) + &leaf("services", &o.karma.to_string());
        out += &leaf("type", "Sprite");
        format!("<spirit>{out}</spirit>")
    });
    let bound = of(SPIRIT).chain(of(SPRITE)).map(spirit);
    out += &list("spirits", bound.chain(sprites).map(Ok))?;
    let grade = |res: bool, step: &GradeStep, grade: i32| {
        let mut out = leaf("res", flag(res)) + &leaf("grade", &grade.to_string());
        out += &leaf("group", flag(step.group));
        out += &leaf("ordeal", flag(step.ordeal));
        out += &leaf("schooling", flag(step.schooling));
        format!("<initiationgrade>{out}</initiationgrade>")
    };
    let steps = &base.purchases;
    let initiation = steps.initiations.iter().zip(1..);
    let initiation = initiation.map(|(step, n)| grade(false, step, n));
    let submersion = steps.submersions.iter().zip(1..);
    let grades = initiation.chain(submersion.map(|(step, n)| grade(true, step, n)));
    out += &list("initiationgrades", grades.map(Ok))?;
    let lessons = of("metamagic/metamagics").chain(of(ECHO));
    out += &list("metamagics", lessons.map(|i| learned("metamagic", i)))?;
    for (tag, one, kind) in [
        ("arts", "art", "metamagic/arts"),
        ("enhancements", "enhancement", "powers/enhancements"),
    ] {
        out += &list(tag, of(kind).map(|i| learned(one, i)))?;
    }
    out += &list("critterpowers", of(POWER).map(critter::xml))?;
    out += &list("spells", base.spells.iter().map(spell).map(Ok))?;
    out += &list("powers", base.adept_powers.iter().map(power))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Item data can come from anyone's file, so its names can't be trusted.
    #[test]
    fn names_that_arent_plain_are_refused() {
        for bad in [
            "x><quality>",
            "@a\" b",
            "@",
            "",
            "1a",
            "a b",
            "$other",
            "\u{e9}",
            "a:b",
        ] {
            for data in [json!({bad: "v"}), json!({"fine": [{bad: {"x": "v"}}]})] {
                let error = element("bonus", &data).unwrap_err().to_string();
                assert!(
                    error.contains(bad.trim_start_matches('@')),
                    "{bad}: {error}"
                );
            }
        }
        let good = json!({"_a-1.b": {"@c": "<\" e=\"", "$text": "d&"}});
        assert_eq!(
            element("bonus", &good).unwrap(),
            "<bonus><_a-1.b c=\"&lt;&quot; e=&quot;\">d&amp;</_a-1.b></bonus>"
        );
    }

    #[test]
    fn a_tradition_has_only_the_known_spirits() {
        let with = |field: &str| {
            tradition(&OwnedItem {
                name: "Mine".to_string(),
                data: json!({"spirits": {field: "Spirit of Air"}}),
                ..Default::default()
            })
        };
        assert!(with("spiritcombat").unwrap().contains("<spiritcombat>"));
        for bad in ["x><quality>", "quality"] {
            assert!(with(bad).unwrap_err().to_string().contains(bad));
        }
    }
}
