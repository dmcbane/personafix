use crate::model::rule_table::Rule;
use crate::model::said::{Said, decimal, k, name, word};
use crate::model::{
    attributes::{Attributes, Metatype, PriorityGrant, RacialLimits},
    belongings::Belongings,
    build::{Budget, BuildMethod, BuildSettings},
    character::{CharacterBase, CharacterDraft, ComputedCharacter},
    edition::Edition,
    improvements::Improvement,
    magic::MagicTradition,
    priority::PriorityLevel,
    validation::{ValidationError, ValidationSeverity},
};
use crate::say;

use crate::engine::{
    availability, books, critter,
    effects::{Effect, EffectKind, total},
    feeding, fit,
    learning::{self, Trait},
    magic, natural_magic,
    people::contacts,
    qualities, resolver,
    resonance::{self, SpecialLoss},
    sheet, spell_limits, stacker, two_forms,
};

use super::{
    critters, life_modules,
    sr5_karma::{self, Accounts, is_point_buy, special_after_loss, special_start},
    sr5_priority,
    traits::CharacterRules,
};

/// SR5 rules implementation using the Priority system.
pub struct SR5Rules;

impl SR5Rules {
    /// Skills that came free must be what the magic priority gives.
    fn validate_free_skills(
        &self,
        draft: &CharacterDraft,
        level: PriorityLevel,
        error: &mut dyn FnMut(&str, Said),
    ) {
        let group = sr5_priority::free_groups_of(level, draft);
        let free_groups = draft.skill_groups.iter().filter(|g| g.free > 0);
        if group.is_some() && free_groups.clone().count() > 1 {
            error(
                "skill_groups",
                say!("Only one skill group comes free with the magic priority"),
            );
        }
        for own in free_groups {
            let most = group.as_ref();
            let most = most.filter(|(names, _)| names.contains(&own.name));
            let rating = most.map_or(0, |(_, rating)| *rating);
            if own.free > rating || own.free > own.rating {
                error(
                    "skill_groups",
                    say!(
                        "{name} is free up to rating {rating}, not {free}",
                        name = name("skills/skillgroups", &own.name),
                        rating,
                        free = &own.free
                    ),
                );
            }
        }
        let (count, rating) = sr5_priority::free_skills_of(level, draft);
        let free = draft.skills.iter().filter(|s| s.free > 0);
        if free.clone().count() > count {
            error(
                "skills",
                say!(
                    "The magic priority gives {count} free skills, not {chosen}",
                    count,
                    chosen = free.clone().count()
                ),
            );
        }
        let named = sr5_priority::free_skill_names(level, draft);
        for skill in free {
            let fits = named.is_none_or(|names| names.contains(&skill.name));
            let rating = if fits { rating } else { 0 };
            if skill.free <= rating && skill.free <= skill.rating {
                continue;
            }
            error(
                &format!("skills.{}", skill.name),
                say!(
                    "{name} is free up to rating {rating}, not {free}",
                    name = name("skills/skills", &skill.name),
                    rating,
                    free = &skill.free
                ),
            );
        }
    }

    fn validate_magic(
        &self,
        draft: &CharacterDraft,
        build: &BuildSettings,
        error: &mut dyn FnMut(&str, Said),
    ) {
        // Each grade of initiation or submersion makes room for one more.
        let grades = match draft.magic_tradition {
            Some(MagicTradition::Technomancer) => &draft.purchases.submersions,
            _ => &draft.purchases.initiations,
        };
        let maximum = 6 + grades.len() as u8;
        let priority = draft.priority_selection.as_ref();
        let priority = priority.filter(|_| !is_point_buy(build));
        let level = priority.map(|p| p.magic_or_resonance);
        let rating = draft.attributes.magic.or(draft.attributes.resonance);
        let base = draft.as_base();
        let natural = natural_magic::of(&base);
        let Some(tradition) = draft.magic_tradition else {
            if let Some(problem) = natural_magic::rating_problem(&base) {
                error("attributes.magic", problem);
            }
            let critter = draft
                .racial_limits
                .as_ref()
                .and_then(|l| l.critter.as_ref());
            if draft.attributes.magic.is_some() && natural.is_none() && critter.is_none() {
                error(
                    "attributes.magic",
                    say!("Nothing about the character gives it Magic"),
                );
            }
            // A.I.s get Depth for it.
            if draft.attributes.depth.is_none() && level.is_some_and(|l| l != PriorityLevel::E) {
                error(
                    "magic_tradition",
                    say!(
                        "Awakened tradition must be chosen (Magician, Adept, Mystic Adept, or Technomancer)"
                    ),
                );
                if rating.is_none() {
                    error(
                        "attributes.magic",
                        say!("Magic or resonance attribute is required"),
                    );
                }
            }
            return;
        };
        if tradition == MagicTradition::Technomancer && natural.is_some() {
            error(
                "magic_tradition",
                say!("A character with natural Magic can't have Resonance"),
            );
        }
        if tradition == MagicTradition::Apprentice && !spell_limits::kind_chosen(&base) {
            error(
                "qualities",
                say!("An apprentice has to choose a kind of spell and a kind of spirit"),
            );
        }
        if level == Some(PriorityLevel::E) {
            return;
        }
        let Some(starting) = special_start(&base, build) else {
            error(
                "magic_tradition",
                say!(
                    "{tradition} is not available at priority {level}",
                    tradition = word(format!("{tradition:?}")),
                    level = format!("{level:?}")
                ),
            );
            return;
        };
        match rating {
            None => error(
                "attributes.magic",
                say!(
                    "Magic or resonance attribute is required (starting {starting})",
                    starting
                ),
            ),
            Some(v) if v > maximum => error(
                "attributes.magic",
                say!(
                    "Magic/resonance rating {value} exceeds maximum {maximum}",
                    value = v,
                    maximum
                ),
            ),
            Some(v) if v < starting => error(
                "attributes.magic",
                say!(
                    "Magic/resonance rating {value} is below its free starting {starting}",
                    value = v,
                    starting
                ),
            ),
            Some(_) => {}
        }
    }
}

fn build_of(draft: &CharacterDraft) -> BuildSettings {
    draft
        .build
        .clone()
        .unwrap_or_else(|| BuildSettings::standard(Edition::SR5))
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

/// The draft's accounts, with the metatype's limits and what its priority gives. Both grants are
/// None in a karma build.
struct Creation {
    build: BuildSettings,
    accounts: Accounts,
    grant: Option<PriorityGrant>,
}

fn creation(draft: &CharacterDraft, limits: &RacialLimits) -> Creation {
    let build = build_of(draft);
    let priority = draft.priority_selection.as_ref();
    let grant = priority
        .filter(|_| !is_point_buy(&build))
        .and_then(|p| metatype_grant(limits, p.metatype));
    let metatype_karma = match &grant {
        Some(grant) => grant.karma,
        None if is_point_buy(&build) => {
            limits
                .cost
                .saturating_mul(draft.rules().get(Rule::MetatypePrice))
                / 100
        }
        None => 0,
    };
    let left = draft.essence();
    let losses = match draft.rules().on(Rule::LossLowersMaximum) {
        true => SpecialLoss::default(),
        false => SpecialLoss {
            magic: left.magic_loss,
            resonance: left.resonance_loss,
        },
    };
    let accounts = sr5_karma::accounts(draft, limits, &build, losses, metatype_karma);
    Creation {
        build,
        accounts,
        grant,
    }
}

impl CharacterRules for SR5Rules {
    fn creation_method(&self) -> &str {
        "Priority"
    }

    fn karma_cost_skill(&self, from: u8, to: u8) -> u32 {
        let active = Trait::Active("");
        learning::cost(active, from.into(), to.into(), &[], Edition::SR5, true) as u32
    }

    fn karma_cost_attribute(&self, from: u8, to: u8) -> u32 {
        let any = Trait::Attribute("");
        learning::cost(any, from.into(), to.into(), &[], Edition::SR5, true) as u32
    }

    fn budget(&self, draft: &CharacterDraft) -> Vec<Budget> {
        if critters::is_one(draft) {
            return vec![];
        }
        let limits = draft
            .racial_limits
            .clone()
            .or_else(|| self.racial_limits(&draft.metatype));
        let Some(limits) = limits else {
            return vec![];
        };
        let Creation {
            build,
            accounts,
            grant,
        } = creation(draft, &limits);
        let mut lines = vec![Budget::new(
            "karma",
            k("Karma"),
            accounts.karma_spent(),
            build.points,
        )];
        // Knowledge beyond its own points is paid with skill points, where there are any.
        let extra_knowledge = (accounts.knowledge_points - accounts.knowledge_pool).max(0);
        if is_point_buy(&build) {
            if build.method == BuildMethod::LifeModules {
                let spent = accounts.karma_on("life_modules");
                lines.push(Budget::part("life_modules", k("Modules"), spent));
            }
            for (key, label) in [
                ("attributes", k("Attr")),
                ("skills", k("Skills")),
                ("skill_groups", k("Groups")),
                ("spells", k("Spells")),
                ("complex_forms", k("Forms")),
            ] {
                lines.push(Budget::part(key, label, accounts.karma_on(key)));
            }
        } else if let Some(priority) = &draft.priority_selection {
            let (skills, groups) = sr5_priority::skill_points(priority.skills);
            lines.extend([
                Budget::new(
                    "attributes",
                    k("Attr"),
                    accounts.attribute_points,
                    // A.I.s have only half the attributes.
                    sr5_priority::attribute_points(priority.attributes)
                        / if limits.depth.is_some() { 2 } else { 1 },
                ),
                Budget::new(
                    "special",
                    k("Special"),
                    accounts.special_points,
                    grant.map_or(0, |g| g.special_points),
                ),
                Budget::new(
                    "skills",
                    k("Skills"),
                    accounts.skill_points + extra_knowledge,
                    skills,
                ),
                Budget::new("skill_groups", k("Groups"), accounts.group_points, groups),
            ]);
            let (count, _) = sr5_priority::free_skills_of(priority.magic_or_resonance, draft);
            let group = sr5_priority::free_groups_of(priority.magic_or_resonance, draft);
            if group.is_some() {
                let used = draft.skill_groups.iter().filter(|g| g.free > 0).count();
                lines.push(Budget::new("free_groups", k("Free groups"), used as i64, 1));
            }
            if count > 0 {
                let used = draft.skills.iter().filter(|s| s.free > 0).count();
                let line = Budget::new("free_skills", k("Free skills"), used as i64, count as i64);
                lines.push(line);
            }
        } else {
            return vec![];
        }
        let knowledge = Budget::new(
            "knowledge",
            k("Knowledge"),
            accounts.knowledge_points,
            accounts.knowledge_pool,
        );
        lines.extend([
            if is_point_buy(&build) {
                knowledge
            } else {
                knowledge.soft()
            },
            Budget::new(
                "qualities.positive",
                k("Qual +"),
                accounts.positive_qualities,
                draft.rules().get(Rule::QualityLimit),
            ),
            Budget::new(
                "qualities.negative",
                k("Qual −"),
                accounts.negative_qualities,
                draft.rules().get(Rule::QualityLimit),
            ),
            Budget::new(
                "contacts",
                k("Contacts"),
                accounts.contact_points,
                accounts.contact_pool,
            )
            .soft(),
            Budget::new("resources", "¥", draft.gear_cost(), accounts.nuyen),
        ]);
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
        let Creation {
            build,
            accounts,
            grant,
        } = creation(draft, &limits);
        let point_buy = is_point_buy(&build);
        let priority = draft.priority_selection.as_ref().filter(|_| !point_buy);
        if priority.is_none() && !point_buy {
            errors.push(ValidationError {
                severity: ValidationSeverity::Error,
                field: "priority_selection".to_string(),
                message: say!("Priority selection is required for SR5 character creation"),
            });
            return errors;
        }

        validate_attribute_bounds(&mut errors, &draft.attributes, &limits);
        let animal = two_forms::as_animal(&draft.as_base());
        let animal = animal.and_then(|a| Some((a.attributes, a.racial_limits?)));
        if let Some((attributes, limits)) = &animal {
            let mut wrong = vec![];
            validate_attribute_bounds(&mut wrong, attributes, limits);
            // They have the same Edge.
            wrong.retain(|e| e.field != "attributes.edge");
            errors.extend(wrong.into_iter().map(|e| ValidationError {
                message: say!("Animal form: {problem}", problem = &e.message),
                ..e
            }));
        }

        if build.method == BuildMethod::LifeModules {
            // They were applied when chosen; this only finds what didn't fit.
            let lost = life_modules::apply(&mut draft.clone(), &limits);
            let notes = draft.purchases.life_modules.iter().flat_map(|m| {
                let note = |n: &String| {
                    say!(
                        "{name}: {note}",
                        name = name("lifemodules/modules", &m.name),
                        note = n
                    )
                };
                m.notes.iter().map(note)
            });
            errors.extend(
                lost.into_iter()
                    .chain(notes)
                    .map(|message| ValidationError {
                        severity: ValidationSeverity::Warning,
                        field: "life_modules".to_string(),
                        message,
                    }),
            );
        }

        let mut error = |field: &str, message: Said| {
            errors.push(ValidationError {
                severity: ValidationSeverity::Error,
                field: field.to_string(),
                message,
            });
        };
        if let Some(priority) = priority {
            for message in sr5_priority::validate_priority_selection(priority, &build) {
                error("priority_selection", message);
            }
            if grant.is_none() {
                let race = match limits.metavariant.as_deref() {
                    Some(variant) => name("metatypes/metavariants", variant),
                    None => name("metatypes/metatypes", draft.metatype.name()),
                };
                error(
                    "priority_selection",
                    say!(
                        "{name} is not available at metatype priority {level}",
                        name = race,
                        level = format!("{:?}", priority.metatype)
                    ),
                );
            }
            self.validate_free_skills(draft, priority.magic_or_resonance, &mut error);
        }
        let spent = accounts.karma_spent();
        if spent > build.points {
            error(
                "karma",
                say!(
                    "Karma spent ({spent}) exceeds the {points} available",
                    spent,
                    points = &build.points
                ),
            );
        }
        let gear = draft.gear_account();
        let rules = draft.rules();
        let most = rules.get(Rule::MostForNuyen);
        let max_nuyen_karma = most.saturating_add(gear.nuyen_maximum).max(0);
        for problem in gear.problems {
            error("nuyen", say!("No price for {problem}", problem));
        }
        for problem in fit::problems(&draft.items, draft.rules()) {
            error("items", problem);
        }
        for problem in availability::problems(draft) {
            error("availability", problem);
        }
        let karma = draft.purchases.nuyen_points.unwrap_or(0);
        if karma > max_nuyen_karma {
            error(
                "resources",
                say!(
                    "At most {most} karma can be turned into nuyen, not {karma}",
                    most = max_nuyen_karma,
                    karma
                ),
            );
        }

        let unlimited_negative =
            rules.on(Rule::UnlimitedNegative) || rules.on(Rule::NothingBeyondLimit);
        for line in self.budget(draft).iter().filter(|l| l.is_over() && !l.soft) {
            let available = line.available.unwrap_or(0);
            let (field, what) = match line.key.as_str() {
                "qualities.positive" if rules.on(Rule::UnlimitedPositive) => continue,
                "qualities.negative" if unlimited_negative => continue,
                "attributes" => ("attributes", k("Attribute points")),
                "special" if grant.is_some() => {
                    ("special_attribute_pool", k("Special attribute points"))
                }
                "skills" => ("skills", k("Skill points")),
                "skill_groups" => ("skill_groups", k("Skill group points")),
                "knowledge" => ("skills.knowledge", k("Knowledge points")),
                "qualities.positive" => ("qualities.positive", k("Karma for positive qualities")),
                "qualities.negative" => ("qualities.negative", k("Karma from negative qualities")),
                "resources" => ("resources", k("Nuyen")),
                // Reported above.
                _ => continue,
            };
            error(
                field,
                say!(
                    "{what} spent ({spent}) exceed {available}",
                    what = word(what),
                    spent = &line.spent,
                    available
                ),
            );
        }

        for message in critter::creation_problems(draft) {
            error("critter", message);
        }
        for (field, problem) in learning::creation_problems(draft) {
            error(field, problem);
        }
        let effects = learning::effects_of(draft);
        for skill in &draft.skills {
            let max =
                learning::most_at_creation(&effects, &skill.name, rules.get(Rule::SkillAtCreation));
            let field = format!("skills.{}", skill.name);
            if skill.rating > max {
                error(
                    &field,
                    say!(
                        "Skill {name} rating {rating} exceeds creation maximum of {max}",
                        name = name("skills/skills", &skill.name),
                        rating = &skill.rating,
                        max
                    ),
                );
            }
            if skill.specializations.iter().filter(|s| !s.free).count() > 1 {
                error(
                    &field,
                    say!(
                        "{name} can have one specialization at creation",
                        name = name("skills/skills", &skill.name)
                    ),
                );
            }
        }

        let usual = rules.get(Rule::KnowledgeAtCreation);
        for skill in draft.knowledge_skills.iter().filter(|s| !s.native) {
            let max = learning::most_at_creation(&effects, &skill.name, usual);
            if skill.rating > max {
                error(
                    "skills.knowledge",
                    say!(
                        "{name} {rating} can't start above {max}",
                        name = name("skills/skills", &skill.name),
                        rating = &skill.rating,
                        max
                    ),
                );
            }
        }
        let most = rules.get(Rule::GroupAtCreation);
        for group in &draft.skill_groups {
            if i32::from(group.rating) > most {
                error(
                    "skill_groups",
                    say!(
                        "Skill group {name} can't start above {most}",
                        name = name("skills/skillgroups", &group.name),
                        most
                    ),
                );
            }
        }

        // A shapeshifter is made as the animal (Run Faster p. 102).
        let (a, limits_at) = match &animal {
            Some((attributes, limits)) => (attributes, limits),
            None => (&draft.attributes, &limits),
        };
        let at_maximum = [
            (a.body, limits_at.body),
            (a.agility, limits_at.agility),
            (a.reaction, limits_at.reaction),
            (a.strength, limits_at.strength),
            (a.willpower, limits_at.willpower),
            (a.logic, limits_at.logic),
            (a.intuition, limits_at.intuition),
            (a.charisma, limits_at.charisma),
        ];
        let at_maximum = at_maximum
            .iter()
            .filter(|(v, (_, max))| *max > 0 && v >= max);
        let at_maximum = at_maximum.count();
        let most = rules.get(Rule::AttributesAtMaximum);
        if at_maximum as i32 > most {
            let most = match most {
                1 => say!("Only one attribute"),
                most => say!("At most {most} attributes", most),
            };
            error(
                "attributes",
                say!(
                    "{most} can be at the maximum, not {at_maximum}",
                    most,
                    at_maximum
                ),
            );
        }

        self.validate_magic(draft, &build, &mut error);
        if limits.depth.is_some() {
            let given = priority.filter(|_| !point_buy);
            let start = given.map_or(1, |p| sr5_priority::starting_depth(p.magic_or_resonance));
            if draft.attributes.depth.is_none_or(|depth| depth < start) {
                error("attributes.depth", say!("Depth starts at {start}", start));
            }
        }
        let now = self.apply_improvements(&draft.as_base(), &[]);
        let problems = magic::problems(&now).into_iter();
        let problems = problems.chain(magic::too_strong(&now, true));
        for (field, message) in problems.chain(resonance::problems(&now, true)) {
            error(field, message);
        }

        let grades = &draft.purchases;
        let grades = grades.initiations.iter().chain(&grades.submersions);
        if grades.count() > 0 && !rules.on(Rule::InitiationAtCreation) {
            error(
                "initiation",
                say!("Initiation and submersion wait until play"),
            );
        }

        let essence = draft.essence().essence;
        if essence.0 <= 0 {
            error(
                "augmentations",
                say!(
                    "Essence is {essence}; it must stay above 0",
                    essence = decimal(essence.as_f64(), 2)
                ),
            );
        }
        if let Some(problem) = qualities::special_modifications(&now.base) {
            error("items", problem);
        }
        if let Some(limit) = qualities::metagenic_limit(&draft.qualities, &now.effects) {
            let (positive, negative) = (accounts.metagenic_positive, accounts.metagenic_negative);
            if positive.max(negative) > limit {
                error(
                    "qualities.metagenic",
                    say!(
                        "Metagenic qualities ({positive} and {negative}) go up to {limit} each",
                        positive,
                        negative,
                        limit
                    ),
                );
            }
            // One point more is allowed, and paid for.
            if !(0..=1).contains(&(positive - negative)) {
                error(
                    "qualities.metagenic",
                    say!(
                        "Metagenic qualities must balance: {positive} against {negative}",
                        positive,
                        negative
                    ),
                );
            }
        }

        if accounts.contact_points > accounts.contact_pool {
            let overflow = accounts.contact_points - accounts.contact_pool;
            errors.push(ValidationError {
                severity: ValidationSeverity::Warning,
                field: "contacts".to_string(),
                message: say!("Contact points ({contact_points}) exceed free pool ({contact_pool}); {overflow} point(s) cost {karma} karma each", contact_points = &accounts.contact_points, contact_pool = &accounts.contact_pool, overflow, karma = draft.rules().get(Rule::ContactKarma)),
            });
        }
        let friends = draft
            .qualities
            .iter()
            .any(|q| q.name == contacts::HIGH_PLACES);
        let effects = learning::effects_of(draft);
        for contact in contacts::too_dear(&draft.contacts, &effects, friends) {
            errors.push(ValidationError {
                severity: ValidationSeverity::Error,
                field: "contacts".to_string(),
                message: say!(
                    "{name} costs {points} points; a contact can cost {most}",
                    name = &contact.name,
                    points = contacts::points(contact, &effects),
                    most = contacts::MOST_POINTS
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
        let base = &*natural_magic::filled(base);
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
        let build = base.build.clone();
        let build = build.unwrap_or_else(|| BuildSettings::standard(Edition::SR5));
        let start = special_start(base, &build);
        let grades = &base.purchases;
        for (special, code, loss, grades) in [
            (
                &mut attributes.magic,
                "MAG",
                left.magic_loss,
                grades.initiations.len(),
            ),
            (
                &mut attributes.resonance,
                "RES",
                left.resonance_loss,
                grades.submersions.len(),
            ),
        ] {
            let mine = sheet.effects.iter().filter(|e| e.name == code);
            let more: Vec<Effect> = mine.cloned().collect();
            let more = total(&more, EffectKind::Attribute, Edition::SR5) as i32;
            let shut = match code {
                "MAG" => base.purchases.fed.shut,
                _ => 0,
            };
            *special = special.map(|v| {
                // Without a starting value the whole rating is at risk.
                let usual = || special_after_loss(v, start.unwrap_or(v), loss);
                let left = base.rules().after_loss(v, grades, loss, usual);
                (i32::from(left.saturating_sub(shut)) + more).clamp(0, 255) as u8
            });
        }

        let bonus = |kind: EffectKind| sheet.total(kind, Edition::SR5);
        let boxes =
            |base: u8, kind: EffectKind| (i32::from(base) + bonus(kind)).clamp(0, 255) as u8;
        let physical = self.physical_condition_monitor(attributes.body);
        let stun = self.stun_condition_monitor(attributes.willpower);
        let initiative = self.initiative_score(attributes.reaction, attributes.intuition)
            + bonus(EffectKind::Initiative);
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

        let as_animal = two_forms::as_animal(base)
            .map(|animal| Box::new(self.apply_improvements(&animal, improvements)));
        let animal = as_animal.as_deref().and_then(two_forms::summary);

        ComputedCharacter {
            animal,
            as_animal,
            people: Default::default(),
            physical_condition_monitor: boxes(physical, EffectKind::PhysicalMonitor),
            stun_condition_monitor: boxes(stun, EffectKind::StunMonitor),
            initiative,
            initiative_dice: base.rules().initiative_dice(dice),
            effective_armor: armor.max(0) as u32,
            impact_armor: None,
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
        let edition = Edition::SR5;
        let limits = match metatype {
            Metatype::Human => RacialLimits {
                most_initiative: None,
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
                priority: sr5_priority::core_metatype_grants(metatype),
                bonus: None,
                critter: None,
                depth: None,
            },
            Metatype::Elf => RacialLimits {
                most_initiative: None,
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
                cost: 40,
                priority: sr5_priority::core_metatype_grants(metatype),
                bonus: None,
                critter: None,
                depth: None,
            },
            Metatype::Dwarf => RacialLimits {
                most_initiative: None,
                animal: None,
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
                bonus: None,
                critter: None,
                depth: None,
            },
            Metatype::Ork => RacialLimits {
                most_initiative: None,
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
                cost: 50,
                priority: sr5_priority::core_metatype_grants(metatype),
                bonus: None,
                critter: None,
                depth: None,
            },
            Metatype::Troll => RacialLimits {
                most_initiative: None,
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
                cost: 90,
                priority: sr5_priority::core_metatype_grants(metatype),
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
    // An A.I. has no more Edge than Depth.
    let edge = (limits.edge.0, attrs.depth.unwrap_or(limits.edge.1));
    let checks = [
        ("body", attrs.body, limits.body),
        ("agility", attrs.agility, limits.agility),
        ("reaction", attrs.reaction, limits.reaction),
        ("strength", attrs.strength, limits.strength),
        ("willpower", attrs.willpower, limits.willpower),
        ("logic", attrs.logic, limits.logic),
        ("intuition", attrs.intuition, limits.intuition),
        ("charisma", attrs.charisma, limits.charisma),
        ("edge", attrs.edge, edge),
    ];
    let depth = (attrs.depth.zip(limits.depth)).map(|(value, range)| ("depth", value, range));

    for (name, value, (min, max)) in checks.into_iter().chain(depth) {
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
        magic::MagicTradition,
        priority::{PriorityLevel, PrioritySelection},
        qualities::{Quality, QualityType},
        skills::Skill,
    };
    use crate::model::{
        build::BuildMethod,
        magic::AdeptPower,
        skills::{SkillGroup, Specialization},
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
        draft.nuyen_spent = 27_000; // 1,000¥ more than 10 karma can add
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
        draft.nuyen_spent = 7_001; // paid with 1 karma
        assert_eq!(line(&draft, "resources").available, Some(9_000));
        draft.nuyen_spent = 27_001;
        assert_eq!(priority_fields(&draft), ["resources"]);
    }

    fn karma_on(draft: &CharacterDraft, key: &str) -> i32 {
        let limits = rules().racial_limits(&draft.metatype).unwrap();
        creation(draft, &limits).accounts.karma_on(key)
    }

    #[test]
    fn karma_goes_on_top_of_points() {
        let mut draft = make_legal_human_draft();
        let points = |draft: &CharacterDraft, key: &str| {
            let lines = rules().budget(draft);
            lines.into_iter().find(|b| b.key == key).unwrap().spent
        };
        let before = points(&draft, "attributes");
        draft.attributes.body = 5;
        draft.purchases.attribute_karma = [("body".to_string(), 2)].into();
        assert_eq!(points(&draft, "attributes"), before); // 3 by points, as before
        assert_eq!(karma_on(&draft, "attributes"), 5 * 4 + 5 * 5);

        draft.skills = vec![Skill {
            karma: 1,
            specializations: vec![Specialization {
                name: "Revolvers".to_string(),
                bonus: 2,
                karma: true,
                free: false,
            }],
            ..make_skill("Pistols", "AGI", 4)
        }];
        assert_eq!(points(&draft, "skills"), 3);
        assert_eq!(karma_on(&draft, "skills"), 2 * 4 + 7);

        // Raised further than its group.
        draft.skill_groups = vec![SkillGroup {
            name: "Firearms".to_string(),
            skills: vec!["Pistols".to_string(), "Longarms".to_string()],
            rating: 3,
            karma: 1,
            ..Default::default()
        }];
        assert_eq!(points(&draft, "skills"), 0);
        assert_eq!(points(&draft, "skill_groups"), 2);
        assert_eq!(karma_on(&draft, "skill_groups"), 5 * 3);
        assert_eq!(karma_on(&draft, "skills"), 2 * 4 + 7);
    }

    #[test]
    fn free_priority_skills_cost_nothing_and_are_limited() {
        let mut draft = make_legal_human_draft();
        draft
            .priority_selection
            .as_mut()
            .unwrap()
            .magic_or_resonance = PriorityLevel::B;
        draft.magic_tradition = Some(MagicTradition::Magician);
        let free = |name: &str, free: u8| Skill {
            free,
            ..make_skill(name, "MAG", 4)
        };
        draft.skills = vec![free("Spellcasting", 4), free("Summoning", 4)];
        let spent = |draft: &CharacterDraft| {
            let lines = rules().budget(draft);
            lines.into_iter().find(|b| b.key == "skills").unwrap().spent
        };
        assert_eq!(spent(&draft), 0);
        assert!(!priority_fields(&draft).contains(&"skills".to_string()));
        draft.skills.push(free("Binding", 4));
        assert!(priority_fields(&draft).contains(&"skills".to_string()));
    }

    #[test]
    fn a_karma_build_pays_karma_for_everything() {
        let mut draft = make_legal_human_draft();
        draft.priority_selection = None;
        draft.build = Some(BuildSettings {
            method: BuildMethod::Karma,
            points: 800,
            max_nuyen_karma: 235,
            ..BuildSettings::standard(Edition::SR5)
        });
        draft.attributes = Attributes {
            body: 3,
            agility: 1,
            reaction: 1,
            strength: 1,
            willpower: 1,
            logic: 1,
            intuition: 1,
            charisma: 1,
            edge: 3,
            essence: 600,
            magic: Some(3),
            resonance: None,
            depth: None,
        };
        draft.magic_tradition = Some(MagicTradition::MysticAdept);
        assert_eq!(
            karma_on(&draft, "attributes"),
            5 * (2 + 3) + 5 * 3 + 5 * (2 + 3)
        );
        draft.skills = vec![make_skill("Pistols", "AGI", 3)];
        draft.skill_groups = vec![];
        assert_eq!(karma_on(&draft, "skills"), 2 * (1 + 2 + 3));
        draft.nuyen_spent = 9_000;
        assert_eq!(karma_on(&draft, "nuyen"), 5);
        assert!(!priority_fields(&draft).contains(&"priority_selection".to_string()));
        // Powers are bought with power points, 5 karma each.
        draft.adept_powers = vec![AdeptPower {
            name: "Improved Reflexes".to_string(),
            cost: 100,
            rating: 1,
            extra_cost: 50,
            ..Default::default()
        }];
        assert_eq!(karma_on(&draft, "power_points"), 10);
        draft.build.as_mut().unwrap().points = 60;
        assert!(priority_fields(&draft).contains(&"karma".to_string()));
    }

    #[test]
    fn karma_bought_magic_survives_essence_loss() {
        // Resonance 3 by priority and 1 by karma, with 5 points of Essence gone.
        assert_eq!(special_after_loss(4, 3, 5), 1);
        assert_eq!(special_after_loss(4, 4, 1), 3);
    }

    #[test]
    fn changelings_balance_their_mutations() {
        let mutation = |name: &str, kind, cost| Quality {
            metagenic: true,
            ..make_quality(name, kind, cost)
        };
        let mut draft = make_legal_human_draft();
        let fields = |draft: &CharacterDraft| {
            let all = priority_fields(draft);
            all.iter().filter(|f| *f == "qualities.metagenic").count()
        };
        draft.qualities = vec![
            make_quality("Changeling (Class I SURGE)", QualityType::Positive, 10),
            mutation("Third Arm", QualityType::Positive, 10),
        ];
        assert_eq!(fields(&draft), 1);
        draft
            .qualities
            .push(mutation("Scales", QualityType::Negative, 9));
        assert_eq!(fields(&draft), 0);
        draft.qualities[1].cost = 31;
        draft.qualities[2].cost = 31;
        assert_eq!(fields(&draft), 1); // balanced, but over 30
    }

    #[test]
    fn essence_must_stay_above_zero() {
        let mut draft = make_legal_human_draft();
        draft.augmentations = vec![make_aug("Everything", 600, AugmentationGrade::Standard)];
        assert!(priority_fields(&draft).contains(&"augmentations".to_string()));
    }

    #[test]
    fn qualities_change_what_augmentations_cost() {
        let mut ware = make_aug("Arm", 100, AugmentationGrade::Used);
        let named = |name: &str| make_quality(name, QualityType::Positive, 5);
        let essence = |ware: &Augmentation, name: &str| {
            let mut draft = make_legal_human_draft();
            draft.augmentations = vec![ware.clone()];
            draft.qualities = vec![named(name)];
            600 - draft.essence().essence.0
        };
        assert_eq!(essence(&ware, "Other"), 125);
        assert_eq!(essence(&ware, "Biocompatibility (Cyberware)"), 115);
        assert_eq!(essence(&ware, "Biocompatibility (Bioware)"), 125);
        assert_eq!(essence(&ware, "Sensitive System"), 250);
        ware.augmentation_type = AugmentationType::Bioware;
        assert_eq!(essence(&ware, "Prototype Transhuman"), 25);
        ware.prototype = Some(false);
        assert_eq!(essence(&ware, "Prototype Transhuman"), 125);
        ware.prototype = None;
        ware.ungraded = true;
        assert_eq!(essence(&ware, "Prototype Transhuman"), 100);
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
        let over = rules().budget(&draft);
        let over = over.iter().filter(|b| b.is_over() && !b.soft).count();
        let maximum = |f: &String| f.starts_with("attributes.");
        let fields = priority_fields(&draft);
        assert_eq!(fields.iter().filter(|f| !maximum(f)).count(), over + 1); // two at maximum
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
    fn an_ai_gets_depth_for_its_magic_priority() {
        let mut draft = make_legal_human_draft();
        let mut limits = rules().racial_limits(&Metatype::Human).unwrap();
        for range in [
            &mut limits.body,
            &mut limits.agility,
            &mut limits.reaction,
            &mut limits.strength,
        ] {
            *range = (0, 0);
        }
        limits.depth = Some((1, 6));
        draft.racial_limits = Some(limits);
        let a = &mut draft.attributes;
        (a.body, a.agility, a.reaction, a.strength) = (0, 0, 0, 0);
        (a.willpower, a.logic, a.intuition, a.charisma) = (3, 3, 3, 3);
        (a.edge, a.magic, a.depth) = (2, None, Some(4));
        let selection = draft.priority_selection.as_mut().unwrap();
        let level = selection.attributes;
        let old = std::mem::replace(&mut selection.magic_or_resonance, PriorityLevel::B);
        if selection.metatype == PriorityLevel::B {
            selection.metatype = old;
        } else if selection.skills == PriorityLevel::B {
            selection.skills = old;
        } else {
            selection.resources = old;
        }
        draft.magic_tradition = None;
        let line = |draft: &CharacterDraft, key: &str| {
            let lines = rules().budget(draft);
            let line = lines.into_iter().find(|b| b.key == key).unwrap();
            (line.spent, line.available)
        };
        let half = i64::from(sr5_priority::attribute_points(level) / 2);
        assert_eq!(line(&draft, "attributes"), (8, Some(half)));
        assert_eq!(line(&draft, "free_skills"), (0, Some(2)));
        let fields = priority_fields(&draft);
        let mine = |f: &&String| f.contains("depth") || f.contains("magic");
        assert_eq!(fields.iter().filter(mine).count(), 0, "{fields:?}");

        // Priority B gives 4, and two more are special points.
        let before = line(&draft, "special").0;
        draft.attributes.depth = Some(6);
        assert_eq!(line(&draft, "special").0, before + 2);
        draft.attributes.depth = Some(3);
        assert!(priority_fields(&draft).contains(&"attributes.depth".to_string()));
        // No more Edge than Depth.
        (draft.attributes.depth, draft.attributes.edge) = (Some(4), 5);
        assert!(priority_fields(&draft).contains(&"attributes.edge".to_string()));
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
        let before = rules().budget(&make_legal_human_draft())[0].spent;
        assert_eq!(rules().budget(&draft)[0].spent, before + 5);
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
                depth: None,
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
            items: vec![],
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
        let attr_spent = creation(&draft, &limits).accounts.attribute_points;
        assert_eq!(attr_spent, 21);

        // Validate skill points: 27 spent ≤ 28 (Priority C)
        let skill_spent = creation(&draft, &limits).accounts.skill_points;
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
            items: vec![],
            knowledge_skills: vec![],
            tradition_name: None,
            notes: String::new(),
            priority_selection: draft.priority_selection.clone(),
            magic_tradition: draft.magic_tradition,
            essence_hole: 0,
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
                depth: None,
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
            items: vec![],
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
            ungraded: false,
            prototype: None,
            grade_percent: None,
        }
    }

    #[test]
    fn only_the_best_armor_counts() {
        // Core p. 169
        let rules = rules();
        assert_eq!(rules.effective_armor(&[]), 0);
        assert_eq!(rules.effective_armor(&[12]), 12);
        assert_eq!(rules.effective_armor(&[9, 12, 6]), 12);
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
