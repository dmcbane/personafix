use crate::model::rule_table::Rule;
use crate::model::said::{Joint, Said, decimal, k, list, name, skill_name, word};
use crate::model::{
    attributes::{Attributes, Metatype, RacialLimits},
    belongings::Belongings,
    build::{Budget, BuildSettings},
    character::{CharacterBase, CharacterDraft, ComputedCharacter},
    edition::Edition,
    improvements::Improvement,
    qualities::QualityType,
    validation::{ValidationError, ValidationSeverity},
};
use crate::say;

use crate::engine::{
    availability, books, changed, critter,
    effects::{EffectKind, Limits, effective_limits},
    feeding, fit,
    learning::{self, Trait},
    magic, natural_magic, resolver, resonance, sheet, stacker,
};

use super::{critters, martial_arts, sr4_bp, sr4_priority, traits::CharacterRules};

/// SR4 rules implementation using the Build Point system.
pub struct SR4Rules;

fn build_of(draft: &CharacterDraft) -> BuildSettings {
    draft
        .build
        .clone()
        .unwrap_or_else(|| BuildSettings::standard(Edition::SR4))
}

impl CharacterRules for SR4Rules {
    fn creation_method(&self) -> &str {
        "Build Points"
    }

    fn karma_cost_skill(&self, from: u8, to: u8) -> u32 {
        let active = Trait::Active("");
        learning::cost(active, from.into(), to.into(), &[], Edition::SR4, true) as u32
    }

    fn karma_cost_attribute(&self, from: u8, to: u8) -> u32 {
        let any = Trait::Attribute("");
        learning::cost(any, from.into(), to.into(), &[], Edition::SR4, true) as u32
    }

    fn budget(&self, draft: &CharacterDraft) -> Vec<Budget> {
        if critters::is_one(draft) {
            return vec![];
        }
        let Some(limits) = draft
            .racial_limits
            .clone()
            .or_else(|| self.racial_limits(&draft.metatype))
        else {
            return vec![];
        };
        if let Some(made) = sr4_priority::of(draft, &limits) {
            return made.budget();
        }
        let build = build_of(draft);
        let method = sr4_bp::method(draft);
        let unit = if method.karma { k("Karma") } else { k("BP") };
        let total = sr4_bp::total(draft, &limits);
        let mut lines = vec![Budget::new("bp_total", unit, total, build.points)];
        lines.extend(
            sr4_bp::costs(draft, &limits)
                .into_iter()
                .map(|(key, label, cost)| Budget::part(key, label, cost)),
        );
        if !method.karma {
            lines.push(
                Budget::new(
                    "knowledge_points",
                    k("Free knowledge"),
                    sr4_bp::knowledge_needed(draft),
                    sr4_bp::knowledge_pool(draft),
                )
                .soft(),
            );
        }
        let gear = draft.gear_account();
        let bought = i64::from(sr4_bp::cost_resources(draft)) * method.nuyen_per_point;
        let available = bought + gear.extra_nuyen;
        lines.push(Budget::new("nuyen", "¥", gear.cost, available));
        lines
    }

    fn validate_creation(&self, draft: &CharacterDraft) -> Vec<ValidationError> {
        if let Some(problems) = critters::problems(draft) {
            return problems;
        }
        let mut errors = Vec::new();
        let Some(limits) = draft
            .racial_limits
            .clone()
            .or_else(|| self.racial_limits(&draft.metatype))
        else {
            errors.push(ValidationError {
                severity: ValidationSeverity::Error,
                field: "metatype".to_string(),
                message: say!(
                    "No attribute limits known for {metatype}",
                    metatype = name("metatypes/metatypes", draft.metatype.name())
                ),
            });
            return errors;
        };

        // Check attribute bounds
        validate_attribute_bounds(&mut errors, &draft.attributes, &limits);

        let mut error = |field: &str, message: Said| {
            errors.push(ValidationError {
                severity: ValidationSeverity::Error,
                field: field.to_string(),
                message,
            });
        };
        let by_priority = sr4_priority::of(draft, &limits);
        let points = !sr4_priority::chosen(draft);
        if !points && by_priority.is_none() {
            error(
                "priority",
                say!("The priorities of this character are missing"),
            );
        }
        let build = build_of(draft);
        let method = sr4_bp::method(draft);
        let unit = word(if method.karma { k("karma") } else { k("BP") });

        // Attributes: at most half the points, and only one at its maximum.
        let primary = sr4_bp::cost_primary(draft, &limits);
        let (counted, half) = if method.karma {
            let special = sr4_bp::cost_special(draft, &limits);
            (
                match draft.rules().on(Rule::SpecialInHalf) {
                    true => primary + special,
                    false => primary,
                },
                build.points / 2 + 2 * limits.cost,
            )
        } else {
            (primary, build.points / 2)
        };
        let rules = draft.rules();
        if points && build.points > 0 && counted > half && rules.on(Rule::HalfOnAttributes) {
            error(
                "attributes",
                say!(
                    "Attributes cost {counted} {unit}; at most {half} may be spent on them",
                    counted,
                    unit,
                    half
                ),
            );
        }
        let at_max: Vec<&str> = sr4_bp::primary(draft, &limits)
            .into_iter()
            .filter(|(_, value, (min, max))| value == max && max > min)
            .map(|(code, ..)| code)
            .collect();
        let most = rules.get(Rule::AttributesAtMaximum);
        if at_max.len() as i32 > most {
            let most = match most {
                1 => say!("Only one attribute may start at its maximum"),
                most => say!("At most {most} attributes may start at their maximum", most),
            };
            error(
                "attributes.maximum",
                say!(
                    "{most}, not {names}",
                    most,
                    names = list(at_max.into_iter().map(word), Joint::Comma)
                ),
            );
        }

        // One skill at 6, or two at 5; the rest at 4 or less. Aptitude lifts one to 7.
        let effects = learning::effects_of(draft);
        let active: Vec<(&str, u8)> = draft
            .skills
            .iter()
            .map(|s| (s.name.as_str(), s.rating))
            .collect();
        let knowledge: Vec<(&str, u8)> = draft
            .knowledge_skills
            .iter()
            .map(|s| (s.name.as_str(), s.rating))
            .collect();
        for (field, label, skills, most) in [
            ("skills", k("active"), active, Rule::SkillAtCreation),
            (
                "knowledge_skills",
                k("knowledge"),
                knowledge,
                Rule::KnowledgeAtCreation,
            ),
        ] {
            let usual = rules.get(most);
            for (skill, rating) in &skills {
                let max = learning::most_at_creation(&effects, skill, usual);
                if *rating > max {
                    error(
                        &format!("{field}.{skill}"),
                        say!(
                            "Skill {name} rating {rating} exceeds creation maximum of {max}",
                            name = skill_name(*skill),
                            rating,
                            max
                        ),
                    );
                }
            }
            let sixes = skills.iter().filter(|(_, r)| *r >= 6).count();
            let fives = skills.iter().filter(|(_, r)| *r == 5).count();
            if usual <= 6 && (sixes > 1 || fives > 2 || (sixes == 1 && fives > 0)) {
                error(
                    field,
                    say!(
                        "Only one {label} skill may start at 6, or two at 5, with the rest at 4 or less",
                        label = word(label)
                    ),
                );
            }
        }
        let most = rules.get(Rule::GroupAtCreation);
        let high = draft.skill_groups.iter();
        for group in high.filter(|g| i32::from(g.rating) > most) {
            error(
                &format!("skill_groups.{}", group.name),
                say!(
                    "Skill group {name} can't start above {most}",
                    name = name("skills/skillgroups", &group.name),
                    most
                ),
            );
        }

        let total = sr4_bp::total(draft, &limits);
        // A budget of 0 counts points without limiting them.
        if points && build.points > 0 && total > build.points {
            error(
                "bp_total",
                say!(
                    "Total {unit} ({total}) exceeds maximum ({points})",
                    unit,
                    total,
                    points = &build.points
                ),
            );
        }

        let limit = rules.get(Rule::QualityLimit);
        let positive = sr4_bp::quality_points(draft, QualityType::Positive, true)
            + martial_arts::sr4_ratings(&draft.items, rules, method.karma);
        if positive > limit && !rules.on(Rule::UnlimitedPositive) {
            error(
                "qualities.positive",
                say!(
                    "Positive quality {unit} ({positive}) exceeds maximum ({limit})",
                    unit,
                    positive,
                    limit
                ),
            );
        }
        let enemies = sr4_bp::enemy_points(draft);
        let negative = sr4_bp::quality_points(draft, QualityType::Negative, true) + enemies;
        let unlimited = rules.on(Rule::UnlimitedNegative) || rules.on(Rule::NothingBeyondLimit);
        if negative > limit && !unlimited {
            error(
                "qualities.negative",
                say!(
                    "Negative quality {unit} ({negative}) exceeds maximum ({limit})",
                    unit,
                    negative,
                    limit
                ),
            );
        }
        if enemies > method.max_enemies {
            error(
                "contacts.enemies",
                say!(
                    "Enemies give {enemies} {unit}; at most {most} is allowed",
                    enemies,
                    unit,
                    most = &method.max_enemies
                ),
            );
        }

        for (field, problem) in by_priority.iter().flat_map(|made| made.problems()) {
            error(field, problem);
        }
        let by_points = points;
        let points = sr4_bp::cost_resources(draft);
        let max_points = sr4_bp::max_nuyen_points(draft);
        if by_points && points > max_points {
            error(
                "resources",
                say!(
                    "Resource {unit} ({points}) exceeds maximum ({max_points})",
                    unit,
                    points,
                    max_points
                ),
            );
        }
        let gear = draft.gear_account();
        let bought = i64::from(points) * method.nuyen_per_point + gear.extra_nuyen;
        if by_points && gear.cost > bought {
            error(
                "nuyen",
                say!(
                    "Gear costs {cost}¥ but only {bought}¥ was bought",
                    cost = &gear.cost,
                    bought
                ),
            );
        }
        for problem in gear.problems {
            error("nuyen", say!("No price for {problem}", problem));
        }
        for problem in fit::problems(&draft.items, draft.rules()) {
            error("items", problem);
        }
        for problem in availability::problems(draft) {
            error("availability", problem);
        }

        for message in critter::creation_problems(draft) {
            error("critter", message);
        }
        for (field, problem) in learning::creation_problems(draft) {
            error(field, problem);
        }

        // Spells and complex forms are limited by skill and Logic.
        let rating = |skill: &str, group: &str| {
            let own = draft.skills.iter().find(|s| s.name == skill);
            let group = draft.skill_groups.iter().find(|g| g.name == group);
            own.map_or(0, |s| s.rating)
                .max(group.map_or(0, |g| g.rating))
        };
        let casting =
            rating("Spellcasting", "Sorcery").max(rating("Ritual Spellcasting", "Sorcery"));
        let max_spells = 2 * usize::from(casting);
        // The example with priorities (p. 40) has more, so there the letter alone decides.
        if by_points && draft.spells.len() > max_spells {
            error(
                "spells",
                say!(
                    "{spells} spells known; Spellcasting {casting} allows {max_spells}",
                    spells = draft.spells.len(),
                    casting,
                    max_spells
                ),
            );
        }
        let now = self.apply_improvements(&draft.as_base(), &[]);
        let problems = magic::problems(&now).into_iter();
        let problems = problems.chain(magic::too_strong(&now, true));
        for (field, message) in problems.chain(resonance::problems(&now, true)) {
            error(field, message);
        }

        if let Some(problem) = natural_magic::rating_problem(&draft.as_base()) {
            error("attributes.magic", problem);
        }

        // Magic + Resonance mutual exclusivity: a character cannot be both Awakened and
        // a technomancer in SR4.
        if draft.attributes.magic.is_some() && draft.attributes.resonance.is_some() {
            errors.push(ValidationError {
                severity: ValidationSeverity::Error,
                field: "magic_resonance".to_string(),
                message: say!("A character cannot have both Magic and Resonance (Awakened and technomancer are mutually exclusive in SR4)"),
            });
        }

        // Essence overage: augmentations cannot collectively cost more than 6.00 essence.
        let remaining_essence = draft.essence().essence;
        if remaining_essence.0 <= 0 {
            errors.push(ValidationError {
                severity: ValidationSeverity::Error,
                field: "essence".to_string(),
                message: say!(
                    "Augmentations exceed maximum essence (remaining: {left})",
                    left = decimal(f64::from(remaining_essence.0) / 100.0, 2)
                ),
            });
        }

        // Incompatible quality detection: check each quality's incompatible_with list against
        // the IDs of the other selected qualities.
        let quality_ids: Vec<&str> = draft.qualities.iter().map(|q| q.id.as_str()).collect();
        for quality in &draft.qualities {
            for incompat_id in &quality.incompatible_with {
                if quality_ids.contains(&incompat_id.as_str()) {
                    let other_name = draft
                        .qualities
                        .iter()
                        .find(|q| q.id == *incompat_id)
                        .map(|q| q.name.as_str())
                        .unwrap_or(incompat_id.as_str());
                    errors.push(ValidationError {
                        severity: ValidationSeverity::Warning,
                        field: "qualities.incompatible".to_string(),
                        message: say!(
                            "{name} is incompatible with {other}",
                            name = name("qualities/qualities", &quality.name),
                            other = name("qualities/qualities", other_name)
                        ),
                    });
                    break;
                }
            }
        }

        errors
    }

    fn apply_improvements(
        &self,
        base: &CharacterBase,
        improvements: &[Improvement],
    ) -> ComputedCharacter {
        let base = &*natural_magic::filled(base);
        // Collect improvements from the character's qualities, augmentations, etc.
        let mut all_improvements = resolver::resolve_improvements(base);
        all_improvements.extend(improvements.iter().cloned());

        let limits = base.racial_limits.clone();
        let limits = limits.or_else(|| self.racial_limits(&base.metatype));
        let sheet = sheet::compute(base, limits.as_ref());
        // Characters from before items carried their game data have these instead.
        let mut attributes =
            stacker::apply_improvements_to_attributes(&sheet.attributes, &all_improvements);

        let left = base.essence();
        attributes.essence = feeding::essence(base);
        let rules = base.rules();
        let grades = &base.purchases;
        let less =
            |v, grades: usize, loss| rules.after_loss(v, grades, loss, || v.saturating_sub(loss));
        if !changed::is_zombie(base) {
            attributes.magic =
                (attributes.magic).map(|v| less(v, grades.initiations.len(), left.magic_loss));
        }
        // Essence can lift it above its maximum (Runner's Companion p. 77).
        let boost = grades.fed.boosts.get("MAG").copied().unwrap_or(0);
        attributes.magic = attributes.magic.map(|m| m.saturating_add(boost));
        attributes.resonance =
            (attributes.resonance).map(|v| less(v, grades.submersions.len(), left.resonance_loss));

        let bonus = |kind: EffectKind| sheet.total(kind, Edition::SR4);
        let boxes =
            |base: u8, kind: EffectKind| (i32::from(base) + bonus(kind)).clamp(0, 255) as u8;
        let physical = self.physical_condition_monitor(attributes.body);
        let stun = self.stun_condition_monitor(attributes.willpower);
        let mut initiative = self.initiative_score(attributes.reaction, attributes.intuition)
            + bonus(EffectKind::Initiative);
        if let Some(most) = limits.as_ref().and_then(|l| l.most_initiative) {
            // It moves with the maximums of the attributes it comes from.
            let none = Limits::default();
            let lifted = |code| effective_limits(&sheet.effects, code, none).aug as i32;
            initiative = initiative.min(i32::from(most) + lifted("REA") + lifted("INT"));
        }
        let old_dice = all_improvements.iter().map(|imp| match imp {
            Improvement::InitiativeDice { value } => *value,
            _ => 0,
        });
        let dice = i32::from(self.initiative_dice())
            + old_dice.sum::<i32>()
            + bonus(EffectKind::InitiativeDice)
            + bonus(EffectKind::InitiativeDiceExtra);

        let belongings = Belongings::of(base);
        let worn = base.armor.iter().filter(|a| a.armor_value > 0);
        let worn: Vec<u32> = worn.map(|a| a.armor_value as u32).collect();
        let old_armor = self.effective_armor(&worn) as i32;
        let armor = sheet.worn.rating.max(old_armor) + bonus(EffectKind::Armor);
        let impact = sheet.effects.iter().filter(|e| e.kind == EffectKind::Armor);
        let impact = sheet.worn.impact + impact.map(|e| e.aug as i32).sum::<i32>();

        ComputedCharacter {
            people: Default::default(),
            animal: None,
            as_animal: None,
            physical_condition_monitor: boxes(physical, EffectKind::PhysicalMonitor),
            stun_condition_monitor: boxes(stun, EffectKind::StunMonitor),
            initiative,
            initiative_dice: base.rules().initiative_dice(dice),
            effective_armor: armor.max(0) as u32,
            impact_armor: (!base.items.is_empty()).then_some(impact.max(0) as u32),
            base: base.clone(),
            belongings,
            active_improvements: all_improvements,
            effects: sheet.effects,
            unapplied: sheet.unapplied,
            pools: Default::default(),
            magic: Default::default(),
            resonance: Default::default(),
            arms: Default::default(),
            vehicles: Default::default(),
            matrix: Default::default(),
            actions: vec![],
            ai: None,
            drugs: Default::default(),
            critter: Default::default(),
            other_books: books::others(base),
            condition: Default::default(),
            movement: Default::default(),
            learning: Default::default(),
            sr6: None,
            computed_attributes: attributes,
            validation_errors: Vec::new(),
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
        reaction as i32 + intuition as i32
    }

    fn initiative_dice(&self) -> u8 {
        1
    }

    fn racial_limits(&self, metatype: &Metatype) -> Option<RacialLimits> {
        let edition = Edition::SR4;
        let limits = match metatype {
            Metatype::Human => RacialLimits {
                most_initiative: Some(18),
                animal: None,
                metatype: metatype.clone(),
                edition,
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
                category: "Metahuman".to_string(),
                cost: 0,
                priority: vec![],
                bonus: None,
                critter: None,
                depth: None,
            },
            Metatype::Elf => RacialLimits {
                most_initiative: Some(18),
                animal: None,
                metatype: metatype.clone(),
                edition,
                body: (1, 6),
                agility: (2, 7),
                reaction: (1, 6),
                strength: (1, 6),
                willpower: (1, 6),
                logic: (1, 6),
                intuition: (1, 6),
                charisma: (3, 8),
                edge: (1, 6),
                metavariant: None,
                category: "Metahuman".to_string(),
                cost: 30,
                priority: vec![],
                bonus: None,
                critter: None,
                depth: None,
            },
            Metatype::Dwarf => RacialLimits {
                most_initiative: Some(16),
                animal: None,
                metatype: metatype.clone(),
                edition,
                body: (2, 7),
                agility: (1, 6),
                reaction: (1, 5),
                strength: (3, 8),
                willpower: (2, 7),
                logic: (1, 6),
                intuition: (1, 6),
                charisma: (1, 6),
                edge: (1, 6),
                metavariant: None,
                category: "Metahuman".to_string(),
                cost: 25,
                priority: vec![],
                bonus: None,
                critter: None,
                depth: None,
            },
            Metatype::Ork => RacialLimits {
                most_initiative: Some(18),
                animal: None,
                metatype: metatype.clone(),
                edition,
                body: (4, 9),
                agility: (1, 6),
                reaction: (1, 6),
                strength: (3, 8),
                willpower: (1, 6),
                logic: (1, 5),
                intuition: (1, 6),
                charisma: (1, 5),
                edge: (1, 6),
                metavariant: None,
                category: "Metahuman".to_string(),
                cost: 20,
                priority: vec![],
                bonus: None,
                critter: None,
                depth: None,
            },
            Metatype::Troll => RacialLimits {
                most_initiative: Some(16),
                animal: None,
                metatype: metatype.clone(),
                edition,
                body: (5, 10),
                agility: (1, 5),
                reaction: (1, 6),
                strength: (5, 10),
                willpower: (1, 6),
                logic: (1, 5),
                intuition: (1, 5),
                charisma: (1, 4),
                edge: (1, 6),
                metavariant: None,
                category: "Metahuman".to_string(),
                cost: 40,
                priority: vec![],
                bonus: None,
                critter: None,
                depth: None,
            },
            Metatype::Other(_) => return None,
        };
        Some(limits)
    }

    fn max_skill_rating(&self) -> u8 {
        12
    }
}

fn validate_attribute_bounds(
    errors: &mut Vec<ValidationError>,
    attrs: &Attributes,
    limits: &RacialLimits,
) {
    let checks = [
        ("body", attrs.body, limits.body),
        ("agility", attrs.agility, limits.agility),
        ("reaction", attrs.reaction, limits.reaction),
        ("strength", attrs.strength, limits.strength),
        ("willpower", attrs.willpower, limits.willpower),
        ("logic", attrs.logic, limits.logic),
        ("intuition", attrs.intuition, limits.intuition),
        ("charisma", attrs.charisma, limits.charisma),
        ("edge", attrs.edge, limits.edge),
    ];

    for (name, value, (min, max)) in checks {
        if value < min {
            errors.push(ValidationError {
                severity: ValidationSeverity::Error,
                field: format!("attributes.{name}"),
                message: say!(
                    "{name} ({value}) is below racial minimum ({min})",
                    name = word(name),
                    value,
                    min
                ),
            });
        }
        if value > max {
            errors.push(ValidationError {
                severity: ValidationSeverity::Error,
                field: format!("attributes.{name}"),
                message: say!(
                    "{name} ({value}) exceeds racial maximum ({max})",
                    name = word(name),
                    value,
                    max
                ),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        augmentations::{Augmentation, AugmentationGrade, AugmentationType},
        contacts::Contact,
        qualities::{Quality, QualityType},
        skills::Skill,
    };
    use serde_json::json;

    fn rules() -> SR4Rules {
        SR4Rules
    }

    // -- Karma cost tests --

    #[test]
    fn karma_cost_skill_single_step() {
        // Rating 2→3 costs 3×2 = 6 karma
        assert_eq!(rules().karma_cost_skill(2, 3), 6);
    }

    #[test]
    fn karma_cost_skill_range() {
        // A new skill costs 4, then 2×2 + 3×2 + 4×2.
        assert_eq!(rules().karma_cost_skill(0, 4), 22);
    }

    #[test]
    fn karma_cost_skill_no_change() {
        assert_eq!(rules().karma_cost_skill(3, 3), 0);
    }

    #[test]
    fn karma_cost_attribute_single_step() {
        // Rating 4→5 costs 5×5 = 25 karma
        assert_eq!(rules().karma_cost_attribute(4, 5), 25);
    }

    #[test]
    fn karma_cost_attribute_range() {
        // Rating 3→5: (4×5)+(5×5) = 20+25 = 45 karma
        assert_eq!(rules().karma_cost_attribute(3, 5), 45);
    }

    // -- Essence tests --

    #[test]
    fn lost_essence_lowers_magic() {
        let mut base = make_base_character();
        base.attributes.magic = Some(5);
        let magic = |base: &CharacterBase| {
            let computed = rules().apply_improvements(base, &[]);
            computed.computed_attributes.magic
        };
        assert_eq!(magic(&base), Some(5));
        base.augmentations = vec![make_aug("Datajack", 10, AugmentationGrade::Standard)];
        assert_eq!(magic(&base), Some(4));
        base.augmentations[0].essence_cost = 600;
        assert_eq!(magic(&base), Some(0));
    }

    // -- Racial limits tests --

    #[test]
    fn racial_limits_human() {
        let limits = rules().racial_limits(&Metatype::Human).unwrap();
        assert_eq!(limits.body, (1, 6));
        assert_eq!(limits.edge, (2, 7));
    }

    #[test]
    fn racial_limits_elf() {
        let limits = rules().racial_limits(&Metatype::Elf).unwrap();
        assert_eq!(limits.agility, (2, 7));
        assert_eq!(limits.charisma, (3, 8));
        assert_eq!(limits.edge, (1, 6));
    }

    #[test]
    fn racial_limits_dwarf() {
        let limits = rules().racial_limits(&Metatype::Dwarf).unwrap();
        assert_eq!(limits.body, (2, 7));
        assert_eq!(limits.strength, (3, 8));
        assert_eq!(limits.reaction, (1, 5));
        assert_eq!(limits.willpower, (2, 7));
    }

    #[test]
    fn racial_limits_ork() {
        let limits = rules().racial_limits(&Metatype::Ork).unwrap();
        assert_eq!(limits.body, (4, 9));
        assert_eq!(limits.strength, (3, 8));
        assert_eq!(limits.charisma, (1, 5));
        assert_eq!(limits.logic, (1, 5));
    }

    #[test]
    fn racial_limits_troll() {
        let limits = rules().racial_limits(&Metatype::Troll).unwrap();
        assert_eq!(limits.body, (5, 10));
        assert_eq!(limits.strength, (5, 10));
        assert_eq!(limits.agility, (1, 5));
        assert_eq!(limits.charisma, (1, 4));
    }

    // -- Condition monitor tests --

    #[test]
    fn physical_condition_monitor_body_5() {
        assert_eq!(rules().physical_condition_monitor(5), 11);
    }

    #[test]
    fn physical_condition_monitor_body_4() {
        assert_eq!(rules().physical_condition_monitor(4), 10);
    }

    #[test]
    fn stun_condition_monitor_willpower_4() {
        assert_eq!(rules().stun_condition_monitor(4), 10);
    }

    #[test]
    fn stun_condition_monitor_willpower_3() {
        assert_eq!(rules().stun_condition_monitor(3), 10);
    }

    // -- Initiative tests --

    #[test]
    fn initiative_score_basic() {
        assert_eq!(rules().initiative_score(4, 5), 9);
    }

    #[test]
    fn initiative_dice_default() {
        assert_eq!(rules().initiative_dice(), 1);
    }

    // -- Validation tests --

    #[test]
    fn validate_legal_character_no_errors() {
        let draft = make_legal_human_draft();
        let errors = rules().validate_creation(&draft);
        let real_errors: Vec<_> = errors
            .iter()
            .filter(|e| e.severity == ValidationSeverity::Error)
            .collect();
        assert!(
            real_errors.is_empty(),
            "Expected no errors, got: {real_errors:?}"
        );
    }

    #[test]
    fn validate_over_bp_budget() {
        let mut draft = make_legal_human_draft();
        // Max out all attributes to blow the budget
        draft.attributes.body = 6;
        draft.attributes.agility = 6;
        draft.attributes.reaction = 6;
        draft.attributes.strength = 6;
        draft.attributes.willpower = 6;
        draft.attributes.logic = 6;
        draft.attributes.intuition = 6;
        draft.attributes.charisma = 6;
        draft.attributes.edge = 7;
        let errors = rules().validate_creation(&draft);
        assert!(errors.iter().any(|e| e.field == "bp_total"));
    }

    #[test]
    fn validate_attribute_over_racial_max() {
        let mut draft = make_legal_human_draft();
        draft.attributes.body = 8; // Human max is 6
        let errors = rules().validate_creation(&draft);
        assert!(errors.iter().any(|e| e.field == "attributes.body"));
    }

    #[test]
    fn validate_attribute_below_racial_min() {
        let mut draft = make_legal_human_draft();
        draft.attributes.edge = 1; // Human Edge min is 2
        let errors = rules().validate_creation(&draft);
        assert!(errors.iter().any(|e| e.field == "attributes.edge"));
    }

    #[test]
    fn validate_skill_over_creation_max() {
        let mut draft = make_legal_human_draft();
        draft.skills.push(Skill {
            id: "s1".to_string(),
            name: "Pistols".to_string(),
            linked_attribute: "AGI".to_string(),
            group: None,
            rating: 7, // Max is 6
            specializations: vec![],
            ..Default::default()
        });
        let errors = rules().validate_creation(&draft);
        assert!(errors.iter().any(|e| e.field == "skills.Pistols"));
    }

    fn messages(draft: &CharacterDraft) -> String {
        let errors = rules().validate_creation(draft);
        errors
            .iter()
            .map(|e| format!("{}: {}\n", e.field, e.message))
            .collect()
    }

    #[test]
    fn attributes_take_at_most_half_the_points_and_one_maximum() {
        let mut draft = make_legal_human_draft();
        draft.attributes.body = 6;
        assert!(!messages(&draft).contains("attributes.maximum"));
        draft.attributes.agility = 6;
        draft.attributes.strength = 6;
        draft.attributes.logic = 6;
        let found = messages(&draft);
        assert!(found.contains("attributes.maximum"), "{found}");
        assert!(found.contains("at most 200"), "{found}");
    }

    #[test]
    fn one_skill_at_six_or_two_at_five() {
        let with = |ratings: &[u8]| {
            let mut draft = make_legal_human_draft();
            draft.skills = ratings
                .iter()
                .map(|r| make_skill(&format!("Skill {r}"), "AGI", *r))
                .collect();
            messages(&draft)
        };
        for legal in [&[6, 4, 4][..], &[5, 5, 4]] {
            assert!(!with(legal).contains("active skill"), "{legal:?}");
        }
        for illegal in [&[6, 5][..], &[6, 6], &[5, 5, 5]] {
            assert!(with(illegal).contains("active skill"), "{illegal:?}");
        }
    }

    #[test]
    fn karma_characters_have_their_own_limits() {
        let mut draft = make_legal_human_draft();
        draft.build = Some(BuildSettings::sr4_karma());
        draft.qualities = vec![make_quality("Big", QualityType::Positive, 35)];
        assert!(!messages(&draft).contains("qualities.positive"));
        draft.qualities[0].cost = 36;
        assert!(messages(&draft).contains("qualities.positive"));
        draft.purchases.nuyen_points = Some(101);
        assert!(messages(&draft).contains("exceeds maximum (100)"));
    }

    #[test]
    fn spells_are_limited_by_spellcasting() {
        let mut draft = make_legal_human_draft();
        draft.spells = vec![crate::model::magic::Spell {
            id: String::new(),
            name: "Stunbolt".to_string(),
            category: crate::model::magic::SpellCategory::Combat,
            spell_type: crate::model::magic::SpellType::Mana,
            range: String::new(),
            damage: String::new(),
            duration: String::new(),
            drain: String::new(),
            source: String::new(),
            page: String::new(),
            ..Default::default()
        }];
        assert!(messages(&draft).contains("spells:"));
        draft.skills.push(make_skill("Spellcasting", "MAG", 1));
        assert!(!messages(&draft).contains("spells:"));
    }

    #[test]
    fn validate_positive_quality_limit() {
        let mut draft = make_legal_human_draft();
        // Add positive qualities totaling > 35 BP
        draft
            .qualities
            .push(make_quality("Q1", QualityType::Positive, 20));
        draft
            .qualities
            .push(make_quality("Q2", QualityType::Positive, 20));
        let errors = rules().validate_creation(&draft);
        assert!(errors.iter().any(|e| e.field == "qualities.positive"));
    }

    #[test]
    fn validate_negative_quality_limit() {
        let mut draft = make_legal_human_draft();
        draft
            .qualities
            .push(make_quality("Q1", QualityType::Negative, 20));
        draft
            .qualities
            .push(make_quality("Q2", QualityType::Negative, 20));
        let errors = rules().validate_creation(&draft);
        assert!(errors.iter().any(|e| e.field == "qualities.negative"));
    }

    #[test]
    fn validate_resource_bp_limit() {
        let mut draft = make_legal_human_draft();
        draft.nuyen_spent = 300_000; // 60 BP, max is 50
        let errors = rules().validate_creation(&draft);
        assert!(errors.iter().any(|e| e.field == "resources"));
    }

    // -- apply_improvements tests --

    #[test]
    fn apply_improvements_basic() {
        let base = make_base_character();
        let improvements = vec![Improvement::AttributeModifier {
            attribute: "body".to_string(),
            value: 2,
        }];
        let computed = rules().apply_improvements(&base, &improvements);
        assert_eq!(computed.computed_attributes.body, base.attributes.body + 2);
    }

    #[test]
    fn apply_improvements_computes_condition_monitors() {
        let base = make_base_character();
        let computed = rules().apply_improvements(&base, &[]);
        assert_eq!(
            computed.physical_condition_monitor,
            rules().physical_condition_monitor(base.attributes.body)
        );
        assert_eq!(
            computed.stun_condition_monitor,
            rules().stun_condition_monitor(base.attributes.willpower)
        );
    }

    #[test]
    fn apply_improvements_computes_initiative() {
        let base = make_base_character();
        let computed = rules().apply_improvements(&base, &[]);
        assert_eq!(
            computed.initiative,
            rules().initiative_score(base.attributes.reaction, base.attributes.intuition)
        );
        assert_eq!(computed.initiative_dice, 1);
    }

    #[test]
    fn apply_improvements_initiative_dice_bonus() {
        let base = make_base_character();
        let improvements = vec![Improvement::InitiativeDice { value: 2 }];
        let computed = rules().apply_improvements(&base, &improvements);
        assert_eq!(computed.initiative_dice, 3);
    }

    #[test]
    fn initiative_stops_at_its_own_maximum() {
        let mut base = make_base_character();
        let mut limits = rules().racial_limits(&base.metatype).unwrap();
        limits.most_initiative = Some(9);
        base.racial_limits = Some(limits);
        let quality = |bonus| Quality {
            data: Some(json!({ "bonus": bonus })),
            ..Default::default()
        };
        let score = |base: &CharacterBase| rules().apply_improvements(base, &[]).initiative;
        assert_eq!(score(&base), 6);
        base.qualities = vec![quality(json!({"initiative": "7"}))];
        assert_eq!(score(&base), 9);
        // What lifts its attributes lifts this too.
        let lifts = json!({"specificattribute": {"name": "REA", "max": "2"}});
        base.qualities.push(quality(lifts));
        assert_eq!(score(&base), 11);
    }

    #[test]
    fn metatypes_have_their_printed_initiative_maximum() {
        // SR4A p. 81
        let most = |m| rules().racial_limits(&m).unwrap().most_initiative;
        let all = [
            Metatype::Human,
            Metatype::Elf,
            Metatype::Dwarf,
            Metatype::Ork,
            Metatype::Troll,
        ];
        assert_eq!(all.map(most), [18, 18, 16, 18, 16].map(Some));
    }

    #[test]
    fn apply_improvements_computes_essence() {
        let mut base = make_base_character();
        base.augmentations.push(make_aug(
            "Wired Reflexes 1",
            200,
            AugmentationGrade::Standard,
        ));
        let computed = rules().apply_improvements(&base, &[]);
        assert_eq!(computed.computed_attributes.essence, 400); // 600 - 200
    }

    // -- Canonical Street Samurai test --

    #[test]
    fn canonical_sr4_street_samurai() {
        // A BP-legal SR4 Human Street Samurai build.
        // Attributes (costs): BOD 5(40), AGI 5(40), REA 4(30), STR 4(30),
        //   WIL 3(20), LOG 2(10), INT 4(30), CHA 2(10), EDG 3(10)
        // = 220 BP on attributes
        let mut draft = CharacterDraft {
            name: "Street Samurai".to_string(),
            edition: Edition::SR4,
            metatype: Metatype::Human,
            racial_limits: None,
            build: None,
            purchases: Default::default(),
            attributes: Attributes {
                body: 5,
                agility: 5,
                reaction: 4,
                strength: 4,
                willpower: 3,
                logic: 1,
                intuition: 4,
                charisma: 2,
                edge: 3,
                essence: 600,
                magic: None,
                resonance: None,
                depth: None,
            },
            skills: vec![
                make_skill("Automatics", "AGI", 5),         // 20 BP
                make_skill("Pistols", "AGI", 4),            // 16 BP
                make_skill("Dodge", "REA", 4),              // 16 BP
                make_skill("Perception", "INT", 3),         // 12 BP
                make_skill("Infiltration", "AGI", 3),       // 12 BP
                make_skill("Intimidation", "CHA", 2),       // 8 BP
                make_skill("Pilot Ground Craft", "REA", 1), // 4 BP
            ],
            // Skills: 88 BP
            skill_groups: vec![],
            qualities: vec![
                make_quality("Ambidextrous", QualityType::Positive, 5), // 5 BP
                make_quality("High Pain Tolerance", QualityType::Positive, 5), // 5 BP
                make_quality("SINner", QualityType::Negative, 5),       // -5 BP
                make_quality("Addiction (Mild)", QualityType::Negative, 5), // -5 BP
            ],
            // Qualities: 5 + 5 - 5 - 5 = 0 BP
            augmentations: vec![],
            spells: vec![],
            adept_powers: vec![],
            complex_forms: vec![],
            contacts: vec![
                Contact {
                    id: "c1".to_string(),
                    name: "Fixer".to_string(),
                    connection: 3,
                    loyalty: 3,
                    archetype: "Fixer".to_string(),
                    notes: String::new(),
                    ..Default::default()
                },
                Contact {
                    id: "c2".to_string(),
                    name: "Street Doc".to_string(),
                    connection: 2,
                    loyalty: 2,
                    archetype: "Street Doc".to_string(),
                    notes: String::new(),
                    ..Default::default()
                },
            ],
            // Contacts: (3+3)+(2+2) = 10 BP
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
            nuyen_spent: 200_000, // 40 BP
        };
        draft.creation_points_spent = 0; // Will be calculated

        // Verify BP breakdown
        let limits = rules().racial_limits(&Metatype::Human).unwrap();
        assert_eq!(sr4_bp::cost_attributes(&draft, &limits), 210);
        assert_eq!(sr4_bp::cost_skills(&draft), 88);
        assert_eq!(sr4_bp::cost_qualities(&draft), 0);
        assert_eq!(sr4_bp::cost_contacts(&draft), 10);
        assert_eq!(sr4_bp::cost_resources(&draft), 40);
        let total = sr4_bp::total(&draft, &limits);
        assert_eq!(total, 348); // Under 400, legal

        // Validate — should have no errors
        let errors = rules().validate_creation(&draft);
        let real_errors: Vec<_> = errors
            .iter()
            .filter(|e| e.severity == ValidationSeverity::Error)
            .collect();
        assert!(
            real_errors.is_empty(),
            "Street Samurai should be valid, got: {real_errors:?}"
        );

        // Now create as a base character and apply improvements
        let base = CharacterBase {
            id: "ss1".to_string(),
            campaign_id: "camp1".to_string(),
            name: draft.name.clone(),
            edition: Edition::SR4,
            metatype: draft.metatype.clone(),
            racial_limits: None,
            build: None,
            purchases: Default::default(),
            attributes: draft.attributes.clone(),
            skills: draft.skills.clone(),
            skill_groups: draft.skill_groups.clone(),
            qualities: draft.qualities.clone(),
            augmentations: vec![make_aug(
                "Wired Reflexes 1",
                200,
                AugmentationGrade::Standard,
            )],
            spells: vec![],
            adept_powers: vec![],
            complex_forms: vec![],
            contacts: draft.contacts.clone(),
            weapons: vec![],
            armor: vec![],
            gear: vec![],
            vehicles: vec![],
            items: vec![],
            knowledge_skills: vec![],
            tradition_name: None,
            notes: String::new(),
            priority_selection: None,
            magic_tradition: None,
            essence_hole: 0,
        };

        let computed = rules().apply_improvements(&base, &[]);

        // Verify derived stats
        assert_eq!(computed.physical_condition_monitor, 11); // 8 + ceil(5/2) = 11
        assert_eq!(computed.stun_condition_monitor, 10); // 8 + ceil(3/2) = 10
        assert_eq!(computed.initiative, 8); // REA 4 + INT 4
        assert_eq!(computed.initiative_dice, 1);
        assert_eq!(computed.computed_attributes.essence, 400); // 6.00 - 2.00 = 4.00
        assert_eq!(computed.computed_attributes.body, 5);
        assert_eq!(computed.computed_attributes.agility, 5);
    }

    // -- Test helpers --

    fn make_legal_human_draft() -> CharacterDraft {
        // A minimal but legal 400 BP human character
        CharacterDraft {
            name: "Legal Human".to_string(),
            edition: Edition::SR4,
            metatype: Metatype::Human,
            racial_limits: None,
            build: None,
            purchases: Default::default(),
            attributes: Attributes {
                body: 3,
                agility: 3,
                reaction: 3,
                strength: 3,
                willpower: 3,
                logic: 3,
                intuition: 3,
                charisma: 3,
                edge: 3,
                essence: 600,
                magic: None,
                resonance: None,
                depth: None,
            },
            skills: vec![
                make_skill("Pistols", "AGI", 4),
                make_skill("Dodge", "REA", 3),
            ],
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
            nuyen_spent: 50_000,
        }
    }

    fn make_base_character() -> CharacterBase {
        CharacterBase {
            id: "test".to_string(),
            campaign_id: "test".to_string(),
            name: "Test Character".to_string(),
            edition: Edition::SR4,
            metatype: Metatype::Human,
            racial_limits: None,
            build: None,
            purchases: Default::default(),
            attributes: Attributes {
                body: 4,
                agility: 4,
                reaction: 3,
                strength: 3,
                willpower: 3,
                logic: 3,
                intuition: 3,
                charisma: 2,
                edge: 3,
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
            tradition_name: None,
            notes: String::new(),
            priority_selection: None,
            magic_tradition: None,
            essence_hole: 0,
        }
    }

    fn make_skill(name: &str, attr: &str, rating: u8) -> Skill {
        Skill {
            id: name.to_lowercase().replace(' ', "_"),
            name: name.to_string(),
            linked_attribute: attr.to_string(),
            group: None,
            rating,
            specializations: vec![],
            ..Default::default()
        }
    }

    fn make_quality(name: &str, quality_type: QualityType, cost: i32) -> Quality {
        Quality {
            id: name.to_lowercase().replace(' ', "_"),
            name: name.to_string(),
            quality_type,
            cost,
            source: "SR4".to_string(),
            page: "1".to_string(),
            improvements: vec![],
            incompatible_with: vec![],
            ..Default::default()
        }
    }

    fn make_aug(name: &str, essence_cost: i32, grade: AugmentationGrade) -> Augmentation {
        Augmentation {
            id: name.to_lowercase().replace(' ', "_"),
            name: name.to_string(),
            augmentation_type: AugmentationType::Cyberware,
            grade,
            essence_cost,
            availability: "4".to_string(),
            cost: 10000,
            source: "SR4".to_string(),
            page: "1".to_string(),
            improvements: vec![],
            ungraded: false,
            prototype: None,
            grade_percent: None,
        }
    }

    #[test]
    fn only_the_best_armor_counts() {
        // SR4A p. 161
        let rules = SR4Rules;
        assert_eq!(rules.effective_armor(&[]), 0);
        assert_eq!(rules.effective_armor(&[12]), 12);
        assert_eq!(rules.effective_armor(&[9, 12]), 12);
        assert_eq!(rules.effective_armor(&[12, 9, 6]), 12);
    }
}
