//! Shadowrun, Sixth World. What a new character costs is in `sr6_creation`.

use crate::engine::sr6::{self, Traits};
use crate::model::{
    attributes::{Metatype, RacialLimits},
    belongings::Belongings,
    build::Budget,
    character::{CharacterBase, CharacterDraft, ComputedCharacter},
    improvements::Improvement,
    validation::ValidationError,
};

use super::{sr6_creation, traits::CharacterRules};

/// Highest rank of a skill in play (p. 92).
pub const MOST_IN_PLAY: u8 = 9;

pub struct SR6Rules;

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
        sr6_creation::budget(draft)
    }

    fn validate_creation(&self, draft: &CharacterDraft) -> Vec<ValidationError> {
        sr6_creation::validate(draft)
    }

    /// Nothing gives an SR6 character improvements yet, so any are reported.
    fn apply_improvements(
        &self,
        base: &CharacterBase,
        improvements: &[Improvement],
    ) -> ComputedCharacter {
        let attributes = base.attributes.clone();
        let traits = Traits::of(&base.qualities);
        let boxes =
            i32::from(self.physical_condition_monitor(attributes.body)) + traits.physical_boxes();
        let dice = self.initiative_dice();
        let mut unapplied = sr6::unapplied(base);
        unapplied.extend(improvements.iter().map(|i| format!("{i:?}: not applied")));
        ComputedCharacter {
            physical_condition_monitor: boxes.clamp(0, 255) as u8,
            stun_condition_monitor: self.stun_condition_monitor(attributes.willpower),
            initiative: self.initiative_score(attributes.reaction, attributes.intuition),
            initiative_dice: dice,
            sr6: Some(sr6::sheet(&attributes, &traits, dice)),
            effective_armor: 0,
            impact_armor: None,
            belongings: Belongings::of(base),
            base: base.clone(),
            active_improvements: improvements.to_vec(),
            effects: vec![],
            movement: Default::default(),
            critter: Default::default(),
            condition: Default::default(),
            unapplied,
            pools: Default::default(),
            magic: Default::default(),
            resonance: Default::default(),
            arms: Default::default(),
            vehicles: Default::default(),
            matrix: Default::default(),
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

    /// p. 69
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
    use crate::model::{edition::Edition, qualities::Quality};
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
