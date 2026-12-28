//! Characters that become something else: critters that mutate, SR4's cyberzombies, and those a
//! spirit possesses.

use super::effects::{Effect, EffectKind};
use super::{critter::POWER, sheet::CODES};
use crate::model::{
    attributes::{Attributes, RacialLimits},
    character::CharacterBase,
    edition::Edition,
    items::{OwnedItem, find},
    magic::MagicTradition,
    qualities::{Quality, QualityType},
    said::{Said, name},
};
use crate::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};
use crate::say;

const MUTANT: &str = "Mutant Critters";
pub const ZOMBIE: &str = "Cyberzombie";
/// The implant without which nobody becomes one.
pub const STIMULATOR: &str = "Invoked Memory Stimulator";
pub const NORMAL_WEAPONS: &str = "Normal Weapons";

// -- Mutant critters (SR4) --

fn mutant_points(q: &Quality) -> i32 {
    let counts = !q.free && q.data.as_ref().is_some_and(|d| d["mutant"] == "yes");
    if !counts {
        return 0;
    }
    let rating = |n: &i32| q.name.contains(&format!("Rating {n}"));
    let points = (1..=4).find(rating).unwrap_or(1);
    match q.quality_type {
        QualityType::Positive => points,
        QualityType::Negative => -points,
    }
}

/// What a mutant critter was changed by at creation costs it Essence and Intuition, once.
pub fn mutate(base: &mut CharacterBase) {
    let points = skill_points(base);
    let Some(limits) = &mut base.racial_limits else {
        return;
    };
    let Some(critter) = &mut limits.critter else {
        return;
    };
    let Some(skills) = critter.mutates_from.take() else {
        return;
    };
    let a = &base.attributes;
    let more = |value: u8, least: u8| i32::from(value) - i32::from(least);
    let least = |range: Option<(u8, u8)>| range.map_or(0, |r| r.0);
    let attributes = more(a.body, limits.body.0)
        + more(a.agility, limits.agility.0)
        + more(a.reaction, limits.reaction.0)
        + more(a.strength, limits.strength.0)
        + more(a.charisma, limits.charisma.0)
        + more(a.intuition, limits.intuition.0)
        + more(a.logic, limits.logic.0)
        + more(a.willpower, limits.willpower.0)
        + more(a.edge, limits.edge.0)
        + more(a.magic.unwrap_or(0), least(critter.magic))
        + more(a.resonance.unwrap_or(0), least(critter.resonance));
    let half = |n: i32| (n.max(0) + 1) / 2;
    let trained = points - i32::from(skills);
    let qualities: i32 = base.qualities.iter().map(mutant_points).sum();
    let most = (base.attributes.essence / 100 - 1).max(0);
    let lost = (half(attributes) + half(trained) + qualities.max(0)).min(most);
    critter.intuition_lost = half(lost).min(more(a.intuition, 1)).max(0) as u8;
    base.attributes.essence -= lost * 100;
}

/// Every rating, with those of groups counted for each skill in them.
pub fn skill_points(base: &CharacterBase) -> i32 {
    let skills = base.skills.iter().map(|s| i32::from(s.rating));
    let groups = base.skill_groups.iter();
    let groups = groups.map(|g| i32::from(g.rating) * g.skills.len() as i32);
    skills.chain(groups).sum()
}

// -- Cyberzombies (SR4) --

pub fn is_zombie(base: &CharacterBase) -> bool {
    let limits = base.racial_limits.as_ref();
    base.edition == Edition::SR4 && limits.is_some_and(|l| l.category == ZOMBIE)
}

/// Why this character can't become one.
pub fn zombie_problem(base: &CharacterBase) -> Option<Said> {
    if base.edition != Edition::SR4 {
        return Some(say!("Only SR4 characters can become cyberzombies"));
    }
    if is_zombie(base) {
        return Some(say!("The character is a cyberzombie already"));
    }
    if base.essence().essence.0 >= 0 {
        return Some(say!("A cyberzombie needs an Essence below 0"));
    }
    if !base.items.iter().any(|i| i.name == STIMULATOR) {
        return Some(say!(
            "A cyberzombie needs the implant {name}",
            name = name("cyberware/cyberwares", STIMULATOR)
        ));
    }
    None
}

pub(super) fn effects(base: &CharacterBase) -> Vec<Effect> {
    let limits = base.racial_limits.as_ref();
    let lost = limits
        .and_then(|l| l.critter.as_ref())
        .map_or(0, |c| c.intuition_lost);
    let mut out = zombie_effects(base);
    if lost > 0 {
        out.push(Effect {
            source: "Mutation".to_string(),
            ..Effect::new(EffectKind::Attribute, "INT", -f64::from(lost))
        });
    }
    out
}

/// Every attribute can be raised further, by a point for each that Essence is below 0.
fn zombie_effects(base: &CharacterBase) -> Vec<Effect> {
    if !is_zombie(base) {
        return vec![];
    }
    let below = (-base.essence().essence.0).max(0);
    let more = f64::from((below + 99) / 100);
    let codes = CODES.iter().filter(|c| **c != "EDG");
    let raised = codes.map(|code| Effect {
        max: more,
        source: ZOMBIE.to_string(),
        ..Effect::new(EffectKind::Attribute, *code, 0.0)
    });
    let powers = Effect {
        source: ZOMBIE.to_string(),
        ..Effect::new(EffectKind::EnableFeature, "critter", 0.0)
    };
    raised.chain([powers]).collect()
}

/// It loses Resonance, and its Magic becomes 1, which only initiation raises. `items` came with the change.
pub fn become_zombie(base: &mut CharacterBase, items: &[OwnedItem]) -> Result<(), Said> {
    if let Some(problem) = zombie_problem(base) {
        return Err(problem);
    }
    own_limits(base)?.category = ZOMBIE.to_string();
    base.attributes.resonance = None;
    base.attributes.magic = Some(1);
    if base.magic_tradition == Some(MagicTradition::Technomancer) {
        base.magic_tradition = None;
    }
    base.items.extend_from_slice(items);
    Ok(())
}

/// Written down, for a character that uses those of its metatype.
fn own_limits(base: &mut CharacterBase) -> Result<&mut RacialLimits, Said> {
    if base.racial_limits.is_none() {
        let rules: &dyn CharacterRules = match base.edition {
            Edition::SR4 => &SR4Rules,
            _ => &SR5Rules,
        };
        base.racial_limits = rules.racial_limits(&base.metatype);
    }
    let unknown = || {
        say!(
            "Nothing is known about {name}",
            name = name("metatypes/metatypes", base.metatype.to_string())
        )
    };
    base.racial_limits.as_mut().ok_or_else(unknown)
}

// -- Possession --

/// A spirit in someone else's body, as a new character. `immunity` is the power it needs then.
/// SR4 adds the spirit's Magic to the physical attributes of the vessel.
pub fn possess(
    spirit: &CharacterBase,
    vessel: &CharacterBase,
    immunity: OwnedItem,
) -> Result<CharacterBase, Said> {
    if spirit.edition != vessel.edition || spirit.edition == Edition::SR6 {
        return Err(say!("Spirits only possess characters of their own edition"));
    }
    if spirit.id == vessel.id {
        return Err(say!("A spirit can't possess itself"));
    }
    let takes_over = ["Possession", "Inhabitation"];
    if !has_power(spirit, |p| takes_over.contains(&p.name.as_str())) {
        return Err(say!(
            "{name} can't possess anyone",
            name = spirit.name.as_str()
        ));
    }
    let mut out = spirit.clone();
    out.name = format!("{} (Possessed)", vessel.name);
    let mut limits = own_limits(&mut out)?.clone();
    if spirit.edition == Edition::SR4 {
        let magic = spirit.attributes.magic.unwrap_or(0);
        let (own, from) = (&mut out.attributes, &vessel.attributes);
        for (value, body, range) in [
            (&mut own.body, from.body, &mut limits.body),
            (&mut own.agility, from.agility, &mut limits.agility),
            (&mut own.reaction, from.reaction, &mut limits.reaction),
            (&mut own.strength, from.strength, &mut limits.strength),
        ] {
            *value = body.saturating_add(magic);
            *range = (range.0.min(*value), *value);
        }
    }
    // It was about the spirit's own body.
    limits.most_initiative = None;
    out.racial_limits = Some(limits);
    if !has_power(spirit, is_immune) {
        out.items.push(immunity);
    }
    let taken = vessel.items.iter().filter(|i| !of_the_mind(i));
    for item in taken {
        // Both can have got something under the same id, as with what comes with a metatype.
        let mut item = item.clone();
        if find(&spirit.items, &item.id).is_some() {
            item.id = format!("vessel:{}", item.id);
        }
        out.items.push(item);
    }
    out.weapons.extend(vessel.weapons.iter().cloned());
    out.armor.extend(vessel.armor.iter().cloned());
    out.gear.extend(vessel.gear.iter().cloned());
    out.vehicles.extend(vessel.vehicles.iter().cloned());
    out.augmentations
        .extend(vessel.augmentations.iter().cloned());
    Ok(out)
}

pub fn is_immune(power: &OwnedItem) -> bool {
    power.name == "Immunity" && power.choice == NORMAL_WEAPONS
}

fn has_power(base: &CharacterBase, which: impl Fn(&OwnedItem) -> bool) -> bool {
    base.items.iter().any(|i| i.kind == POWER && which(i))
}

/// What stays with the vessel's own mind: powers, spirits and what else isn't a thing.
fn of_the_mind(item: &OwnedItem) -> bool {
    let things = [
        "armor",
        "bioware",
        "cyberware",
        "drugs",
        "gear",
        "lifestyles",
        "vehicles",
        "weapons",
    ];
    !things.contains(&item.file())
}

/// An ordinary animal that mutated: everything can rise by half.
pub fn make_mutant(limits: &mut RacialLimits, now: &Attributes) {
    limits.category = MUTANT.to_string();
    limits.most_initiative = None;
    let half_more = |v: u8| v.saturating_add(v.div_ceil(2));
    for (value, range) in [
        (now.body, &mut limits.body),
        (now.agility, &mut limits.agility),
        (now.reaction, &mut limits.reaction),
        (now.strength, &mut limits.strength),
        (now.charisma, &mut limits.charisma),
        (now.intuition, &mut limits.intuition),
        (now.logic, &mut limits.logic),
        (now.willpower, &mut limits.willpower),
        (now.edge, &mut limits.edge),
    ] {
        *range = (value, half_more(value).max(1));
    }
}

/// So that a mutant's own skills aren't counted as new.
pub fn starts_mutating(limits: &mut RacialLimits, points: i32) {
    if limits.category == MUTANT
        && let Some(critter) = &mut limits.critter
    {
        critter.mutates_from = Some(points.clamp(0, u16::MAX.into()) as u16);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::learning;
    use crate::engine::sheet::{self, tests::base};
    use crate::ledger::events::LedgerEvent;
    use crate::model::{critter::Critter, skills::Skill};
    use serde_json::json;

    fn limits(base: &CharacterBase) -> crate::model::attributes::RacialLimits {
        SR4Rules.racial_limits(&base.metatype).unwrap()
    }

    fn item(kind: &str, name: &str, choice: &str) -> OwnedItem {
        OwnedItem {
            id: name.to_lowercase(),
            kind: kind.to_string(),
            name: name.to_string(),
            choice: choice.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn a_mutant_pays_with_essence_and_intuition_once() {
        let mut c = base(Edition::SR4);
        let mut own = limits(&c);
        c.attributes.essence = 600;
        (own.body.0, own.intuition.0) = (c.attributes.body, 4);
        c.attributes.body += 3;
        c.attributes.intuition = 4;
        for (value, range) in [
            (c.attributes.agility, &mut own.agility),
            (c.attributes.reaction, &mut own.reaction),
            (c.attributes.strength, &mut own.strength),
            (c.attributes.charisma, &mut own.charisma),
            (c.attributes.logic, &mut own.logic),
            (c.attributes.willpower, &mut own.willpower),
            (c.attributes.edge, &mut own.edge),
        ] {
            range.0 = value;
        }
        own.critter = Some(Critter::default());
        own.category = MUTANT.to_string();
        starts_mutating(&mut own, 4);
        c.racial_limits = Some(own);
        c.attributes.magic = None;
        c.skills = vec![Skill {
            rating: 5,
            ..Default::default()
        }];
        let quality = |name: &str, quality_type| Quality {
            name: name.to_string(),
            quality_type,
            data: Some(json!({"mutant": "yes"})),
            ..Default::default()
        };
        c.qualities = vec![
            quality("Fur (Rating 3)", QualityType::Positive),
            quality("Smelly", QualityType::Negative),
        ];
        // 2 for three points of Body, 1 for the skill, 2 for the qualities.
        mutate(&mut c);
        assert_eq!((c.attributes.essence, c.attributes.intuition), (100, 4));
        let sheet = SR4Rules.apply_improvements(&c, &[]);
        assert_eq!(sheet.computed_attributes.intuition, 1);
        mutate(&mut c);
        assert_eq!(c.attributes.essence, 100);
    }

    #[test]
    fn an_animal_can_mutate() {
        let mut c = base(Edition::SR4);
        (c.attributes.body, c.attributes.logic) = (5, 0);
        let mut own = limits(&c);
        make_mutant(&mut own, &c.attributes);
        assert_eq!((own.body, own.logic), ((5, 8), (0, 1)));
        assert_eq!(own.category, MUTANT);
    }

    #[test]
    fn a_cyberzombie_has_no_essence_left() {
        let mut c = base(Edition::SR4);
        c.attributes.essence = 600;
        c.attributes.resonance = Some(4);
        assert!(become_zombie(&mut c, &[]).is_err());
        let mut arm = item("cyberware/cyberwares", STIMULATOR, "");
        arm.data = json!({"ess": "7.5"});
        c.items.push(arm);
        assert_eq!(c.essence().essence.0, -150);
        let before = sheet::compute(&c, c.racial_limits.as_ref());
        let dual = item(POWER, "Dual Natured", "");
        become_zombie(&mut c, &[dual]).unwrap();
        assert!(become_zombie(&mut c, &[]).is_err());
        assert_eq!(
            (c.attributes.magic, c.attributes.resonance),
            (Some(1), None)
        );
        let now = SR4Rules.apply_improvements(&c, &[]);
        assert_eq!(now.computed_attributes.magic, Some(1));
        // The limits rise, not the attributes.
        assert_eq!(now.computed_attributes.body, before.attributes.body);
        let raised = now
            .effects
            .iter()
            .filter(|e| e.source == ZOMBIE && e.max == 2.0);
        assert_eq!(raised.count(), 8);
        let raise = |attribute: &str, from: u8, karma_cost| LedgerEvent::AttributeImproved {
            attribute: attribute.to_string(),
            from,
            to: from + 1,
            karma_cost,
        };
        let most = c.racial_limits.as_ref().unwrap().body.1;
        c.attributes.body = most;
        let mut now = SR4Rules.apply_improvements(&c, &[]);
        now.learning = learning::of(&now, &[]);
        now.total_karma_earned = 100;
        let price = 5 * (i32::from(most) + 1);
        assert_eq!(learning::check(&now, &raise("body", most, price)), Ok(()));
        let refused = learning::check(&now, &raise("magic", 1, 10)).unwrap_err();
        assert!(refused.contains('1'), "{refused}");
    }

    #[test]
    fn a_spirit_takes_over_a_body() {
        let mut spirit = base(Edition::SR4);
        (spirit.id, spirit.attributes.magic) = ("s".to_string(), Some(5));
        spirit.attributes.logic = 6;
        let mut own = limits(&spirit);
        own.critter = Some(Critter::default());
        spirit.racial_limits = Some(own);
        let mut vessel = base(Edition::SR4);
        (vessel.id, vessel.name) = ("v".to_string(), "Bob".to_string());
        (vessel.attributes.body, vessel.attributes.logic) = (4, 2);
        vessel.items = vec![item("armor/armors", "Coat", ""), item(POWER, "Fear", "")];
        let immunity = || item(POWER, "Immunity", NORMAL_WEAPONS);
        assert!(possess(&spirit, &vessel, immunity()).is_err());
        spirit.items = vec![item(POWER, "Possession", "")];
        let both = possess(&spirit, &vessel, immunity()).unwrap();
        assert_eq!(both.name, "Bob (Possessed)");
        assert_eq!((both.attributes.body, both.attributes.logic), (9, 6));
        let names: Vec<&str> = both.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["Possession", "Immunity", "Coat"]);
        assert!(possess(&spirit, &spirit, immunity()).is_err());
        vessel.edition = Edition::SR5;
        assert!(possess(&spirit, &vessel, immunity()).is_err());
    }
}
