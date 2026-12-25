use crate::model::{
    attributes::{Attributes, Metatype, PriorityGrant, RacialLimits},
    augmentations::{Augmentation, AugmentationGrade, Essence},
    build::{Budget, BuildSettings},
    character::{CharacterBase, CharacterDraft, ComputedCharacter},
    edition::Edition,
    improvements::Improvement,
    priority::PriorityLevel,
    validation::{ValidationError, ValidationSeverity},
};

use crate::engine::{resolver, stacker};

use super::{sr5_priority, traits::CharacterRules};

/// SR5 rules implementation using the Priority system.
pub struct SR5Rules;

impl SR5Rules {
    /// Grade multiplier for essence cost (same as SR4).
    fn grade_multiplier(grade: AugmentationGrade) -> i32 {
        match grade {
            AugmentationGrade::Standard => 100,
            AugmentationGrade::Alpha => 80,
            AugmentationGrade::Beta => 70,
            AugmentationGrade::Delta => 50,
            AugmentationGrade::Used => 125,
        }
    }
}

fn build_of(draft: &CharacterDraft) -> BuildSettings {
    draft
        .build
        .clone()
        .unwrap_or_else(|| BuildSettings::standard(Edition::SR5))
}

fn resources_of(build: &BuildSettings, level: PriorityLevel) -> i64 {
    build.resources.get(&level).copied().unwrap_or(0)
}

/// None: the metatype isn't available at this priority.
fn metatype_grant(limits: &RacialLimits, level: PriorityLevel) -> Option<PriorityGrant> {
    let grants = if limits.priority.is_empty() && limits.metavariant.is_none() {
        sr5_priority::core_metatype_grants(&limits.metatype)
    } else {
        limits.priority.clone()
    };
    grants.into_iter().find(|g| g.level == level)
}

/// Edge above the metatype's minimum, plus Magic or Resonance above the free starting value.
fn special_points_spent(
    draft: &CharacterDraft,
    limits: &RacialLimits,
    level: PriorityLevel,
) -> i32 {
    let edge = i32::from(draft.attributes.edge) - i32::from(limits.edge.0);
    let starting = draft
        .magic_tradition
        .and_then(|t| sr5_priority::starting_magic(level, t));
    let rating = draft.attributes.magic.or(draft.attributes.resonance);
    match (starting, rating) {
        (Some(starting), Some(rating)) => edge + i32::from(rating.saturating_sub(starting)),
        _ => edge,
    }
}

impl CharacterRules for SR5Rules {
    fn creation_method(&self) -> &str {
        "Priority"
    }

    fn karma_cost_skill(&self, from: u8, to: u8) -> u32 {
        // Same formula as SR4: new_rating × 2 per step.
        (from + 1..=to).map(|r| r as u32 * 2).sum()
    }

    fn karma_cost_attribute(&self, from: u8, to: u8) -> u32 {
        // Same formula as SR4: new_rating × 5 per step.
        (from + 1..=to).map(|r| r as u32 * 5).sum()
    }

    fn calculate_essence(&self, augmentations: &[Augmentation]) -> Essence {
        let mut remaining = Essence::MAX.0;

        for aug in augmentations {
            let adjusted = (aug.essence_cost * Self::grade_multiplier(aug.grade)) / 100;
            remaining -= adjusted;
        }

        Essence(remaining)
    }

    fn budget(&self, draft: &CharacterDraft) -> Vec<Budget> {
        let limits = draft
            .racial_limits
            .clone()
            .or_else(|| self.racial_limits(&draft.metatype));
        let (Some(limits), Some(priority)) = (limits, &draft.priority_selection) else {
            return vec![];
        };
        let build = build_of(draft);
        let (skills, groups) = sr5_priority::skill_points(priority.skills);
        let contacts: i32 = draft
            .contacts
            .iter()
            .map(|c| i32::from(c.connection) + i32::from(c.loyalty))
            .sum();
        vec![
            Budget::new(
                "attributes",
                "Attr",
                sr5_priority::attribute_points_spent(draft, &limits),
                sr5_priority::attribute_points(priority.attributes),
            ),
            Budget::new(
                "special",
                "Special",
                special_points_spent(draft, &limits, priority.magic_or_resonance),
                metatype_grant(&limits, priority.metatype).map_or(0, |g| g.special_points),
            ),
            Budget::new(
                "skills",
                "Skills",
                sr5_priority::skill_points_spent(draft),
                skills,
            ),
            Budget::new(
                "skill_groups",
                "Groups",
                sr5_priority::skill_group_points_spent(draft),
                groups,
            ),
            Budget::new(
                "qualities.positive",
                "Qual +",
                sr5_priority::positive_quality_karma(draft),
                build.quality_limit,
            ),
            Budget::new(
                "qualities.negative",
                "Qual −",
                sr5_priority::negative_quality_karma(draft),
                build.quality_limit,
            ),
            Budget::new(
                "contacts",
                "Contacts",
                contacts,
                i32::from(draft.attributes.charisma) * build.contact_multiplier,
            )
            .soft(),
            Budget::new(
                "resources",
                "¥",
                draft.gear_cost(),
                resources_of(&build, priority.resources),
            ),
        ]
    }

    fn validate_creation(&self, draft: &CharacterDraft) -> Vec<ValidationError> {
        let mut errors = Vec::new();
        let Some(limits) = draft
            .racial_limits
            .clone()
            .or_else(|| self.racial_limits(&draft.metatype))
        else {
            errors.push(ValidationError {
                severity: ValidationSeverity::Error,
                field: "metatype".to_string(),
                message: format!("No attribute limits known for {}", draft.metatype),
            });
            return errors;
        };

        // Priority selection must be present
        let Some(ref priority) = draft.priority_selection else {
            errors.push(ValidationError {
                severity: ValidationSeverity::Error,
                field: "priority_selection".to_string(),
                message: "Priority selection is required for SR5 character creation".to_string(),
            });
            return errors;
        };

        let build = build_of(draft);
        let priority_errors = sr5_priority::validate_priority_selection(priority, &build);
        for msg in priority_errors {
            errors.push(ValidationError {
                severity: ValidationSeverity::Error,
                field: "priority_selection".to_string(),
                message: msg,
            });
        }

        // Attribute bounds
        validate_attribute_bounds(&mut errors, &draft.attributes, &limits);

        // Attribute points budget
        let attr_allocated = sr5_priority::attribute_points(priority.attributes);
        let attr_spent = sr5_priority::attribute_points_spent(draft, &limits);
        if attr_spent > attr_allocated {
            errors.push(ValidationError {
                severity: ValidationSeverity::Error,
                field: "attributes".to_string(),
                message: format!(
                    "Attribute points spent ({attr_spent}) exceed allocation ({attr_allocated})"
                ),
            });
        }

        // Skill points budget
        let (skill_allocated, group_allocated) = sr5_priority::skill_points(priority.skills);
        let skill_spent = sr5_priority::skill_points_spent(draft);
        let group_spent = sr5_priority::skill_group_points_spent(draft);
        if skill_spent > skill_allocated {
            errors.push(ValidationError {
                severity: ValidationSeverity::Error,
                field: "skills".to_string(),
                message: format!(
                    "Skill points spent ({skill_spent}) exceed allocation ({skill_allocated})"
                ),
            });
        }
        if group_spent > group_allocated {
            errors.push(ValidationError {
                severity: ValidationSeverity::Error,
                field: "skill_groups".to_string(),
                message: format!(
                    "Skill group points spent ({group_spent}) exceed allocation ({group_allocated})"
                ),
            });
        }

        // Skill rating caps
        for skill in &draft.skills {
            if skill.rating > self.max_skill_rating_at_creation() {
                errors.push(ValidationError {
                    severity: ValidationSeverity::Error,
                    field: format!("skills.{}", skill.name),
                    message: format!(
                        "Skill {} rating {} exceeds creation maximum of {}",
                        skill.name,
                        skill.rating,
                        self.max_skill_rating_at_creation()
                    ),
                });
            }
        }

        // Quality karma limits
        let pos_karma = sr5_priority::positive_quality_karma(draft);
        if pos_karma > build.quality_limit {
            errors.push(ValidationError {
                severity: ValidationSeverity::Error,
                field: "qualities.positive".to_string(),
                message: format!(
                    "Positive quality karma ({pos_karma}) exceeds maximum ({})",
                    build.quality_limit
                ),
            });
        }

        let neg_karma = sr5_priority::negative_quality_karma(draft);
        if neg_karma > build.quality_limit {
            errors.push(ValidationError {
                severity: ValidationSeverity::Error,
                field: "qualities.negative".to_string(),
                message: format!(
                    "Negative quality karma ({neg_karma}) exceeds maximum ({})",
                    build.quality_limit
                ),
            });
        }

        let mut error = |field: &str, message: String| {
            errors.push(ValidationError {
                severity: ValidationSeverity::Error,
                field: field.to_string(),
                message,
            });
        };

        // Magic or Resonance: the priority gives a free starting value; raising it further costs
        // special attribute points.
        const MAGIC_RESONANCE_MAX: u8 = 6;
        let level = priority.magic_or_resonance;
        let rating = draft.attributes.magic.or(draft.attributes.resonance);
        match draft.magic_tradition {
            _ if level == PriorityLevel::E => {}
            None => {
                error(
                    "magic_tradition",
                    "Awakened tradition must be chosen (Magician, Adept, Mystic Adept, or Technomancer)"
                        .to_string(),
                );
                if rating.is_none() {
                    error(
                        "attributes.magic",
                        "Magic or resonance attribute is required".to_string(),
                    );
                }
            }
            Some(tradition) => match sr5_priority::starting_magic(level, tradition) {
                None => error(
                    "magic_tradition",
                    format!("{tradition:?} is not available at priority {level:?}"),
                ),
                Some(starting) => match rating {
                    None => error(
                        "attributes.magic",
                        format!("Magic or resonance attribute is required (starting {starting})"),
                    ),
                    Some(v) if v > MAGIC_RESONANCE_MAX => error(
                        "attributes.magic",
                        format!("Magic/resonance rating {v} exceeds maximum {MAGIC_RESONANCE_MAX}"),
                    ),
                    Some(v) if v < starting => error(
                        "attributes.magic",
                        format!("Magic/resonance rating {v} is below its free starting {starting}"),
                    ),
                    Some(_) => {}
                },
            },
        }

        let special_spent = special_points_spent(draft, &limits, level);
        let grant = metatype_grant(&limits, priority.metatype);
        match grant {
            None => error(
                "priority_selection",
                format!(
                    "{} is not available at metatype priority {:?}",
                    limits
                        .metavariant
                        .as_deref()
                        .unwrap_or(draft.metatype.name()),
                    priority.metatype
                ),
            ),
            Some(g) if special_spent > g.special_points => error(
                "special_attribute_pool",
                format!(
                    "Special attribute points spent ({special_spent}) exceed pool ({})",
                    g.special_points
                ),
            ),
            Some(_) => {}
        }
        if let Some(karma) = grant.map(|g| g.karma).filter(|k| *k > 0) {
            errors.push(ValidationError {
                severity: ValidationSeverity::Warning,
                field: "priority_selection".to_string(),
                message: format!("This metatype costs {karma} extra karma"),
            });
        }

        // Contacts: free points from Charisma; excess overflows (Warning, not Error)
        let contact_free_pool = draft.attributes.charisma as i32 * build.contact_multiplier;
        let contact_points_spent: i32 = draft
            .contacts
            .iter()
            .map(|c| c.connection as i32 + c.loyalty as i32)
            .sum();
        if contact_points_spent > contact_free_pool {
            let overflow = contact_points_spent - contact_free_pool;
            errors.push(ValidationError {
                severity: ValidationSeverity::Warning,
                field: "contacts".to_string(),
                message: format!(
                    "Contact points ({contact_points_spent}) exceed free pool ({contact_free_pool}); {overflow} point(s) cost 1 karma each"
                ),
            });
        }

        // Resource limit
        let resource_limit = resources_of(&build, priority.resources);
        if draft.gear_cost() > resource_limit {
            errors.push(ValidationError {
                severity: ValidationSeverity::Error,
                field: "resources".to_string(),
                message: format!(
                    "Nuyen spent ({}) exceeds priority allocation ({resource_limit})",
                    draft.gear_cost()
                ),
            });
        }

        errors
    }

    fn apply_improvements(
        &self,
        base: &CharacterBase,
        improvements: &[Improvement],
    ) -> ComputedCharacter {
        let mut all_improvements = resolver::resolve_improvements(base);
        all_improvements.extend(improvements.iter().cloned());

        let computed_attributes =
            stacker::apply_improvements_to_attributes(&base.attributes, &all_improvements);

        let essence = self.calculate_essence(&base.augmentations);
        let mut final_attributes = computed_attributes;
        final_attributes.essence = essence.0;
        for special in [&mut final_attributes.magic, &mut final_attributes.resonance] {
            *special = special.map(|v| v.saturating_sub(essence.special_loss()));
        }

        let phys_cm = self.physical_condition_monitor(final_attributes.body);
        let stun_cm = self.stun_condition_monitor(final_attributes.willpower);
        let init = self.initiative_score(final_attributes.reaction, final_attributes.intuition);

        let bonus_init_dice: i32 = all_improvements
            .iter()
            .filter_map(|imp| {
                if let Improvement::InitiativeDice { value } = imp {
                    Some(*value)
                } else {
                    None
                }
            })
            .sum();
        let init_dice = (self.initiative_dice() as i32 + bonus_init_dice).clamp(1, 5) as u8;

        ComputedCharacter {
            base: base.clone(),
            active_improvements: all_improvements,
            computed_attributes: final_attributes,
            validation_errors: Vec::new(),
            total_karma_earned: 0,
            total_karma_spent: 0,
            nuyen: 0,
            physical_condition_monitor: phys_cm,
            stun_condition_monitor: stun_cm,
            initiative: init,
            initiative_dice: init_dice,
            initiation_grade: 0,
            submersion_grade: 0,
            effective_armor: {
                let ratings: Vec<u32> = base
                    .armor
                    .iter()
                    .filter_map(|a| {
                        if a.armor_value > 0 {
                            Some(a.armor_value as u32)
                        } else {
                            None
                        }
                    })
                    .collect();
                self.effective_armor(&ratings)
            },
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
        let edition = Edition::SR5;
        let limits = match metatype {
            Metatype::Human => RacialLimits {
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
                priority: sr5_priority::core_metatype_grants(metatype),
            },
            Metatype::Elf => RacialLimits {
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
                cost: 40,
                priority: sr5_priority::core_metatype_grants(metatype),
            },
            Metatype::Dwarf => RacialLimits {
                metatype: metatype.clone(),
                edition,
                body: (3, 8),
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
                cost: 50,
                priority: sr5_priority::core_metatype_grants(metatype),
            },
            Metatype::Ork => RacialLimits {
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
                cost: 50,
                priority: sr5_priority::core_metatype_grants(metatype),
            },
            Metatype::Troll => RacialLimits {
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
                cost: 90,
                priority: sr5_priority::core_metatype_grants(metatype),
            },
            Metatype::Other(_) => return None,
        };
        Some(limits)
    }

    fn max_skill_rating_at_creation(&self) -> u8 {
        6
    }

    fn max_skill_rating(&self) -> u8 {
        12
    }

    fn effective_armor(&self, ratings: &[u32]) -> u32 {
        if ratings.is_empty() {
            return 0;
        }
        let mut sorted = ratings.to_vec();
        sorted.sort_unstable_by(|a, b| b.cmp(a));
        let highest = sorted[0];
        let stacked: u32 = sorted[1..].iter().map(|&r| r / 2).sum();
        highest + stacked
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
                message: format!("{name} ({value}) is below racial minimum ({min})"),
            });
        }
        if value > max {
            errors.push(ValidationError {
                severity: ValidationSeverity::Error,
                field: format!("attributes.{name}"),
                message: format!("{name} ({value}) exceeds racial maximum ({max})"),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        augmentations::{AugmentationGrade, AugmentationType},
        contacts::Contact,
        magic::MagicTradition,
        priority::{PriorityLevel, PrioritySelection},
        qualities::{Quality, QualityType},
        skills::Skill,
    };

    fn rules() -> SR5Rules {
        SR5Rules
    }

    // -- Karma cost tests --

    #[test]
    fn karma_cost_skill_single_step() {
        assert_eq!(rules().karma_cost_skill(2, 3), 6);
    }

    #[test]
    fn karma_cost_skill_range() {
        assert_eq!(rules().karma_cost_skill(0, 4), 20);
    }

    #[test]
    fn karma_cost_attribute_range() {
        assert_eq!(rules().karma_cost_attribute(3, 5), 45);
    }

    // -- Essence tests --

    #[test]
    fn essence_no_augmentations() {
        assert_eq!(rules().calculate_essence(&[]), Essence::MAX);
    }

    #[test]
    fn essence_standard_grade() {
        let augs = vec![make_aug("Cybereyes", 50, AugmentationGrade::Standard)];
        assert_eq!(rules().calculate_essence(&augs), Essence(550));
    }

    #[test]
    fn essence_alpha_grade() {
        let augs = vec![make_aug("Cybereyes", 50, AugmentationGrade::Alpha)];
        // 50 × 0.8 = 40
        assert_eq!(rules().calculate_essence(&augs), Essence(560));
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
    }

    #[test]
    fn racial_limits_dwarf() {
        let limits = rules().racial_limits(&Metatype::Dwarf).unwrap();
        assert_eq!(limits.body, (3, 8));
        assert_eq!(limits.strength, (3, 8));
        assert_eq!(limits.willpower, (2, 7));
    }

    #[test]
    fn racial_limits_ork() {
        let limits = rules().racial_limits(&Metatype::Ork).unwrap();
        assert_eq!(limits.body, (4, 9));
        assert_eq!(limits.strength, (3, 8));
    }

    #[test]
    fn racial_limits_troll() {
        let limits = rules().racial_limits(&Metatype::Troll).unwrap();
        assert_eq!(limits.body, (5, 10));
        assert_eq!(limits.strength, (5, 10));
        assert_eq!(limits.charisma, (1, 4));
    }

    // -- Condition monitor tests --

    #[test]
    fn physical_condition_monitor_body_5() {
        assert_eq!(rules().physical_condition_monitor(5), 11);
    }

    #[test]
    fn stun_condition_monitor_willpower_4() {
        assert_eq!(rules().stun_condition_monitor(4), 10);
    }

    // -- Validation tests --

    #[test]
    fn validate_missing_priority_selection() {
        let mut draft = make_legal_human_draft();
        draft.priority_selection = None;
        let errors = rules().validate_creation(&draft);
        assert!(errors.iter().any(|e| e.field == "priority_selection"));
    }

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
    fn validate_attribute_over_racial_max() {
        let mut draft = make_legal_human_draft();
        draft.attributes.body = 8; // Human max is 6
        let errors = rules().validate_creation(&draft);
        assert!(errors.iter().any(|e| e.field == "attributes.body"));
    }

    #[test]
    fn validate_attribute_points_exceeded() {
        let mut draft = make_legal_human_draft();
        // Priority D attributes = 14 points. Max out everything to exceed.
        draft.attributes.body = 6;
        draft.attributes.agility = 6;
        draft.attributes.reaction = 6;
        // That's 5+5+5 = 15, over 14
        let errors = rules().validate_creation(&draft);
        assert!(errors.iter().any(|e| e.field == "attributes"));
    }

    #[test]
    fn validate_skill_points_exceeded() {
        let mut draft = make_legal_human_draft();
        // Priority C skills = 28 points.
        draft.skills = vec![
            make_skill("A", "AGI", 6),
            make_skill("B", "AGI", 6),
            make_skill("C", "AGI", 6),
            make_skill("D", "AGI", 6),
            make_skill("E", "AGI", 6),
        ]; // 30 > 28
        let errors = rules().validate_creation(&draft);
        assert!(errors.iter().any(|e| e.field == "skills"));
    }

    #[test]
    fn validate_skill_over_creation_max() {
        let mut draft = make_legal_human_draft();
        draft.skills.push(Skill {
            id: "s1".to_string(),
            name: "Pistols".to_string(),
            linked_attribute: "AGI".to_string(),
            group: None,
            rating: 7,
            specializations: vec![],
            ..Default::default()
        });
        let errors = rules().validate_creation(&draft);
        assert!(errors.iter().any(|e| e.field == "skills.Pistols"));
    }

    #[test]
    fn validate_positive_quality_limit() {
        let mut draft = make_legal_human_draft();
        draft
            .qualities
            .push(make_quality("Q1", QualityType::Positive, 15));
        draft
            .qualities
            .push(make_quality("Q2", QualityType::Positive, 15));
        let errors = rules().validate_creation(&draft);
        assert!(errors.iter().any(|e| e.field == "qualities.positive"));
    }

    #[test]
    fn validate_resource_limit() {
        let mut draft = make_legal_human_draft();
        // Swap priorities: put E on resources, A on metatype
        draft.priority_selection = Some(PrioritySelection {
            metatype: PriorityLevel::A,
            attributes: PriorityLevel::B,
            magic_or_resonance: PriorityLevel::D,
            skills: PriorityLevel::C,
            resources: PriorityLevel::E, // 6,000¥ limit
        });
        draft.nuyen_spent = 10_000;
        let errors = rules().validate_creation(&draft);
        assert!(errors.iter().any(|e| e.field == "resources"));
    }

    #[test]
    fn validate_magic_required_when_magic_priority_set() {
        let mut draft = make_legal_human_draft();
        // Switch magic_or_resonance from E (Mundane) to B (Adept 6); adjust
        // resources away from A to keep all 5 levels distinct: D/A/B/C/E
        draft.priority_selection = Some(PrioritySelection {
            metatype: PriorityLevel::D,
            attributes: PriorityLevel::A,
            magic_or_resonance: PriorityLevel::B,
            skills: PriorityLevel::C,
            resources: PriorityLevel::E,
        });
        // magic attribute still None → should error
        draft.attributes.magic = None;
        let errors = rules().validate_creation(&draft);
        assert!(
            errors.iter().any(|e| e.field == "attributes.magic"),
            "Expected magic attribute error, got: {errors:?}"
        );
    }

    #[test]
    fn validate_magic_over_racial_max_errors() {
        // Magic 7 exceeds the racial max of 6 for all SR5 metatypes.
        let mut draft = make_legal_human_draft();
        draft.priority_selection = Some(PrioritySelection {
            metatype: PriorityLevel::A, // 13 special points — plenty
            attributes: PriorityLevel::B,
            magic_or_resonance: PriorityLevel::C,
            skills: PriorityLevel::D,
            resources: PriorityLevel::E,
        });
        draft.magic_tradition = Some(MagicTradition::Magician);
        draft.attributes.magic = Some(7); // exceeds racial max of 6
        let errors = rules().validate_creation(&draft);
        assert!(
            errors.iter().any(|e| e.field == "attributes.magic"),
            "Expected magic-exceeds-racial-max error, got: {errors:?}"
        );
    }

    #[test]
    fn validate_magic_tradition_required_when_awakened() {
        let mut draft = make_legal_human_draft();
        draft.priority_selection = Some(PrioritySelection {
            metatype: PriorityLevel::D,
            attributes: PriorityLevel::A,
            magic_or_resonance: PriorityLevel::B,
            skills: PriorityLevel::C,
            resources: PriorityLevel::E,
        });
        draft.attributes.magic = Some(6);
        draft.magic_tradition = None; // tradition not chosen → should error
        let errors = rules().validate_creation(&draft);
        assert!(
            errors.iter().any(|e| e.field == "magic_tradition"),
            "Expected magic_tradition error, got: {errors:?}"
        );
    }

    #[test]
    fn validate_mundane_magic_priority_allows_null_magic() {
        let draft = make_legal_human_draft(); // uses priority E / magic = None
        let errors = rules().validate_creation(&draft);
        let real_errors: Vec<_> = errors
            .iter()
            .filter(|e| e.severity == ValidationSeverity::Error)
            .collect();
        assert!(
            real_errors.is_empty(),
            "Mundane character should have no magic errors, got: {real_errors:?}"
        );
    }

    #[test]
    fn validate_special_attribute_pool_overspent_errors() {
        // Metatype E = 1 special point; Magician starting magic 3 (priority C);
        // spending 2 on magic (to 5) + 1 on edge (to 3) = 3 > 1 pool → error.
        let mut draft = make_legal_human_draft();
        draft.priority_selection = Some(PrioritySelection {
            metatype: PriorityLevel::E, // 1 special point
            attributes: PriorityLevel::B,
            magic_or_resonance: PriorityLevel::C,
            skills: PriorityLevel::A,
            resources: PriorityLevel::D,
        });
        draft.magic_tradition = Some(MagicTradition::Magician);
        draft.attributes.magic = Some(5); // 2 points above starting 3
        draft.attributes.edge = 3; // 1 point above racial min 2
        let errors = rules().validate_creation(&draft);
        assert!(
            errors.iter().any(|e| e.field == "special_attribute_pool"),
            "Expected special pool error, got: {errors:?}"
        );
    }

    #[test]
    fn validate_special_attribute_pool_within_budget_passes() {
        // Metatype B = 11 special points; Magician starting magic 3 (priority C);
        // spending 2 on magic (to 5) + 0 on edge = 2 ≤ 11 → no error.
        let mut draft = make_legal_human_draft();
        draft.priority_selection = Some(PrioritySelection {
            metatype: PriorityLevel::B,
            attributes: PriorityLevel::D,
            magic_or_resonance: PriorityLevel::C,
            skills: PriorityLevel::A,
            resources: PriorityLevel::E,
        });
        draft.magic_tradition = Some(MagicTradition::Magician);
        draft.attributes.magic = Some(5); // 2 above starting 3
        let errors = rules().validate_creation(&draft);
        let pool_errors: Vec<_> = errors
            .iter()
            .filter(|e| e.field == "special_attribute_pool")
            .collect();
        assert!(
            pool_errors.is_empty(),
            "Should be within budget, got: {pool_errors:?}"
        );
    }

    #[test]
    fn budget_follows_the_build_settings() {
        let mut draft = make_legal_human_draft();
        let line = |draft: &CharacterDraft, key: &str| {
            let lines = rules().budget(draft);
            lines.into_iter().find(|b| b.key == key).unwrap()
        };
        assert_eq!(line(&draft, "attributes").available, Some(20));
        assert_eq!(line(&draft, "special").available, Some(3));
        let mut build = BuildSettings::standard(Edition::SR5);
        build.quality_limit = 13;
        build.contact_multiplier = 6;
        build.resources = PriorityLevel::ALL.map(|l| (l, 7_000)).into();
        draft.build = Some(build);
        assert_eq!(line(&draft, "qualities.positive").available, Some(13));
        assert_eq!(line(&draft, "resources").available, Some(7_000));
        assert_eq!(
            line(&draft, "contacts").available,
            Some(i64::from(draft.attributes.charisma) * 6)
        );
        draft.nuyen_spent = 7_001;
        assert_eq!(priority_fields(&draft), ["resources"]);
    }

    #[test]
    fn every_overspent_budget_is_also_an_error() {
        let mut draft = make_legal_human_draft();
        assert_eq!(priority_fields(&draft), Vec::<String>::new());
        assert!(!rules().budget(&draft).iter().any(Budget::is_over));
        draft.nuyen_spent = 1_000_000;
        draft.attributes.edge = 7;
        draft.attributes.body = 6;
        draft.attributes.strength = 6;
        draft.attributes.charisma = 6;
        draft.qualities = vec![
            make_quality("P", QualityType::Positive, 40),
            make_quality("N", QualityType::Negative, 40),
        ];
        let over = rules()
            .budget(&draft)
            .iter()
            .filter(|b| b.is_over() && !b.soft)
            .count();
        assert_eq!(priority_fields(&draft).len(), over);
    }

    fn priority_fields(draft: &CharacterDraft) -> Vec<String> {
        let errors = rules().validate_creation(draft);
        errors
            .into_iter()
            .filter(|e| e.severity == ValidationSeverity::Error)
            .map(|e| e.field)
            .collect()
    }

    fn awakened(level: PriorityLevel, tradition: MagicTradition, magic: u8) -> CharacterDraft {
        let mut draft = make_legal_human_draft();
        let selection = draft.priority_selection.as_mut().unwrap();
        let old = std::mem::replace(&mut selection.magic_or_resonance, level);
        for slot in [
            &mut selection.metatype,
            &mut selection.attributes,
            &mut selection.skills,
            &mut selection.resources,
        ] {
            if *slot == level {
                *slot = old;
            }
        }
        draft.magic_tradition = Some(tradition);
        draft.attributes.magic = Some(magic);
        draft.attributes.edge = 2;
        draft
    }

    #[test]
    fn starting_magic_depends_on_tradition() {
        // Magic 6 at priority B is free for an adept, but a magician pays for 2 points of it, and
        // the human at priority D has 3.
        assert!(
            priority_fields(&awakened(PriorityLevel::B, MagicTradition::Adept, 6))
                .iter()
                .all(|f| f != "special_attribute_pool")
        );
        let mut magician = awakened(PriorityLevel::B, MagicTradition::Magician, 6);
        magician.attributes.edge = 4;
        assert!(priority_fields(&magician).contains(&"special_attribute_pool".to_string()));
        let adept = awakened(PriorityLevel::A, MagicTradition::Adept, 6);
        assert!(priority_fields(&adept).contains(&"magic_tradition".to_string()));
        let low = awakened(PriorityLevel::B, MagicTradition::Adept, 2);
        assert!(priority_fields(&low).contains(&"attributes.magic".to_string()));
    }

    #[test]
    fn metatype_priority_depends_on_metatype() {
        let mut draft = make_legal_human_draft();
        draft.metatype = Metatype::Troll; // priority D
        assert!(priority_fields(&draft).contains(&"priority_selection".to_string()));

        // A metavariant uses its own row and mentions its karma cost.
        let mut limits = rules().racial_limits(&Metatype::Human).unwrap();
        limits.metavariant = Some("Nartaki".to_string());
        limits.priority = vec![PriorityGrant {
            level: PriorityLevel::D,
            special_points: 2,
            karma: 5,
        }];
        let mut draft = make_legal_human_draft();
        draft.attributes.edge = 5;
        draft.racial_limits = Some(limits);
        assert_eq!(priority_fields(&draft), ["special_attribute_pool"]);
        let all = rules().validate_creation(&draft);
        assert!(all.iter().any(|e| e.message.contains("5 extra karma")));
    }

    #[test]
    fn validate_contacts_over_free_pool_flagged_as_warning() {
        // Free pool = Cha × 3 = 2 × 3 = 6 points.
        // Contact with connection 4 + loyalty 4 = 8 points → 2 points over free pool.
        let mut draft = make_legal_human_draft();
        draft.attributes.charisma = 2;
        draft.contacts.push(Contact {
            id: "c1".to_string(),
            name: "Fixer".to_string(),
            connection: 4,
            loyalty: 4,
            archetype: "Fixer".to_string(),
            notes: String::new(),
            ..Default::default()
        });
        let errors = rules().validate_creation(&draft);
        assert!(
            errors
                .iter()
                .any(|e| e.field == "contacts" && e.severity == ValidationSeverity::Warning),
            "Expected contacts overflow warning, got: {errors:?}"
        );
    }

    #[test]
    fn validate_contacts_within_free_pool_is_clean() {
        // Free pool = Cha × 3 = 3 × 3 = 9 points.
        // Contact with connection 4 + loyalty 4 = 8 ≤ 9 → no contacts warning.
        let mut draft = make_legal_human_draft();
        draft.attributes.charisma = 3;
        draft.contacts.push(Contact {
            id: "c1".to_string(),
            name: "Fixer".to_string(),
            connection: 4,
            loyalty: 4,
            archetype: "Fixer".to_string(),
            notes: String::new(),
            ..Default::default()
        });
        let errors = rules().validate_creation(&draft);
        assert!(
            !errors
                .iter()
                .any(|e| e.field == "contacts" && e.severity == ValidationSeverity::Warning),
            "Should be within free pool, got: {errors:?}"
        );
    }

    // -- apply_improvements tests --

    #[test]
    fn apply_improvements_basic() {
        let base = make_base_character();
        let imps = vec![Improvement::AttributeModifier {
            attribute: "body".to_string(),
            value: 2,
        }];
        let computed = rules().apply_improvements(&base, &imps);
        assert_eq!(computed.computed_attributes.body, base.attributes.body + 2);
    }

    #[test]
    fn apply_improvements_computes_derived_stats() {
        let base = make_base_character();
        let computed = rules().apply_improvements(&base, &[]);
        assert_eq!(
            computed.physical_condition_monitor,
            rules().physical_condition_monitor(base.attributes.body)
        );
        assert_eq!(
            computed.initiative,
            rules().initiative_score(base.attributes.reaction, base.attributes.intuition)
        );
    }

    // -- Canonical SR5 Adept test --

    #[test]
    fn canonical_sr5_adept() {
        // Priority-legal SR5 Human Adept build:
        //   A: Attributes (24 points)
        //   B: Magic (Adept, Magic 6)
        //   C: Skills (28/2)
        //   D: Metatype (Human, 0 special)
        //   E: Resources (6,000¥)
        let draft = CharacterDraft {
            name: "Adept".to_string(),
            edition: Edition::SR5,
            metatype: Metatype::Human,
            racial_limits: None,
            build: None,
            purchases: Default::default(),
            attributes: Attributes {
                body: 4,      // +3
                agility: 5,   // +4
                reaction: 4,  // +3
                strength: 3,  // +2
                willpower: 3, // +2
                logic: 2,     // +1
                intuition: 5, // +4
                charisma: 3,  // +2
                // Total: 3+4+3+2+2+1+4+2 = 21 (≤ 24)
                edge: 3,
                essence: 600,
                magic: Some(6),
                resonance: None,
            },
            skills: vec![
                make_skill("Unarmed Combat", "AGI", 6), // 6
                make_skill("Blades", "AGI", 5),         // 5
                make_skill("Sneaking", "AGI", 5),       // 5
                make_skill("Perception", "INT", 4),     // 4
                make_skill("Gymnastics", "AGI", 4),     // 4
                make_skill("Running", "STR", 2),        // 2
                make_skill("Pilot Ground Craft", "REA", 1), // 1
                                                        // Total: 27 (≤ 28)
            ],
            skill_groups: vec![],
            qualities: vec![
                make_quality("Agile Defender", QualityType::Positive, 10),
                make_quality("Mentor Spirit", QualityType::Positive, 5),
                make_quality("SINner (National)", QualityType::Negative, 5),
                make_quality("Code of Honor", QualityType::Negative, 15),
            ],
            augmentations: vec![],
            spells: vec![],
            adept_powers: vec![],
            complex_forms: vec![],
            contacts: vec![Contact {
                id: "c1".to_string(),
                name: "Sensei".to_string(),
                connection: 3,
                loyalty: 3,
                archetype: "Martial Arts Instructor".to_string(),
                notes: String::new(),
                ..Default::default()
            }],
            weapons: vec![],
            armor: vec![],
            gear: vec![],
            vehicles: vec![],
            knowledge_skills: vec![],
            priority_selection: Some(PrioritySelection {
                metatype: PriorityLevel::D,
                attributes: PriorityLevel::A,
                magic_or_resonance: PriorityLevel::B,
                skills: PriorityLevel::C,
                resources: PriorityLevel::E,
            }),
            magic_tradition: Some(MagicTradition::Adept),
            tradition_name: None,
            creation_points_spent: 0,
            nuyen_spent: 5_000,
        };

        // Validate attribute points: 21 spent ≤ 24 (Priority A)
        let limits = rules().racial_limits(&Metatype::Human).unwrap();
        let attr_spent = sr5_priority::attribute_points_spent(&draft, &limits);
        assert_eq!(attr_spent, 21);

        // Validate skill points: 27 spent ≤ 28 (Priority C)
        let skill_spent = sr5_priority::skill_points_spent(&draft);
        assert_eq!(skill_spent, 27);

        // Validate — should have no errors
        let errors = rules().validate_creation(&draft);
        let real_errors: Vec<_> = errors
            .iter()
            .filter(|e| e.severity == ValidationSeverity::Error)
            .collect();
        assert!(
            real_errors.is_empty(),
            "Adept should be valid, got: {real_errors:?}"
        );

        // Create base character and compute
        let base = CharacterBase {
            id: "adept1".to_string(),
            campaign_id: "camp1".to_string(),
            name: draft.name.clone(),
            edition: Edition::SR5,
            metatype: draft.metatype.clone(),
            racial_limits: None,
            build: None,
            purchases: Default::default(),
            attributes: draft.attributes.clone(),
            skills: draft.skills.clone(),
            skill_groups: vec![],
            qualities: draft.qualities.clone(),
            augmentations: vec![],
            spells: vec![],
            adept_powers: vec![],
            complex_forms: vec![],
            contacts: draft.contacts.clone(),
            weapons: vec![],
            armor: vec![],
            gear: vec![],
            vehicles: vec![],
            knowledge_skills: vec![],
            tradition_name: None,
            notes: String::new(),
            priority_selection: draft.priority_selection.clone(),
            magic_tradition: draft.magic_tradition,
        };

        let computed = rules().apply_improvements(&base, &[]);

        // Verify derived stats
        assert_eq!(computed.physical_condition_monitor, 10); // 8 + ceil(4/2) = 10
        assert_eq!(computed.stun_condition_monitor, 10); // 8 + ceil(3/2) = 10
        assert_eq!(computed.initiative, 9); // REA 4 + INT 5 = 9
        assert_eq!(computed.initiative_dice, 1);
        assert_eq!(computed.computed_attributes.essence, 600); // No augmentations, full essence
        assert_eq!(computed.computed_attributes.body, 4);
        assert_eq!(computed.computed_attributes.agility, 5);
        assert_eq!(computed.computed_attributes.magic, Some(6));
    }

    // -- Test helpers --

    fn make_legal_human_draft() -> CharacterDraft {
        // A minimal valid SR5 human with Priority D/A/B/C/E
        CharacterDraft {
            name: "Legal Human".to_string(),
            edition: Edition::SR5,
            metatype: Metatype::Human,
            racial_limits: None,
            build: None,
            purchases: Default::default(),
            attributes: Attributes {
                body: 3,      // +2
                agility: 3,   // +2
                reaction: 3,  // +2
                strength: 2,  // +1
                willpower: 2, // +1
                logic: 2,     // +1
                intuition: 3, // +2
                charisma: 2,  // +1
                // Total: 12 (≤ 14 from Priority D)
                edge: 2,
                essence: 600,
                magic: None,
                resonance: None,
            },
            skills: vec![
                make_skill("Pistols", "AGI", 4),
                make_skill("Dodge", "REA", 3),
            ],
            // 7 ≤ 28 (Priority C)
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
            knowledge_skills: vec![],
            priority_selection: Some(PrioritySelection {
                metatype: PriorityLevel::D,
                attributes: PriorityLevel::B,
                magic_or_resonance: PriorityLevel::E,
                skills: PriorityLevel::C,
                resources: PriorityLevel::A,
            }),
            magic_tradition: None,
            tradition_name: None,
            creation_points_spent: 0,
            nuyen_spent: 5_000,
        }
    }

    fn make_base_character() -> CharacterBase {
        CharacterBase {
            id: "test".to_string(),
            campaign_id: "test".to_string(),
            name: "Test".to_string(),
            edition: Edition::SR5,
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
            knowledge_skills: vec![],
            tradition_name: None,
            notes: String::new(),
            priority_selection: None,
            magic_tradition: None,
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
            source: "SR5".to_string(),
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
            source: "SR5".to_string(),
            page: "1".to_string(),
            improvements: vec![],
        }
    }

    #[test]
    fn effective_armor_sr5_stacking() {
        let rules = rules();
        // Single piece: full value
        assert_eq!(rules.effective_armor(&[12]), 12);
        // Two pieces: highest + floor(second / 2)
        assert_eq!(rules.effective_armor(&[12, 9]), 12 + 4); // 9/2 = 4.5 → 4
        // Three pieces: highest + floor(second/2) + floor(third/2)
        assert_eq!(rules.effective_armor(&[12, 9, 6]), 12 + 4 + 3);
        // Empty: 0
        assert_eq!(rules.effective_armor(&[]), 0);
    }

    #[test]
    fn initiation_karma_cost_is_10_plus_grade_times_3() {
        let rules = rules();
        assert_eq!(rules.initiation_karma_cost(1), 13); // 10 + 1×3
        assert_eq!(rules.initiation_karma_cost(2), 16); // 10 + 2×3
        assert_eq!(rules.initiation_karma_cost(5), 25); // 10 + 5×3
    }

    #[test]
    fn submersion_karma_cost_is_10_plus_grade_times_3() {
        let rules = rules();
        assert_eq!(rules.submersion_karma_cost(1), 13);
        assert_eq!(rules.submersion_karma_cost(3), 19);
    }
}
