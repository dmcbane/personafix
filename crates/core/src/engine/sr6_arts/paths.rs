//! Quality paths: stories told by gaining, losing and changing qualities. Companion p. 138-142.
//!
//! The steps come from the game data, so nothing here knows what a path is about.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::data::{entry, rules};
use crate::engine::sr6::EXPERT;
use crate::model::{
    character::CharacterBase,
    qualities::{self, GRANTED, Quality, QualityType},
    said::{self, Said},
};
use crate::say;

/// The `step` of an entry.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct PathStep {
    /// What has to have happened, for the player to say so.
    pub when: String,
    /// Ids of the qualities it takes: all of the first, and one of the second.
    pub needs: Vec<String>,
    pub needs_any: Vec<String>,
    /// Ids of those that it can't follow.
    pub forbids: Vec<String>,
    /// It takes an expertise.
    pub expert: bool,
    /// Ids of the qualities that go.
    pub drops: Vec<String>,
    pub gains: Vec<Gain>,
    /// Less than 0: the character receives it.
    pub karma: i32,
    /// Percent of that for those who have this quality, by its id.
    pub karma_with: BTreeMap<String, i32>,
    /// The player works out the price.
    pub open_karma: bool,
    pub nuyen_at_least: i64,
    /// A quality of the player's choice, at the price of creation.
    pub buys: Option<Buys>,
    /// What has to be named. "": nothing.
    pub asks: String,
    /// One of these. What differs only in the brackets is the same thing.
    pub options: Vec<String>,
    /// The name is that of one of the character's weapons.
    pub weapon: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Gain {
    pub id: String,
    /// The player picks one. Empty: it has none.
    pub levels: Vec<u8>,
    /// What was named for the step is the choice of this quality.
    pub named: bool,
    /// Only for those who don't have it.
    pub if_missing: bool,
    /// It goes when the first quality of the step does.
    pub attached: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Buys {
    /// Karma that can only be used for this.
    pub credit: i32,
    /// It can also be used to be rid of a negative quality.
    pub buy_off: bool,
}

/// A step that was taken, as the history keeps it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StepTaken {
    pub name: String,
    /// The entry of the step.
    #[ts(type = "Record<string, unknown>")]
    pub data: Value,
    /// What was named for it.
    #[serde(default)]
    pub choice: String,
    /// The qualities it brings, in the order of the data, then the one that was bought.
    #[serde(default)]
    pub gained: Vec<Quality>,
    /// Id of the character's quality that was bought off. "": none.
    #[serde(default)]
    pub bought_off: String,
    pub karma: i32,
    pub nuyen: i64,
}

pub fn step(data: &Value, name: &str) -> Result<PathStep, Said> {
    let step = data.get("step").ok_or_else(|| {
        say!(
            "{name}: it isn't a step",
            name = said::name("qualities/paths", name)
        )
    })?;
    PathStep::deserialize(step).map_err(|e| {
        say!(
            "{name}: its rules can't be read: {problem}",
            name = said::name("qualities/paths", name),
            problem = e.to_string()
        )
    })
}

fn has(base: &CharacterBase, id: &str) -> bool {
    base.qualities.iter().any(|q| entry(q) == id)
}

/// Why it can't be taken now. "": it can.
pub fn blocked(base: &CharacterBase, step: &PathStep) -> Said {
    let expert = |bonus: u8| bonus >= EXPERT;
    let mut special = base.skills.iter().flat_map(|s| &s.specializations);
    if !step.needs.iter().all(|id| has(base, id))
        || !step.needs_any.is_empty() && !step.needs_any.iter().any(|id| has(base, id))
    {
        return say!("another quality has to come first");
    }
    if step.forbids.iter().any(|id| has(base, id)) {
        return say!("the character is past it");
    }
    if step.expert && !special.any(|s| expert(s.bonus)) {
        return say!("it takes an expertise");
    }
    if step.options.is_empty() || !open_options(base, step).is_empty() {
        return Said::default();
    }
    say!("nothing is left to choose")
}

fn kind_of(option: &str) -> &str {
    option.split(" (").next().unwrap_or(option)
}

/// What can still be chosen: nothing twice.
pub fn open_options(base: &CharacterBase, step: &PathStep) -> Vec<String> {
    let Some(first) = step.gains.iter().find(|g| g.named) else {
        return step.options.clone();
    };
    let taken = base.qualities.iter().filter(|q| entry(q) == first.id);
    let taken: Vec<&str> = taken.map(|q| kind_of(&q.choice)).collect();
    // The book has room for three.
    if taken.len() >= MOST_OPTIONS {
        return vec![];
    }
    let open = step.options.iter();
    let open = open.filter(|o| !taken.contains(&kind_of(o)));
    open.cloned().collect()
}

const MOST_OPTIONS: usize = 3;

/// Karma for the step itself.
pub fn karma(base: &CharacterBase, step: &PathStep) -> i32 {
    let percents = step.karma_with.iter();
    let percents = percents.filter(|(id, _)| has(base, id)).map(|(_, p)| *p);
    // Halves are rounded up (p. 140).
    percents.fold(step.karma, |k, p| {
        (k * p.clamp(0, 1_000) + 99).div_euclid(100)
    })
}

/// What the step brings to this character.
pub fn gains<'a>(base: &'a CharacterBase, step: &'a PathStep) -> impl Iterator<Item = &'a Gain> {
    let wanted = |g: &&Gain| !g.if_missing || !has(base, &g.id);
    step.gains.iter().filter(wanted)
}

/// Refuses what the step doesn't allow. Returns its karma and what it says it cost.
pub fn price(base: &CharacterBase, taken: &StepTaken) -> Result<(i32, i32), Said> {
    let name = &taken.name;
    let step = step(&taken.data, name)?;
    let problem = blocked(base, &step);
    if !problem.is_empty() {
        return Err(say!(
            "{name}: {problem}",
            name = said::name("qualities/paths", name),
            problem
        ));
    }
    let choice = taken.choice.trim();
    if step.asks.is_empty() != choice.is_empty() {
        return Err(say!(
            "{name}: name what it is about: {asks}",
            name = said::name("qualities/paths", name),
            asks = said::name("", &step.asks)
        ));
    }
    if !step.options.is_empty() && !open_options(base, &step).iter().any(|o| o == choice) {
        return Err(say!(
            "{name}: {choice} can't be chosen",
            name = said::name("qualities/paths", name),
            choice = said::name("", choice)
        ));
    }
    if step.weapon && !weapons(base).iter().any(|w| w == choice) {
        return Err(say!(
            "{name}: the character has no {choice}",
            name = said::name("qualities/paths", name),
            choice = said::name("", choice)
        ));
    }
    let wrong = || {
        say!(
            "{name}: it brings something else",
            name = said::name("qualities/paths", name)
        )
    };
    let mut gained = taken.gained.iter();
    for gain in gains(base, &step) {
        let q = gained.next().ok_or_else(wrong)?;
        let level = match gain.levels.as_slice() {
            [] => q.level == 0,
            levels => levels.contains(&q.level),
        };
        let named = if gain.named { choice } else { "" };
        if entry(q) != gain.id || !level || q.choice != named {
            return Err(wrong());
        }
    }
    let mut karma = karma(base, &step);
    if step.open_karma {
        if taken.karma <= 0 {
            return Err(say!(
                "{name}: work out what it costs",
                name = said::name("qualities/paths", name)
            ));
        }
        karma = taken.karma;
    }
    let bought = gained.next();
    if gained.next().is_some() {
        return Err(wrong());
    }
    let left = base.qualities.iter().find(|q| q.id == taken.bought_off);
    let paid = match (&step.buys, bought, left) {
        (None, None, None) if taken.bought_off.is_empty() => 0,
        (Some(_), None, None) if taken.bought_off.is_empty() => 0,
        (Some(buys), Some(q), None) if taken.bought_off.is_empty() => {
            if q.quality_type != QualityType::Positive || rules(q)?.play_only || q.cost < 0 {
                return Err(say!(
                    "{name}: {quality} can't be bought with it",
                    name = said::name("qualities/paths", name),
                    quality = q.said()
                ));
            }
            (q.cost - buys.credit).max(0)
        }
        (Some(buys), None, Some(q)) if buys.buy_off => {
            if q.quality_type != QualityType::Negative || q.free {
                return Err(say!(
                    "{name}: {quality} can't be bought off",
                    name = said::name("qualities/paths", name),
                    quality = q.said()
                ));
            }
            (q.cost.abs() - buys.credit).max(0)
        }
        _ => return Err(wrong()),
    };
    if taken.nuyen < step.nuyen_at_least || step.nuyen_at_least == 0 && taken.nuyen != 0 {
        let least = step.nuyen_at_least;
        return Err(say!(
            "{name}: it takes {least} nuyen or more",
            name = said::name("qualities/paths", name),
            least
        ));
    }
    Ok((karma + paid, taken.karma))
}

/// Names of the weapons someone has, whatever they are fitted in.
pub fn weapons(base: &CharacterBase) -> Vec<String> {
    fn gather(items: &[crate::model::items::OwnedItem], out: &mut Vec<String>) {
        for item in items {
            if item.kind == "weapons/weapons" && !out.contains(&item.name) {
                out.push(item.name.clone());
            }
            gather(&item.children, out);
        }
    }
    let mut out = vec![];
    gather(&base.items, &mut out);
    out
}

/// Changes the character's qualities as the step says.
pub fn take(base: &mut CharacterBase, taken: &StepTaken) -> Result<(), Said> {
    let step = step(&taken.data, &taken.name)?;
    let attached: Vec<bool> = gains(base, &step).map(|g| g.attached).collect();
    let drops = |q: &&Quality| step.drops.iter().any(|d| d == entry(q));
    let gone: Vec<String> = base
        .qualities
        .iter()
        .filter(drops)
        .map(|q| q.id.clone())
        .collect();
    let bought_off = (!taken.bought_off.is_empty()).then(|| taken.bought_off.clone());
    for id in gone.iter().chain(&bought_off) {
        qualities::remove(&mut base.qualities, id);
    }
    let own_id = |q: &Quality| match q.choice.as_str() {
        "" => entry(q).to_string(),
        choice => format!("{}:{choice}", entry(q)),
    };
    let first = taken.gained.first().map(own_id).unwrap_or_default();
    for (i, q) in taken.gained.iter().enumerate() {
        let part = attached.get(i) == Some(&true);
        base.qualities.push(Quality {
            id: match part {
                true => format!("{GRANTED}{first}:{i}"),
                false => own_id(q),
            },
            free: part,
            ..q.clone()
        });
    }
    Ok(())
}

/// Whether it stands for a point on a path.
pub fn is_state(q: &Quality) -> bool {
    let data = q.data.as_ref();
    data.is_some_and(|d| d["qualityPath"].is_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::model::{edition::Edition, items::OwnedItem};
    use serde_json::json;

    pub(crate) fn owned(id: &str, choice: &str, level: u8, cost: i32) -> Quality {
        Quality {
            id: match choice {
                "" => id.to_string(),
                _ => format!("{id}:{choice}"),
            },
            name: id.to_string(),
            quality_type: match cost < 0 {
                true => QualityType::Negative,
                false => QualityType::Positive,
            },
            cost,
            level,
            choice: choice.to_string(),
            data: Some(json!({"id": id})),
            ..Default::default()
        }
    }

    fn taken(step: Value, choice: &str, gained: Vec<Quality>, karma: i32) -> StepTaken {
        StepTaken {
            name: "Step".to_string(),
            data: json!({"step": step}),
            choice: choice.to_string(),
            gained,
            karma,
            ..Default::default()
        }
    }

    #[test]
    fn a_pet_brings_someone_to_feed_and_both_go_together() {
        let mut c = base(Edition::SR6);
        let adopt = json!({"needs": ["whistle"], "karma": 7, "karmaWith": {"grief": 50}, "asks": "the pet",
            "gains": [{"id": "pet", "named": true}, {"id": "mouths", "levels": [1, 2], "attached": true}]});
        let mut step = taken(
            adopt,
            "Rex",
            vec![owned("pet", "Rex", 0, 0), owned("mouths", "", 2, -4)],
            7,
        );
        assert!(price(&c, &step).is_err());
        c.qualities.push(owned("whistle", "", 0, 3));
        assert_eq!(price(&c, &step), Ok((7, 7)));
        step.gained[1].level = 3;
        assert!(price(&c, &step).is_err());
        step.gained[1].level = 2;
        take(&mut c, &step).unwrap();
        assert_eq!(c.qualities.len(), 3);
        assert!(c.qualities[2].free);
        let bye = json!({"needs": ["pet"], "drops": ["pet"], "gains": [{"id": "grief"}]});
        let bye = taken(bye, "", vec![owned("grief", "", 0, 0)], 0);
        assert_eq!(price(&c, &bye), Ok((0, 0)));
        take(&mut c, &bye).unwrap();
        let left: Vec<&str> = c.qualities.iter().map(|q| q.id.as_str()).collect();
        assert_eq!(left, ["whistle", "grief"]);
        // Half of 7, rounded up.
        assert_eq!(price(&c, &step).unwrap().0, 4);
    }

    #[test]
    fn an_option_is_taken_once_and_only_three_fit() {
        let mut c = base(Edition::SR6);
        let polish = json!({"asks": "what", "options": ["Shiny (left)", "Shiny (right)", "Loud", "Wet", "Odd"],
            "gains": [{"id": "polish", "named": true}]});
        for option in ["Shiny (left)", "Loud", "Wet"] {
            let step = taken(
                polish.clone(),
                option,
                vec![owned("polish", option, 0, 5)],
                0,
            );
            assert!(price(&c, &step).is_ok(), "{option}");
            take(&mut c, &step).unwrap();
            let again = taken(
                polish.clone(),
                "Shiny (right)",
                vec![owned("polish", "Shiny (right)", 0, 5)],
                0,
            );
            assert!(price(&c, &again).is_err());
        }
        let step = step(&json!({"step": polish}), "").unwrap();
        assert_eq!(blocked(&c, &step), "nothing is left to choose");
    }

    #[test]
    fn a_reward_pays_for_a_quality_or_for_being_rid_of_one() {
        let mut c = base(Edition::SR6);
        c.qualities.push(owned("curse", "", 0, -14));
        let deal = json!({"buys": {"credit": 10, "buyOff": true}});
        let mut step = taken(deal, "", vec![owned("charm", "", 0, 12)], 2);
        assert_eq!(price(&c, &step), Ok((2, 2)));
        step.gained = vec![owned("vice", "", 0, -3)];
        assert!(price(&c, &step).is_err());
        step.gained.clear();
        step.bought_off = "curse".to_string();
        assert_eq!(price(&c, &step).unwrap().0, 4);
        take(&mut c, &step).unwrap();
        assert!(c.qualities.is_empty());
    }

    #[test]
    fn a_step_can_ask_for_a_weapon_and_for_nuyen() {
        let mut c = base(Edition::SR6);
        let bond = json!({"asks": "the weapon", "weapon": true, "nuyenAtLeast": 300});
        let mut step = taken(bond, "Mop", vec![], 0);
        step.nuyen = 300;
        assert!(price(&c, &step).is_err());
        c.items.push(OwnedItem {
            kind: "weapons/weapons".to_string(),
            name: "Mop".to_string(),
            ..Default::default()
        });
        assert_eq!(price(&c, &step), Ok((0, 0)));
        step.nuyen = 299;
        assert!(price(&c, &step).is_err());
        assert!(super::step(&json!({"step": {"magic": 1}}), "").is_err());
    }
}
