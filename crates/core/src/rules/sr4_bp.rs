//! What a new SR4 character costs, in build points or in karma.
//!
//! Behaviour is specified in `docs/parity/creation-sr4.md`.

use super::{martial_arts, sr4::SR4Rules, traits::CharacterRules};
use crate::engine::{
    effects::{Effect, EffectKind},
    learning, magic, magic_prices, natural_magic,
    qualities::allowance,
    resonance, sr4_forms,
};
use crate::model::said::k;
use crate::model::{
    attributes::RacialLimits,
    build::BuildMethod,
    character::CharacterDraft,
    contacts::Contact,
    qualities::QualityType,
    rule_table::{Rule, Rules},
    skills::KnowledgeSkill,
};

/// Limits on the rules in `docs/parity/creation-sr4.md` section 1 that differ by method.
#[derive(Debug, Clone, Copy)]
pub struct Method {
    pub karma: bool,
    /// Cost of one point of quality.
    pub quality: i32,
    /// Of one point of contact or enemy.
    pub contact: i32,
    pub nuyen_per_point: i64,
    pub max_nuyen_points: i32,
    pub max_enemies: i32,
}

pub fn method(draft: &CharacterDraft) -> Method {
    let rules = draft.rules();
    let max_nuyen_points = rules.get(Rule::MostForNuyen);
    match draft.build.as_ref().map(|b| b.method) {
        Some(BuildMethod::Karma) => Method {
            karma: true,
            quality: rules.get(Rule::QualityKarma),
            contact: rules.get(Rule::ContactKarma),
            nuyen_per_point: rules.get(Rule::NuyenPerKarma).into(),
            max_nuyen_points,
            max_enemies: 50,
        },
        _ => Method {
            karma: false,
            quality: 1,
            contact: rules.get(Rule::ContactPoints),
            nuyen_per_point: rules.get(Rule::NuyenPerPoint).into(),
            max_nuyen_points,
            max_enemies: 25,
        },
    }
}

/// `from + (from + 1) + … + to`
fn sum(from: i32, to: i32) -> i32 {
    (from..=to).sum()
}

/// Raising an attribute from `min` to `value`. Reaching the maximum costs extra build points.
fn attribute(value: u8, (min, max): (u8, u8), rules: Rules, karma: bool) -> i32 {
    let (v, min, max) = (i32::from(value), i32::from(min), i32::from(max));
    if karma {
        rules.get(Rule::AttributeKarma) * sum(min + 1, v)
    } else {
        let last = match v == max && max > min {
            true => rules.get(Rule::MaximumPoints),
            false => 0,
        };
        rules.get(Rule::AttributePoints) * (v - min) + last
    }
}

/// The eight physical and mental attributes, as (code, value, limits).
pub fn primary(draft: &CharacterDraft, l: &RacialLimits) -> [(&'static str, u8, (u8, u8)); 8] {
    let a = &draft.attributes;
    [
        ("BOD", a.body, l.body),
        ("AGI", a.agility, l.agility),
        ("REA", a.reaction, l.reaction),
        ("STR", a.strength, l.strength),
        ("CHA", a.charisma, l.charisma),
        ("INT", a.intuition, l.intuition),
        ("LOG", a.logic, l.logic),
        ("WIL", a.willpower, l.willpower),
    ]
}

pub fn cost_primary(draft: &CharacterDraft, limits: &RacialLimits) -> i32 {
    let karma = method(draft).karma;
    let rules = draft.rules();
    let from_one = karma && rules.on(Rule::AttributesFromOne);
    primary(draft, limits)
        .into_iter()
        .map(|(_, value, (min, max))| {
            let above = if from_one { min.saturating_sub(1) } else { 0 };
            let range = (min - above, max);
            attribute(value.saturating_sub(above), range, rules, karma)
        })
        .sum()
}

/// Edge, Magic and Resonance. Magic and Resonance are as bought, before any Essence loss.
pub fn cost_special(draft: &CharacterDraft, limits: &RacialLimits) -> i32 {
    let karma = method(draft).karma;
    let a = &draft.attributes;
    // What comes with the character's nature or talent is paid for with that.
    let natural = natural_magic::of(&draft.as_base()).map(|n| (n.start, n.max.max(6)));
    let talent: i32 = [(a.magic, natural.unwrap_or((1, 6))), (a.resonance, (1, 6))]
        .into_iter()
        .filter_map(|(v, range)| Some((v.filter(|v| *v > 0)?, range)))
        .map(|(v, range)| attribute(v, range, draft.rules(), karma))
        .sum();
    attribute(a.edge, limits.edge, draft.rules(), karma) + talent
}

pub fn cost_attributes(draft: &CharacterDraft, limits: &RacialLimits) -> i32 {
    cost_primary(draft, limits) + cost_special(draft, limits)
}

/// Points above rating 6 cost double.
fn skill_rating(rating: i32, rules: Rules, karma: bool) -> i32 {
    match (rating, karma) {
        (0, _) => 0,
        (r, false) => rules.get(Rule::SkillPoints) * (r + (r - 6).max(0)),
        (r, true) => {
            rules.get(Rule::NewSkillKarma) + rules.get(Rule::SkillKarma) * (sum(2, r) + sum(7, r))
        }
    }
}

/// What qualities make of a category's price, in percent.
pub(super) fn price(category: &str, effects: &[Effect]) -> i32 {
    learning::percent(EffectKind::CategoryKarmaPercent, category, effects, false)
}

/// Active skills, specializations and skill groups.
pub fn cost_skills(draft: &CharacterDraft) -> i32 {
    let karma = method(draft).karma;
    let rules = draft.rules();
    let effects = learning::effects_of(draft);
    let specialization = rules.get(match karma {
        true => Rule::SpecializationKarma,
        false => Rule::SpecializationPoints,
    });
    let active: i32 = draft
        .skills
        .iter()
        .map(|s| {
            let factor = price(&s.category, &effects);
            let specializations = if s.exotic { 0 } else { s.specializations.len() };
            let mut group = draft.skill_groups.iter();
            let group = group
                .find(|g| !s.exotic && g.skills.contains(&s.name))
                .filter(|_| rules.on(Rule::SkillsAboveGroup))
                .map_or(0, |g| g.rating.min(s.rating));
            let levels = skill_rating(s.rating.into(), rules, karma)
                - skill_rating(group.into(), rules, karma);
            factor * levels / 100 + specialization * specializations as i32
        })
        .sum();
    let groups: i32 = draft
        .skill_groups
        .iter()
        .map(|g| match (i32::from(g.rating), karma) {
            (0, _) => 0,
            (r, false) => rules.get(Rule::GroupPoints) * r,
            (r, true) => rules.get(Rule::NewGroupKarma) + rules.get(Rule::GroupKarma) * sum(2, r),
        })
        .sum();
    active + groups
}

/// Free knowledge skill points. Only build point characters get them, unless the table says
/// otherwise.
pub fn knowledge_pool(draft: &CharacterDraft) -> i32 {
    let rules = draft.rules();
    if method(draft).karma && !rules.on(Rule::KnowledgeWithKarma) {
        0
    } else {
        (i32::from(draft.attributes.intuition) + i32::from(draft.attributes.logic))
            * rules.get(Rule::FreeKnowledge)
    }
}

/// Knowledge points used, or karma for characters built with karma.
pub fn knowledge_needed(draft: &CharacterDraft) -> i32 {
    let karma = method(draft).karma;
    let rules = draft.rules();
    let first = rules.get(Rule::NewKnowledgeKarma);
    let linguist = draft.adept_powers.iter().any(|p| p.name == "Linguistics");
    let effects = learning::effects_of(draft);
    let one = |k: &KnowledgeSkill| {
        let r = i32::from(k.rating);
        let specializations = k.specializations.len() as i32;
        let free_first = linguist && k.category == "Language" && r > 0;
        if karma {
            let rating = match r {
                0 => 0,
                _ => first + rules.get(Rule::KnowledgeKarma) * sum(2, r),
            };
            let specialization = rules.get(Rule::KnowledgeSpecializationKarma);
            return rating + specialization * specializations - if free_first { first } else { 0 };
        }
        let rating = r * price(&k.category, &effects) / 100;
        rating + specializations - i32::from(free_first)
    };
    draft
        .knowledge_skills
        .iter()
        .filter(|k| !k.native)
        .map(one)
        .sum()
}

/// Karma for the levels that free points pay for in a karma build: first the first level of every
/// skill, then the second, and so on. Specializations are never free.
fn free_levels(draft: &CharacterDraft) -> i32 {
    let mut left = knowledge_pool(draft);
    if left <= 0 {
        return 0;
    }
    let rules = draft.rules();
    let skills = draft.knowledge_skills.iter().filter(|k| !k.native);
    let ratings: Vec<i32> = skills.map(|k| k.rating.into()).collect();
    let mut karma = 0;
    for level in 1..=ratings.iter().copied().max().unwrap_or(0) {
        let learned = ratings.iter().filter(|r| **r >= level).count() as i32;
        let each = match level {
            1 => rules.get(Rule::NewKnowledgeKarma),
            _ => level * rules.get(Rule::KnowledgeKarma),
        };
        karma += each * learned.min(left);
        left = (left - learned).max(0);
    }
    karma.min(knowledge_needed(draft))
}

pub fn cost_knowledge(draft: &CharacterDraft) -> i32 {
    let needed = knowledge_needed(draft);
    if method(draft).karma {
        needed - free_levels(draft)
    } else {
        draft.rules().get(Rule::KnowledgePoints) * (needed - knowledge_pool(draft)).max(0)
    }
}

/// Points of one kind of quality, without those that are free. `limited`: only those that count against the limit.
pub fn quality_points(draft: &CharacterDraft, kind: QualityType, limited: bool) -> i32 {
    let points: i32 = draft
        .qualities
        .iter()
        .filter(|q| q.quality_type == kind && !q.free && !(limited && q.outside_limit))
        .map(|q| q.cost.abs())
        .sum();
    (points - allowance(draft, kind)) * method(draft).quality
}

/// Negative qualities give points back.
pub fn cost_qualities(draft: &CharacterDraft) -> i32 {
    let rules = draft.rules();
    let beyond = match rules.on(Rule::NothingBeyondLimit) {
        true => {
            let counted = quality_points(draft, QualityType::Negative, true) + enemy_points(draft);
            (counted - rules.get(Rule::QualityLimit)).max(0)
        }
        false => 0,
    };
    quality_points(draft, QualityType::Positive, false)
        - quality_points(draft, QualityType::Negative, false)
        + beyond
}

/// What its ratings add up to. A free one and a pet count for nothing.
pub(super) fn contact_ratings(contact: &Contact) -> i32 {
    if contact.free || contact.pet {
        return 0;
    }
    let ratings = [contact.connection, contact.loyalty, contact.group_rating];
    ratings.into_iter().map(i32::from).sum()
}

/// Negative for an enemy.
pub fn cost_contact(draft: &CharacterDraft, contact: &Contact) -> i32 {
    contact_ratings(contact) * method(draft).contact * if contact.enemy { -1 } else { 1 }
}

fn contact_points(draft: &CharacterDraft, enemies: bool) -> i32 {
    let all = draft.contacts.iter().filter(|c| c.enemy == enemies);
    all.map(|c| cost_contact(draft, c).abs()).sum()
}

pub fn cost_contacts(draft: &CharacterDraft) -> i32 {
    let rules = draft.rules();
    let free = i32::from(draft.attributes.charisma) * rules.get(Rule::FreeContacts)
        + rules.get(Rule::FreeContactPoints);
    (contact_points(draft, false) - free * method(draft).contact).max(0)
}

/// Points gained for having enemies.
pub fn enemy_points(draft: &CharacterDraft) -> i32 {
    contact_points(draft, true)
}

/// Points turned into nuyen: those the player chose, or enough to pay for the gear.
pub fn cost_resources(draft: &CharacterDraft) -> i32 {
    draft.purchases.nuyen_points.unwrap_or_else(|| {
        let per_point = method(draft).nuyen_per_point;
        // Any part of a point costs a whole one.
        let gear = draft.gear_account();
        let missing = (gear.cost - gear.extra_nuyen).max(0);
        ((missing + per_point - 1) / per_point) as i32
    })
}

pub fn max_nuyen_points(draft: &CharacterDraft) -> i32 {
    let method = method(draft);
    let raised = draft.gear_account().nuyen_maximum;
    let raised = if method.karma { raised * 2 } else { raised };
    // Characters saved before qualities had their game data.
    let old = draft.qualities.iter();
    let born_rich = old.filter(|q| q.name == "Born Rich" && q.data.is_none());
    let fifth = method.max_nuyen_points / 5 * born_rich.count() as i32;
    raised.max(method.max_nuyen_points.saturating_add(fifth))
}

pub fn cost_spells(draft: &CharacterDraft) -> i32 {
    let each = match method(draft).karma {
        true => Rule::SpellKarma,
        false => Rule::SpellPoints,
    };
    draft.rules().get(each) * draft.spells.len() as i32
}

pub fn cost_complex_forms(draft: &CharacterDraft) -> i32 {
    let karma = method(draft).karma;
    let rules = draft.rules();
    draft
        .complex_forms
        .iter()
        .filter(|f| !f.free)
        .map(|f| sr4_forms::at_creation(f, rules, karma))
        .sum()
}

/// Bonded foci, services of spirits and sprites, initiation and submersion.
pub(super) fn cost_magic(draft: &CharacterDraft) -> [(&'static str, &'static str, i32); 5] {
    let karma = method(draft).karma;
    let now = SR4Rules.apply_improvements(&draft.as_base(), &[]);
    let (services, _) = magic::services(&now.base);
    let rules = draft.rules();
    let (foci, service) = match karma {
        true => (magic::bonding_karma(&now), rules.get(Rule::SpiritKarma)),
        false => (
            rules.get(Rule::FocusPoints) * magic::bonded_force(&now),
            rules.get(Rule::SpiritPoints),
        ),
    };
    let (tasks, _) = resonance::services(&now.base);
    let steps = &draft.purchases.initiations;
    let initiation = magic::grades_karma(rules, steps)
        + magic::learned_karma(&now.base)
        + magic_prices::membership_karma(&now.base);
    [
        ("foci", k("Foci"), foci),
        ("spirits", k("Spirits"), service * services),
        ("initiation", k("Initiation"), initiation),
        ("sprites", k("Sprites"), service * tasks),
        (
            "submersion",
            k("Submersion"),
            resonance::submersion_karma(&now.base),
        ),
    ]
}

/// Everything the character has spent, as (key, label, cost).
pub fn costs(
    draft: &CharacterDraft,
    limits: &RacialLimits,
) -> Vec<(&'static str, &'static str, i32)> {
    let metatype = match method(draft).karma {
        true => {
            limits
                .cost
                .saturating_mul(draft.rules().get(Rule::MetatypePrice))
                / 100
        }
        false => limits.cost,
    };
    let mut out = vec![
        ("metatype", k("Metatype"), metatype),
        ("attributes", k("Attr"), cost_attributes(draft, limits)),
        ("skills", k("Skills"), cost_skills(draft)),
        ("knowledge", k("Knowledge"), cost_knowledge(draft)),
        ("qualities", k("Qual"), cost_qualities(draft)),
        (
            "martial_arts",
            k("Martial arts"),
            martial_arts::cost(&draft.items, &[], draft.rules(), method(draft).karma),
        ),
        (
            "contacts",
            k("Contacts"),
            cost_contacts(draft) - enemy_points(draft),
        ),
        ("spells", k("Spells"), cost_spells(draft)),
        ("complex_forms", k("Forms"), cost_complex_forms(draft)),
        ("resources", k("Res"), cost_resources(draft)),
    ];
    // Most characters have none of these, so they have no line.
    out.extend(
        cost_magic(draft)
            .into_iter()
            .filter(|(_, _, cost)| *cost > 0),
    );
    out
}

pub fn total(draft: &CharacterDraft, limits: &RacialLimits) -> i32 {
    costs(draft, limits).into_iter().map(|(_, _, c)| c).sum()
}

#[cfg(test)]
mod tests {
    #[test]
    fn metatype_costs_bp() {
        let mut limits = human_limits();
        let human = total(&minimal_draft(), &limits);
        limits.cost = 30;
        assert_eq!(total(&minimal_draft(), &limits), human + 30);
    }

    use super::*;
    use crate::model::{
        attributes::{Attributes, Metatype},
        contacts::Contact,
        edition::Edition,
        qualities::Quality,
        skills::Skill,
    };

    fn human_limits() -> RacialLimits {
        RacialLimits {
            most_initiative: None,
            animal: None,
            metatype: Metatype::Human,
            edition: Edition::SR4,
            body: (1, 6),
            agility: (1, 6),
            reaction: (1, 6),
            strength: (1, 6),
            willpower: (1, 6),
            logic: (1, 6),
            intuition: (1, 6),
            charisma: (1, 6),
            edge: (2, 7),
            metavariant: None,
            category: String::new(),
            cost: 0,
            priority: vec![],
            bonus: None,
            critter: None,
            depth: None,
        }
    }

    fn minimal_draft() -> CharacterDraft {
        CharacterDraft {
            name: "Test".to_string(),
            edition: Edition::SR4,
            metatype: Metatype::Human,
            racial_limits: None,
            build: None,
            purchases: Default::default(),
            attributes: Attributes {
                body: 1,
                agility: 1,
                reaction: 1,
                strength: 1,
                willpower: 1,
                logic: 1,
                intuition: 1,
                charisma: 1,
                edge: 2,
                essence: 600,
                magic: None,
                resonance: None,
                depth: None,
            },
            skills: vec![],
            skill_groups: vec![],
            qualities: vec![],
            augmentations: vec![],
            spells: vec![],
            adept_powers: vec![],
            complex_forms: vec![],
            contacts: vec![],
            weapons: vec![],
            armor: vec![],
            gear: vec![],
            vehicles: vec![],
            items: vec![],
            knowledge_skills: vec![],
            priority_selection: None,
            magic_tradition: None,
            tradition_name: None,
            creation_points_spent: 0,
            nuyen_spent: 0,
        }
    }

    #[test]
    fn bp_attributes_at_racial_min_costs_zero() {
        let draft = minimal_draft();
        assert_eq!(cost_attributes(&draft, &human_limits()), 0);
    }

    #[test]
    fn bp_attributes_above_min_costs_10_per_point() {
        let mut draft = minimal_draft();
        draft.attributes.body = 4; // 3 above min
        draft.attributes.agility = 3; // 2 above min
        assert_eq!(cost_attributes(&draft, &human_limits()), 50); // 30 + 20
    }

    #[test]
    fn bp_skills_4_per_rating() {
        let mut draft = minimal_draft();
        draft.skills.push(Skill {
            id: "s1".to_string(),
            name: "Pistols".to_string(),
            linked_attribute: "AGI".to_string(),
            group: None,
            rating: 4,
            specializations: vec![],
            ..Default::default()
        });
        assert_eq!(cost_skills(&draft), 16);
    }

    #[test]
    fn bp_qualities_positive_costs_negative_gives() {
        let mut draft = minimal_draft();
        draft.qualities.push(Quality {
            id: "q1".to_string(),
            name: "Ambidextrous".to_string(),
            quality_type: QualityType::Positive,
            cost: 5,
            source: "SR4".to_string(),
            page: "1".to_string(),
            improvements: vec![],
            incompatible_with: vec![],
            ..Default::default()
        });
        draft.qualities.push(Quality {
            id: "q2".to_string(),
            name: "Addiction".to_string(),
            quality_type: QualityType::Negative,
            cost: 10,
            source: "SR4".to_string(),
            page: "1".to_string(),
            improvements: vec![],
            incompatible_with: vec![],
            ..Default::default()
        });
        assert_eq!(cost_qualities(&draft), -5); // 5 - 10
    }

    #[test]
    fn bp_resources_5000_nuyen_per_bp() {
        let mut draft = minimal_draft();
        draft.nuyen_spent = 100_000;
        assert_eq!(cost_resources(&draft), 20);
    }

    #[test]
    fn bp_contacts_connection_plus_loyalty() {
        let mut draft = minimal_draft();
        draft.contacts.push(Contact {
            id: "c1".to_string(),
            name: "Fixer".to_string(),
            connection: 3,
            loyalty: 2,
            archetype: "Fixer".to_string(),
            notes: String::new(),
            ..Default::default()
        });
        assert_eq!(cost_contacts(&draft), 5);
    }

    fn karma_draft() -> CharacterDraft {
        let mut draft = minimal_draft();
        draft.build = Some(crate::model::build::BuildSettings::sr4_karma());
        draft
    }

    #[test]
    fn reaching_an_attribute_maximum_costs_15_more_build_points() {
        let mut draft = minimal_draft();
        draft.attributes.body = 6;
        assert_eq!(cost_attributes(&draft, &human_limits()), 65);
        let mut draft = karma_draft();
        draft.attributes.body = 6;
        assert_eq!(cost_attributes(&draft, &human_limits()), 100); // 5 × (2+3+4+5+6)
    }

    #[test]
    fn the_first_point_of_magic_comes_with_the_quality() {
        let mut draft = minimal_draft();
        draft.attributes.magic = Some(5);
        assert_eq!(cost_attributes(&draft, &human_limits()), 40);
    }

    #[test]
    fn skills_above_six_specializations_and_doubled_categories() {
        let skill = |rating, category: &str, specs: usize| Skill {
            rating,
            category: category.to_string(),
            specializations: vec![Default::default(); specs],
            ..Default::default()
        };
        let mut draft = minimal_draft();
        draft.skills = vec![skill(7, "Combat Active", 1)];
        assert_eq!(cost_skills(&draft), 34);
        draft.skills[0].exotic = true;
        assert_eq!(cost_skills(&draft), 32);
        draft.skills = vec![skill(3, "Technical Active", 1)];
        draft.qualities = vec![Quality {
            name: "Uneducated".to_string(),
            quality_type: QualityType::Negative,
            cost: -20,
            ..Default::default()
        }];
        assert_eq!(cost_skills(&draft), 26); // 2 × 12 + 2
        let mut draft = karma_draft();
        draft.skills = vec![skill(7, "Combat Active", 0)];
        assert_eq!(cost_skills(&draft), 72);
    }

    #[test]
    fn knowledge_skills_use_the_free_points_first() {
        let skill = |rating, native| KnowledgeSkill {
            name: "Bars".to_string(),
            category: "Street".to_string(),
            rating,
            native,
            ..Default::default()
        };
        let mut draft = minimal_draft(); // INT 1 + LOG 1: 6 free points
        draft.knowledge_skills = vec![skill(6, false), skill(0, true)];
        assert_eq!(cost_knowledge(&draft), 0);
        draft.knowledge_skills.push(skill(2, false));
        assert_eq!(cost_knowledge(&draft), 4);
        let mut draft = karma_draft();
        draft.knowledge_skills = vec![skill(3, false)];
        assert_eq!(cost_knowledge(&draft), 7); // 2 + 2 + 3
    }

    #[test]
    fn spells_forms_enemies_and_free_qualities() {
        let mut draft = minimal_draft();
        draft.complex_forms = vec![crate::model::magic::ComplexForm {
            rating: 4,
            ..Default::default()
        }];
        assert_eq!(cost_complex_forms(&draft), 4);
        draft.contacts = vec![Contact {
            connection: 2,
            loyalty: 3,
            enemy: true,
            ..Default::default()
        }];
        assert_eq!((cost_contacts(&draft), enemy_points(&draft)), (0, 5));
        draft.qualities = vec![Quality {
            cost: 10,
            free: true,
            ..Default::default()
        }];
        assert_eq!(cost_qualities(&draft), 0);
        draft.build = karma_draft().build;
        assert_eq!(cost_complex_forms(&draft), 11); // 2 + 2 + 3 + 4
        assert_eq!(enemy_points(&draft), 10);
    }

    #[test]
    fn nuyen_costs_whole_points_unless_chosen() {
        let mut draft = minimal_draft();
        draft.nuyen_spent = 5_001;
        assert_eq!(cost_resources(&draft), 2);
        draft.purchases.nuyen_points = Some(20);
        assert_eq!(cost_resources(&draft), 20);
    }
}
