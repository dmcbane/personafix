use super::*;
use serde_json::Map;

const EDITIONS: [Edition; 2] = [Edition::SR4, Edition::SR5];

/// Something each field can hold.
fn sample(field: &Field) -> &'static str {
    match field.holds {
        Holds::Number => "3",
        Holds::Text => "Something",
        Holds::Flag { value } => value,
        Holds::Attribute => "BOD",
        Holds::NameOf {
            kind: "actions/actions",
        } => "Data Spike",
        Holds::NameOf { .. } => "Something",
        Holds::OneOf { options } => options[0].0,
    }
}

fn build(fields: &[Field], all: bool) -> Value {
    let mut out = json!("");
    for field in fields.iter().filter(|f| all || f.needed) {
        let mut at = &mut out;
        for part in field.path.split('/').filter(|p| !p.is_empty()) {
            if !at.is_object() {
                *at = match at.as_str() {
                    Some(text) if !text.is_empty() => json!({ "$text": text }),
                    _ => Value::Object(Map::new()),
                };
            }
            at = &mut at[part];
        }
        match at {
            Value::Object(o) => drop(o.insert("$text".to_string(), sample(field).into())),
            at => *at = sample(field).into(),
        }
    }
    out
}

/// What a pick can be.
fn pick(asks: &str) -> &'static str {
    match asks {
        "a limit" => "Mental",
        "an attribute" | "a physical attribute" => "BOD",
        _ => "Picked",
    }
}

/// The engine gives these to the character as things of its own, so there is no effect.
const COMES_WITH: [&str; 8] = [
    "addqualities",
    "addmetamagic",
    "addspell",
    "addecho",
    "addweapon",
    "naturalweapon",
    "critterpowers",
    "disablequality",
];

#[test]
fn every_bonus_offered_is_applied() {
    let mut wrong: Vec<String> = vec![];
    for edition in EDITIONS {
        for row in rows(edition) {
            let tag = row.tag;
            if row.on == On::Vehicle {
                assert!(vehicles::applies(tag, edition), "{edition} {tag}");
                continue;
            }
            if tag != "selecttext" {
                assert_eq!(support(tag, edition), Support::Applied, "{edition} {tag}");
            }
            let optional = row.fields.iter().all(|f| !f.needed) && !row.fields.is_empty();
            for all in [false, true] {
                if optional && !all {
                    continue;
                }
                let node = build(row.fields, all);
                let done = compile_one(tag, &node, edition, 1.0, pick(row.asks));
                let known = COMES_WITH.contains(&tag);
                if !done.problems.is_empty() || done.effects.is_empty() != known {
                    wrong.push(format!("{edition} {tag} {node}: {:?}", done.problems));
                }
            }
            let asked = compile_one(tag, &build(row.fields, false), edition, 1.0, "");
            if asked.choices_needed.is_empty() != row.asks.is_empty() {
                wrong.push(format!("{edition} {tag} asks {:?}", asked.choices_needed));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A bonus that was just added has nothing chosen yet, so everyone reads these.
#[test]
fn what_is_missing_in_a_new_bonus_can_be_translated() {
    for (tag, english) in [
        ("specificattribute", "specificattribute: no attribute named"),
        ("cyberseeker", "cyberseeker: no attribute named"),
        ("limitmodifier", "limitmodifier: there is no '' limit"),
    ] {
        let not = meaning(&json!({ tag: "" }), Edition::SR5, 1, On::Character).not;
        assert_eq!(not, [english], "{tag}");
        let told = serde_json::to_value(&not[0]).unwrap();
        assert!(told["template"].is_string(), "{told}");
    }
}

#[test]
fn every_field_changes_something() {
    let mut wrong: Vec<String> = vec![];
    for edition in EDITIONS {
        for row in rows(edition).filter(|r| r.on != On::Vehicle && !COMES_WITH.contains(&r.tag)) {
            for left_out in row.fields {
                // Where nothing is said, it is the sample.
                if let ("movementreplace", "speed") | ("quality", "") | ("limit", "name") =
                    (row.tag, left_out.path)
                {
                    continue;
                }
                let some: Vec<Field> = (row.fields.iter())
                    .filter(|f| f.path != left_out.path)
                    .copied()
                    .collect();
                let made = |fields: &[Field]| {
                    let node = build(fields, true);
                    compile_one(row.tag, &node, edition, 1.0, pick(row.asks))
                };
                let (tag, path) = (row.tag, left_out.path);
                if made(row.fields) == made(&some) {
                    wrong.push(format!("{edition} {tag}: {path}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_bonus_is_offered_once_or_only_raw() {
    for edition in EDITIONS {
        let mut seen = std::collections::BTreeSet::new();
        for row in rows(edition) {
            assert!(seen.insert(row.tag), "{edition} {} twice", row.tag);
        }
        for tag in raw_only(edition) {
            let known = support(tag, edition) != Support::Unsupported;
            assert!(known && !seen.contains(tag), "{edition} {tag}");
        }
    }
}

#[test]
fn a_block_is_told_in_words() {
    let bonus = json!({
        "@unique": "x",
        "specificattribute": {"name": "REA", "val": "Rating"},
        "selectattribute": {"val": "1"},
        "selectattributes": {"selectattribute": [{"val": "1"}, {"val": "2"}]},
        "initiativepass": "Rating",
        "selecttext": "",
        "addqualities": {"addquality": "Made Up"},
        "laserveins": "3",
        "ambidextrous": "",
    });
    let said = meaning(&bonus, Edition::SR5, 2, On::Character);
    assert_eq!(
        said.does,
        [
            "A quality: Made Up",
            "Initiative: +2 dice; only the best source counts",
            "The attribute picked: +1",
            "The attribute picked: +1",
            "The attribute picked: +2",
            "The player says what it is for",
            "Reaction: +2",
        ]
    );
    assert_eq!(said.not.len(), 2, "{:?}", said.not);
    assert!(said.not[0].contains("only noted") && said.not[1].contains("laserveins"));
    // A number that makes no sense is told, not taken for 0.
    let wrong = meaning(&json!({"reach": "Banana"}), Edition::SR5, 1, On::Character);
    assert!(wrong.not[0].contains("Banana"), "{wrong:?}");
    // The same bonus on something that has none.
    let speed = json!({"speed": "+2", "reach": "1"});
    let said = meaning(&speed, Edition::SR5, 1, place("vehicles/mods", ""));
    assert_eq!(said.does, ["Speed: +2"]);
    assert_eq!(said.not.len(), 1);
    let said = meaning(&speed, Edition::SR5, 1, place("weapons/weapons", ""));
    assert_eq!(said.not.len(), 2);
}

mod sr6_entries {
    use super::super::sr6::*;
    use serde_json::{Value, json};

    use crate::engine::sr6_gear::data::Effect;
    use serde::Deserialize;

    fn value(part: &Part) -> Value {
        match part.takes {
            Takes::Number => json!(2),
            Takes::ByAttribute => json!({"body": 2}),
            Takes::BySkill | Takes::ByTest => json!({"Something": 2}),
            Takes::ByFiringMode => json!({"BF": 2}),
            Takes::Flag => json!(true),
        }
    }

    #[test]
    fn every_part_is_one_the_engine_reads() {
        for part in parts() {
            let effect = json!({ part.field: value(part) });
            let read = Effect::deserialize(&effect).unwrap();
            assert_ne!(read, Effect::default(), "{}", part.field);
            let item = json!({"name": "Spanner", "effects": effect});
            let said = meaning(&item, "gear/gears", 1);
            assert_eq!(said.does.len(), 1, "{}", part.field);
            assert!(said.not.is_empty());
        }
    }

    /// The reader itself says which fields there are.
    #[test]
    fn no_field_of_the_engine_is_forgotten() {
        let error = Effect::deserialize(&json!({"nonsense": 1})).unwrap_err();
        let error = error.to_string();
        let (_, fields) = error.split_once("expected one of").unwrap();
        for field in fields.split(',').map(|f| f.trim().trim_matches('`')) {
            let known = parts().iter().any(|p| p.field == field) || DETAILS.contains(&field);
            assert!(known, "{field}");
        }
    }

    #[test]
    fn an_entry_is_told_in_words() {
        let item = json!({"name": "Spanner", "effects": [
            {"attributes": {"body": 1}, "perRating": true, "when": "wireless"},
            {"skills": {"Lying": 2}, "situation": "on Mondays"},
        ], "play": {"lines": [{"at": ["Edge"], "text": "not twice"}]}});
        assert_eq!(
            meaning(&item, "gear/gears", 2).does,
            [
                "Body: +1, for each point of rating, only when wireless",
                "Lying: +2 dice, only then: on Mondays",
                "In play, at Edge: not twice",
            ]
        );
        let spell = json!({"category": "Illusion", "source": "XX", "page": "9",
            "cast": {"against": "Charm", "effect": ["Glows", "hums"]}});
        let told = meaning(&spell, "spells/spells", 1);
        assert_eq!(told.does, ["Against it: Charm", "Glows; hums"]);
        assert!(told.not.is_empty(), "{:?}", told.not);
        let silent = json!({"category": "Illusion", "source": "XX", "page": "9"});
        assert_eq!(meaning(&silent, "spells/spells", 1).not.len(), 1);
        // A quality keeps them under another name.
        let quality = json!({"name": "Rubbery", "bonuses": {"initiative": 1},
            "effects": {"physicalBoxes": 2}});
        let said = meaning(&quality, QUALITY, 1);
        assert_eq!(said.does, ["Initiative: +1", "physical boxes: 2"]);
        for wrong in [
            json!({"effects": {"flight": 1}}),
            json!({"effects": {"attributes": {"Beauty": 1}}}),
            json!({"rules": {"flight": 1}}),
            json!({"play": {"lines": [{"text": "{oops"}]}}),
        ] {
            assert_eq!(problems(&wrong, "gear/gears").len(), 1, "{wrong}");
        }
    }
}
