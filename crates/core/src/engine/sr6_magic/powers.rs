//! Adept powers: what they cost and what they do. p. 156-158.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{Points, data::rules, foci, grades, has_powers, mentors};
use crate::engine::sr6_gear::data::rules_of;
use crate::model::said::{self, Said};
use crate::model::{
    character::CharacterBase,
    items::OwnedItem,
    magic::{AdeptPower, MagicTradition, power_key},
};
use crate::rules::{sr6_point_buy::powers_not_bought, sr6_start::magic_gained};
use crate::say;

const POWER: &str = "powers/powers";
/// More levels than any power can have. What a file says isn't trusted.
const LEVELS: u8 = 50;

/// Hundredths of a power point for each level.
pub fn cost(power: &AdeptPower) -> Result<i32, Said> {
    let name = &power.name;
    let data = power.data.as_ref();
    let data = data.ok_or_else(|| {
        say!(
            "{name}: the game data doesn't have it",
            name = said::name("powers/powers", name)
        )
    })?;
    each(data, name, &power.choice)
}

/// The same, for a power that something gives.
pub fn each(data: &Value, name: &str, choice: &str) -> Result<i32, Said> {
    let magic = rules(Some(data), name)?;
    if magic.points_otherwise > 0 && !magic.skills_at_points.iter().any(|s| s == choice) {
        return match choice {
            "" => Err(say!(
                "{name}: choose what it is for",
                name = said::name("powers/powers", name)
            )),
            _ => Ok(magic.points_otherwise),
        };
    }
    let points = data["points"].as_str().and_then(|p| p.parse::<f64>().ok());
    let points = points.filter(|p| *p > 0.0 && *p < 100.0);
    let points = points.ok_or_else(|| {
        say!(
            "{name}: the data doesn't say what it costs",
            name = said::name("powers/powers", name)
        )
    })?;
    Ok((points * 100.0).round() as i32)
}

pub fn has_levels(data: &Value) -> bool {
    data["levels"] == "True"
}

/// Hundredths of a power point for all levels bought.
pub fn price(power: &AdeptPower) -> Result<i32, Said> {
    Ok(cost(power)?.saturating_mul(power.bought().min(LEVELS.into())))
}

/// Each with its cost filled in, for the player to see.
pub fn priced(power: &AdeptPower) -> Result<AdeptPower, Said> {
    Ok(AdeptPower {
        cost: cost(power)?,
        ..power.clone()
    })
}

/// What can't be: a missing choice, a level too many, or a power that is there twice.
pub fn problems(powers: &[AdeptPower]) -> Vec<Said> {
    let mut out = vec![];
    for (i, power) in powers.iter().enumerate() {
        let (key, name) = (power.key(), power.said());
        let Some(data) = &power.data else {
            out.push(say!("{name}: the game data doesn't have it", name));
            continue;
        };
        let known = match rules_of(data, &power.name) {
            Ok(known) => known,
            Err(e) => {
                out.push(e);
                continue;
            }
        };
        if let Some(pick) = known.pick {
            let listed = pick.options.is_empty() || pick.options.contains(&power.choice);
            if power.choice.is_empty() || !listed {
                out.push(say!("{name}: choose what it is for", name = &name));
            }
        }
        let most = match has_levels(data) {
            true => known.highest_rating.unwrap_or(LEVELS),
            false => 1,
        };
        if power.rating > most {
            out.push(say!("{name} has {most} levels at most", name = &name, most));
        }
        if powers[..i].iter().any(|p| p.key() == key) {
            out.push(say!("{name} is there twice", name));
        }
        out.extend(cost(power).err());
    }
    out
}

/// The powers a character has, from whatever source, as items that do something.
pub fn as_items(base: &CharacterBase) -> Vec<OwnedItem> {
    let mut out: Vec<OwnedItem> = vec![];
    if !has_powers(base.magic_tradition) {
        return out;
    }
    for p in &base.adept_powers {
        let Some(data) = &p.data else { continue };
        let levels = i32::from(p.rating.clamp(1, LEVELS));
        add(&mut out, &p.id, &p.name, &p.choice, levels, data);
    }
    let awake = base
        .items
        .iter()
        .flat_map(with_parts)
        .filter(|i| foci::is_awake(i));
    for item in awake {
        // What can't be read is among the problems.
        let mut given = foci::held(item).unwrap_or_default();
        given.extend(mentors::gifts(item, base.magic_tradition).unwrap_or_default());
        for (g, levels) in given {
            add(&mut out, &item.id, &g.name, &g.choice, levels, &g.data);
        }
    }
    out
}

fn with_parts(item: &OwnedItem) -> Vec<&OwnedItem> {
    let parts = item.children.iter().flat_map(with_parts);
    std::iter::once(item).chain(parts).collect()
}

/// A power that comes from something else: a focus or a mentor spirit. The shop fills it in.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Given {
    pub name: String,
    #[serde(default)]
    pub choice: String,
    pub data: Value,
}

pub fn given(item: &OwnedItem) -> Result<Vec<Given>, Said> {
    let given = item.data.get("given");
    given
        .map_or(Ok(vec![]), Vec::<Given>::deserialize)
        .map_err(|e| {
            say!(
                "{name}: the powers it gives can't be read: {problem}",
                name = said::name(&item.kind, &item.name),
                problem = e.to_string()
            )
        })
}

/// One power as the character has it now.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Power {
    /// Of the power that was bought, or of what gives it.
    pub id: String,
    pub name: String,
    pub level: i32,
    /// It has levels at all.
    pub levels: bool,
    /// Hundredths of a power point for all levels that were bought.
    pub cost: i32,
    /// Dice to roll when it is used.
    pub roll: Option<i32>,
    /// Drain when it ends.
    pub drain: i32,
    /// Initiative while it lasts.
    pub initiative: i32,
    /// How it is used, such as "Minor Action".
    pub activation: String,
}

/// `focus`: dice that a focus adds to tests with Magic.
pub fn of(base: &CharacterBase, magic: i32, focus: i32) -> Vec<Sr6Power> {
    let one = |item: OwnedItem| {
        // What can't be read is among the problems.
        let magical = rules(Some(&item.data), &item.name).unwrap_or_default();
        let own = base.adept_powers.iter().find(|p| p.key() == item.name);
        Sr6Power {
            level: item.rating,
            levels: has_levels(&item.data),
            cost: own.and_then(|p| price(p).ok()).unwrap_or(0),
            roll: magical.rolled.then_some(magic + item.rating + focus),
            drain: magical.drain_per_level.saturating_mul(item.rating),
            initiative: magical.initiative_per_level.saturating_mul(item.rating),
            activation: item.data["activation"].as_str().unwrap_or("").to_string(),
            id: item.id,
            name: item.name,
        }
    };
    as_items(base).into_iter().map(one).collect()
}

/// Power points in hundredths. Adepts have as many as Magic. Mystic adepts set some of the Magic
/// they start with aside for them, and lose one with each point of Magic (p. 66, 156, 158). Adepts
/// made with character points can start with fewer.
pub fn points(base: &CharacterBase) -> Points {
    let lost = i32::from(base.essence().magic_loss);
    let own = match base.magic_tradition {
        Some(MagicTradition::MysticAdept) => base.purchases.power_points.unwrap_or(0).into(),
        _ => base.attributes.magic.map_or(0, i32::from) - powers_not_bought(base),
    };
    let own = match base.magic_tradition {
        // Half a point for each point of Magic set aside or gained since, and so half a point goes
        // with each that is lost (Companion p. 148).
        Some(MagicTradition::AlternateMystic) => {
            let share = i32::from(base.purchases.power_points.unwrap_or(0));
            50 * (share + magic_gained(base) - lost)
        }
        _ => 100 * (own - lost),
    };
    // Taken instead of a metamagic (p. 168).
    let taught = grades::count(base, |r| r.power_points > 0);
    let used = base.adept_powers.iter();
    Points {
        used: used
            .map(|p| price(p).unwrap_or(0))
            .fold(0, i32::saturating_add),
        available: own.max(0) + taught * 100,
    }
}

/// With power points that were spent but aren't there.
pub fn all_problems(base: &CharacterBase) -> Vec<Said> {
    if !has_powers(base.magic_tradition) {
        return match base.adept_powers.is_empty() {
            true => vec![],
            false => vec![say!("Only adepts and mystic adepts have adept powers")],
        };
    }
    let mut out = problems(&base.adept_powers);
    for power in &base.adept_powers {
        let rules = power
            .data
            .as_ref()
            .and_then(|d| rules_of(d, &power.name).ok());
        let of_skill = rules
            .and_then(|r| r.pick)
            .is_some_and(|p| !p.skills_of.is_empty());
        let known = base
            .skills
            .iter()
            .any(|s| s.name == power.choice && s.rating > 0);
        if of_skill && !known && !power.choice.is_empty() {
            out.push(say!(
                "{name} needs a rank in that skill",
                name = power.said()
            ));
        }
    }
    let points = points(base);
    if points.is_over() {
        let shown = |hundredths: i32| f64::from(hundredths) / 100.0;
        let (used, available) = (shown(points.used), shown(points.available));
        out.push(say!(
            "Powers cost {used} power points, of {available}",
            used,
            available
        ));
    }
    out
}

/// Levels of one power add up; one without levels isn't had twice.
fn add(all: &mut Vec<OwnedItem>, id: &str, name: &str, choice: &str, levels: i32, data: &Value) {
    let label = power_key(name, choice);
    if let Some(own) = all.iter_mut().find(|p| p.name == label) {
        if has_levels(data) {
            own.rating += levels;
        }
        return;
    }
    all.push(OwnedItem {
        id: id.to_string(),
        kind: POWER.to_string(),
        name: label,
        rating: levels,
        choice: choice.to_string(),
        data: data.clone(),
        ..Default::default()
    });
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::grades::tests::lesson;
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::engine::sr6::Traits;
    use crate::model::{edition::Edition, priority::PriorityLevel, rule_table::Rule};
    use crate::rules::sr6_creation::tests::blank;
    use crate::rules::{sr6::SR6Rules, traits::CharacterRules};
    use serde_json::json;

    pub(crate) fn power(name: &str, levels: u8, choice: &str, more: Value) -> AdeptPower {
        let mut data = json!({"name": name, "points": "0.75", "levels": "True"});
        let more = more.as_object().unwrap().clone();
        data.as_object_mut().unwrap().extend(more);
        AdeptPower {
            rating: levels,
            choice: choice.to_string(),
            ..AdeptPower::new(format!("id {name}{choice}"), data).unwrap()
        }
    }

    #[test]
    fn a_price_can_depend_on_the_skill() {
        assert_eq!(price(&power("Hop", 3, "", json!({}))), Ok(225));
        let knack = json!({"magic": {"skillsAtPoints": ["Biting"], "pointsOtherwise": 20}});
        assert_eq!(price(&power("Knack", 2, "Biting", knack.clone())), Ok(150));
        assert_eq!(price(&power("Knack", 2, "Singing", knack.clone())), Ok(40));
        assert!(price(&power("Knack", 2, "", knack)).is_err());
        assert!(price(&power("Odd", 1, "", json!({"points": null}))).is_err());
        let gift = AdeptPower {
            granted: true,
            ..power("Hop", 3, "", json!({}))
        };
        assert_eq!(price(&gift), Ok(0));
    }

    #[test]
    fn finds_what_can_not_be() {
        let pick = json!({"rules": {"pick": {"options": ["Nose"]}, "highestRating": 2}});
        let good = power("Itch", 2, "Nose", pick.clone());
        assert!(problems(std::slice::from_ref(&good)).is_empty());
        assert_eq!(problems(&[good.clone(), good]).len(), 1);
        assert_eq!(problems(&[power("Itch", 1, "Ear", pick.clone())]).len(), 1);
        assert_eq!(problems(&[power("Itch", 3, "Nose", pick)]).len(), 1);
        assert_eq!(
            problems(&[power("Hum", 2, "", json!({"levels": "False"}))]).len(),
            1
        );
    }

    #[test]
    fn powers_change_the_sheet_of_adepts() {
        let mut c = base(Edition::SR6);
        let quick = json!({"effects": {"initiativeDice": 1, "attributes": {"reaction": 1},
            "alone": true, "perRating": true}});
        c.adept_powers = vec![power("Hop", 2, "", quick)];
        let plain = SR6Rules.apply_improvements(&c, &[]);
        assert_eq!(plain.initiative_dice, 1);
        c.magic_tradition = Some(MagicTradition::Adept);
        let now = SR6Rules.apply_improvements(&c, &[]);
        assert_eq!(now.initiative_dice, 3);
        assert_eq!(now.initiative, plain.initiative + 2);
    }

    #[test]
    fn swc_p148_another_kind_of_mystic_adept() {
        use crate::engine::sr6::skill_blocked;
        use crate::rules::sr6_start::Start;
        let mut d = blank();
        d.priority_selection.as_mut().unwrap().magic_or_resonance = PriorityLevel::C;
        d.magic_tradition = Some(MagicTradition::AlternateMystic);
        // Without the rule nobody can be one.
        let start = Start::of(&d).unwrap();
        assert!(start.talent.is_none());
        assert!(start.problems.iter().any(|p| p.0 == "magic_tradition"));

        let build = d.build.as_mut().unwrap();
        build.house.rules.insert(Rule::AlternateMystics, 1);
        let usual = build.sr6.as_mut().unwrap();
        for talent in usual.talents.get_mut(&PriorityLevel::C).unwrap() {
            talent.tradition = MagicTradition::MysticAdept;
            talent.rating = 4;
        }
        d.attributes.magic = Some(4);
        d.purchases.power_points = Some(2);
        let start = Start::of(&d).unwrap();
        assert_eq!((start.talent, start.most_for_powers), (Some(4), 4));
        assert_eq!(start.learning.free, 4);
        assert_eq!(points(&d.as_base()).available, 100);
        // Raised with adjustment points, with karma, or in play.
        d.attributes.magic = Some(7);
        assert_eq!(points(&d.as_base()).available, 250);
        assert_eq!(Start::of(&d).unwrap().learning.free, 4);
        let mut c = d.as_base();
        c.items.push(crate::model::items::OwnedItem {
            kind: "cyberware/cyberwares".to_string(),
            data: json!({"ess": 1.0}),
            ..Default::default()
        });
        assert_eq!(points(&c).available, 200);

        let traits = Traits::of(&[]);
        let blocked = |skill| skill_blocked(d.magic_tradition, &traits, skill, "MAG").is_some();
        assert_eq!(
            ["Sorcery", "Conjuring", "Enchanting"].map(blocked),
            [false, true, true]
        );
        assert!(!super::super::spells::enchants(d.magic_tradition));
        assert!(!super::super::spirits::summons(d.magic_tradition));
    }

    #[test]
    fn power_points_go_with_magic() {
        let mut c = base(Edition::SR6);
        (c.attributes.magic, c.attributes.essence) = (Some(5), 600);
        c.adept_powers = vec![power("Hop", 3, "", json!({}))];
        assert_eq!(all_problems(&c).len(), 1);
        assert!(as_items(&c).is_empty());
        c.magic_tradition = Some(MagicTradition::Adept);
        let of = |c: &CharacterBase| (points(c).used, points(c).available);
        assert_eq!(of(&c), (225, 500));
        c.essence_hole = 120;
        assert_eq!(of(&c), (225, 300));
        // A mystic adept has those set aside for it.
        c.magic_tradition = Some(MagicTradition::MysticAdept);
        c.purchases.power_points = Some(4);
        assert_eq!(of(&c), (225, 200));
        assert_eq!(all_problems(&c), ["Powers cost 2.25 power points, of 2"]);
        c.purchases.initiations = vec![Default::default()];
        c.items = vec![lesson("More", json!({"magic": {"powerPoints": 1}}))];
        assert_eq!(of(&c), (225, 300));
    }

    #[test]
    fn a_power_that_is_used_says_what_to_roll() {
        let mut c = base(Edition::SR6);
        c.magic_tradition = Some(MagicTradition::Adept);
        let burst = json!({"magic": {"rolled": true, "drainPerLevel": 2, "initiativePerLevel": 3}});
        c.adept_powers = vec![power("Burst", 2, "Nose", burst)];
        let now = &of(&c, 4, 0)[0];
        assert_eq!((now.name.as_str(), now.cost), ("Burst (Nose)", 150));
        assert_eq!((now.roll, now.drain, now.initiative), (Some(6), 4, 6));
    }
}
