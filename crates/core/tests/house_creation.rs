//! What a table's own rules change for new characters, with the prices worked out by hand.

mod house;

use house::{build, karma_on, points, problems, runner};
use personafix_core::model::{build::BuildMethod, edition::Edition, rule_table::Rule, skills::*};

fn skill(name: &str, rating: u8, karma: u8) -> Skill {
    Skill {
        name: name.to_string(),
        id: name.to_string(),
        group: Some("Stealth".to_string()),
        rating,
        karma,
        ..Default::default()
    }
}

fn stealth(rating: u8) -> SkillGroup {
    SkillGroup {
        name: "Stealth".to_string(),
        skills: ["Sneaking", "Palming", "Disguise"]
            .map(String::from)
            .to_vec(),
        rating,
        ..Default::default()
    }
}

fn specialized(mut skill: Skill) -> Skill {
    skill.specializations = vec![Specialization {
        name: "Crowds".to_string(),
        bonus: 2,
        ..Default::default()
    }];
    skill
}

#[test]
fn levels_above_a_group_cost_karma_unless_points_may_pay() {
    let mut d = runner(Edition::SR5, BuildMethod::Priority);
    d.skill_groups = vec![stealth(2)];
    d.skills = vec![skill("Sneaking", 4, 0)];
    assert_eq!(points(&d, "skills"), 0);
    assert_eq!(karma_on(&d, "skills"), 2 * (3 + 4));
    build(&mut d).insert(Rule::PointsAboveGroup, 1);
    assert_eq!(points(&d, "skills"), 2);
    assert_eq!(karma_on(&d, "skills"), 0);
}

#[test]
fn a_table_decides_whether_a_group_can_be_exceeded() {
    let says = |d: &_| {
        let all = problems(d);
        all.iter().any(|m| m.contains("above its group Stealth"))
    };
    for (edition, allowed) in [(Edition::SR4, false), (Edition::SR5, true)] {
        let mut d = runner(edition, BuildMethod::Karma);
        d.skill_groups = vec![stealth(2)];
        d.skills = vec![skill("Sneaking", 3, 0)];
        assert_eq!(says(&d), !allowed, "{edition}");
        build(&mut d).insert(Rule::SkillsAboveGroup, (!allowed).into());
        assert_eq!(says(&d), allowed, "{edition}");
    }
}

#[test]
fn sr4_pays_only_for_the_levels_above_the_group() {
    for (method, whole, above) in [
        (BuildMethod::BuildPoints, 20 + 4 * 4, 20 + 2 * 4),
        (BuildMethod::Karma, 20 + 4 + 4 + 6 + 8, 20 + 6 + 8),
    ] {
        let mut d = runner(Edition::SR4, method);
        d.skill_groups = vec![stealth(2)];
        d.skills = vec![skill("Sneaking", 4, 0)];
        assert_eq!(points(&d, "skills"), whole);
        build(&mut d).insert(Rule::SkillsAboveGroup, 1);
        assert_eq!(points(&d, "skills"), above);
    }
}

#[test]
fn a_skill_bought_with_karma_is_specialized_with_karma() {
    let mut d = runner(Edition::SR5, BuildMethod::Priority);
    d.skills = vec![specialized(skill("Sneaking", 2, 2))];
    assert_eq!(points(&d, "skills"), 0);
    assert_eq!(karma_on(&d, "skills"), 2 + 4 + 7);
    build(&mut d).insert(Rule::PointsForSpecialization, 1);
    assert_eq!(points(&d, "skills"), 1);
    assert_eq!(karma_on(&d, "skills"), 2 + 4);
    // One level by points is enough.
    let mut d = runner(Edition::SR5, BuildMethod::Priority);
    d.skills = vec![specialized(skill("Sneaking", 2, 1))];
    assert_eq!(points(&d, "skills"), 2);
}

#[test]
fn a_specialization_in_a_group_costs_karma_when_it_breaks_the_group() {
    let mut d = runner(Edition::SR5, BuildMethod::Priority);
    d.skill_groups = vec![stealth(2)];
    d.skills = vec![specialized(skill("Sneaking", 2, 0))];
    assert_eq!(karma_on(&d, "skills"), 7);
    build(&mut d).insert(Rule::SpecializationBreaksGroup, 0);
    assert_eq!(karma_on(&d, "skills"), 0);
    assert_eq!(points(&d, "skills"), 1);
}

#[test]
fn skills_raised_together_can_cost_what_their_group_would() {
    let mut d = runner(Edition::SR5, BuildMethod::Karma);
    d.skills = ["Sneaking", "Palming", "Disguise"]
        .map(|n| skill(n, 3, 3))
        .to_vec();
    d.skills[0].rating = 4;
    build(&mut d).insert(Rule::EqualSkillsAsGroup, 1);
    let alone = 3 * (2 + 4 + 6) + 8;
    // Nobody has said how big the group is.
    assert_eq!(karma_on(&d, "skills"), alone);
    d.purchases.group_sizes = [("Stealth".to_string(), 3)].into();
    assert_eq!(karma_on(&d, "skills"), 5 + 10 + 15 + 8);
    d.skills.pop();
    assert_eq!(karma_on(&d, "skills"), 2 * (2 + 4 + 6) + 8);
}
