//! How fast a character walks, runs, swims and flies, in metres per combat turn. Rules are under
//! "Movement" in `docs/parity/effects-sr4.md` and `effects-sr5.md`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    effects::{Effect, EffectKind},
    pools::attribute,
    sheet::{agility_of_legs, agility_without_limbs},
};
use crate::model::said::k;
use crate::model::{character::ComputedCharacter, edition::Edition, rule_table::Rule};
use crate::rules::{sr5::SR5Rules, traits::CharacterRules};

pub const WAYS: [&str; 3] = ["Ground", "Swim", "Fly"];

/// What each hit of a test to run faster adds in SR4, in metres.
const SR4_SPRINT: f64 = 2.0;

/// The rates of a metatype, on the ground, in water and in the air. SR4 has metres; SR5 has
/// multipliers of Agility, and metres per hit for sprinting.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rates {
    /// "Animal form", for one that has two. Empty: it has one.
    pub form: String,
    pub walk: [f64; 3],
    pub run: [f64; 3],
    pub sprint: [f64; 3],
}

/// The forms of a shapeshifter.
pub const ANIMAL: &str = k("Animal form");
pub const METAHUMAN: &str = k("Metahuman form");

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Movement {
    /// The shape it is for. Empty: the only one.
    pub form: String,
    /// "Ground", "Swim" or "Fly".
    pub way: String,
    /// Metres in a combat turn. 0: the rules give none.
    pub walk: f64,
    pub run: f64,
    /// Metres more for each hit.
    pub sprint: f64,
}

/// To two decimals, as the numbers in the data can be fractions.
fn tidy(metres: f64) -> f64 {
    (metres.max(0.0) * 100.0).round() / 100.0
}

pub fn of(c: &ComputedCharacter, rates: &[Rates]) -> Vec<Movement> {
    let one = |r: &Rates| match c.base.edition {
        Edition::SR4 => sr4(&c.effects, r),
        Edition::SR5 => sr5(c, r),
        Edition::SR6 => vec![],
    };
    let all = rates.iter().flat_map(one);
    all.filter(|m| m.walk + m.run + m.sprint > 0.0).collect()
}

fn percent(effects: &[Effect], way: &str, speed: &str) -> f64 {
    let mine = |e: &&Effect| e.kind == EffectKind::Movement && e.name == way && e.detail == speed;
    effects.iter().filter(mine).map(|e| e.aug).sum::<f64>() / 100.0
}

fn sr4(effects: &[Effect], rates: &Rates) -> Vec<Movement> {
    let faster = |way: usize, metres: f64| {
        let more = percent(effects, WAYS[way], "");
        metres + (metres * more).floor()
    };
    let mut out: Vec<Movement> = (0..3)
        .map(|way| Movement {
            form: rates.form.clone(),
            way: WAYS[way].to_string(),
            walk: tidy(faster(way, rates.walk[way])),
            run: tidy(faster(way, rates.run[way])),
            sprint: 0.0,
        })
        .collect();
    if out[0].run > 0.0 {
        out[0].sprint = SR4_SPRINT;
    }
    let given = effects
        .iter()
        .filter(|e| e.kind == EffectKind::MovementRate && e.name == "Fly");
    let given: f64 = given.map(|e| e.value).sum();
    if rates.walk[2] == 0.0 && given > 0.0 {
        out[2].walk = given;
    } else if rates.walk[2] == 0.0 && given < 0.0 {
        // So many times as fast as on foot.
        out[2].walk = tidy(out[0].walk * -given);
        out[2].run = tidy(out[0].run * -given);
    }
    out
}

fn sr5(c: &ComputedCharacter, rates: &Rates) -> Vec<Movement> {
    let limits = c.base.racial_limits.clone();
    let limits = limits.or_else(|| SR5Rules.racial_limits(&c.base.metatype));
    let legs = c.base.rules().on(Rule::MoveWithLegs);
    let legs = legs.then(|| agility_of_legs(&c.base, limits.as_ref(), &c.effects));
    let own = legs
        .flatten()
        .unwrap_or_else(|| agility_without_limbs(&c.base, limits.as_ref(), &c.effects));
    let swimming = f64::from(attribute(c, "AGI") + attribute(c, "STR")) / 2.0;
    let rate = |way: usize, speed: &str, from_race: f64| {
        let named = |kind| {
            let all = c.effects.iter().filter(move |e| e.kind == kind);
            all.filter(|e| e.name == WAYS[way] && e.detail == speed)
        };
        let instead = named(EffectKind::MovementRate).map(|e| e.value);
        let base = instead.reduce(f64::max).unwrap_or(from_race);
        let more: f64 = named(EffectKind::Movement).map(|e| e.value).sum();
        (base + more) * (1.0 + percent(&c.effects, WAYS[way], speed))
    };
    let one = |way: usize| {
        let times = match way {
            1 => swimming,
            _ => f64::from(own),
        };
        Movement {
            form: rates.form.clone(),
            way: WAYS[way].to_string(),
            walk: tidy(rate(way, "walk", rates.walk[way]) * times),
            run: tidy(rate(way, "run", rates.run[way]) * times),
            sprint: tidy(rate(way, "sprint", rates.sprint[way])),
        }
    };
    (0..3).map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::super::sheet::tests::base;
    use super::*;
    use crate::model::items::OwnedItem;
    use crate::rules::sr4::SR4Rules;
    use serde_json::{Value, json};

    fn ware(bonus: Value) -> OwnedItem {
        OwnedItem {
            kind: "cyberware/cyberwares".to_string(),
            data: json!({ "bonus": bonus }),
            ..Default::default()
        }
    }

    /// Way, walk, run and sprint of a human with Agility 4 and Strength 3.
    fn human(edition: Edition, bonuses: Vec<Value>) -> Vec<(String, f64, f64, f64)> {
        let mut base = base(edition);
        base.attributes.agility = 4;
        base.items = bonuses.into_iter().map(ware).collect();
        let (c, rates) = match edition {
            Edition::SR4 => (
                SR4Rules.apply_improvements(&base, &[]),
                Rates {
                    walk: [10.0, 5.0, 0.0],
                    run: [25.0, 0.0, 0.0],
                    ..Default::default()
                },
            ),
            Edition::SR5 | Edition::SR6 => (
                SR5Rules.apply_improvements(&base, &[]),
                Rates {
                    walk: [2.0, 1.0, 0.0],
                    run: [4.0, 0.0, 0.0],
                    sprint: [2.0, 1.0, 0.0],
                    ..Default::default()
                },
            ),
        };
        let all = of(&c, &[rates]).into_iter();
        all.map(|m| (m.way, m.walk, m.run, m.sprint)).collect()
    }

    fn row(way: &str, walk: f64, run: f64, sprint: f64) -> (String, f64, f64, f64) {
        (way.to_string(), walk, run, sprint)
    }

    #[test]
    fn sr5_multiplies_agility() {
        let plain = human(Edition::SR5, vec![]);
        // Swimming takes (4 + 3) / 2.
        let expected = [row("Ground", 8.0, 16.0, 2.0), row("Swim", 3.5, 0.0, 1.0)];
        assert_eq!(plain, expected);
    }

    #[test]
    fn sr5_adds_before_it_takes_percentages() {
        let fast = human(
            Edition::SR5,
            vec![
                json!({ "walkmultiplier": { "category": "Ground", "val": "1" },
                        "sprintbonus": { "category": "Ground", "val": "100" } }),
                json!({ "walkmultiplier": { "category": "Ground", "percent": "50" },
                        "runmultiplier": { "category": "Ground", "percent": "50" } }),
                json!({ "movementreplace": [
                    { "category": "Fly", "speed": "walk", "val": "2" },
                    { "category": "Fly", "speed": "run", "val": "4" },
                    { "category": "Fly", "speed": "sprint", "val": "300" }] }),
            ],
        );
        let expected = [
            row("Ground", 18.0, 24.0, 3.0),
            row("Swim", 3.5, 0.0, 1.0),
            row("Fly", 8.0, 16.0, 3.0),
        ];
        assert_eq!(fast, expected);
    }

    #[test]
    fn sr4_counts_metres() {
        let expected = [row("Ground", 10.0, 25.0, 2.0), row("Swim", 5.0, 0.0, 0.0)];
        assert_eq!(human(Edition::SR4, vec![]), expected);
        // 75% of 25 is 18.75; flying is twice as fast as running.
        let fast = human(
            Edition::SR4,
            vec![
                json!({ "movementpercent": "50" }),
                json!({ "movementpercent": "25", "swimpercent": "50", "flyspeed": "-2" }),
            ],
        );
        let expected = [
            row("Ground", 17.0, 43.0, 2.0),
            row("Swim", 7.0, 0.0, 0.0),
            row("Fly", 34.0, 86.0, 0.0),
        ];
        assert_eq!(fast, expected);
    }
}
