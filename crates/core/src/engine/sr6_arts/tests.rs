//! What a character can do with a quality or a power that takes a roll: `tests` in its data.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::engine::sr6::attribute;
use crate::model::{attributes::Attributes, character::ComputedCharacter, said::Said};
use crate::say;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
pub enum TestKind {
    #[default]
    Action,
    /// Damage takes no dice from it.
    Steady,
    /// It heals its hits and Body.
    Heals,
    /// Only a number, nothing to roll.
    Value,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
struct Test {
    name: String,
    /// Codes of attributes, or "ESS" for whole points of Essence.
    dice: Vec<String>,
    plus: i32,
    /// 0: once.
    times: i32,
    /// What is rolled against it.
    against: String,
    text: String,
    kind: TestKind,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6PowerTest {
    pub source: String,
    pub name: String,
    pub dice: i32,
    /// Codes of the attributes in its dice, each counted this many times.
    pub attributes: Vec<String>,
    pub times: i32,
    pub against: String,
    pub text: String,
    pub kind: TestKind,
}

/// Whole points of Essence, which are no attribute.
const ESSENCE: &str = "ESS";

fn dice(test: &Test, attributes: &Attributes) -> Result<i32, Said> {
    let mut sum = test.plus;
    for code in &test.dice {
        sum += match code.as_str() {
            ESSENCE => attributes.essence.max(0) / 100,
            // Who isn't Awakened can still have a power that uses Magic.
            "MAG" => attributes.magic.unwrap_or(0).into(),
            code => attribute(attributes, code).map(i32::from).ok_or_else(|| {
                say!(
                    "{name}: '{code}' isn't an attribute",
                    name = &test.name,
                    code
                )
            })?,
        };
    }
    Ok(sum.saturating_mul(test.times.max(1)).max(0))
}

/// Those of all qualities. What can't be read is added to the notes.
pub fn of(c: &ComputedCharacter, notes: &mut Vec<Said>) -> Vec<Sr6PowerTest> {
    let mut out: Vec<Sr6PowerTest> = vec![];
    for q in &c.base.qualities {
        let Some(own) = q.data.as_ref().and_then(|d| d.get("tests")) else {
            continue;
        };
        let read = Vec::<Test>::deserialize(own).map_err(|e| Said::untranslated(e.to_string()));
        let read = read.and_then(|all| {
            let each = all.into_iter().map(|t| {
                Ok(Sr6PowerTest {
                    source: q.label(),
                    dice: dice(&t, &c.computed_attributes)?,
                    times: t.times.max(1),
                    attributes: t.dice.into_iter().filter(|a| a != ESSENCE).collect(),
                    name: t.name,
                    against: t.against,
                    text: t.text,
                    kind: t.kind,
                })
            });
            each.collect::<Result<Vec<_>, Said>>()
        });
        match read {
            Ok(all) => out.extend(all),
            Err(problem) => notes.push(say!(
                "{name}: its tests can't be read: {problem}",
                name = q.said(),
                problem
            )),
        }
    }
    // The same power from two sources is one power.
    let mut seen: Vec<String> = vec![];
    out.retain(|t| {
        let new = !seen.contains(&t.name);
        seen.push(t.name.clone());
        new
    });
    out
}

#[cfg(test)]
mod checks {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::ledger::projection::project;
    use crate::model::{edition::Edition, qualities::Quality};
    use crate::rules::sr6::SR6Rules;
    use serde_json::{Value, json};

    fn with(tests: Value) -> (Vec<Sr6PowerTest>, Vec<Said>) {
        let mut c = base(Edition::SR6);
        (c.attributes.charisma, c.attributes.body) = (4, 3);
        c.qualities = vec![Quality {
            name: "Hum".to_string(),
            data: Some(json!({"tests": tests})),
            ..Default::default()
        }];
        let mut notes = vec![];
        let all = of(&project(&c, &[], &SR6Rules), &mut notes);
        (all, notes)
    }

    #[test]
    fn dice_come_from_attributes_and_essence() {
        let (all, notes) = with(json!([
            {"name": "Hum", "dice": ["CHA", "BOD"], "against": "Ears"},
            {"name": "Howl", "dice": ["CHA"], "plus": 1, "times": 2},
            {"name": "Ward", "dice": ["ESS"], "kind": "value"},
            {"name": "Hum", "dice": ["BOD"]}]));
        let dice: Vec<i32> = all.iter().map(|t| t.dice).collect();
        assert_eq!((dice, notes.len()), (vec![7, 10, 6], 0));
        assert_eq!(all[2].kind, TestKind::Value);
        // What a state changes is counted where they are.
        assert_eq!(
            (all[1].attributes.as_slice(), all[1].times),
            (&["CHA".to_string()][..], 2)
        );
        assert_eq!((all[2].attributes.len(), all[2].times), (0, 1));
    }

    #[test]
    fn without_magic_a_power_has_no_dice_for_it() {
        let (all, notes) = with(json!([{"name": "Hum", "dice": ["MAG", "CHA"]}]));
        assert_eq!((all[0].dice, notes.len()), (4, 0));
    }

    #[test]
    fn what_is_not_known_is_reported() {
        for odd in [json!([{"dice": ["ZEN"]}]), json!([{"tune": 1}]), json!(3)] {
            let (all, notes) = with(odd);
            assert_eq!((all.len(), notes.len()), (0, 1));
        }
    }
}
