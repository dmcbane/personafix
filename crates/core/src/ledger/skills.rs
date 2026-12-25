//! What learning does to a character's skills and skill groups.

use crate::engine::sr6::EXPERT;
use crate::model::{
    character::CharacterBase,
    edition::Edition,
    skills::{Skill, SkillGroup, Specialization},
};

fn holds(group: &SkillGroup, name: &str) -> bool {
    group.skills.iter().any(|s| s == name)
}

/// Splits a group into skills of its rating.
fn break_up(base: &mut CharacterBase, at: usize) {
    let group = base.skill_groups.remove(at);
    for name in &group.skills {
        match base.skills.iter_mut().find(|s| s.name == *name) {
            Some(skill) => skill.rating = skill.rating.max(group.rating),
            None => base.skills.push(Skill {
                id: name.clone(),
                name: name.clone(),
                group: Some(group.name.clone()),
                rating: group.rating,
                ..Default::default()
            }),
        }
    }
}

/// The skill itself, apart from its group. In SR4 that breaks the group for good; in SR5 the rest
/// keep it, and it is whole again once they catch up.
fn single<'a>(base: &'a mut CharacterBase, name: &str, subject: &str) -> Option<&'a mut Skill> {
    if let Some(at) = base.skill_groups.iter().position(|g| holds(g, name)) {
        if base.edition == Edition::SR4 {
            break_up(base, at);
        } else if !base.skills.iter().any(|s| s.name == name) {
            let group = &base.skill_groups[at];
            base.skills.push(Skill {
                id: name.to_string(),
                name: name.to_string(),
                group: Some(group.name.clone()),
                rating: group.rating,
                ..Default::default()
            });
        }
    }
    let mut all = base.skills.iter_mut();
    // Older entries don't say what an exotic skill covers.
    all.find(|s| s.name == name && (subject.is_empty() || s.subject() == subject))
}

/// Sets a skill's rating. One the character didn't have is learned.
pub fn raise(base: &mut CharacterBase, name: &str, subject: &str, to: u8, attribute: &str) {
    if let Some(skill) = single(base, name, subject) {
        skill.rating = to;
        if skill.linked_attribute.is_empty() {
            skill.linked_attribute = attribute.to_string();
        }
        return;
    }
    base.skills.push(Skill {
        id: name.to_string(),
        name: name.to_string(),
        linked_attribute: attribute.to_string(),
        rating: to,
        ..Default::default()
    });
}

pub fn learn(base: &mut CharacterBase, skill: &Skill) {
    match single(base, &skill.name, skill.subject()) {
        Some(own) if !skill.exotic => own.rating = own.rating.max(skill.rating),
        _ => base.skills.push(skill.clone()),
    }
}

pub fn raise_group(base: &mut CharacterBase, name: &str, members: &[String], to: u8) {
    match base.skill_groups.iter_mut().find(|g| g.name == name) {
        Some(group) => group.rating = to,
        None => base.skill_groups.push(SkillGroup {
            name: name.to_string(),
            skills: members.to_vec(),
            rating: to,
            ..Default::default()
        }),
    }
    for skill in base.skills.iter_mut().filter(|s| members.contains(&s.name)) {
        skill.rating = skill.rating.max(to);
    }
}

/// SR6: false if there is no such specialization.
pub fn become_expert(base: &mut CharacterBase, skill: &str, name: &str) -> bool {
    let skill = base.skills.iter_mut().find(|s| s.name == skill);
    let found = skill.and_then(|s| s.specializations.iter_mut().find(|s| s.name == name));
    found.map(|s| s.bonus = EXPERT).is_some()
}

/// False if there is no such skill.
pub fn specialize(base: &mut CharacterBase, skill: &str, knowledge: bool, name: &str) -> bool {
    let new = Specialization {
        name: name.to_string(),
        bonus: 2,
        ..Default::default()
    };
    let found = match knowledge {
        true => {
            let mut all = base.knowledge_skills.iter_mut();
            all.find(|k| k.name == skill)
                .map(|k| &mut k.specializations)
        }
        false => single(base, skill, "").map(|s| &mut s.specializations),
    };
    found.map(|all| all.push(new)).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::learning::learned;
    use crate::engine::sheet::tests::base;

    fn grouped(edition: Edition) -> CharacterBase {
        let mut c = base(edition);
        c.skill_groups = vec![SkillGroup {
            name: "Firearms".to_string(),
            skills: ["Pistols", "Longarms"].map(str::to_string).to_vec(),
            rating: 3,
            ..Default::default()
        }];
        c
    }

    #[test]
    fn raising_one_skill_breaks_an_sr4_group_for_good() {
        let mut c = grouped(Edition::SR4);
        raise(&mut c, "Pistols", "", 4, "AGI");
        assert!(c.skill_groups.is_empty());
        let ratings = ["Pistols", "Longarms"].map(|s| learned(&c, s));
        assert_eq!(ratings, [4, 3]);
        let mut c = grouped(Edition::SR4);
        assert!(specialize(&mut c, "Longarms", false, "Shotguns"));
        assert!(c.skill_groups.is_empty());
        assert_eq!(learned(&c, "Longarms"), 3);
    }

    #[test]
    fn an_sr5_group_goes_on_once_its_skills_are_equal() {
        let mut c = grouped(Edition::SR5);
        raise(&mut c, "Pistols", "", 4, "AGI");
        assert_eq!((learned(&c, "Pistols"), learned(&c, "Longarms")), (4, 3));
        raise(&mut c, "Longarms", "", 4, "AGI");
        raise_group(
            &mut c,
            "Firearms",
            &["Pistols".into(), "Longarms".into()],
            5,
        );
        assert_eq!((learned(&c, "Pistols"), learned(&c, "Longarms")), (5, 5));
        assert_eq!(c.skill_groups.len(), 1);
    }

    #[test]
    fn exotic_skills_are_told_apart_by_what_they_cover() {
        let exotic = |subject: &str| Skill {
            name: "Exotic Melee Weapon".to_string(),
            exotic: true,
            rating: 1,
            specializations: vec![Specialization {
                name: subject.to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut c = base(Edition::SR5);
        learn(&mut c, &exotic("Whip"));
        learn(&mut c, &exotic("Garrote"));
        raise(&mut c, "Exotic Melee Weapon", "Garrote", 2, "AGI");
        let ratings: Vec<u8> = c.skills.iter().map(|s| s.rating).collect();
        assert_eq!(ratings, [1, 2]);
    }

    #[test]
    fn a_specialization_needs_its_skill() {
        assert!(!specialize(
            &mut base(Edition::SR5),
            "Con",
            false,
            "Fast Talk"
        ));
    }
}
