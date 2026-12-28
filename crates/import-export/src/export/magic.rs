//! What makes a character Awakened, for a Chummer5a file.

use personafix_core::engine::{
    ai,
    critter::POWER,
    magic::{FETTER, MENTOR, SPIRIT, TRADITION},
    resonance::{ECHO, PARAGON, SPRITE, STREAM},
};
use personafix_core::model::{
    character::CharacterBase,
    details::Extras,
    items::OwnedItem,
    magic::{AdeptPower, GradeStep, Spell, SpellType},
    qualities::GRANTED,
};
use serde_json::Value;

use super::kept;
use super::people::{power_id, uuid_of};
use super::sr5::{escape_xml, flag};
use crate::critter;
use crate::error::{ImportError, ImportResult};
use crate::items::text;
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

/// What an imported file said of a thing beside the fields in `out`.
pub(crate) fn more(out: &mut String, data: &Value) -> ImportResult<()> {
    let fields = data.as_object().filter(|d| d.contains_key("guid"));
    for (name, value) in fields.into_iter().flatten() {
        // Added by the importer from the game data, or written with the rest.
        let ours = ["bonus", "choices", "choice1", "choice2", "spirits"].contains(&name.as_str());
        if !ours && !out.contains(&format!("<{name}>")) {
            out.push_str(&element(name, value)?);
        }
    }
    Ok(())
}

/// A list with a line for each entry.
pub(super) fn list(
    tag: &str,
    entries: impl Iterator<Item = ImportResult<String>>,
) -> ImportResult<String> {
    let entries = entries.map(|e| Ok(format!("    {}\n", e?)));
    let entries: String = entries.collect::<ImportResult<_>>()?;
    Ok(format!("  <{tag}>\n{entries}  </{tag}>\n"))
}

fn tradition(item: &OwnedItem) -> ImportResult<String> {
    let mut out = leaf("guid", &uuid_of(&item.id)) + &leaf("traditiontype", "MAG");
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
    let mut out = leaf("guid", &uuid_of(&item.id)) + &leaf("traditiontype", "RES");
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

fn mentor(item: &OwnedItem, extras: &Extras) -> ImportResult<String> {
    // The importer adds the mask by itself.
    let masked = |c: &&OwnedItem| c.name == "Mentor's Mask";
    let mut out = leaf("guid", &uuid_of(&item.id)) + &leaf("name", &item.name);
    out += &leaf("extra", &item.choice);
    for field in ["source", "page", "advantage", "disadvantage"] {
        out += &leaf(field, item.field(field));
    }
    let kind = match item.kind.as_str() {
        PARAGON => "Paragon",
        _ => "MentorSpirit",
    };
    out += &leaf("mentortype", kind);
    out += &leaf("mentormask", flag(item.children.iter().any(|c| masked(&c))));
    more(&mut out, &item.data)?;
    out += &element("bonus", &item.data["bonus"])?;
    let picked = item.children.iter().filter(|c| !masked(c));
    for (tag, choice) in ["choice1", "choice2"].iter().zip(picked) {
        out += &element(tag, &choice.data["bonus"])?;
    }
    out += &note_of(extras, item);
    Ok(format!("<mentorspirit>{out}</mentorspirit>"))
}

fn spirit(item: &OwnedItem, extras: &Extras) -> String {
    let fettered = item.children.iter().any(|c| c.kind == FETTER);
    let mut out = leaf("guid", &uuid_of(&item.id)) + &leaf("name", &item.name);
    out += &leaf("crittername", &item.choice);
    out += &leaf("services", &item.quantity.to_string());
    out += &leaf("force", &item.rating.to_string());
    out += &leaf("bound", flag(item.bonded));
    out += &leaf("fettered", flag(fettered));
    let kind = match item.kind.as_str() {
        SPRITE => "Sprite",
        _ => "Spirit",
    };
    out += &note_of(extras, item);
    format!("<spirit>{out}<type>{kind}</type></spirit>")
}

/// Something learned at a grade of initiation or submersion.
fn learned(tag: &str, item: &OwnedItem, extras: &Extras) -> ImportResult<String> {
    let mut out = leaf("guid", &uuid_of(&item.id)) + &leaf("name", &item.name);
    let grade = match item.id.starts_with(GRANTED) {
        true => -1,
        false => item.rating,
    };
    out += &leaf("grade", &grade.to_string());
    out += &leaf("extra", &item.choice);
    let lesson = if item.kind == ECHO {
        "Echo"
    } else {
        "Metamagic"
    };
    out += &leaf("improvementsource", lesson);
    if tag == "metamagic" {
        out += &leaf("paidwithkarma", item.field("paidwithkarma"));
        // Ours, for one that came with an art.
        out += &leaf("included", flag(item.included));
    }
    more(&mut out, &item.data)?;
    for field in ["source", "page"] {
        out += &leaf(field, item.field(field));
    }
    out += &element("bonus", &item.data["bonus"])?;
    out += &note_of(extras, item);
    Ok(format!("<{tag}>{out}</{tag}>"))
}

fn spell(s: &Spell, extras: &Extras) -> ImportResult<String> {
    let kind = match s.spell_type {
        SpellType::Mana => "M",
        SpellType::Physical => "P",
    };
    let (mut out, id) = (String::new(), uuid_of(&s.id));
    // Files tell apart whether the spell is one of those, and whether the player made it one.
    let of_file = s.data.as_ref().filter(|d| d.get("guid").is_some());
    let extended = s.extended || of_file.is_some_and(|d| text(d, "extended") == "True");
    for (tag, value) in [
        ("guid", id.as_str()),
        ("name", &s.name),
        ("descriptors", &s.descriptors),
        ("category", s.category.name()),
        ("type", kind),
        ("range", &s.range),
        ("damage", &s.damage),
        ("duration", &s.duration),
        ("dv", &s.drain),
        ("limited", flag(s.limited)),
        ("extended", flag(extended)),
        ("customextended", flag(s.extended)),
        ("alchemical", flag(s.alchemical)),
        ("barehandedadept", flag(s.barehanded)),
        ("freebonus", flag(s.free)),
        ("extra", &s.choice),
        ("source", &s.source),
        ("page", &s.page),
    ] {
        out += &leaf(tag, value);
    }
    out += &leaf("notes", extras.note(&s.id, &s.id));
    if let Some(data) = &s.data {
        more(&mut out, data)?;
        if data.get("guid").is_some() {
            out += &element("bonus", &data["bonus"])?;
        }
    }
    Ok(format!("<spell>{out}</spell>"))
}

fn power(p: &AdeptPower, extras: &Extras) -> ImportResult<String> {
    let points = |hundredths: i32| format!("{:.2}", f64::from(hundredths) / 100.0);
    let (mut out, id) = (String::new(), power_id(p));
    for (tag, text) in [
        ("guid", id.as_str()),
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
        more(&mut out, data)?;
        out += &element("bonus", &data["bonus"])?;
    }
    out += &leaf("notes", extras.power_note(p));
    Ok(format!("<power>{out}</power>"))
}

pub(super) fn xml(base: &CharacterBase, extras: &Extras) -> ImportResult<String> {
    let of = |kind: &'static str| base.items.iter().filter(move |i| i.kind == kind);
    let mut out: String = of(TRADITION)
        .take(1)
        .map(tradition)
        .chain(of(STREAM).take(1).map(stream))
        .collect::<ImportResult<_>>()?;
    let mentors = of(MENTOR).chain(of(PARAGON));
    out += &list("mentorspirits", mentors.map(|m| mentor(m, extras)))?;
    out += &shared(base, extras, false)?;
    for (tag, one, kind) in [
        ("arts", "art", "metamagic/arts"),
        ("enhancements", "enhancement", "powers/enhancements"),
    ] {
        out += &list(tag, of(kind).map(|i| learned(one, i, extras)))?;
    }
    out += &list("aiprograms", of(ai::PROGRAM).map(critter::program_xml))?;
    out += &list("powers", base.adept_powers.iter().map(|p| power(p, extras)))?;
    Ok(out)
}

/// What files for both editions have in the same form.
pub(super) fn shared(base: &CharacterBase, extras: &Extras, sr4: bool) -> ImportResult<String> {
    let of = |kind: &'static str| base.items.iter().filter(move |i| i.kind == kind);
    // Characters imported by older versions have sprites as karma spent.
    let other = base.purchases.other.iter().filter(|o| o.kind == "Spirit");
    let sprites = other.map(|o| {
        let mut out = leaf("name", &o.name) + &leaf("services", &o.karma.to_string());
        out += &leaf("type", "Sprite");
        format!("<spirit>{out}</spirit>")
    });
    let bound = of(SPIRIT).chain(of(SPRITE)).map(|s| spirit(s, extras));
    let mut out = list("spirits", bound.chain(sprites).map(Ok))?;
    let grade = |res: bool, step: &GradeStep, grade: i32| {
        let kind = if res { "submersion" } else { "initiation" };
        let mut out = leaf("guid", &uuid_of(&format!("{kind}:{grade}")));
        out += &leaf("res", flag(res));
        out += &leaf("grade", &grade.to_string());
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
    out += &list(
        "metamagics",
        lessons.map(|i| learned("metamagic", i, extras)),
    )?;
    out += &list(
        "critterpowers",
        of(POWER).map(|p| {
            let xml = critter::xml(p, sr4)?;
            Ok(xml.replace(
                "</critterpower>",
                &format!("{}</critterpower>", note_of(extras, p)),
            ))
        }),
    )?;
    out += &list("spells", base.spells.iter().map(|s| spell(s, extras)))?;
    Ok(out)
}

/// The player's own notes on it.
fn note_of(extras: &Extras, item: &OwnedItem) -> String {
    leaf("notes", kept::note_of(extras, item).as_str().unwrap_or(""))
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
