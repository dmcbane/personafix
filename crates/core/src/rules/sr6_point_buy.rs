//! Making an SR6 character with character points. Page numbers are those of the Companion.

use std::collections::BTreeMap;

use super::sr6_start::{
    CharacterPoints, LEARNED_PER_POINT, Learning, Start, first_talent, learns, raised,
};
use crate::engine::sr6_arts::infected;
use crate::model::said::{k, word};
use crate::model::{
    character::{CharacterBase, CharacterDraft},
    magic::MagicTradition,
    sr6_methods::{Sr6Method, Sr6PointBuy, rating},
};
use crate::say;

/// p. 28-29. Spells, forms and powers count from Magic or Resonance as it was raised.
pub fn start(draft: &CharacterDraft, rules: &Sr6PointBuy) -> Start {
    use MagicTradition::*;
    let first = first_talent(draft);
    let talent = rating(&rules.talents, first);
    let bought = &draft.purchases.sr6;
    let (value, lost) = raised(draft);
    let powers = i32::from(draft.purchases.power_points.unwrap_or(0));
    // What Essence takes, it takes of the power points first (core p. 158).
    let (power_cost, left) = match first {
        Some(Adept) => (rules.power_cost, 0),
        Some(MysticAdept) => (rules.mystic_power_cost, value - powers.max(lost)),
        _ => (0, value - lost),
    };
    let most = match learns(draft.magic_tradition) {
        true => LEARNED_PER_POINT * left.max(0),
        false => 0,
    };
    let mut problems = vec![];
    if first.is_some() && talent.is_none() {
        problems.push(("magic_tradition", say!("This talent isn't available")));
    }
    let mut check = |what: &str, number: i32, most: i32| {
        if number < 0 || number > most {
            let problem = say!(
                "{number} {what} for character points, but at most {most}",
                number,
                what = word(what),
                most
            );
            problems.push(("points", problem));
        }
    };
    check(k("times nuyen"), bought.nuyen, rules.nuyen.more);
    check(k("spells or complex forms"), bought.learned, most);
    let learned = bought.learned.clamp(0, most);
    let nuyen = bought.nuyen.clamp(0, rules.nuyen.more.max(0));
    let spent = talent.map_or(0, |_| rules.talent_cost)
        + rules.nuyen.price(nuyen)
        + powers * power_cost
        + learned * rules.learned_cost;
    Start {
        attributes: rules.attributes,
        adjustment: rules.adjustment,
        skills: rules.skills,
        character_points: Some(CharacterPoints {
            total: rules.points,
            spent,
        }),
        nuyen: rules.free_nuyen + i64::from(nuyen) * rules.nuyen_step,
        metatype_karma: draft.racial_limits.as_ref().map_or(0, |l| l.cost),
        talent,
        learning: Learning {
            free: learned,
            most,
        },
        most_for_powers: if power_cost > 0 { value } else { 0 },
        problems,
        life: None,
    }
}

/// How many power points fewer than its Magic an adept started with. Magic that is raised in play
/// still gives one each.
pub fn powers_not_bought(base: &CharacterBase) -> i32 {
    let method = base.build.as_ref().and_then(|b| b.sr6_method.as_ref());
    // An infection that made someone an adept brings its own points.
    let first = infected::first_talent(&base.qualities, base.magic_tradition);
    let adept = first == Some(MagicTradition::Adept);
    let Some(Sr6Method::PointBuy(rules)) = method.filter(|_| adept) else {
        return 0;
    };
    let bought = &base.purchases;
    let more = |levels: &BTreeMap<String, u8>| levels.get("magic").copied().map_or(0, i32::from);
    let start = rating(&rules.talents, first).unwrap_or(0)
        + more(&bought.attribute_adjusted)
        + more(&bought.attribute_karma);
    (start - i32::from(bought.power_points.unwrap_or(0))).max(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sr6_magic::{
        powers,
        spells::{self, tests::hum},
    };
    use crate::model::{
        build::BuildMethod, sr6::Sr6Talent, sr6_methods::Sr6Pool, validation::ValidationSeverity,
    };
    use crate::rules::sr6_creation::{budget, tests::blank, validate};

    /// Invented prices.
    fn draft(talent: Option<MagicTradition>, magic: u8) -> CharacterDraft {
        use MagicTradition::*;
        let pool = |free, more, cost| Sr6Pool { free, more, cost };
        let offered = [Magician, Adept, MysticAdept, AspectedSorcery, Technomancer];
        let talents = offered.map(|tradition| Sr6Talent {
            tradition,
            rating: 1,
        });
        let mut draft = blank();
        let build = draft.build.as_mut().unwrap();
        build.method = BuildMethod::PointBuy;
        build.sr6 = None;
        build.sr6_method = Some(Sr6Method::PointBuy(Sr6PointBuy {
            points: 60,
            talent_cost: 7,
            talents: talents.to_vec(),
            attributes: pool(3, 10, 2),
            adjustment: pool(1, 8, 3),
            skills: pool(5, 9, 2),
            nuyen: pool(0, 6, 1),
            free_nuyen: 1_000,
            nuyen_step: 500,
            power_cost: 3,
            mystic_power_cost: 5,
            learned_cost: 2,
        }));
        draft.priority_selection = None;
        draft.racial_limits.as_mut().unwrap().cost = 9;
        draft.magic_tradition = talent;
        let emerged = talent == Some(Technomancer);
        let value = talent.map(|_| magic);
        draft.attributes.magic = value.filter(|_| !emerged);
        draft.attributes.resonance = value.filter(|_| emerged);
        if talent.is_some() && magic > 1 {
            let field = if emerged { "resonance" } else { "magic" };
            draft.purchases.attribute_adjusted = [(field.to_string(), magic - 1)].into();
        }
        draft
    }

    fn line(draft: &CharacterDraft, key: &str) -> (i64, i64) {
        let line = budget(draft).into_iter().find(|b| b.key == key).unwrap();
        (line.spent, line.available.unwrap())
    }

    fn says(draft: &CharacterDraft, severity: ValidationSeverity, what: &str) -> bool {
        let mut all = validate(draft).into_iter();
        all.any(|e| e.severity == severity && e.message.contains(what))
    }

    fn wrong(draft: &CharacterDraft, what: &str) -> bool {
        says(draft, ValidationSeverity::Error, what)
    }

    #[test]
    fn points_beyond_the_free_ones_cost_character_points() {
        let mut d = draft(None, 0);
        assert_eq!(line(&d, "points"), (0, 60));
        assert_eq!(line(&d, "attributes"), (0, 13));
        assert_eq!(line(&d, "karma"), (9, 50));
        assert!(wrong(&d, "60 character points left"));
        assert!(says(
            &d,
            ValidationSeverity::Warning,
            "Attribute points left: 3"
        ));
        d.attributes.body = 4;
        assert_eq!(line(&d, "points").0, 0);
        assert!(!says(&d, ValidationSeverity::Warning, "Attribute points"));
        d.attributes.agility = 5;
        assert_eq!(line(&d, "points").0, 8);
        d.attributes.edge = 4;
        d.purchases.attribute_adjusted = [("edge".to_string(), 3)].into();
        assert_eq!(line(&d, "points").0, 14);
        d.attributes.logic = 6;
        d.attributes.strength = 6;
        assert!(wrong(&d, "17 attribute points used, of 13"));
    }

    #[test]
    fn nuyen_is_bought_in_steps() {
        let mut d = draft(None, 0);
        d.purchases.sr6.nuyen = 4;
        assert_eq!(line(&d, "resources"), (0, 3_000));
        assert_eq!(line(&d, "points").0, 4);
        d.purchases.sr6.nuyen = 7;
        assert!(wrong(&d, "at most 6"));
        d.purchases.sr6.nuyen = -1;
        assert!(wrong(&d, "at most 6"));
        assert_eq!(line(&d, "resources").1, 1_000);
    }

    #[test]
    fn spells_cost_points_or_karma() {
        let mut d = draft(Some(MagicTradition::Magician), 3);
        assert_eq!(line(&d, "points").0, 7 + 3);
        assert_eq!(spells::start(&d).spells.available, 6);
        d.spells = ["a", "b", "c"].map(hum).to_vec();
        assert_eq!(line(&d, "karma").0, 9 + 15);
        d.purchases.sr6.learned = 2;
        assert_eq!(line(&d, "karma").0, 9 + 5);
        assert_eq!(line(&d, "points").0, 10 + 4);
        d.purchases.sr6.learned = 5;
        assert!(says(&d, ValidationSeverity::Warning, "left: 2"));
        d.purchases.sr6.learned = 7;
        assert!(wrong(&d, "at most 6"));
        d.spells = ["a", "b", "c", "d", "e", "f", "g"].map(hum).to_vec();
        assert!(wrong(&d, "7 spells and rituals to start with, of 6"));
        // The priority table doesn't sell any.
        assert_eq!(spells::start(&blank()).spells.available, 0);
    }

    #[test]
    fn complex_forms_go_by_resonance_as_it_was_raised() {
        let d = draft(Some(MagicTradition::Technomancer), 4);
        assert_eq!(line(&d, "forms"), (0, 8));
        assert!(!says(&d, ValidationSeverity::Warning, "forms left"));
        assert_eq!(line(&d, "points").0, 7 + 6);
    }

    #[test]
    fn mystic_adepts_split_what_they_raised() {
        let mut d = draft(Some(MagicTradition::MysticAdept), 5);
        d.purchases.power_points = Some(2);
        let start = spells::start(&d);
        assert_eq!((start.spells.available, start.most_for_powers), (6, 5));
        assert_eq!(line(&d, "points").0, 7 + 9 + 10);
        d.purchases.power_points = Some(6);
        assert!(wrong(&d, "Only 5 power points"));
    }

    #[test]
    fn an_adept_has_the_power_points_that_were_bought() {
        let mut d = draft(Some(MagicTradition::Adept), 4);
        let points = |d: &CharacterDraft| powers::points(&d.as_base()).available;
        assert_eq!(points(&d), 0);
        d.purchases.power_points = Some(3);
        assert_eq!(points(&d), 300);
        assert_eq!(line(&d, "points").0, 7 + 6 + 9);
        // Raised in play.
        d.attributes.magic = Some(5);
        assert_eq!(points(&d), 400);
    }

    /// Companion p. 104: karma pays for an infection, so character points don't.
    #[test]
    fn points_pay_for_the_talent_before_an_infection() {
        let mundane = budget(&draft(None, 0));
        let mut infected = draft(None, 0);
        infected.magic_tradition = Some(MagicTradition::Magician);
        infected.attributes.magic = Some(1);
        infected.qualities.push(crate::model::qualities::Quality {
            data: Some(
                serde_json::json!({"id": "rot", "arts": {"infection": {"strain": "II",
                "awakens": "Magician"}}}),
            ),
            ..Default::default()
        });
        let points = |all: &[crate::model::build::Budget]| {
            all.iter().find(|b| b.key == "points").unwrap().spent
        };
        assert_eq!(points(&budget(&infected)), points(&mundane));
        let wrong = validate(&infected).into_iter().map(|e| e.message);
        assert!(!wrong.into_iter().any(|e| e.contains("isn't available")));
    }

    /// What an infection awakens comes with all of its power points.
    #[test]
    fn an_infection_brings_powers_of_its_own() {
        let mut base = draft(None, 0).as_base();
        base.magic_tradition = Some(MagicTradition::Adept);
        base.attributes.magic = Some(1);
        base.qualities.push(crate::model::qualities::Quality {
            data: Some(serde_json::json!({"id": "rot",
                "arts": {"infection": {"strain": "II", "awakens": "Adept"}}})),
            ..Default::default()
        });
        assert_eq!(powers_not_bought(&base), 0);
        assert_eq!(start_points(&base), 0);
    }

    fn start_points(base: &CharacterBase) -> i32 {
        let mut draft = draft(None, 0);
        draft.magic_tradition = base.magic_tradition;
        draft.attributes = base.attributes.clone();
        draft.qualities = base.qualities.clone();
        start(&draft, rules_of(&draft))
            .character_points
            .unwrap()
            .spent
    }

    fn rules_of(draft: &CharacterDraft) -> &Sr6PointBuy {
        match draft.build.as_ref().unwrap().sr6_method.as_ref().unwrap() {
            Sr6Method::PointBuy(rules) => rules,
            _ => unreachable!(),
        }
    }
}
