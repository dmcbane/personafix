//! SR6: what a character's attributes, skills and qualities come to. Page numbers are those of the
//! core rulebook.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::pools::{Pool, Pools, SkillFacts, SkillPool};
use super::sr6_arts::{self, Sr6Arts, infected};
use super::sr6_change::{self, Sr6Change};
use super::sr6_edge::{self, Sr6Edge};
use super::sr6_fighting::{self, Sr6CheaperEdge};
use super::sr6_gear::{
    arms::{self, Sr6Weapon, User},
    bonuses::Bonuses,
    close::{self, Sr6Grapple, Sr6Healing},
    data::without_rules,
    drugs,
    limbs::{self, Sr6Limb},
    rides::{self, Sr6Vehicle},
};
use super::sr6_magic::{self, Sr6Magic};
use super::sr6_matrix::Sr6Matrix;
use super::sr6_traits::{
    self,
    play::{self, Sr6Play},
};
use crate::model::said::{Said, k};
use crate::model::{
    attributes::{Attributes, RacialLimits},
    character::{CharacterBase, ComputedCharacter},
    magic::MagicTradition,
    qualities::{GRANTED, Quality},
    rule_table::Rule,
    skills::{KnowledgeSkill, Skill},
    sr6::{Sr6Effects, effects},
};
use crate::rules::{sr6_creation::KNOWLEDGE, sr6_life_path};
use crate::say;

pub const LANGUAGE: &str = "Language";
/// Levels of a language: known, specialist, expert.
pub const LANGUAGE_LEVELS: u8 = 3;
pub const SPECIALIZED: u8 = 2;
pub const EXPERT: u8 = 3;

/// Physical and mental attributes: field, code and name.
pub const ATTRIBUTES: [(&str, &str, &str); 8] = [
    ("body", "BOD", k("Body")),
    ("agility", "AGI", k("Agility")),
    ("reaction", "REA", k("Reaction")),
    ("strength", "STR", k("Strength")),
    ("willpower", "WIL", k("Willpower")),
    ("logic", "LOG", k("Logic")),
    ("intuition", "INT", k("Intuition")),
    ("charisma", "CHA", k("Charisma")),
];
pub const SPECIAL: [(&str, &str, &str); 3] = [
    ("edge", "EDG", k("Edge")),
    ("magic", "MAG", k("Magic")),
    ("resonance", "RES", k("Resonance")),
];

/// Numbers that only SR6 has.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Sheet {
    /// With the armor that is worn.
    pub defense_rating: i32,
    /// At close range; there is none further away.
    pub unarmed_attack_rating: i32,
    /// None: nothing that is worn says what others think of it.
    #[serde(default)]
    pub social_rating: Option<i32>,
    pub major_actions: i32,
    pub minor_actions: i32,
    pub lift_kg: i32,
    pub lift_overhead_kg: i32,
    /// Which count for tests that use only that limb is for the players to say.
    #[serde(default)]
    pub limbs: Vec<Sr6Limb>,
    /// Filled in with the pools, which they need.
    #[serde(default)]
    pub weapons: Vec<Sr6Weapon>,
    /// None: no hands to hold anyone with.
    #[serde(default)]
    pub grapple: Option<Sr6Grapple>,
    #[serde(default)]
    pub healing: Sr6Healing,
    #[serde(default)]
    pub vehicles: Vec<Sr6Vehicle>,
    #[serde(default)]
    pub matrix: Sr6Matrix,
    /// None: not Awakened.
    #[serde(default)]
    pub magic: Option<Sr6Magic>,
    #[serde(default)]
    pub arts: Sr6Arts,
    /// An optional rule: a box of Physical damage becomes Stun for every 8 points of Defense Rating,
    /// or every 4 against blasts (Companion p. 149).
    #[serde(default)]
    pub armor_stuns: bool,
    #[serde(default)]
    pub edge: Sr6Edge,
    /// What optional rules made of the character, and what they could.
    #[serde(default)]
    pub change: Sr6Change,
    pub play: Sr6Play,
    #[serde(default)]
    pub cheaper_edge: Vec<Sr6CheaperEdge>,
}

/// An attribute by its field or code. None: the character has none.
pub fn attribute(a: &Attributes, which: &str) -> Option<u8> {
    match which {
        "body" | "BOD" => Some(a.body),
        "agility" | "AGI" => Some(a.agility),
        "reaction" | "REA" => Some(a.reaction),
        "strength" | "STR" => Some(a.strength),
        "willpower" | "WIL" => Some(a.willpower),
        "logic" | "LOG" => Some(a.logic),
        "intuition" | "INT" => Some(a.intuition),
        "charisma" | "CHA" => Some(a.charisma),
        "edge" | "EDG" => Some(a.edge),
        "magic" | "MAG" => a.magic,
        "resonance" | "RES" => a.resonance,
        _ => None,
    }
}

/// Lowest and highest natural rating. Magic and Resonance go to 6 for everyone (p. 65).
pub fn range(limits: &RacialLimits, field: &str) -> (u8, u8) {
    match field {
        "body" => limits.body,
        "agility" => limits.agility,
        "reaction" => limits.reaction,
        "strength" => limits.strength,
        "willpower" => limits.willpower,
        "logic" => limits.logic,
        "intuition" => limits.intuition,
        "charisma" => limits.charisma,
        "edge" => limits.edge,
        _ => (0, 6),
    }
}

/// What all of a character's qualities do.
pub struct Traits {
    all: Vec<(String, Sr6Effects)>,
    /// Highest ratings of the Infected, by metatype.
    infected: Option<Quality>,
    /// Effects that couldn't be read.
    pub problems: Vec<Said>,
}

impl Traits {
    pub fn of(qualities: &[Quality]) -> Self {
        let mut traits = Traits {
            all: vec![],
            infected: infected::of(qualities).map(|i| i.quality.clone()),
            problems: vec![],
        };
        let species = format!("{GRANTED}metatype:");
        for q in qualities {
            match effects(q) {
                Ok(mut e) => {
                    // The printed limits of a species count its own traits already.
                    if q.id.starts_with(&species) {
                        e.maxima.clear();
                        e.attribute_maximum = 0;
                    }
                    traits.all.push((q.choice.to_lowercase(), e));
                }
                Err(problem) => traits.problems.push(problem),
            }
        }
        traits
    }

    fn chosen<'a>(&'a self, names: &[&str]) -> impl Iterator<Item = &'a Sr6Effects> {
        let names: Vec<String> = names.iter().map(|n| n.to_lowercase()).collect();
        let mine = self.all.iter().filter(move |(c, _)| names.contains(c));
        mine.map(|(_, e)| e)
    }

    fn all(&self) -> impl Iterator<Item = &Sr6Effects> {
        self.all.iter().map(|(_, e)| e)
    }

    pub fn skill_maximum(&self, skill: &str, usual: i32) -> i32 {
        usual + self.chosen(&[skill]).map(|e| e.skill_maximum).sum::<i32>()
    }

    pub fn forbids(&self, skill: &str) -> bool {
        self.chosen(&[skill]).any(|e| e.no_ranks)
    }

    pub fn physical_boxes(&self) -> i32 {
        self.all().map(|e| e.physical_boxes).sum()
    }

    pub fn defense_rating(&self) -> i32 {
        self.all().map(|e| e.defense_rating).sum()
    }

    /// Nuyen for each karma (p. 66).
    pub fn nuyen_per_karma(&self) -> i64 {
        let better = self.all().map(|e| e.nuyen_per_karma).max();
        better.filter(|n| *n > 0).unwrap_or(2_000)
    }

    /// How many attributes, and skills, can start at their highest (p. 64-65).
    pub fn at_maximum(&self) -> (usize, usize) {
        // One that forbids it wins over one that allows more.
        let number = |all: Vec<usize>| match all.contains(&0) {
            true => 0,
            false => all.into_iter().max().unwrap_or(1),
        };
        let attributes = self.all().filter_map(|e| e.attributes_at_maximum);
        let skills = self.all().filter_map(|e| e.skills_at_maximum);
        (number(attributes.collect()), number(skills.collect()))
    }

    /// Lowest and highest natural rating of an attribute, by its field.
    pub fn attribute_range(&self, limits: &RacialLimits, field: &str) -> (i32, i32) {
        let (least, most) = range(limits, field);
        let changed = self.infected.as_ref().and_then(infected::read);
        let changed = changed.and_then(|i| i.maximum(limits.metatype.name(), field));
        let most = changed.unwrap_or(most.into());
        let names = ATTRIBUTES.iter().chain(&SPECIAL);
        let names = names.filter(|a| a.0 == field).flat_map(|a| [a.0, a.1, a.2]);
        let names: Vec<&str> = names.collect();
        let chosen: i32 = self.chosen(&names).map(|e| e.attribute_maximum).sum();
        let own = self.all().filter_map(|e| e.maxima.get(field));
        // p. 76: a quality can't take it below 2.
        let now = (most + chosen + own.sum::<i32>()).max(most.min(2));
        (i32::from(least).min(now), now)
    }

    /// Hundredths of Essence that are gone, from what the augmentations cost.
    pub fn essence_loss(&self, full: i32, ware: i32) -> i32 {
        let times = self.all().filter_map(|e| e.essence_times).max();
        let mut lost = ware.saturating_mul(times.unwrap_or(1).clamp(1, 10));
        let mut free: Vec<&Sr6Effects> = self.all().filter(|e| e.essence_free > 0).collect();
        free.sort_by_key(|e| -e.essence_at_most);
        for e in free {
            // What was lost before it could be had stays lost.
            let before = lost.min((full - e.essence_at_most).max(0));
            lost = before.max(lost - e.essence_free);
        }
        lost
    }

    pub fn small_monitor(&self) -> bool {
        self.all().any(|e| e.small_monitor)
    }

    pub fn loyalty_maximum(&self) -> Option<u8> {
        self.all().filter_map(|e| e.loyalty_maximum).min()
    }

    /// Karma for a new language and for each further level, and how many levels there are.
    pub fn languages(&self) -> ((i32, i32), u8) {
        let price = self.all().filter_map(|e| e.language_karma).min();
        let levels = self.all().filter_map(|e| e.language_levels).max();
        // For everyone, however they were created (Companion p. 31).
        let usual = (KNOWLEDGE, 2);
        (price.unwrap_or(usual), levels.unwrap_or(LANGUAGE_LEVELS))
    }
}

/// Adjustment points raise Edge, Magic and Resonance, and what the metatype can have above 6
/// (p. 64). Qualities that raise a limit don't count.
pub fn adjustable(limits: &RacialLimits, field: &str) -> bool {
    SPECIAL.iter().any(|s| s.0 == field) || range(limits, field).1 > 6
}

/// Why a character can't learn a skill. None: it can.
pub fn skill_blocked(
    tradition: Option<MagicTradition>,
    traits: &Traits,
    name: &str,
    attribute: &str,
) -> Option<Said> {
    use MagicTradition::*;
    if traits.forbids(name) {
        return Some(say!("a quality rules it out"));
    }
    match (attribute, tradition) {
        ("RES", Some(Technomancer)) => None,
        ("RES", _) => Some(say!("only technomancers can learn it")),
        ("MAG", Some(Magician | MysticAdept)) => None,
        ("MAG", Some(AlternateMystic)) if name == "Sorcery" => None,
        ("MAG", Some(AlternateMystic)) => Some(say!(
            "this kind of mystic adept neither conjures nor enchants"
        )),
        // p. 159
        ("MAG", Some(t)) if t.aspect() == Some(name) => None,
        ("MAG", Some(t)) if t.aspect().is_some() => {
            Some(say!("aspected magicians have only one magical skill"))
        }
        ("MAG", _) => Some(say!("only magicians can learn it")),
        _ => None,
    }
}

/// How a language is spoken, or that the character knows about something (p. 97-99).
pub fn knowledge_level(own: &KnowledgeSkill) -> &'static str {
    match (own.category.as_str(), own.native, own.rating) {
        (_, true, _) => k("native"),
        (LANGUAGE, _, 0 | 1) => k("basic"),
        (LANGUAGE, _, 2) => k("specialist"),
        (LANGUAGE, _, 3) => k("expert"),
        (LANGUAGE, _, _) => k("native"),
        _ => "",
    }
}

fn skill_pool(c: &ComputedCharacter, fact: &SkillFacts, own: Option<&Skill>) -> SkillPool {
    let rating = own.map_or(0, |s| i32::from(s.rating));
    let value = attribute(&c.computed_attributes, &fact.attribute).map(i32::from);
    // The lowest of all limbs counts, unless one does it alone (p. 288).
    let limbs = c.sr6.iter().flat_map(|s| &s.limbs);
    let value = value.map(|own| match fact.attribute.as_str() {
        "AGI" => limbs.map(|l| l.agility).fold(own, i32::min),
        "STR" => limbs.map(|l| l.strength).fold(own, i32::min),
        _ => own,
    });
    let pool = match (value, own) {
        (None, _) => None,
        // One kind of weapon at a time (p. 95).
        (Some(_), Some(s)) if fact.exotic && s.specializations.is_empty() => None,
        (Some(value), _) if rating > 0 => Some(value + rating),
        // p. 92
        (Some(value), _) if fact.defaults => Some(value - 1).filter(|p| *p > 0),
        _ => None,
    };
    SkillPool {
        name: fact.name.clone(),
        attribute: fact.attribute.clone(),
        rating,
        pool,
        specializations: own.map(|s| s.specializations.clone()).unwrap_or_default(),
        ..Default::default()
    }
}

/// Tests made with attributes alone, with their codes.
const TESTS: [(&str, &[&str]); 10] = [
    (k("Defense"), &["REA", "INT"]),
    // p. 108
    (k("Surprise"), &["REA", "INT"]),
    (k("Resist damage"), &["BOD"]),
    // p. 67-68
    (k("Composure"), &["WIL", "CHA"]),
    (k("Judge intentions"), &["WIL", "INT"]),
    (k("Memory"), &["LOG", "INT"]),
    (k("Lift and carry"), &["BOD", "WIL"]),
    // p. 121
    (TOXINS, &["BOD", "WIL"]),
    // p. 120
    (k("Healing: Stun"), &["BOD", "WIL"]),
    (k("Healing: Physical"), &["BOD", "BOD"]),
];
const TOXINS: &str = k("Toxin resistance");

/// The tests that an attribute counts for, by its code.
pub fn tests_with(code: &str) -> impl Iterator<Item = &'static str> {
    let all = TESTS.iter().filter(move |t| t.1.contains(&code));
    all.map(|t| t.0)
}

fn tests(a: &Attributes) -> Vec<Pool> {
    let value = |code: &&str| attribute(a, code).map_or(0, i32::from);
    let test = |(name, codes): &(&str, &[&str])| Pool {
        name: name.to_string(),
        value: codes.iter().map(value).sum(),
        ..Default::default()
    };
    TESTS.iter().map(test).collect()
}

pub fn pools(c: &ComputedCharacter, facts: &[SkillFacts]) -> Pools {
    let own = |name: &str| c.base.skills.iter().find(|s| s.name == name);
    let mut skills: Vec<SkillPool> = facts
        .iter()
        .filter(|f| !f.knowledge)
        .map(|f| skill_pool(c, f, own(&f.name)))
        .collect();
    for s in &c.base.skills {
        if facts.iter().any(|f| f.name == s.name) {
            continue;
        }
        let fact = SkillFacts {
            name: s.name.clone(),
            attribute: s.linked_attribute.clone(),
            exotic: s.exotic,
            ..Default::default()
        };
        skills.push(skill_pool(c, &fact, Some(s)));
    }
    let mut pools = Pools {
        skills,
        limits: vec![],
        tests: tests(&c.computed_attributes),
        // p. 319
        wound_step: 3,
        wound_offset: 0,
        wound_shared: 0,
        sustain: Default::default(),
        load: None,
        look_up: vec![],
    };
    let extras = sr6_traits::extras(&c.base);
    let bonuses = Bonuses::at_table(&c.base).with(&extras);
    bonuses.add_to(&mut pools);
    play::add_to(&bonuses, &mut pools);
    close::rest(&c.base, &mut pools);
    pools
}

/// A sprite that is a character of its own.
fn is_sprite(limits: &RacialLimits) -> bool {
    let critter = limits.critter.as_ref().and_then(|c| c.sr6.as_ref());
    critter.is_some_and(|c| !c.matrix.is_empty())
}

/// Fills in what needs the pools.
pub fn arm(c: &mut ComputedCharacter) {
    let extras = sr6_traits::extras(&c.base);
    let bonuses = Bonuses::at_table(&c.base).with(&extras);
    let mut items = sr6_traits::weapons(&c.base);
    items.extend(c.base.items.iter().cloned());
    let user = User {
        attributes: &c.computed_attributes,
        pools: &c.pools,
        bonuses: &bonuses,
        items: &items,
    };
    let body = c.computed_attributes.body.into();
    let mut notes = vec![];
    let mut play = play::of(&bonuses, &c.pools, body, &mut notes);
    play.states.extend(play::common(
        c.base.rules(),
        body,
        c.computed_attributes.willpower.into(),
    ));
    if infected::lives_on_essence(&c.base) {
        play.states.extend(play::boosts());
    }
    c.drugs = drugs::of(&c.base.items);
    let mut weapons = arms::of(&user, &mut notes);
    weapons.extend(sr6_arts::weapons(&c.base, &user, &mut notes));
    let mut grapple = close::grapple(&user);
    if c.base.racial_limits.as_ref().is_some_and(is_sprite) {
        grapple = None;
        // Without a body there are no fists and no steps.
        weapons.retain(|w| !w.id.is_empty());
        play.paces.clear();
    }
    let vehicles = rides::of(&user, &mut notes);
    c.unapplied.extend(notes);
    let magic = sr6_magic::of(c);
    let arts = sr6_arts::sheet(c);
    if let Some(sheet) = &mut c.sr6 {
        (sheet.weapons, sheet.vehicles) = (weapons, vehicles);
        sheet.play = play;
        sheet.grapple = grapple;
        sheet.healing = close::healing(&c.base, &c.computed_attributes, &c.pools);
        sheet.cheaper_edge = sr6_fighting::cheaper_edge(&c.base.items);
        sheet.magic = magic;
        sheet.arts = arts;
        sheet.edge = sr6_edge::of(&c.base);
        sr6_edge::mark(&c.base, &mut sheet.play.reminders);
        sheet.change = sr6_change::sheet(&c.base);
    }
}

pub fn sheet(
    a: &Attributes,
    traits: &Traits,
    bonuses: &Bonuses,
    armor: i32,
    initiative_dice: u8,
) -> Sr6Sheet {
    let strength = i32::from(a.strength);
    let worn = armor + bonuses.defense_rating();
    // Companion p. 151
    let turn = 5 + i32::from(bonuses.plays(Rule::SixMinorActions));
    Sr6Sheet {
        defense_rating: i32::from(a.body) + traits.defense_rating() + worn,
        unarmed_attack_rating: arms::unarmed_attack_rating(a, bonuses),
        social_rating: None,
        major_actions: 1,
        // p. 40, and no more than 5 at the start of a turn (p. 107)
        minor_actions: (1 + i32::from(initiative_dice) + bonuses.minor_actions()).clamp(0, turn),
        // p. 68
        lift_kg: strength * strength * 10,
        lift_overhead_kg: strength * strength * 5,
        limbs: limbs::of(bonuses),
        weapons: vec![],
        grapple: None,
        healing: Default::default(),
        vehicles: vec![],
        matrix: Default::default(),
        magic: None,
        arts: Default::default(),
        change: Default::default(),
        play: Default::default(),
        cheaper_edge: vec![],
        edge: Default::default(),
        armor_stuns: bonuses.plays(Rule::ArmorStuns),
    }
}

/// Notes on what the app can't apply, with where to read about it.
pub fn unapplied(base: &CharacterBase) -> Vec<Said> {
    let mut notes = Traits::of(&base.qualities).problems;
    let extras = sr6_traits::extras(base);
    notes.extend(Bonuses::at_table(base).with(&extras).notes);
    notes.extend(without_rules(&base.items));
    notes.extend(sr6_fighting::notes(&base.items));
    notes.extend(close::untold(base));
    notes.extend(sr6_life_path::unapplied(base));
    notes.extend(sr6_magic::spells::untold(&base.spells));
    let unknown = base.qualities.iter().filter(|q| q.data.is_none());
    notes.extend(unknown.map(|q| say!("{name}: the game data doesn't have it", name = q.said())));
    notes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::items::OwnedItem;
    use crate::rules::{sr6::SR6Rules, traits::CharacterRules};

    /// p. 288
    #[test]
    fn the_lowest_limb_makes_the_pool() {
        let mut base = crate::engine::sheet::tests::base(crate::model::edition::Edition::SR6);
        (base.attributes.agility, base.attributes.strength) = (4, 1);
        let tail = OwnedItem {
            kind: "cyberware/cyberwares".to_string(),
            data: serde_json::json!({"rules": {"limb": true}}),
            ..Default::default()
        };
        let fact = |attribute: &str| SkillFacts {
            name: attribute.to_string(),
            attribute: attribute.to_string(),
            defaults: true,
            ..Default::default()
        };
        let mut pools = |items| {
            base.items = items;
            let c = SR6Rules.apply_improvements(&base, &[]);
            let of = super::pools(&c, &[fact("AGI"), fact("STR")]);
            of.skills.iter().map(|s| s.pool).collect::<Vec<_>>()
        };
        assert_eq!(pools(vec![]), [Some(3), None]);
        assert_eq!(pools(vec![tail]), [Some(1), None]);
    }
}
