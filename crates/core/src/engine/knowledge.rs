//! Knowledge and language skills, learned or from software and hardwiring.

use super::effects::{Effect, EffectKind, total};
use super::pools::SkillFacts;
use crate::model::{
    character::ComputedCharacter, edition::Edition, qualities::Quality, skills::KnowledgeSkill,
};

/// The kinds of knowledge that can be learned.
pub const CATEGORIES: [&str; 5] = ["Academic", "Interest", "Language", "Professional", "Street"];

pub fn attribute(category: &str) -> &'static str {
    match category {
        "Academic" | "Professional" => "LOG",
        _ => "INT",
    }
}

/// How many languages can have been spoken from childhood.
pub fn native_languages(effects: &[Effect], qualities: &[Quality], edition: Edition) -> usize {
    // SR4's data doesn't say what Bilingual does.
    let bilingual = edition == Edition::SR4 && qualities.iter().any(|q| q.name == "Bilingual");
    let more = total(effects, EffectKind::NativeLanguages, edition).max(0.0) as usize;
    1 + more + usize::from(bilingual)
}

/// The rating software and hardwiring give a knowledge skill.
pub fn software(c: &ComputedCharacter, name: &str) -> i32 {
    let edition = c.base.edition;
    let best = |kind| {
        let mine = c
            .effects
            .iter()
            .filter(|e| e.kind == kind && e.name == name);
        mine.map(|e| e.value as i32).max().unwrap_or(0)
    };
    let has = |kind| c.effects.iter().any(|e| e.kind == kind);
    let limit = match edition {
        // Skillwires can read it as well, and neither limits it.
        Edition::SR4 if has(EffectKind::Skillwire) || has(EffectKind::SkillsoftAccess) => i32::MAX,
        Edition::SR4 => 0,
        _ => total(&c.effects, EffectKind::SkillsoftAccess, edition) as i32,
    };
    best(EffectKind::KnowledgeHardwire).max(best(EffectKind::Knowsoft).min(limit))
}

/// The knowledge skills it learned, then those it only has from software and hardwiring.
pub fn all(c: &ComputedCharacter, facts: &[SkillFacts]) -> Vec<KnowledgeSkill> {
    let mut out = c.base.knowledge_skills.clone();
    for e in &c.effects {
        let given = matches!(e.kind, EffectKind::Knowsoft | EffectKind::KnowledgeHardwire);
        if !given || software(c, &e.name) == 0 || out.iter().any(|k| k.name == e.name) {
            continue;
        }
        let fact = facts.iter().find(|f| f.knowledge && f.name == e.name);
        out.push(KnowledgeSkill {
            name: e.name.clone(),
            category: match fact {
                Some(f) if e.detail.is_empty() => f.category.clone(),
                _ => e.detail.clone(),
            },
            ..Default::default()
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::pools::{self, SkillPool};
    use crate::engine::sheet::tests::base;
    use crate::model::{
        character::CharacterBase,
        items::OwnedItem,
        skills::{Skill, Specialization},
    };
    use crate::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};
    use serde_json::{Value, json};

    fn gear(name: &str, rating: i32, choice: &str, bonus: Value) -> OwnedItem {
        OwnedItem {
            kind: "gear/gears".to_string(),
            name: name.to_string(),
            rating,
            choice: choice.to_string(),
            data: json!({
                "category": if name.ends_with("soft") { "Skillsofts" } else { "" },
                "bonus": bonus,
            }),
            ..Default::default()
        }
    }

    fn rolled(c: &CharacterBase, name: &str) -> Option<SkillPool> {
        let rules: &dyn CharacterRules = match c.edition {
            Edition::SR4 => &SR4Rules,
            _ => &SR5Rules,
        };
        let c = rules.apply_improvements(c, &[]);
        let facts = SkillFacts {
            name: "Biology".to_string(),
            category: "Academic".to_string(),
            knowledge: true,
            ..Default::default()
        };
        let pools = pools::of(&c, &[facts]);
        pools.skills.into_iter().find(|s| s.name == name)
    }

    #[test]
    fn sr5_knowsofts_need_access_and_stop_at_it() {
        let mut c = base(Edition::SR5);
        c.attributes.logic = 5;
        let soft = json!({"skillsoft": {"@excludecategory": "Language", "val": "Rating"}});
        c.items = vec![gear("Knowsoft", 4, "Biology", soft)];
        assert_eq!(rolled(&c, "Biology"), None);
        let jack = json!({"skillsoftaccess": "Rating"});
        c.items.push(gear("Skilljack", 3, "", jack));
        let biology = rolled(&c, "Biology").unwrap();
        assert_eq!((biology.rating, biology.pool), (3, Some(8)));
        // Learned better than the software.
        c.knowledge_skills = vec![KnowledgeSkill {
            name: "Biology".to_string(),
            category: "Academic".to_string(),
            rating: 5,
            ..Default::default()
        }];
        assert_eq!(rolled(&c, "Biology").unwrap().rating, 5);
    }

    #[test]
    fn hardwired_knowledge_needs_nothing_else() {
        let mut c = base(Edition::SR5);
        let wired = json!({"hardwires": {"@knowledgeskill": "True", "$text": "Rating"}});
        c.items = vec![gear("Knowledge Hardwires", 2, "Biology", wired)];
        assert_eq!(rolled(&c, "Biology").unwrap().pool, Some(5));
    }

    #[test]
    fn sr4_knowsofts_work_in_full_with_any_way_to_read_them() {
        let mut c = base(Edition::SR4);
        c.items = vec![gear(
            "Linguasoft",
            4,
            "Sperethiel",
            json!({"selecttext": ""}),
        )];
        assert_eq!(rolled(&c, "Sperethiel"), None);
        for reader in [json!({"skillwire": "1"}), json!({"skillsoftaccess": ""})] {
            c.items.truncate(1);
            c.items.push(gear("Reader", 1, "", reader));
            let language = rolled(&c, "Sperethiel").unwrap();
            assert_eq!((language.rating, language.pool), (4, Some(7)));
        }
    }

    fn talker(edition: Edition, bonus: Value, choice: &str) -> SkillPool {
        let mut c = base(edition);
        c.attributes.logic = 6;
        c.skills = vec![Skill {
            name: "Negotiation".to_string(),
            linked_attribute: "CHA".to_string(),
            rating: 2,
            specializations: vec![Specialization {
                name: "Diplomacy".to_string(),
                bonus: 2,
                ..Default::default()
            }],
            ..Default::default()
        }];
        c.items = vec![gear("Test", 0, choice, bonus)];
        rolled(&c, "Negotiation").unwrap()
    }

    #[test]
    fn another_attribute_is_offered_when_it_is_better() {
        let swap = |attribute: &str| {
            let bonus = json!({"swapskillspecattribute": {
                "limittoskill": "Negotiation", "spec": "Diplomacy", "attribute": attribute,
            }});
            talker(Edition::SR5, bonus, "")
        };
        let better = swap("LOG");
        assert_eq!(better.pool, Some(5));
        assert_eq!(better.situational[0].value, 3);
        assert_eq!(better.situational[0].when, "Diplomacy, rolled with LOG");
        assert!(swap("INT").situational.is_empty());
    }

    #[test]
    fn sr4_mind_over_matter_replaces_the_attribute() {
        let mut c = base(Edition::SR4);
        c.attributes.logic = 6;
        c.skills = vec![Skill {
            name: "Pistols".to_string(),
            linked_attribute: "AGI".to_string(),
            rating: 2,
            ..Default::default()
        }];
        c.items = vec![gear("Test", 0, "AGI", json!({"swapskillattribute": ""}))];
        let pistols = rolled(&c, "Pistols").unwrap();
        assert_eq!((pistols.attribute.as_str(), pistols.pool), ("LOG", Some(8)));
    }

    #[test]
    fn expertise_and_lost_confidence_change_specializations() {
        let expert = json!({"selectexpertise": {"@limittoskill": "Negotiation"}});
        let skill = talker(Edition::SR5, expert, "Diplomacy");
        let named = |s: &SkillPool| s.specializations[0].bonus;
        assert_eq!((skill.specializations.len(), named(&skill)), (1, 3));
        let shaken = json!({"selectskill": {"val": "-2", "disablespecializationeffects": ""}});
        let skill = talker(Edition::SR5, shaken, "Negotiation");
        assert_eq!((skill.pool, named(&skill)), (Some(3), 0));
    }
}
