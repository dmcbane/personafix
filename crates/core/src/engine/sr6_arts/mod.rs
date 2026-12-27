//! SR6: who may have which quality, quality paths, changelings and the Infected.
//! Page numbers are those of the Companion.

pub mod brought;
pub mod data;
pub mod infected;
pub mod paths;
pub mod requirements;
pub mod tests;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use self::data::{entry, rules};
use self::infected::InfectedSheet;
use self::tests::Sr6PowerTest;
use crate::engine::sr6_gear::arms::{self, Sr6Weapon, User};
use crate::ledger::{events::LedgerEvent, projection::project};
use crate::model::said::{self, Said};
use crate::model::{
    character::{CharacterBase, ComputedCharacter},
    items::OwnedItem,
    qualities::Quality,
    sr6::quality_price,
};
use crate::rules::sr6::SR6Rules;
use crate::say;

/// More levels than this are a mistake in the character file.
const LEVELS: u8 = 20;

/// What to remember about a quality in play.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ArtsNote {
    pub name: String,
    pub place: Said,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Arts {
    pub notes: Vec<ArtsNote>,
    pub infected: Option<InfectedSheet>,
    pub tests: Vec<Sr6PowerTest>,
    /// What the rules leave to the players, and what they don't allow.
    pub warnings: Vec<Said>,
}

/// As something that has effects. None: it has none.
fn effects_of(base: &CharacterBase, q: &Quality) -> Option<OwnedItem> {
    // What can't be read is among the findings.
    let own = rules(q).ok()?;
    let option = own.option_effects.get(&q.choice);
    let mut effects: Value = option.or(own.effects.as_ref())?.clone();
    let fades = own.infection.is_some() || own.infected_power;
    if let Value::Object(effects) = &mut effects
        && fades
        && infected::has_lost_magic(base)
    {
        effects.retain(|field, _| ["defenseRating", "perRating"].contains(&field.as_str()));
    }
    // The same power from two sources counts twice.
    if let Value::Object(effects) = &mut effects {
        effects.entry("group").or_insert(json!(q.id));
    }
    let weapon = match own.weapon_of.as_str() {
        "" => q.choice.clone(),
        id => {
            let mut all = base.qualities.iter();
            all.find(|o| entry(o) == id)
                .map(|o| o.choice.clone())
                .unwrap_or_default()
        }
    };
    Some(OwnedItem {
        id: q.id.clone(),
        kind: "qualities/qualities".to_string(),
        name: q.label(),
        choice: weapon,
        rating: q.level.clamp(1, LEVELS).into(),
        equipped: true,
        quantity: 1.0,
        data: json!({"effects": effects}),
        ..Default::default()
    })
}

/// What the qualities of this area do, as things with effects.
pub fn as_items(base: &CharacterBase) -> Vec<OwnedItem> {
    let all = base.qualities.iter();
    all.filter_map(|q| effects_of(base, q)).collect()
}

/// What qualities add to each month of a lifestyle.
pub fn monthly(qualities: &[Quality]) -> i32 {
    let all = qualities
        .iter()
        .filter_map(|q| Some(rules(q).ok()?.monthly));
    all.fold(0, |sum, n| sum.saturating_add(n))
}

/// Claws, teeth and tails.
pub fn weapons(base: &CharacterBase, user: &User, notes: &mut Vec<Said>) -> Vec<Sr6Weapon> {
    let mut out = vec![];
    for q in &base.qualities {
        let own = rules(q).unwrap_or_default();
        for (i, data) in own.weapons.into_iter().enumerate() {
            let item = OwnedItem {
                id: format!("{}:{i}", q.id),
                kind: "weapons/weapons".to_string(),
                name: data["name"].as_str().unwrap_or(&q.name).to_string(),
                equipped: true,
                quantity: 1.0,
                data,
                ..Default::default()
            };
            match arms::weapon(&item, &q.name, user, None) {
                Ok(found) => out.extend(found),
                Err(problem) => notes.push(problem),
            }
        }
    }
    out
}

/// The app does all that it can for this quality, so it isn't listed as missing.
pub fn is_covered(q: &Quality) -> bool {
    rules(q)
        .is_ok_and(|r| !r.notes.is_empty() || r.effects.is_some() || !r.option_effects.is_empty())
}

pub fn sheet(c: &mut ComputedCharacter) -> Sr6Arts {
    let mut problems = vec![];
    let tests = tests::of(c, &mut problems);
    c.unapplied.extend(problems);
    let base = &c.base;
    let mut notes = vec![];
    for q in &base.qualities {
        // The newer data says it where it matters in play.
        if q.data.as_ref().is_some_and(|d| d.get("play").is_some()) {
            continue;
        }
        let lines = rules(q).unwrap_or_default().notes;
        if !lines.is_empty() {
            notes.push(ArtsNote {
                name: q.label(),
                place: say!("{source} p. {page}", source = &q.source, page = &q.page),
                lines,
            });
        }
    }
    let found = requirements::check(base, false);
    Sr6Arts {
        notes,
        infected: infected::sheet(base),
        tests,
        warnings: found.warnings.into_iter().chain(found.errors).collect(),
    }
}

/// Karma for gaining or losing a quality in play. None: it changes hands for nothing.
pub fn price(base: &CharacterBase, q: &Quality, removing: bool) -> Result<Option<i32>, Said> {
    let own = rules(q)?;
    if removing {
        if own.infection.is_some() {
            return Err(say!(
                "There is no cure for {name}",
                name = said::name("qualities/qualities", &q.name)
            ));
        }
        if paths::is_state(q) && own.buy_off.is_none() {
            return Err(say!("{name} goes with a step of its path", name = q.said()));
        }
        return Ok(own.buy_off.or_else(|| quality_price(q, true)));
    }
    if own.infection.is_some() {
        return infected::price_in_play(base, q).map(Some);
    }
    if paths::is_state(q) && !own.pays_later {
        return Err(say!("{name} is a step of a quality path", name = q.said()));
    }
    match own.not_doubled || own.infected_power {
        true => Ok(Some(q.cost)),
        false => Ok(quality_price(q, false)),
    }
}

/// Whether the character may owe the karma (p. 105).
pub fn can_owe(event: &LedgerEvent) -> bool {
    let LedgerEvent::QualityAdded {
        quality: Some(q), ..
    } = event
    else {
        return false;
    };
    rules(q).is_ok_and(|r| r.infection.is_some())
}

/// Refuses what leaves the character with something that the rules don't allow and that wasn't
/// there before.
pub fn check(c: &ComputedCharacter, event: &LedgerEvent) -> Result<(), Said> {
    use LedgerEvent::*;
    let matters = matches!(
        event,
        QualityAdded { .. }
            | QualityRemoved { .. }
            | PathStepped { .. }
            | ItemAcquired { .. }
            | ItemChanged { .. }
            | ItemMoved { .. }
            | ContactAdded { .. }
            | ContactChanged { .. }
            | ContactSaved { .. }
    );
    if !matters {
        return Ok(());
    }
    if let QualityAdded {
        quality: Some(q), ..
    } = event
    {
        brought::check(&c.base, q)?;
    }
    let after = project(&c.base, std::slice::from_ref(event), &SR6Rules);
    let before = requirements::check(&c.base, false).errors;
    let now = requirements::check(&after.base, false).errors;
    match now.into_iter().find(|p| !before.contains(p)) {
        Some(problem) => Err(problem),
        None => Ok(()),
    }
}

#[cfg(test)]
mod checks {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::model::{edition::Edition, magic::MagicTradition};

    fn owned(id: &str, choice: &str, arts: Value) -> Quality {
        Quality {
            id: format!("{id}:{choice}"),
            name: id.to_string(),
            choice: choice.to_string(),
            data: Some(json!({"id": id, "effectInProse": true, "arts": arts})),
            source: "XX".to_string(),
            page: "7".to_string(),
            cost: 6,
            ..Default::default()
        }
    }

    #[test]
    fn a_natural_weapon_can_be_favored_and_customized() {
        let mut c = base(Edition::SR6);
        let horn = json!({"name": "Horn", "damageValue": 3, "damageType": "P",
            "attackRatings": [9, null, null, null, null], "rules": {"skill": "Close Combat"}});
        c.qualities = vec![
            owned("goat", "", json!({"weapons": [horn]})),
            owned(
                "fond",
                "Horn",
                json!({"effects": {"chosenWeapon": 1, "chosenWeaponRating": 2}}),
            ),
            owned(
                "polish",
                "Sharp",
                json!({"weaponOf": "fond",
                "optionEffects": {"Sharp": {"chosenWeaponDamage": 1}, "Long": {"chosenWeaponRating": 5}}}),
            ),
        ];
        let mut sheet = project(&c, &[], &SR6Rules);
        crate::engine::sr6::arm(&mut sheet);
        let weapons = sheet.sr6.unwrap().weapons;
        let horn = weapons.iter().find(|w| w.name == "Horn").unwrap();
        assert_eq!(
            (horn.damage.as_str(), horn.attack_ratings[0]),
            ("4P", Some(11))
        );
        // Bare hands get none of it.
        assert_ne!(weapons[0].damage, "4P");
    }

    #[test]
    fn notes_are_shown_and_not_counted_as_missing() {
        let mut c = base(Edition::SR6);
        c.qualities = vec![
            owned("howler", "", json!({"notes": ["howls"]})),
            owned("odd", "", json!({})),
        ];
        let mut sheet = project(&c, &[], &SR6Rules);
        crate::engine::sr6::arm(&mut sheet);
        let notes = &sheet.sr6.as_ref().unwrap().arts.notes;
        assert_eq!((notes.len(), &*notes[0].place), (1, "XX p. 7"));
        // Unless it says more about play.
        let mut newer = c.clone();
        newer.qualities[0].data.as_mut().unwrap()["play"] = json!({"lines": []});
        assert!(
            super::sheet(&mut project(&newer, &[], &SR6Rules))
                .notes
                .is_empty()
        );
        let missing: Vec<_> = sheet
            .unapplied
            .iter()
            .filter(|u| u.contains("howler"))
            .collect();
        assert!(missing.is_empty());
        assert!(sheet.unapplied.iter().any(|u| u.contains("odd")));
    }

    #[test]
    fn armor_that_comes_and_armor_that_is_bought_add_up() {
        let mut c = base(Edition::SR6);
        let bare = project(&c, &[], &SR6Rules);
        let rating = |c: &ComputedCharacter| {
            let mut c = c.clone();
            crate::engine::sr6::arm(&mut c);
            c.sr6.unwrap().defense_rating
        };
        let hide =
            json!({"infectedPower": true, "effects": {"defenseRating": 1, "perRating": true}});
        c.qualities = vec![owned("hide", "", hide.clone()), owned("hide", "2", hide)];
        c.qualities[1].choice = String::new();
        c.qualities[1].level = 2;
        assert_eq!(rating(&project(&c, &[], &SR6Rules)), rating(&bare) + 3);
    }

    #[test]
    fn what_a_quality_brings_comes_and_goes_with_it_in_play() {
        let mut c = base(Edition::SR6);
        c.attributes.body = 3;
        c.attributes.charisma = 1;
        let arts = json!({"attributes": {"body": 1, "charisma": -1},
            "contact": {"archetype": "Digger", "connection": 5, "loyalty": 1},
            "knowledge": [{"name": "Wormish", "category": "Language", "native": true}]});
        let q = owned("pals", "", arts);
        let add = LedgerEvent::QualityAdded {
            quality_id: q.id.clone(),
            quality_name: q.name.clone(),
            karma_cost: 0,
            quality: Some(Box::new(q.clone())),
        };
        let remove = LedgerEvent::QualityRemoved {
            quality_id: q.id.clone(),
            quality_name: q.name.clone(),
            karma_cost: 0,
        };
        let with = project(&c, std::slice::from_ref(&add), &SR6Rules).base;
        let known = c.knowledge_skills.len();
        assert_eq!((with.attributes.body, with.attributes.charisma), (4, 1));
        assert_eq!(
            (with.contacts.len(), with.knowledge_skills.len()),
            (1, known + 1)
        );
        let without = project(&c, &[add.clone(), remove], &SR6Rules).base;
        assert_eq!(
            (without.attributes.body, without.attributes.charisma),
            (3, 1)
        );
        assert_eq!(
            (without.contacts.len(), without.knowledge_skills.len()),
            (0, known)
        );

        // Nothing goes above the highest.
        let limits = json!({"metatype": "Mole", "edition": "SR6",
            "body": [1, 3], "agility": [1, 6], "reaction": [1, 6], "strength": [1, 6],
            "willpower": [1, 6], "logic": [1, 6], "intuition": [1, 6], "charisma": [1, 6],
            "edge": [1, 5]});
        c.racial_limits = Some(serde_json::from_value(limits).unwrap());
        assert!(check(&project(&c, &[], &SR6Rules), &add).is_err());
        c.attributes.body = 2;
        assert_eq!(check(&project(&c, &[], &SR6Rules), &add), Ok(()));
    }

    #[test]
    fn some_qualities_are_only_for_magicians() {
        let mut c = base(Edition::SR6);
        c.qualities = vec![owned("draft", "", json!({"magicUsers": true}))];
        let mut fits = |talent| {
            c.magic_tradition = talent;
            requirements::check(&c, true).errors.is_empty()
        };
        assert!(fits(Some(MagicTradition::Magician)) && fits(Some(MagicTradition::MysticAdept)));
        assert!(fits(Some(MagicTradition::AspectedSorcery)));
        assert!(!fits(None) && !fits(Some(MagicTradition::Adept)));
        assert!(!fits(Some(MagicTradition::Technomancer)));
    }

    #[test]
    fn paths_and_powers_have_prices_of_their_own() {
        let c = base(Edition::SR6);
        let of = |arts: Value, removing| price(&c, &owned("x", "", arts), removing);
        assert_eq!(of(json!({}), false), Ok(Some(12)));
        assert_eq!(of(json!({"infectedPower": true}), false), Ok(Some(6)));
        assert_eq!(of(json!({"buyOff": 5}), true), Ok(Some(5)));
        assert!(of(json!({"infection": {}}), true).is_err());
        let mut step = owned("x", "", json!({}));
        step.data.as_mut().unwrap()["qualityPath"] = json!("Oath");
        assert!(price(&c, &step, false).is_err() && price(&c, &step, true).is_err());
    }
}
