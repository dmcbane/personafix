//! What an entry requires of whoever takes it, for looking at and for putting together.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use super::{
    average,
    table::{Field, Holds},
    words::attribute,
};
use crate::engine::requirements::{Facts, check, children, describe, text};
use crate::model::{
    edition::Edition,
    said::{Arg, IntoArg, Joint, Said, list, word},
};
use crate::say;

/// A condition to choose from.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct Need {
    pub tag: &'static str,
    pub label: &'static str,
    pub fields: &'static [Field],
}

const fn need(tag: &'static str, label: &'static str, fields: &'static [Field]) -> Need {
    Need { tag, label, fields }
}

const fn field(path: &'static str, label: &'static str, holds: Holds) -> Field {
    Field {
        path,
        label,
        holds,
        needed: true,
    }
}

const fn named(kind: &'static str) -> [Field; 1] {
    [field("", "Name", Holds::NameOf { kind })]
}

const AT_LEAST: &[Field] = &[field("", "At least", Holds::Number)];

pub const NEEDS: &[Need] = &[
    need("quality", "A quality", &named("qualities/qualities")),
    need("metatype", "A metatype", &named("metatypes/metatypes")),
    need(
        "metavariant",
        "A metavariant",
        &[field("", "Name", Holds::Text)],
    ),
    need(
        "metatypecategory",
        "A kind of metatype",
        &named("metatypes/categories"),
    ),
    need("magenabled", "Magic", &[]),
    need("resenabled", "Resonance", &[]),
    need("tradition", "A tradition", &named("traditions/traditions")),
    need("power", "An adept power", &named("powers/powers")),
    need("spell", "A spell", &named("spells/spells")),
    need("metamagic", "A metamagic", &named("metamagic/metamagics")),
    need("echo", "An echo", &named("echoes/echoes")),
    need(
        "critterpower",
        "A critter power",
        &named("critterpowers/powers"),
    ),
    need("cyberware", "Cyberware", &named("cyberware/cyberwares")),
    need("bioware", "Bioware", &named("bioware/biowares")),
    need(
        "ess",
        "Essence",
        &[field(
            "",
            "At least, or less than with a minus sign",
            Holds::Number,
        )],
    ),
    need("initiategrade", "Initiate grade", AT_LEAST),
    need("submersiongrade", "Submersion grade", AT_LEAST),
    need("careerkarma", "Karma earned in play", AT_LEAST),
    need(
        "attribute",
        "An attribute",
        &[
            field("name", "Attribute", Holds::Attribute),
            field("total", "At least", Holds::Number),
        ],
    ),
    need(
        "skill",
        "A skill",
        &[
            field(
                "name",
                "Skill",
                Holds::NameOf {
                    kind: "skills/skills",
                },
            ),
            field("val", "At least", Holds::Number),
        ],
    ),
];

/// Whether the app checks what entries of this kind require.
pub fn checked(kind: &str, edition: Edition) -> bool {
    edition != Edition::SR6
        && (kind.starts_with("vehicles/")
            || matches!(
                kind,
                "qualities/qualities"
                    | "critterpowers/powers"
                    | "lifemodules/modules"
                    | "martialarts/martialarts"
                    | "martialarts/techniques"
                    | "weapons/accessories"
            ))
}

fn words(tag: &str, node: &Value) -> Arg {
    let joined = |with| list(children(node).map(|(t, n)| words(t, n)), with);
    let what = describe(tag, node);
    let said = match tag {
        "group" | "allof" => return joined(Joint::And),
        "grouponeof" | "oneof" => return joined(Joint::Or),
        "attribute" => say!(
            "{attribute} {total}",
            attribute = word(attribute(text(&node["name"]))),
            total = text(&node["total"])
        ),
        "metatype" | "metatypecategory" | "ess" | "careerkarma" | "initiategrade"
        | "submersiongrade" | "magenabled" | "resenabled" => return what,
        "skill" => say!("the skill {what}", what),
        "quality" => say!("the quality {what}", what),
        "metavariant" => say!("the metavariant {what}", what),
        "tradition" => say!("the tradition {what}", what),
        "power" => say!("the adept power {what}", what),
        "spell" => say!("the spell {what}", what),
        "metamagic" => say!("the metamagic {what}", what),
        "echo" => say!("the echo {what}", what),
        "critterpower" => say!("the critter power {what}", what),
        "cyberware" => say!("the cyberware {what}", what),
        "bioware" => say!("the bioware {what}", what),
        tag if tag.ends_with("details") => say!("to be fitted to the right thing"),
        tag => return list([tag.into_arg(), what], Joint::Space),
    };
    said.into_arg()
}

/// More options than this are only counted.
const MOST: usize = 12;

/// What an entry requires and rules out, and what of that the app can't tell.
pub fn told(data: &Value, kind: &str, edition: Edition) -> (Vec<Said>, Vec<Said>) {
    let mut said = vec![];
    for (block, required) in [("required", true), ("forbidden", false)] {
        for (tag, group) in children(&json!({ block: data.get(block) }))
            .flat_map(|(_, block)| children(block))
            .collect::<Vec<_>>()
        {
            let mut parts: Vec<Arg> = match tag {
                "oneof" | "allof" => children(group).map(|(t, n)| words(t, n)).collect(),
                _ => vec![words(tag, group)],
            };
            let one = parts.len() == 1;
            let more = parts.len().saturating_sub(MOST);
            if more > 0 {
                parts.truncate(MOST);
                parts.push(say!("{n} more", n = more).into_arg());
            }
            if parts.is_empty() {
                continue;
            }
            let what = list(parts, Joint::Comma);
            said.push(match (required, tag) {
                (true, "oneof") if !one => say!("Needs one of: {options}", options = what),
                (true, _) => say!("Needs: {what}", what),
                (false, "oneof") => say!("Not with: {what}", what),
                (false, _) => say!("Not with all of: {what}", what),
            });
        }
    }
    if said.is_empty() {
        return (said, vec![]);
    }
    if !checked(kind, edition) {
        return (said, vec![say!("The app doesn't check what it needs")]);
    }
    let unknown = unknown(data).into_iter();
    let unknown = unknown.map(|what| say!("The app can't tell whether this is met: {what}", what));
    (said, unknown.collect())
}

/// Conditions that the app knows nothing about.
fn unknown(data: &Value) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let facts = Facts::from_draft(&average(Edition::SR5).as_draft(), 6.0);
    for block in ["required", "forbidden"] {
        for (_, node) in children(&json!({ block: data.get(block) })) {
            look(node, &facts, &mut out);
        }
    }
    out
}

/// One condition at a time, as a group stops at the first that settles it.
fn look(node: &Value, facts: &Facts, out: &mut BTreeSet<String>) {
    for (tag, node) in children(node) {
        match tag {
            "oneof" | "allof" | "group" | "grouponeof" => look(node, facts, out),
            // Looked at where things are fitted together.
            tag if tag.ends_with("details") || tag == "accessory" => {}
            _ => out.extend(check(&json!({"required": {"allof": {tag: node}}}), "", facts).unknown),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_condition_offered_can_be_told() {
        for need in NEEDS {
            let mut node = json!("");
            for field in need.fields {
                let value = match field.holds {
                    Holds::Attribute => "BOD",
                    Holds::Number => "3",
                    _ => "Something",
                };
                match field.path {
                    "" => node = json!(value),
                    path => {
                        if !node.is_object() {
                            node = json!({});
                        }
                        node[path] = json!(value);
                    }
                }
            }
            let data = json!({"required": {"allof": {need.tag: node}}});
            let (said, unknown) = told(&data, "qualities/qualities", Edition::SR5);
            assert_eq!(said.len(), 1, "{}", need.tag);
            assert!(unknown.is_empty(), "{}: {unknown:?}", need.tag);
        }
    }

    #[test]
    fn requirements_are_told_in_words() {
        let data = json!({
            "required": {
                "oneof": {"quality": ["Glow", "Shine"], "metatype": "Elf"},
                "allof": {"skill": {"name": "Lying", "val": "3"}, "moonphase": "full"},
            },
            "forbidden": {"oneof": {"cyberware": "Third Eye"}},
        });
        let (said, unknown) = told(&data, "qualities/qualities", Edition::SR5);
        assert_eq!(
            said,
            [
                "Needs: moonphase full, the skill Lying 3",
                "Needs one of: Elf, the quality Glow, the quality Shine",
                "Not with: the cyberware Third Eye",
            ]
        );
        assert_eq!(unknown.len(), 1);
        assert!(unknown[0].ends_with("moonphase"));
        let (_, unknown) = told(&data, "gear/gears", Edition::SR5);
        assert_eq!(unknown, ["The app doesn't check what it needs"]);
        let none = json!({"required": {"oneof": ""}});
        assert_eq!(told(&none, "gear/gears", Edition::SR5), (vec![], vec![]));
    }
}
