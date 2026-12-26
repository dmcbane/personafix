//! Bonuses that a player made up. Chummer keeps each as an "improvement" of the character; here
//! they are items of a kind of their own, with a bonus as in the game data.

use personafix_core::engine::effects::CUSTOM;
use personafix_core::model::edition::Edition;
use personafix_core::model::items::{MADE_UP, OwnedItem};
use serde_json::{Value, json};

use crate::export::sr5::flag;
use crate::items::{each, text};

/// Improvements that are just a number, by Chummer's name and by that of the bonus.
const NUMBERS: [(&str, &str); 25] = [
    ("Armor", "armor"),
    ("FireArmor", "firearmor"),
    ("ColdArmor", "coldarmor"),
    ("ElectricityArmor", "electricityarmor"),
    ("DamageResistance", "damageresistance"),
    ("Dodge", "dodge"),
    ("Initiative", "initiative"),
    ("MatrixInitiative", "matrixinitiative"),
    ("Reach", "reach"),
    ("UnarmedDV", "unarmeddv"),
    ("UnarmedAP", "unarmedap"),
    ("Composure", "composure"),
    ("JudgeIntentions", "judgeintentions"),
    ("Memory", "memory"),
    ("Surprise", "surprise"),
    ("SpellResistance", "spellresistance"),
    ("FatigueResist", "fatigueresist"),
    ("PhysicalCMRecovery", "physicalcmrecovery"),
    ("StunCMRecovery", "stuncmrecovery"),
    ("PhysicalLimit", "physicallimit"),
    ("MentalLimit", "mentallimit"),
    ("SocialLimit", "sociallimit"),
    ("Notoriety", "notoriety"),
    ("PublicAwareness", "publicawareness"),
    ("StreetCred", "streetcred"),
];
/// Those of them that Chummer for SR4 knows. It refuses a file with any other.
const OF_SR4: [&str; 10] = [
    "DamageResistance",
    "Initiative",
    "MatrixInitiative",
    "Reach",
    "UnarmedDV",
    "UnarmedAP",
    "Composure",
    "JudgeIntentions",
    "Memory",
    "Notoriety",
];
/// Those with a number for something with a name.
const NAMED: [(&str, &str); 2] = [("Skill", "specificskill"), ("SkillGroup", "skillgroup")];

/// Those of a file. What can't be read is added to `notes`.
pub fn read(root: &Value, notes: &mut Vec<String>) -> Vec<OwnedItem> {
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
        let number = NUMBERS.iter().find(|(k, _)| *k == kind);
        let named = NAMED.iter().find(|(k, _)| *k == kind);
        let (tag, bonus) = if kind == "Attribute" {
            let bonus = json!({
                "name": text(i, "improvedname"),
                "val": text(i, "aug"),
                "min": text(i, "min"),
                "max": text(i, "max"),
                "aug": text(i, "augmax"),
            });
            ("specificattribute", bonus)
        } else if let Some((_, tag)) = number {
            (*tag, json!(text(i, "val")))
        } else if let Some((_, tag)) = named {
            let bonus = json!({"name": text(i, "improvedname"), "bonus": text(i, "val")});
            (*tag, bonus)
        } else {
            notes.push(format!("{name}: a custom bonus to {kind}"));
            continue;
        };
        out.push(OwnedItem {
            id: uuid::Uuid::new_v4().to_string(),
            kind: MADE_UP.to_string(),
            name: name.to_string(),
            equipped: ["True", "1"].contains(&text(i, "enabled")),
            data: json!({"name": name, "bonus": {"@unique": CUSTOM, tag: bonus}}),
            ..Default::default()
        });
    }
    out
}

/// Whether `read` makes something of a made up improvement of this type, or it is part of a value.
pub fn is_read(kind: &str) -> bool {
    let mut all = NUMBERS.iter().chain(&NAMED);
    matches!(kind, "Attribute" | "Attributelevel") || all.any(|(k, _)| *k == kind)
}

/// Those of a character for a file, with what is written about single things while they are used.
/// What Chummer has no such improvement for is added to `notes`.
pub fn write(items: &[OwnedItem], edition: Edition, notes: &mut Vec<String>) -> Vec<Value> {
    let mut all = vec![];
    collect(items, true, &mut all);
    let mut out = vec![];
    for (name, bonus, on) in all {
        let tags = bonus.as_object().into_iter().flatten();
        for (tag, payload) in tags.filter(|(tag, _)| !tag.starts_with(['@', '$'])) {
            let nodes = match payload {
                Value::Array(all) => all.iter().collect(),
                one => vec![one],
            };
            for node in nodes {
                let Some(mut fields) = improvement(tag, node, edition) else {
                    notes.push(format!(
                        "{name}: Chummer can't hold this bonus made by hand: {tag} {node}"
                    ));
                    continue;
                };
                fields["improvementsource"] = json!("Custom");
                fields["custom"] = json!("True");
                fields["customname"] = json!(name);
                fields["enabled"] = json!(flag(on));
                fields["rating"] = json!("1");
                out.push(fields);
            }
        }
    }
    out
}

fn collect<'a>(items: &'a [OwnedItem], used: bool, out: &mut Vec<(&'a str, &'a Value, bool)>) {
    for item in items {
        let used = used && item.in_use();
        if item.kind == MADE_UP {
            out.push((&item.name, &item.data["bonus"], item.equipped));
        }
        if item.by_hand.bonus.is_object() {
            out.push((item.called(), &item.by_hand.bonus, used));
        }
        let inert = ["weapons", "vehicles", "lifestyles"].contains(&item.file());
        collect(&item.children, used && !inert, out);
    }
}

fn improvement(tag: &str, node: &Value, edition: Edition) -> Option<Value> {
    let field = |name: &str| match text(node, name) {
        "" => "0",
        value => value,
    };
    // Chummer has the number, not how it is worked out.
    let whole = |text: &str| text.parse::<i32>().is_ok();
    if tag == "specificattribute" {
        return whole(field("val")).then(|| {
            json!({
                "improvementttype": "Attribute", "improvedname": text(node, "name"), "val": "0",
                "aug": field("val"), "min": field("min"), "max": field("max"),
                "augmax": field("aug"),
            })
        });
    }
    if let Some((kind, _)) = NAMED.iter().find(|(_, t)| *t == tag) {
        let more = node
            .as_object()?
            .keys()
            .any(|k| !["name", "bonus"].contains(&k.as_str()));
        return (whole(field("bonus")) && !more).then(|| {
            json!({"improvementttype": kind, "improvedname": text(node, "name"), "val": field("bonus")})
        });
    }
    let (kind, _) = NUMBERS.iter().find(|(_, t)| *t == tag)?;
    if edition == Edition::SR4 && !OF_SR4.contains(kind) {
        return None;
    }
    let value = node.as_str().filter(|v| whole(v))?;
    Some(json!({"improvementttype": kind, "improvedname": "", "val": value}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_that_chummer_knows_is_written() {
        let bonus = json!({"@unique": CUSTOM, "dodge": "1", "reach": "2", "memory": "Rating"});
        let items = [OwnedItem {
            kind: MADE_UP.to_string(),
            name: "Odd".to_string(),
            data: json!({ "bonus": bonus }),
            ..Default::default()
        }];
        let written = |edition| {
            let mut notes = vec![];
            let all = write(&items, edition, &mut notes);
            let kinds: Vec<_> = all.iter().map(|i| i["improvementttype"].clone()).collect();
            (kinds, notes.len())
        };
        assert_eq!(written(Edition::SR4), (vec![json!("Reach")], 2));
        let both = vec![json!("Dodge"), json!("Reach")];
        assert_eq!(written(Edition::SR5), (both, 1));
    }

    #[test]
    fn newer_files_switch_them_on_with_a_number() {
        let one = |enabled: &str| json!({"custom": "True", "improvementttype": "Reach", "val": "1", "enabled": enabled});
        let all = ["True", "1", "False", "0"].map(one);
        let root = json!({"improvements": {"improvement": all}});
        let on: Vec<_> = read(&root, &mut vec![])
            .iter()
            .map(|i| i.equipped)
            .collect();
        assert_eq!(on, [true, true, false, false]);
    }
}
