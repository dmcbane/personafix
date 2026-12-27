//! What an SR5 character can do in a fight, what it costs and what is rolled for it (core
//! p. 163-168 and 188-192, Run & Gun p. 119-127).
//!
//! The Matrix, magic, Resonance and vehicles have tests of their own elsewhere. Of those only what
//! costs Initiative is here, as it is paid from the same score.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::arms::WeaponStats;
use super::{expr, habits, matrix, pools};
use crate::model::{character::ComputedCharacter, edition::Edition, items::OwnedItem, said::k};
use crate::rules::martial_arts::TECHNIQUE;

/// An action as the game data has it.
#[derive(Debug, Clone, Default)]
pub struct Listed {
    pub name: String,
    /// "Interrupt", "Free", "Simple" or "Complex".
    pub kind: String,
    /// Taken from the Initiative Score.
    pub initiative: i32,
    pub edge: i32,
    pub source: String,
    pub page: String,
    /// "{AGI} + {Gymnastics} v. {Threshold: 3}"
    pub dice: String,
    pub limit: String,
    pub boosts: Vec<Boost>,
    /// Only for those who learned it.
    pub training: bool,
    /// The specialization that counts for it: "Blocking".
    pub specialization: String,
    pub matrix: bool,
}

/// Dice that an action adds to other tests.
#[derive(Debug, Clone, Default)]
pub struct Boost {
    /// "Melee Defense"
    pub test: String,
    pub dice: String,
    pub limit: String,
    pub whole_turn: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CombatAction {
    pub name: String,
    pub kind: String,
    /// Taken from the Initiative Score.
    pub initiative: i32,
    pub edge: i32,
    pub source: String,
    pub page: String,
    /// What it adds to. None: it is a test, or needs none.
    pub adds: Option<Adds>,
    /// What can be rolled, or added, one for each weapon that can be used.
    pub ways: Vec<Way>,
    /// Hits that its test needs. 0: not known, or against someone.
    pub threshold: i32,
    /// The martial arts technique that it needs and the character doesn't know.
    pub untrained: String,
    /// It can't be done without a skill or weapon that the character doesn't have.
    pub lacking: bool,
    /// Only once in a Combat Turn.
    pub once: bool,
    /// Something to keep in mind when it was done.
    pub note: String,
    /// What the game data says about its test, if that wasn't understood.
    pub unread: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum Against {
    /// Close combat and shots.
    Anything,
    Melee,
    Matrix,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Adds {
    pub against: Against,
    /// Until the Combat Turn ends. Otherwise for one test.
    pub whole_turn: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Way {
    /// The weapon, or the quality that allows it. Empty: nothing special.
    pub with: String,
    /// `with` is a quality.
    pub quality: bool,
    pub dice: i32,
    /// "Physical". Empty: there is none.
    pub limit_name: String,
    pub limit: i32,
}

const NAMES: [&str; 94] = [
    k("Aimed Burst @action"),
    k("Ballestra @action"),
    k("Block @action"),
    k("Brain Blaster @action"),
    k("Call a Shot @action"),
    k("Change Device Mode @action"),
    k("Change Gun Mode (Linked Smartgun) @action"),
    k("Change Gun Mode (Not Linked Smartgun) @action"),
    k("Change Linked Device Mode @action"),
    k("Clinch @action"),
    k("Counterstrike @action"),
    k("Dive For Cover @action"),
    k("Dodge @action"),
    k("Double Tap @action"),
    k("Drop Object @action"),
    k("Drop Prone @action"),
    k("Eject Clip (Smartgun) @action"),
    k("Enhanced Suppression @action"),
    k("Escape (Clinch) @action"),
    k("Escape (Subduing) @action"),
    k("Evade @action"),
    k("Finishing Move @action"),
    k("Fire Bow @action"),
    k("Fire Burst Fire @action"),
    k("Fire Full-Auto Complex @action"),
    k("Fire Full-Auto Simple @action"),
    k("Fire Long Burst @action"),
    k("Fire Mounted or Vehicle Weapon @action"),
    k("Fire Semi-Auto @action"),
    k("Fire Semi-Auto Burst @action"),
    k("Fire Single-Shot @action"),
    k("Flechette Suppressive Fire @action"),
    k("Flying Kick @action"),
    k("Full Defense @action"),
    k("Full Offense @action"),
    k("Gesture @action"),
    k("Half Sword @action"),
    k("Haymaker @action"),
    k("Herding @action"),
    k("Hide Gear (No Pat-Down) @action"),
    k("Hide Gear (Pat-Down) @action"),
    k("Hit the Dirt @action"),
    k("Iaijutsu @action"),
    k("Insert Clip @action"),
    k("Intercept @action"),
    k("Kip-Up @action"),
    k("Load and Fire Bow @action"),
    k("Melee Attack @action"),
    k("Multiple Attacks @action"),
    k("Nock Arrow @action"),
    k("Observe in Detail @action"),
    k("Parry @action"),
    k("Pick Up / Put Down @action"),
    k("Playing Possum (Con) @action"),
    k("Playing Possum (Performance) @action"),
    k("Pouncing Dragon @action"),
    k("Pre-Emptive Block @action"),
    k("Pre-Emptive Dodge @action"),
    k("Pre-Emptive Parry @action"),
    k("Protecting the Principle @action"),
    k("Push (Intercept) @action"),
    k("Push (Simple) @action"),
    k("Quick Draw @action"),
    k("Reading the Defense @action"),
    k("Ready Weapon @action"),
    k("Reload Firearm @action"),
    k("Remove Clip @action"),
    k("Reversal (Clinch) @action"),
    k("Reversal (Subduing) @action"),
    k("Right Back at Ya! @action"),
    k("Riposte @action"),
    k("Run @action"),
    k("Run for Your Life / Dive on the Grenade @action"),
    k("Sacrifice Move @action"),
    k("Sacrifice Throw @action"),
    k("Shadow Block v. Dodge @action"),
    k("Shadow Block v. Evade @action"),
    k("Shove @action"),
    k("Speak/Text/Transmit Phrase @action"),
    k("Sprint @action"),
    k("Stand Up @action"),
    k("Subduing @action"),
    k("Suppressive Fire @action"),
    k("Take Aim @action"),
    k("Take Cover @action"),
    k("Throw Person (Interrupt) @action"),
    k("Throw Person (Simple) @action"),
    k("Throw Weapon (Grenade) @action"),
    k("Throw Weapon (Non-Grenade) @action"),
    k("Use Simple Device @action"),
    k("Use Skill @action"),
    k("Full Matrix Defense @action"),
    k("I Am the Firewall (Interrupt) @action"),
    k("Intervene @action"),
];

/// The actions that have a name to translate.
pub fn names() -> impl Iterator<Item = &'static str> {
    let bare = |n: &&'static str| n.trim_end_matches(" @action");
    NAMES.iter().map(bare)
}

const FULL_DEFENSE: &str = "Full Defense";
const FISTS: &str = "Unarmed Combat";

/// Which weapons an attack is for (Run & Gun p. 119-125).
fn suits(action: &str, weapon: &WeaponStats) -> bool {
    let fists = weapon.skill == FISTS;
    match base_name(action) {
        "Block" | "Pre-Emptive Block" | "Flying Kick" | "Reversal" | "Push" | "Shove"
        | "Sacrifice Move" | "Sacrifice Throw" | "Subduing" | "Throw Person" => fists,
        "Parry" | "Pre-Emptive Parry" | "Riposte" => !fists && weapon.reach.is_some(),
        "Ballestra" => matches!(weapon.skill.as_str(), "Clubs" | "Blades"),
        "Half Sword" => weapon.skill == "Blades" && weapon.reach.unwrap_or(0) >= 1,
        // Any weapon can be drawn (core p. 165).
        "Quick Draw" => !fists,
        _ => weapon.reach.is_some(),
    }
}

/// "Reversal (Clinch)" and "Shadow Block v. Dodge" are uses of one technique.
fn base_name(action: &str) -> &str {
    let name = action.split(" (").next().unwrap_or(action);
    name.split(" v. ").next().unwrap_or(name)
}

fn knows(items: &[OwnedItem], technique: &str) -> bool {
    items.iter().any(|i| {
        (i.kind == TECHNIQUE && i.name.eq_ignore_ascii_case(technique))
            || knows(&i.children, technique)
    })
}

/// The technique that teaches an action.
pub fn technique(action: &str) -> &str {
    match base_name(action) {
        // Run & Gun p. 138.
        "Reversal" => "Karmic Response",
        name => name,
    }
}

/// These use something else than Willpower for Full Defense (Run & Gun p. 127), and are no
/// actions of their own.
pub fn replaces_willpower(action: &Listed) -> bool {
    let whole = |b: &Boost| b.whole_turn && b.test == "Ranged Defense";
    action.name != FULL_DEFENSE && action.training && action.boosts.iter().any(whole)
}

/// What the cards of the Matrix, magic, Resonance and vehicles show.
fn elsewhere(action: &Listed) -> bool {
    const OTHERS: [&str; 7] = [
        "{Icon: ",
        "{Vehicle: ",
        "{Spirit: ",
        "{Spell: ",
        "{MAG}",
        "{RES}",
        "{Astral}",
    ];
    const UNTESTED: [&str; 11] = [
        "Activate Focus",
        "Astral Projection",
        "Call Spirit",
        "Call/Dismiss Sprite",
        "Command Spirit",
        "Command Sprite",
        "Control Vehicle",
        "Dismiss Spirit",
        "Make Vehicle Test",
        "Rigger Jump In",
        "Shift Perception",
    ];
    let of = |text: &str| OTHERS.iter().any(|o| text.contains(o));
    of(&action.dice)
        || of(&action.limit)
        || UNTESTED.contains(&action.name.as_str())
        || action.name.starts_with("Cast Spell")
        || action.name.starts_with("Reckless Spellcasting")
}

/// Why a test has no number.
enum Miss {
    /// The character lacks what is needed.
    Lacking,
    /// We don't know what this means.
    Unread,
}

struct Reader<'a> {
    c: &'a ComputedCharacter,
    action: &'a Listed,
    /// Untrained skills can be tried. Not so for the dice that skills add to a defense.
    untrained: bool,
}

impl Reader<'_> {
    /// A skill's own dice, with the specialization that counts for this action.
    fn skill(&self, name: &str) -> Result<i32, Miss> {
        let mut all = self.c.pools.skills.iter();
        let found = all.find(|s| s.name == name).ok_or(Miss::Unread)?;
        let own = found.alone(self.c).ok_or(Miss::Lacking)?;
        if !self.untrained && found.rating < 1 {
            return Err(Miss::Lacking);
        }
        Ok(own + self.special(name))
    }

    fn special(&self, skill: &str) -> i32 {
        let wanted = &self.action.specialization;
        let mut all = self.c.pools.skills.iter().filter(|s| s.name == skill);
        let mut own = all.by_ref().flat_map(|s| &s.specializations);
        let found = own.find(|s| !wanted.is_empty() && s.name == *wanted);
        found.map_or(0, |s| s.bonus.into())
    }

    fn number(&self, token: &str, weapon: Option<&WeaponStats>) -> Result<i32, Miss> {
        let attack = || {
            let weapon = weapon.ok_or(Miss::Lacking)?;
            weapon.pool.ok_or(Miss::Lacking).map(|pool| (weapon, pool))
        };
        match token {
            "BOD" | "AGI" | "REA" | "STR" | "CHA" | "INT" | "LOG" | "WIL" => {
                Ok(pools::attribute(self.c, token))
            }
            "Action: Melee Attack" => Ok(attack()?.1),
            // Without the attribute, but with what the weapon brings: foci count (core p. 168).
            "Weapon: Skill" => {
                let (weapon, pool) = attack()?;
                // Only one specialization counts for a test.
                let more = match weapon.specialization.as_str() {
                    "" => self.special(&weapon.skill),
                    _ => 0,
                };
                let taken = habits::penalty(&self.c.base, &["AGI"]);
                Ok(pool + taken - pools::attribute(self.c, "AGI") + more)
            }
            _ => self.skill(token),
        }
    }

    /// The dice of a test of its own, less what withdrawal takes from its attributes.
    fn test(&self, text: &str, weapon: Option<&WeaponStats>) -> Result<i32, Miss> {
        let tokens = text.split('{').skip(1);
        let codes: Vec<&str> = tokens.filter_map(|p| p.split('}').next()).collect();
        Ok(self.dice(text, weapon)? - habits::penalty(&self.c.base, &codes))
    }

    fn dice(&self, text: &str, weapon: Option<&WeaponStats>) -> Result<i32, Miss> {
        let mut vars: Vec<(&str, f64)> = vec![];
        for part in text.split('{').skip(1) {
            let token = part.split('}').next().unwrap_or_default();
            vars.push((token, self.number(token, weapon)?.into()));
        }
        let dice = expr::evaluate(text, vars.as_slice()).map_err(|_| Miss::Unread)?;
        Ok(dice as i32)
    }

    fn limit(&self, text: &str, weapon: Option<&WeaponStats>) -> Option<(String, i32)> {
        let name = text.trim_matches(['{', '}']);
        let own = |name: &str| {
            let mut all = self.c.pools.limits.iter();
            let found = all.find(|l| l.name == name)?;
            Some((name.to_string(), found.value))
        };
        if let Some(icon) = name.strip_prefix("Icon: ") {
            return Some((icon.to_string(), matrix::icon(self.c, icon)?));
        }
        if !name.starts_with("Weapon: ") {
            return own(name);
        }
        match weapon?.accuracy.parse() {
            Ok(accuracy) => Some((k("Accuracy").to_string(), accuracy)),
            Err(_) => own("Physical"),
        }
    }

    fn way(&self, dice: &str, limit: &str, weapon: Option<&WeaponStats>) -> Result<Way, Miss> {
        // What is added to a defense was counted with the defense.
        let dice = match self.untrained {
            true => self.test(dice, weapon)?,
            false => self.dice(dice, weapon)?,
        };
        let (limit_name, limit) = self.limit(limit, weapon).unwrap_or_default();
        Ok(Way {
            with: weapon.map(|w| w.name.clone()).unwrap_or_default(),
            quality: false,
            dice,
            limit_name,
            limit,
        })
    }

    /// One for each weapon, if there is one in it.
    fn ways(&self, dice: &str, limit: &str) -> Result<Vec<Way>, Miss> {
        if !dice.contains("{Weapon: ") && !dice.contains("{Action: Melee Attack}") {
            return Ok(vec![self.way(dice, limit, None)?]);
        }
        let mut out = vec![];
        let weapons = self.c.arms.weapons.iter();
        for weapon in weapons.filter(|w| suits(&self.action.name, w)) {
            match self.way(dice, limit, Some(weapon)) {
                Ok(way) => out.push(way),
                Err(Miss::Lacking) => {}
                Err(Miss::Unread) => return Err(Miss::Unread),
            }
        }
        if out.is_empty() {
            return Err(Miss::Lacking);
        }
        Ok(out)
    }
}

/// Those are rolled where the weapons are, with recoil and range.
fn is_shot(action: &Listed) -> bool {
    let own = action.dice.split(" v. ").next().unwrap_or_default();
    let shot = own.contains("{Action: Fire") || own.contains("{AGI} + {Weapon: Skill}");
    (shot && !action.dice.contains("{Action: Melee Defense}"))
        || own.contains("{Throwing Weapons}")
        || own.contains("{Gunnery}")
}

fn note(action: &str) -> &'static str {
    match action {
        "Full Offense" => k("No defensive interrupts in this Action Phase"),
        "Ballestra" => {
            k("−1 to defend, and no defensive interrupts until after the next Action Phase")
        }
        "Flying Kick" => k("If it misses, −1 to defend until the next Action Phase"),
        "Hit the Dirt" | "Dive For Cover" => k("Prone from now on"),
        _ => "",
    }
}

fn adds(c: &ComputedCharacter, listed: &Listed, all: &[Listed], out: &mut CombatAction) {
    let boost = |action: &Listed, test: &str| -> Option<Boost> {
        let found = action.boosts.iter().find(|b| b.test == test)?;
        Some(found.clone())
    };
    let (against, own) = match (
        boost(listed, "Ranged Defense"),
        boost(listed, "Melee Defense"),
    ) {
        (Some(b), _) => (Against::Anything, b),
        (None, Some(b)) => (Against::Melee, b),
        (None, None) if listed.matrix => (Against::Matrix, listed.boosts[0].clone()),
        (None, None) => {
            out.unread = listed.boosts[0].test.clone();
            return;
        }
    };
    out.adds = Some(Adds {
        against,
        whole_turn: own.whole_turn,
    });
    let read = |action: &Listed, b: &Boost| {
        // A defense has the Physical limit, also with a weapon (core p. 188 and 192).
        let limit = match b.limit.starts_with("{Weapon: ") {
            true => "{Physical}",
            false => &b.limit,
        };
        let reader = Reader {
            c,
            action,
            untrained: false,
        };
        reader.ways(&b.dice, limit)
    };
    match read(listed, &own) {
        Ok(ways) => out.ways = ways,
        Err(Miss::Lacking) => out.lacking = true,
        Err(Miss::Unread) => out.unread = own.dice.clone(),
    }
    if listed.name != FULL_DEFENSE {
        return;
    }
    for other in all.iter().filter(|a| replaces_willpower(a)) {
        let mut qualities = c.base.qualities.iter();
        let quality = qualities.find(|q| q.name.eq_ignore_ascii_case(&other.name));
        let (Some(quality), Some(b)) = (quality, boost(other, "Ranged Defense")) else {
            continue;
        };
        match read(other, &b) {
            Ok(ways) => out.ways.extend(ways.into_iter().map(|way| Way {
                with: quality.name.clone(),
                quality: true,
                ..way
            })),
            Err(Miss::Lacking) => {}
            Err(Miss::Unread) => out.unread = b.dice.clone(),
        }
    }
}

fn shown(c: &ComputedCharacter, listed: &Listed, all: &[Listed]) -> CombatAction {
    let mut out = CombatAction {
        name: listed.name.clone(),
        kind: listed.kind.clone(),
        initiative: listed.initiative,
        edge: listed.edge,
        source: listed.source.clone(),
        page: listed.page.clone(),
        once: matches!(
            listed.name.as_str(),
            "Finishing Move" | "Protecting the Principle"
        ),
        note: note(&listed.name).to_string(),
        ..Default::default()
    };
    let needed = technique(&listed.name);
    if listed.training && !knows(&c.base.items, needed) {
        out.untrained = needed.to_string();
    }
    if !listed.boosts.is_empty() {
        adds(c, listed, all, &mut out);
        return out;
    }
    let mut sides = listed.dice.split(" v. ");
    let own = sides.next().unwrap_or_default();
    if matches!(own, "" | "None" | "Variable") || is_shot(listed) {
        return out;
    }
    let against = sides.next().unwrap_or_default();
    let threshold = against.strip_prefix("{Threshold: ");
    out.threshold = threshold
        .and_then(|t| t.trim_end_matches('}').parse().ok())
        .unwrap_or(0);
    let reader = Reader {
        c,
        action: listed,
        untrained: true,
    };
    match reader.ways(own, &listed.limit) {
        Ok(ways) => out.ways = ways,
        Err(Miss::Lacking) => out.lacking = true,
        Err(Miss::Unread) => out.unread = own.to_string(),
    }
    out
}

/// `c` needs its pools, weapons and Matrix devices.
pub fn of(c: &ComputedCharacter, all: &[Listed]) -> Vec<CombatAction> {
    if c.base.edition != Edition::SR5 {
        return vec![];
    }
    let online = c.matrix.devices.iter().any(|d| d.active) || c.resonance.persona.is_some();
    let fits = |a: &&Listed| {
        let known = matches!(a.kind.as_str(), "Interrupt" | "Free" | "Simple" | "Complex");
        let here = match a.matrix {
            true => online && a.initiative > 0,
            false => !elsewhere(a),
        };
        known && here && !replaces_willpower(a)
    };
    let mut out: Vec<CombatAction> = all.iter().filter(fits).map(|a| shown(c, a, all)).collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{
        arms::Arms,
        pools::{Pool, Pools, SkillPool},
        sheet::tests::base,
    };
    use crate::model::{qualities::Quality, skills::Specialization};
    use crate::rules::{sr5::SR5Rules, traits::CharacterRules};

    /// Everything is 1, so that sums show what they are made of.
    fn character() -> ComputedCharacter {
        let mut c = SR5Rules.apply_improvements(&base(Edition::SR5), &[]);
        c.computed_attributes = Default::default();
        let skill = |name: &str, rating: i32, own: &[&str]| SkillPool {
            name: name.to_string(),
            attribute: "AGI".to_string(),
            rating,
            pool: Some(pools::attribute(&c, "AGI") + if rating > 0 { rating } else { -1 }),
            specializations: own
                .iter()
                .map(|name| Specialization {
                    name: name.to_string(),
                    bonus: 2,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        let limit = |name: &str, value| Pool {
            name: name.to_string(),
            value,
            ..Default::default()
        };
        c.pools = Pools {
            skills: vec![
                skill(FISTS, 4, &["Blocking"]),
                skill("Blades", 6, &["Parrying"]),
                skill("Gymnastics", 0, &[]),
                skill("Perception", 3, &[]),
            ],
            limits: vec![limit("Physical", 5), limit("Mental", 7)],
            ..Default::default()
        };
        let agility = pools::attribute(&c, "AGI");
        let weapon = |name: &str, skill: &str, dice: i32, reach| WeaponStats {
            name: name.to_string(),
            skill: skill.to_string(),
            pool: Some(agility + dice),
            accuracy: "9".to_string(),
            reach,
            ..Default::default()
        };
        c.arms = Arms {
            weapons: vec![
                weapon("Fists", FISTS, 4, Some(0)),
                weapon("Long blade", "Blades", 6, Some(1)),
                weapon("Popgun", "Pistols", 5, None),
            ],
            ..Default::default()
        };
        c
    }

    fn defense(name: &str, dice: &str, limit: &str, whole_turn: bool, shots: bool) -> Listed {
        let boost = |test: &str| Boost {
            test: test.to_string(),
            dice: dice.to_string(),
            limit: limit.to_string(),
            whole_turn,
        };
        let mut boosts = vec![boost("Melee Defense")];
        boosts.extend(shots.then(|| boost("Ranged Defense")));
        Listed {
            name: name.to_string(),
            kind: "Interrupt".to_string(),
            initiative: 5,
            boosts,
            ..Default::default()
        }
    }

    fn test(name: &str, dice: &str, limit: &str) -> Listed {
        Listed {
            name: name.to_string(),
            kind: "Complex".to_string(),
            dice: dice.to_string(),
            limit: limit.to_string(),
            ..Default::default()
        }
    }

    fn one(c: &ComputedCharacter, listed: Listed) -> CombatAction {
        of(c, &[listed]).remove(0)
    }

    fn ways(action: &CombatAction) -> Vec<(&str, i32, &str, i32)> {
        let all = action.ways.iter();
        all.map(|w| (w.with.as_str(), w.dice, w.limit_name.as_str(), w.limit))
            .collect()
    }

    fn learn(c: &mut ComputedCharacter, name: &str) {
        let known = OwnedItem {
            kind: TECHNIQUE.to_string(),
            name: name.to_string(),
            ..Default::default()
        };
        c.base.items.push(OwnedItem {
            children: vec![known],
            ..Default::default()
        });
    }

    #[test]
    fn sr5_p168_a_block_adds_the_skill_for_one_test_against_close_combat() {
        let block = Listed {
            specialization: "Blocking".to_string(),
            ..defense("Block", "{Unarmed Combat}", "{Physical}", false, false)
        };
        let block = one(&character(), block);
        // The specialization counts.
        assert_eq!(ways(&block), [("", 6, "Physical", 5)]);
        let adds = Adds {
            against: Against::Melee,
            whole_turn: false,
        };
        assert_eq!((block.initiative, block.adds), (5, Some(adds)));
    }

    #[test]
    fn sr5_p192_a_parry_needs_a_weapon_and_has_the_physical_limit() {
        let parry = || Listed {
            specialization: "Parrying".to_string(),
            ..defense(
                "Parry",
                "{Weapon: Skill}",
                "{Weapon: Accuracy}",
                false,
                false,
            )
        };
        let mut c = character();
        assert_eq!(ways(&one(&c, parry())), [("Long blade", 8, "Physical", 5)]);
        // Only one specialization counts for a test, and the pool has it already.
        c.arms.weapons[1].specialization = "Swords".to_string();
        assert_eq!(ways(&one(&c, parry()))[0].1, 6);
        c.arms.weapons.remove(1);
        let parry = one(&c, parry());
        assert!(parry.lacking && parry.ways.is_empty());
    }

    #[test]
    fn a_skill_that_was_not_learned_adds_nothing_to_a_defense() {
        let dodge = defense("Dodge", "{Gymnastics}", "{Physical}", false, false);
        assert!(one(&character(), dodge).lacking);
        // A test with it can be tried.
        let evade = test(
            "Evade",
            "{AGI} + {Gymnastics} v. {Threshold: 1}",
            "{Physical}",
        );
        let c = character();
        let evade = one(&c, evade);
        assert_eq!(evade.ways[0].dice, pools::attribute(&c, "AGI") - 1);
        assert_eq!((evade.threshold, evade.lacking), (1, false));
    }

    #[test]
    fn rg_p127_qualities_replace_willpower_in_full_defense() {
        let full = defense(FULL_DEFENSE, "{WIL}", "", true, true);
        let sharp = Listed {
            training: true,
            ..defense("Sharp Defender", "{Perception}", "{Mental}", true, true)
        };
        let mut c = character();
        let will = pools::attribute(&c, "WIL");
        let all = [full, sharp];
        // Without the quality there is nothing to choose, and it is no action of its own.
        let found = of(&c, &all);
        assert_eq!(found.len(), 1);
        assert_eq!(ways(&found[0]), [("", will, "", 0)]);
        c.base.qualities.push(Quality {
            name: "Sharp defender".to_string(),
            ..Default::default()
        });
        let found = of(&c, &all);
        let expected = [("", will, "", 0), ("Sharp defender", 3, "Mental", 7)];
        assert_eq!(ways(&found[0]), expected);
        assert!(found[0].ways[1].quality);
        assert_eq!(found[0].adds.as_ref().unwrap().against, Against::Anything);
    }

    #[test]
    fn rg_p119_some_actions_need_a_technique() {
        let mut c = character();
        let action = |name: &str| Listed {
            training: true,
            ..test(name, "{Action: Melee Attack} + 2", "{Weapon: Limit}")
        };
        assert_eq!(one(&c, action("Full Offense")).untrained, "Full Offense");
        assert_eq!(
            one(&c, action("Reversal (Hold)")).untrained,
            "Karmic Response"
        );
        for known in ["Full Offense", "Karmic Response", "Throw Person"] {
            learn(&mut c, known);
        }
        for name in ["Full Offense", "Reversal (Hold)", "Throw Person (Fast)"] {
            assert_eq!(one(&c, action(name)).untrained, "", "{name}");
        }
        let agility = pools::attribute(&c, "AGI");
        let full = one(&c, action("Full Offense"));
        let expected = [
            ("Fists", agility + 6, "Accuracy", 9),
            ("Long blade", agility + 8, "Accuracy", 9),
        ];
        assert_eq!(ways(&full), expected);
        // Some are only for bare hands.
        assert_eq!(one(&c, action("Throw Person (Fast)")).ways.len(), 1);
    }

    #[test]
    fn shots_are_rolled_with_the_weapon_and_other_cards_keep_their_own() {
        let c = character();
        let shot = "{AGI} + {Weapon: Skill} v. {Action: Ranged Defense}";
        let shot = one(&c, test("Fire Twice", shot, "{Weapon: Accuracy}"));
        assert!(shot.ways.is_empty() && !shot.lacking && shot.unread.is_empty());
        for dice in [
            "{MAG} + {Arcana}",
            "2 * {Icon: Rating}",
            "{REA} + {Vehicle: Skill}",
        ] {
            assert!(of(&c, &[test("Other", dice, "")]).is_empty(), "{dice}");
        }
    }

    #[test]
    fn what_we_cannot_read_is_said() {
        let odd = one(&character(), test("Odd", "{WIL} + {Moon Phase}", ""));
        assert_eq!(odd.unread, "{WIL} + {Moon Phase}");
        assert!(odd.ways.is_empty());
    }

    #[test]
    fn matrix_interrupts_are_paid_from_the_same_score() {
        let mut c = character();
        let mut wall = defense("Wall", "{WIL}", "", true, false);
        wall.matrix = true;
        wall.boosts[0].test = "WIL Firewall Defense".to_string();
        assert!(of(&c, std::slice::from_ref(&wall)).is_empty());
        c.matrix.devices.push(crate::engine::matrix::Device {
            active: true,
            ..Default::default()
        });
        let found = one(&c, wall);
        assert_eq!(found.adds.unwrap().against, Against::Matrix);
        // A limit of the device in use counts.
        let device = c.matrix.devices.last_mut().unwrap();
        device.attributes.push(matrix::MatrixAttribute {
            name: "Firewall".to_string(),
            value: 3,
        });
        let mut help = test("Help", "{WIL} + 1", "{Icon: Firewall}");
        help.matrix = true;
        help.initiative = 5;
        let way = one(&c, help).ways.remove(0);
        assert_eq!((way.limit_name.as_str(), way.limit), ("Firewall", 3));
    }
}
