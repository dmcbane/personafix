//! Bonuses of SR5 that only a few things have.

use serde_json::Value;

use super::{Compiler, Effect, EffectKind as K, Support, text};
use crate::engine::expr::Variables;
use crate::model::edition::Edition;
use crate::say;

pub(super) fn support(tag: &str, edition: Edition) -> Option<Support> {
    match edition {
        Edition::SR5 => {}
        Edition::SR4 | Edition::SR6 => return None,
    }
    match tag {
        "attributemaxclamp"
        | "skillgrouplevel"
        | "selectarmor"
        | "selectlimit"
        | "defensetest"
        | "addesstophysicalcmrecovery"
        | "addesstostuncmrecovery"
        | "reflexrecorderoptimization" => Some(Support::Applied),
        // Weapons aren't said to be in one hand or the other.
        "ambidextrous" => Some(Support::Recorded),
        _ => None,
    }
}

impl<V: Variables + ?Sized> Compiler<'_, V> {
    /// False: it is another bonus.
    pub(super) fn small(&mut self, tag: &str, node: &Value) -> bool {
        if support(tag, self.ctx.edition).is_none() {
            return false;
        }
        let e = match tag {
            "attributemaxclamp" => Effect::new(K::NoAugmentedMaximum, text(node, ""), 0.0),
            "skillgrouplevel" => {
                let levels = self.number(tag, node, &["val"]);
                let mut e = Effect::new(K::SkillGroup, text(node, "name"), levels);
                e.to_base = true;
                e
            }
            // `armor` reads it from the armor.
            "selectarmor" => {
                self.choice(tag);
                return true;
            }
            "selectlimit" => {
                let Some(choice) = self.choice(tag) else {
                    return true;
                };
                let kind = match choice.as_str() {
                    "Physical" => K::PhysicalLimit,
                    "Mental" => K::MentalLimit,
                    "Social" => K::SocialLimit,
                    _ => {
                        self.problem(say!("{tag}: there is no '{choice}' limit", tag, choice));
                        return true;
                    }
                };
                Effect::new(kind, "", self.number(tag, node, &["val"]))
            }
            "defensetest" => Effect::new(K::Dodge, "", self.number(tag, node, &["", "val"])),
            "addesstophysicalcmrecovery" => {
                Effect::new(K::EssenceHeals, "Recover from injury", 0.0)
            }
            "addesstostuncmrecovery" => Effect::new(K::EssenceHeals, "Recover from stun", 0.0),
            "reflexrecorderoptimization" => Effect::new(K::RecorderEasesGroup, "", 0.0),
            _ => Effect::new(K::Ambidextrous, "", 0.0),
        };
        self.out.effects.push(e);
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::engine::{
        pools::{self, SkillFacts},
        sheet::{self, tests::base},
    };
    use crate::model::{
        attributes::Metatype,
        character::CharacterBase,
        edition::Edition,
        items::{Grade, OwnedItem},
        qualities::Quality,
    };
    use crate::rules::{sr5::SR5Rules, traits::CharacterRules};
    use serde_json::{Value, json};

    fn with(data: Value, choice: &str) -> CharacterBase {
        let mut c = base(Edition::SR5);
        c.qualities = vec![Quality {
            name: "Q".to_string(),
            choice: choice.to_string(),
            data: Some(data),
            ..Default::default()
        }];
        c
    }

    fn facts() -> Vec<SkillFacts> {
        let fact = |name: &str, group: &str| SkillFacts {
            name: name.to_string(),
            attribute: "AGI".to_string(),
            category: "Combat Active".to_string(),
            group: group.to_string(),
            defaults: true,
            ..Default::default()
        };
        vec![
            fact("Pistols", "Firearms"),
            fact("Longarms", "Firearms"),
            fact("Clubs", "Close Combat"),
        ]
    }

    fn pools_of(c: &CharacterBase) -> pools::Pools {
        pools::of(&SR5Rules.apply_improvements(c, &[]), &facts())
    }

    fn bonus(all: &[pools::Pool], name: &str) -> i32 {
        all.iter().find(|p| p.name == name).unwrap().value
    }

    fn skill(c: &CharacterBase, name: &str) -> Option<i32> {
        let pools = pools_of(c);
        pools.skills.iter().find(|s| s.name == name).unwrap().pool
    }

    #[test]
    fn healing_can_count_essence() {
        let heals =
            json!({"bonus": {"addesstophysicalcmrecovery": "", "addesstostuncmrecovery": ""}});
        let mut c = with(json!({}), "");
        assert_eq!(bonus(&pools_of(&c).tests, "Recover from injury"), 6);
        c.qualities = with(heals, "").qualities;
        assert_eq!(bonus(&pools_of(&c).tests, "Recover from injury"), 12);
        assert_eq!(bonus(&pools_of(&c).tests, "Recover from stun"), 12);
        c.attributes.essence = 470;
        assert_eq!(bonus(&pools_of(&c).tests, "Recover from stun"), 10);
    }

    #[test]
    fn one_limit_is_picked_and_defense_can_suffer() {
        let plain = pools_of(&with(json!({}), ""));
        let c = with(json!({"bonus": {"selectlimit": {"val": "1"}}}), "Mental");
        let now = pools_of(&c);
        assert_eq!(
            bonus(&now.limits, "Mental"),
            bonus(&plain.limits, "Mental") + 1
        );
        assert_eq!(bonus(&now.limits, "Social"), bonus(&plain.limits, "Social"));
        let now = pools_of(&with(json!({"bonus": {"defensetest": "-1"}}), ""));
        assert_eq!(
            bonus(&now.tests, "Defense"),
            bonus(&plain.tests, "Defense") - 1
        );
    }

    #[test]
    fn a_mentor_teaches_a_group() {
        let c = with(
            json!({"bonus": {"skillgrouplevel": {"name": "Firearms", "val": "1"}}}),
            "",
        );
        assert_eq!(skill(&c, "Pistols"), Some(4));
        assert_eq!(skill(&c, "Clubs"), Some(2));
    }

    #[test]
    fn a_reflex_recorder_can_help_its_whole_group() {
        let mut c = with(json!({"bonus": {"reflexrecorderoptimization": ""}}), "");
        assert_eq!(skill(&c, "Longarms"), Some(2));
        c.items = vec![OwnedItem {
            kind: "bioware/biowares".to_string(),
            name: "Reflex Recorder".to_string(),
            choice: "Pistols".to_string(),
            data: json!({}),
            ..Default::default()
        }];
        assert_eq!(skill(&c, "Longarms"), Some(3));
        assert_eq!(skill(&c, "Clubs"), Some(2));
    }

    #[test]
    fn the_infirm_cannot_be_augmented_beyond_their_maximum() {
        let infirm = json!({
            "bonus": {"specificattribute": {"name": "STR", "max": "-1"}},
            "firstlevelbonus": {"attributemaxclamp": ["AGI", "STR"]},
        });
        let mut c = with(infirm, "");
        let mut twice = c.qualities[0].clone();
        twice.id = "2".to_string();
        c.qualities.push(twice);
        c.attributes.strength = 3;
        let strong = json!({"bonus": {"specificattribute": {"name": "STR", "val": "4"}}});
        c.items = vec![OwnedItem {
            kind: "bioware/biowares".to_string(),
            data: strong,
            ..Default::default()
        }];
        let limits = SR5Rules.racial_limits(&Metatype::Human).unwrap();
        let strength = |c: &CharacterBase| sheet::compute(c, Some(&limits)).attributes.strength;
        assert_eq!(strength(&c), 4); // 6, less one for each level
        c.qualities.clear();
        assert_eq!(strength(&c), 7);
    }

    #[test]
    fn a_grade_can_take_a_point_of_magic() {
        let mut c = base(Edition::SR5);
        c.attributes.magic = Some(5);
        let part = OwnedItem {
            id: "1".to_string(),
            kind: "cyberware/cyberwares".to_string(),
            name: "Eyes".to_string(),
            grade: Some(Grade {
                essence: 0.75,
                bonus: json!({"specificattribute": {"name": "MAG", "val": "-1", "max": "-1"}}),
                ..Default::default()
            }),
            data: json!({"ess": "0"}),
            ..Default::default()
        };
        let magic = |c: &CharacterBase| {
            let sheet = SR5Rules.apply_improvements(c, &[]);
            sheet.computed_attributes.magic
        };
        assert_eq!(magic(&c), Some(5));
        let built_in = OwnedItem {
            id: "2".to_string(),
            ..part.clone()
        };
        c.items = vec![OwnedItem {
            children: vec![built_in],
            ..part
        }];
        assert_eq!(magic(&c), Some(4));
    }
}
