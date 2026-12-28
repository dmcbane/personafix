//! Shadowrun, Sixth World. What a new character costs is in `sr6_creation`.

use crate::engine::books;
use crate::engine::sr6::{self, Traits};
use crate::engine::sr6_gear::{
    armor,
    bonuses::{Bonuses, MOST_DICE},
};
use crate::engine::{sr6_matrix::emerged::sprite_monitor, sr6_traits};
use crate::model::{
    attributes::{Metatype, RacialLimits},
    belongings::Belongings,
    build::Budget,
    character::{CharacterBase, CharacterDraft, ComputedCharacter},
    improvements::Improvement,
    validation::ValidationError,
};

use super::{critters, sr6_creation, traits::CharacterRules};
use crate::say;

/// Highest rank of a skill in play (p. 92).
pub const MOST_IN_PLAY: u8 = 9;

pub struct SR6Rules;

/// Force or level of a critter.
fn critter_level(limits: &RacialLimits) -> u8 {
    limits.critter.as_ref().map_or(0, |c| c.force)
}

impl CharacterRules for SR6Rules {
    fn creation_method(&self) -> &str {
        "Priority"
    }

    fn karma_cost_skill(&self, from: u8, to: u8) -> u32 {
        sr6_creation::levels(i32::from(from), i32::from(to)) as u32
    }

    fn karma_cost_attribute(&self, from: u8, to: u8) -> u32 {
        sr6_creation::levels(i32::from(from), i32::from(to)) as u32
    }

    fn budget(&self, draft: &CharacterDraft) -> Vec<Budget> {
        if critters::is_one(draft) {
            return vec![];
        }
        sr6_creation::budget(draft)
    }

    fn validate_creation(&self, draft: &CharacterDraft) -> Vec<ValidationError> {
        critters::problems(draft).unwrap_or_else(|| sr6_creation::validate(draft))
    }

    /// Nothing gives an SR6 character improvements yet, so any are reported.
    fn apply_improvements(
        &self,
        base: &CharacterBase,
        improvements: &[Improvement],
    ) -> ComputedCharacter {
        let extras = sr6_traits::extras(base);
        let bonuses = Bonuses::at_table(base).with(&extras);
        let mut attributes = bonuses.augmented(&base.attributes);
        let essence = base.essence();
        attributes.essence = essence.essence.0;
        let less = |value: Option<u8>, by| value.map(|v: u8| v.saturating_sub(by));
        attributes.magic = less(attributes.magic, essence.magic_loss);
        attributes.resonance = less(attributes.resonance, essence.resonance_loss);
        let traits = Traits::of(&base.qualities);
        let boxes = match traits.small_monitor() {
            true => 6 + i32::from(attributes.body / 2),
            false => i32::from(self.physical_condition_monitor(attributes.body)),
        };
        let boxes = boxes
            .saturating_add(traits.physical_boxes())
            .saturating_add(bonuses.physical_boxes());
        // p. 76: nothing takes it below 2.
        let stun = i32::from(self.stun_condition_monitor(attributes.willpower));
        let stun = stun.saturating_add(bonuses.stun_boxes()).clamp(2, 255);
        let limits = base.racial_limits.as_ref();
        let critter = limits.and_then(|l| l.critter.as_ref()?.sr6.as_ref());
        // p. 147 and 215: spirits and most animals have one monitor.
        let (boxes, stun) = match critter.map_or("", |c| &c.monitor) {
            "Body" => (boxes, 0),
            "Willpower" => (stun, 0),
            "Matrix" => {
                let level = i32::from(limits.map_or(0, critter_level));
                (sprite_monitor(level), 0)
            }
            _ => (boxes, stun),
        };
        let printed = limits.and_then(|l| l.critter.as_ref()?.initiative);
        let printed = printed.map(i32::from);
        let own = critter.map_or(self.initiative_dice(), |c| c.initiative_dice);
        let dice = i32::from(own) + bonuses.initiative_dice();
        let dice = dice.clamp(1, MOST_DICE) as u8;
        let mut unapplied = sr6::unapplied(base);
        unapplied.extend(
            improvements
                .iter()
                .map(|i| say!("{name}: not applied", name = format!("{i:?}"))),
        );
        let armor = armor::rating(&bonuses, &mut unapplied);
        let mut sheet = sr6::sheet(&attributes, &traits, &bonuses, armor, dice);
        let house = base.build.as_ref().map(|b| &b.house);
        if house.is_none_or(|h| h.uses_book("FS")) {
            let worn = armor::social_rating(&bonuses, &mut unapplied);
            sheet.social_rating = worn.map(|w| w + i32::from(attributes.charisma));
        }
        if let Some(critter) = critter {
            sheet.major_actions = critter.major_actions.into();
        }
        ComputedCharacter {
            people: Default::default(),
            animal: None,
            as_animal: None,
            physical_condition_monitor: boxes.clamp(0, 255) as u8,
            stun_condition_monitor: stun as u8,
            initiative: printed
                .unwrap_or_else(|| self.initiative_score(attributes.reaction, attributes.intuition))
                .saturating_add(bonuses.initiative())
                .max(0),
            initiative_dice: dice,
            sr6: Some(sheet),
            effective_armor: armor.max(0) as u32,
            impact_armor: None,
            belongings: Belongings::of(base),
            base: base.clone(),
            active_improvements: improvements.to_vec(),
            effects: vec![],
            movement: Default::default(),
            critter: Default::default(),
            other_books: books::others(base),
            condition: Default::default(),
            unapplied,
            pools: Default::default(),
            magic: Default::default(),
            resonance: Default::default(),
            arms: Default::default(),
            vehicles: Default::default(),
            matrix: Default::default(),
            actions: vec![],
            ai: None,
            drugs: Default::default(),
            learning: Default::default(),
            computed_attributes: attributes,
            validation_errors: vec![],
            total_karma_earned: 0,
            total_karma_spent: 0,
            nuyen: 0,
            initiation_grade: base.purchases.initiations.len() as u8,
            submersion_grade: base.purchases.submersions.len() as u8,
        }
    }

    fn physical_condition_monitor(&self, body: u8) -> u8 {
        8 + body.div_ceil(2)
    }

    fn stun_condition_monitor(&self, willpower: u8) -> u8 {
        8 + willpower.div_ceil(2)
    }

    fn initiative_score(&self, reaction: u8, intuition: u8) -> i32 {
        i32::from(reaction) + i32::from(intuition)
    }

    fn initiative_dice(&self) -> u8 {
        1
    }

    /// They come from the game data only.
    fn racial_limits(&self, _metatype: &Metatype) -> Option<RacialLimits> {
        None
    }

    fn max_skill_rating(&self) -> u8 {
        MOST_IN_PLAY
    }

    /// p. 68 and 167
    fn initiation_karma_cost(&self, grade: u8) -> u32 {
        10 + u32::from(grade)
    }

    fn submersion_karma_cost(&self, grade: u8) -> u32 {
        10 + u32::from(grade)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::model::{
        attributes::Attributes, edition::Edition, items::OwnedItem, qualities::Quality,
    };
    use serde_json::json;

    #[test]
    fn derived_numbers() {
        let mut c = base(Edition::SR6);
        c.attributes.body = 5;
        c.attributes.willpower = 2;
        c.attributes.strength = 4;
        c.qualities.push(Quality {
            level: 2,
            data: Some(json!({"effects": {"physicalBoxes": 1, "defenseRating": 1}})),
            ..Default::default()
        });
        let c = SR6Rules.apply_improvements(&c, &[]);
        assert_eq!(c.physical_condition_monitor, 13);
        assert_eq!(c.stun_condition_monitor, 9);
        assert_eq!((c.initiative, c.initiative_dice), (6, 1));
        let sheet = c.sr6.unwrap();
        assert_eq!((sheet.defense_rating, sheet.unarmed_attack_rating), (7, 7));
        assert_eq!((sheet.major_actions, sheet.minor_actions), (1, 2));
        assert_eq!((sheet.lift_kg, sheet.lift_overhead_kg), (160, 80));
        assert!(c.unapplied.is_empty());
    }

    fn thing(kind: &str, data: serde_json::Value) -> OwnedItem {
        OwnedItem {
            id: kind.to_string(),
            kind: kind.to_string(),
            name: "Thing".to_string(),
            data,
            ..Default::default()
        }
    }

    /// Firing Squad p. 50
    #[test]
    fn what_is_worn_counts_for_the_impression() {
        let mut c = base(Edition::SR6);
        c.attributes.charisma = 4;
        let social = |c: &_| {
            SR6Rules
                .apply_improvements(c, &[])
                .sr6
                .unwrap()
                .social_rating
        };
        c.items = vec![thing("armor/armors", json!({"defenseRating": 7}))];
        assert_eq!(social(&c), None);
        for (id, rating) in [("suit", -9), ("hat", 2)] {
            c.items.push(OwnedItem {
                id: id.to_string(),
                ..thing("armor/armors", json!({"socialRating": rating}))
            });
        }
        assert_eq!(social(&c), Some(-3));
        c.items[1].equipped = false;
        assert_eq!(social(&c), Some(6));
        // Only for tables that use the book.
        let mut build = crate::model::build::BuildSettings::standard(Edition::SR6);
        build.house.books = Some(vec!["SWC".to_string()]);
        c.build = Some(build);
        assert_eq!(social(&c), None);
    }

    #[test]
    fn armor_and_hard_skin_raise_the_defense_rating() {
        let mut c = base(Edition::SR6);
        c.attributes.body = 2;
        c.items = vec![
            thing("armor/armors", json!({"defenseRating": 7})),
            thing(
                "bioware/biowares",
                json!({"effects": {"defenseRating": 3}, "defenseRating": 5}),
            ),
        ];
        let c = SR6Rules.apply_improvements(&c, &[]);
        assert_eq!(c.effective_armor, 7);
        assert_eq!(c.belongings.armor[0].armor_value, 7);
        assert_eq!(c.sr6.unwrap().defense_rating, 17);
    }

    #[test]
    fn augmentations_change_the_sheet() {
        let mut c = base(Edition::SR6);
        c.attributes = Attributes {
            body: 3,
            reaction: 3,
            intuition: 2,
            essence: 600,
            magic: Some(5),
            ..c.attributes
        };
        let mut ware = thing(
            "cyberware/cyberwares",
            json!({"ess": 1.2, "effects": {"attributes": {"body": 2, "reaction": 1},
                "initiativeDice": 9, "physicalBoxes": 1}}),
        );
        c.items = vec![ware.clone()];
        let now = SR6Rules.apply_improvements(&c, &[]);
        assert_eq!(now.computed_attributes.body, 5);
        assert_eq!(now.base.attributes.body, 3);
        assert_eq!(now.physical_condition_monitor, 12);
        assert_eq!((now.initiative, now.initiative_dice), (6, 5));
        assert_eq!(now.sr6.unwrap().minor_actions, 5);
        assert_eq!(now.computed_attributes.essence, 480);
        assert_eq!(now.computed_attributes.magic, Some(3));

        ware.data["ess"] = json!(9);
        c.items = vec![ware];
        let now = SR6Rules.apply_improvements(&c, &[]);
        assert_eq!(now.computed_attributes.magic, Some(0));
    }

    #[test]
    fn gear_from_data_without_rules_is_noted() {
        let notes = |item: OwnedItem| {
            let mut c = base(Edition::SR6);
            c.items = vec![item];
            SR6Rules.apply_improvements(&c, &[]).unapplied
        };
        for kind in ["weapons/weapons", "armor/armors", "vehicles/vehicles"] {
            let known = json!({"rules": {}, "defenseRating": 1});
            assert_eq!(notes(thing(kind, known)).len(), 0, "{kind}");
            let old = thing(kind, json!({"defenseRating": 1}));
            let holder = OwnedItem {
                children: vec![old.clone()],
                ..thing("gear/gears", json!({}))
            };
            assert_eq!(notes(old).len(), 1, "{kind}");
            assert_eq!(notes(holder).len(), 1, "{kind}");
        }
    }

    #[test]
    fn says_which_qualities_do_nothing_yet() {
        let mut c = base(Edition::SR6);
        c.qualities.push(Quality {
            name: "Glows".to_string(),
            source: "XX".to_string(),
            page: "12".to_string(),
            data: Some(json!({"effectInProse": true})),
            ..Default::default()
        });
        let c = SR6Rules.apply_improvements(&c, &[]);
        assert_eq!(c.unapplied, ["Glows: not applied, see XX p. 12"]);
    }

    #[test]
    fn every_level_costs_five_times_its_rating() {
        assert_eq!(SR6Rules.karma_cost_attribute(2, 4), 35);
        assert_eq!(SR6Rules.karma_cost_skill(0, 1), 5);
        assert_eq!(SR6Rules.karma_cost_skill(4, 4), 0);
    }
}
