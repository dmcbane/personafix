//! What a step of a quality path has to do with SR6's Heat. Companion p. 141-142.

use serde::Deserialize;
use serde_json::Value;

use crate::model::said::Said;
use crate::say;

/// The `heat` of a step's entry.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
struct Rule {
    /// The step can only be taken with this much Heat.
    at_least: i32,
    at_most: Option<i32>,
    /// Half of it goes.
    half: bool,
    /// Added to it.
    by: i32,
    /// Added to the step's price for each point.
    nuyen_each: i64,
}

fn rule(data: &Value) -> Result<Rule, Said> {
    match data.get("heat") {
        None => Ok(Rule::default()),
        Some(rule) => Rule::deserialize(rule).map_err(|e| {
            say!(
                "What a step does to Heat can't be read: {why}",
                why = e.to_string()
            )
        }),
    }
}

/// What a step costs more with this much Heat. None: it can't be taken with it.
pub fn price(data: &Value, heat: i32) -> Result<Option<i64>, Said> {
    let rule = rule(data)?;
    let fits = heat >= rule.at_least && rule.at_most.is_none_or(|most| heat <= most);
    Ok(fits.then(|| rule.nuyen_each.saturating_mul(heat.into())))
}

/// By how much a step changes it.
pub fn change(data: &Value, heat: i32) -> Result<i32, Said> {
    let rule = rule(data)?;
    // What is left is rounded up.
    let half = if rule.half { heat / 2 } else { 0 };
    Ok(rule.by.saturating_sub(half))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::people::{check, reputation::heat};
    use crate::engine::sheet::tests::base;
    use crate::engine::sr6_arts::paths::StepTaken;
    use crate::ledger::{accounts, events::LedgerEvent, projection::project};
    use crate::model::{edition::Edition, people::Standing};
    use crate::rules::sr6::SR6Rules;
    use serde_json::json;

    #[test]
    fn a_step_changes_heat_and_can_depend_on_it() {
        let gain = LedgerEvent::ReputationChanged {
            what: Standing::Heat,
            by: 7,
            faction: String::new(),
            reason: String::new(),
            karma: 0,
            nuyen: 0,
            helper: String::new(),
            spreads: false,
            spent: false,
        };
        let step = |heat: Value, nuyen: i64| LedgerEvent::PathStepped {
            step: Box::new(StepTaken {
                name: "Hide".to_string(),
                data: json!({"step": {"nuyenAtLeast": 20}, "heat": heat}),
                nuyen,
                ..Default::default()
            }),
        };
        let c = base(Edition::SR6);
        let hot = project(&c, std::slice::from_ref(&gain), &SR6Rules);
        let after = |event: LedgerEvent| {
            let c = project(&c, &[gain.clone(), event], &SR6Rules);
            (heat(&c), c.validation_errors.len())
        };

        let half = json!({"half": true, "nuyenEach": 3});
        assert!(check(&hot, &step(half.clone(), 40)).is_err());
        assert!(check(&hot, &step(half.clone(), 41)).is_ok());
        let events = [gain.clone(), step(half.clone(), 41)];
        assert!(accounts::last(&events).unwrap().blocked.is_empty());
        let fine = after(step(json!({"by": -2}), 20));
        assert_eq!(fine.0, 5);
        assert_eq!(after(step(half, 41)), (4, fine.1));
        assert_eq!(after(step(json!({"by": -9}), 20)).0, 0);

        assert!(check(&hot, &step(json!({"atLeast": 8}), 20)).is_err());
        assert!(check(&hot, &step(json!({"atLeast": 7}), 20)).is_ok());
        assert!(check(&hot, &step(json!({"atMost": 0}), 20)).is_err());
        // What isn't understood is refused, and named if it is in the history already.
        let odd = json!({"twice": true});
        assert!(check(&hot, &step(odd.clone(), 20)).is_err());
        assert_eq!(after(step(odd, 20)), (7, fine.1 + 1));
    }
}
