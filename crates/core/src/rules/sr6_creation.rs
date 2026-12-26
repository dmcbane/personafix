//! Making an SR6 character with priorities. Page numbers are those of the core rulebook.
//!
//! Ratings in a draft are final. The levels bought with adjustment points and with karma are
//! recorded beside them; the rest was bought with attribute or skill points.

use crate::engine::availability;
use crate::engine::sr6::{
    ATTRIBUTES, EXPERT, LANGUAGE, SPECIAL, Traits, adjustable, attribute, skill_blocked,
};
use crate::engine::sr6_gear::{essence, fit};
use crate::engine::sr6_magic;
use crate::engine::sr6_matrix::{
    emerged::{ECHO, SPRITE},
    learning::check_form,
};
use crate::engine::sr6_traits;
use crate::model::{
    attributes::{PriorityGrant, RacialLimits},
    build::{Budget, BuildSettings},
    character::CharacterDraft,
    contacts::Contact,
    edition::Edition,
    magic::MagicTradition,
    qualities::Quality,
    skills::{KnowledgeSkill, Skill},
    sr6::Sr6Priorities,
    validation::{ValidationError, ValidationSeverity},
};

use super::sr5_priority::validate_priority_selection;

/// Highest rank a skill can start at (p. 65).
pub const MOST_AT_CREATION: i32 = 6;
pub const SPECIALIZATION: i32 = 5;
pub const EXPERTISE: i32 = 5;
pub const KNOWLEDGE: i32 = 3;
/// Complex forms for each point of Resonance (p. 189).
const FORMS_PER_POINT: i32 = 2;
/// Most qualities (p. 66).
const QUALITIES: usize = 6;
/// Most karma and nuyen taken into play (p. 66 and 68).
pub const KARMA_KEPT: i64 = 5;
pub const NUYEN_KEPT: i64 = 5_000;

/// Karma to go from one rating to another (p. 69).
pub fn levels(from: i32, to: i32) -> i32 {
    (from + 1..=to).map(|level| 5 * level).sum()
}

/// What a draft has used.
#[derive(Debug, Default, PartialEq)]
pub struct Accounts {
    pub attribute_points: i32,
    pub adjustment_points: i32,
    pub skill_points: i32,
    pub knowledge: i32,
    pub contact_points: i32,
    pub karma: i32,
}

struct Creation<'a> {
    draft: &'a CharacterDraft,
    limits: &'a RacialLimits,
    build: BuildSettings,
    table: Sr6Priorities,
    traits: Traits,
}

/// None: without the game data's tables there is nothing to check against.
fn creation(draft: &CharacterDraft) -> Option<Creation<'_>> {
    let build = draft.build.clone();
    let build = build.unwrap_or_else(|| BuildSettings::standard(Edition::SR6));
    Some(Creation {
        draft,
        limits: draft.racial_limits.as_ref()?,
        table: build.sr6.clone()?,
        build,
        traits: Traits::of(&draft.qualities),
    })
}

fn count(value: usize) -> i32 {
    value as i32
}

/// How much one thing cost: each language level is as much as another skill (p. 67).
fn knowledge_picks(k: &KnowledgeSkill) -> i32 {
    match k.category.as_str() {
        _ if k.native => 0,
        LANGUAGE => i32::from(k.rating.max(1)),
        _ => 1,
    }
}

fn skill_points(s: &Skill) -> i32 {
    let specializations = s.specializations.iter().filter(|s| !s.karma).count();
    i32::from(s.rating) - i32::from(s.karma) + count(specializations)
}

fn skill_karma(s: &Skill) -> i32 {
    let rating = i32::from(s.rating);
    let specializations = s.specializations.iter().filter(|s| s.karma).count();
    levels(rating - i32::from(s.karma), rating) + SPECIALIZATION * count(specializations)
}

fn at_highest(allowed: usize, what: &str, names: &str) -> String {
    match allowed {
        0 => format!("No {what} can start at its highest: {names}"),
        1 => format!("Only one {what} can start at its highest, not {names}"),
        _ => format!("Only {allowed} of these can start at their highest: {names}"),
    }
}

impl Creation<'_> {
    fn grant(&self) -> Option<PriorityGrant> {
        let level = self.draft.priority_selection.as_ref()?.metatype;
        let mut all = self.limits.priority.iter();
        all.find(|g| g.level == level).copied()
    }

    /// Where an attribute starts: at the metatype's lowest, or at what the talent gives.
    fn start(&self, field: &str) -> i32 {
        let talent = || {
            let level = self.draft.priority_selection.as_ref()?.magic_or_resonance;
            let tradition = self.draft.magic_tradition?;
            self.table.talent(level, tradition).map(i32::from)
        };
        match field {
            "magic" | "resonance" => talent().unwrap_or(0),
            _ => self.traits.attribute_range(self.limits, field).0,
        }
    }

    fn adjusted(&self, field: &str) -> i32 {
        let adjusted = &self.draft.purchases.attribute_adjusted;
        adjusted.get(field).copied().unwrap_or(0).into()
    }

    fn karma(&self, field: &str) -> i32 {
        let karma = &self.draft.purchases.attribute_karma;
        karma.get(field).copied().unwrap_or(0).into()
    }

    /// Levels bought with attribute points, if all is well.
    fn points(&self, field: &str) -> i32 {
        let value = attribute(&self.draft.attributes, field);
        let Some(value) = value.map(i32::from) else {
            return 0;
        };
        value - self.start(field) - self.adjusted(field) - self.karma(field)
    }

    fn paid_qualities(&self) -> impl Iterator<Item = &Quality> {
        self.draft.qualities.iter().filter(|q| !q.free)
    }

    fn accounts(&self) -> Accounts {
        let draft = self.draft;
        let fields = || ATTRIBUTES.iter().chain(&SPECIAL).map(|a| a.0);
        let attribute_karma = fields().filter_map(|field| {
            let value = i32::from(attribute(&draft.attributes, field)?);
            Some(levels(value - self.karma(field), value))
        });
        let knowledge = draft.knowledge_skills.iter().map(knowledge_picks);
        let knowledge = knowledge.sum::<i32>();
        let contacts = draft.contacts.iter();
        let contacts = contacts.map(|c| i32::from(c.connection) + i32::from(c.loyalty));
        let karma = attribute_karma.sum::<i32>()
            + draft.skills.iter().map(skill_karma).sum::<i32>()
            + self.paid_qualities().map(|q| q.cost).sum::<i32>()
            + self.knowledge_karma()
            + self.grant().map_or(0, |g| g.karma)
            + sr6_magic::foci::karma(&draft.items)
            + draft.purchases.nuyen_points.unwrap_or(0);
        Accounts {
            attribute_points: ATTRIBUTES.iter().map(|a| self.points(a.0)).sum(),
            adjustment_points: fields().map(|f| self.adjusted(f)).sum(),
            skill_points: draft.skills.iter().map(skill_points).sum(),
            knowledge,
            contact_points: contacts.sum(),
            karma,
        }
    }

    /// For what is beyond the free picks. Those go to the dearest.
    fn knowledge_karma(&self) -> i32 {
        let ((new, level), _) = self.traits.languages();
        let mut prices = vec![];
        for k in &self.draft.knowledge_skills {
            let picks = knowledge_picks(k);
            let first = match k.category == LANGUAGE {
                true => new,
                false => KNOWLEDGE,
            };
            prices.extend((0..picks).map(|i| if i == 0 { first } else { level }));
        }
        prices.sort_by_key(|p| -p);
        prices
            .iter()
            .skip(self.free_knowledge().max(0) as usize)
            .sum()
    }

    fn free_knowledge(&self) -> i32 {
        i32::from(self.draft.attributes.logic) + sr6_magic::mentors::knowledge(&self.draft.items)
    }

    fn nuyen(&self) -> i64 {
        let level = self.draft.priority_selection.as_ref().map(|p| p.resources);
        let given = level.and_then(|l| self.build.resources.get(&l));
        let karma = i64::from(self.draft.purchases.nuyen_points.unwrap_or(0));
        given.copied().unwrap_or(0) + karma * self.traits.nuyen_per_karma()
    }

    fn budget(&self) -> Vec<Budget> {
        let spent = self.accounts();
        let priority = self.draft.priority_selection.as_ref();
        let attributes = priority.and_then(|p| self.table.attribute_points.get(&p.attributes));
        let skills = priority.and_then(|p| self.table.skill_points.get(&p.skills));
        let adjustment = self.grant().map_or(0, |g| g.special_points);
        let charisma = i32::from(self.draft.attributes.charisma);
        let line = |key, label, spent: i32, most: i32| Budget::new(key, label, spent, most);
        let of = |points: Option<&i32>| points.copied().unwrap_or(0);
        let knowledge = self.free_knowledge();
        let contacts = charisma * self.build.contact_multiplier;
        vec![
            line("karma", "Karma", spent.karma, self.build.points),
            line("attributes", "Attr", spent.attribute_points, of(attributes)),
            line("adjustment", "Adjust", spent.adjustment_points, adjustment),
            line("skills", "Skills", spent.skill_points, of(skills)),
            line("knowledge", "Knowledge", spent.knowledge, knowledge).soft(),
            line("contacts", "Contacts", spent.contact_points, contacts),
            Budget::new(
                "resources",
                "Nuyen",
                self.draft.gear_account().cost,
                self.nuyen(),
            ),
        ]
        .into_iter()
        .chain(self.forms())
        .collect()
    }

    /// Complex forms go by the priority table, not by Resonance as it was raised (p. 67). None: not
    /// a technomancer.
    fn forms(&self) -> Option<Budget> {
        let emerged = self.draft.magic_tradition == Some(MagicTradition::Technomancer);
        let known = count(self.draft.complex_forms.len());
        let most = FORMS_PER_POINT * self.start("resonance");
        emerged.then(|| Budget::new("forms", "Forms", known, most))
    }

    fn check_resonance(&self, out: &mut Report) {
        let draft = self.draft;
        let forms = &draft.complex_forms;
        if !forms.is_empty() && self.forms().is_none() {
            out.error("complex_forms", "Only technomancers have complex forms");
        }
        for (i, form) in forms.iter().enumerate() {
            if let Err(problem) = check_form(form, &forms[..i]) {
                out.error("complex_forms", problem);
            }
        }
        // The rules have no price for it before play.
        if !draft.purchases.submersions.is_empty() {
            out.error("submersion", "Submersion starts in play");
        }
        if draft
            .items
            .iter()
            .any(|i| [ECHO, SPRITE].contains(&i.kind.as_str()))
        {
            out.error("resonance", "Echoes and sprites come in play");
        }
    }

    // -- Checks --

    fn check_priorities(&self, out: &mut Report) {
        let Some(chosen) = &self.draft.priority_selection else {
            return out.error("priority", "Choose the priorities");
        };
        for problem in validate_priority_selection(chosen, &self.build) {
            out.error("priority", problem);
        }
        if self.grant().is_none() {
            let name = self.draft.metatype.name();
            let name = self.limits.metavariant.as_deref().unwrap_or(name);
            let level = chosen.metatype;
            out.error(
                "priority.metatype",
                format!("{name} isn't available at metatype priority {level:?}"),
            );
        }
        let level = chosen.magic_or_resonance;
        let talents = self.table.talents.get(&level);
        let mundane = talents.is_none_or(|t| t.is_empty());
        match self.draft.magic_tradition {
            None if !mundane => out.error(
                "magic_tradition",
                format!(
                    "Magic or Resonance priority {level:?} isn't for the mundane: choose a talent"
                ),
            ),
            Some(t) if self.table.talent(level, t).is_none() => out.error(
                "magic_tradition",
                format!("This talent isn't available at Magic or Resonance priority {level:?}"),
            ),
            _ => {}
        }
    }

    fn check_attributes(&self, out: &mut Report) {
        let mut highest = vec![];
        for (i, (field, _, name)) in ATTRIBUTES.iter().chain(&SPECIAL).enumerate() {
            let place = format!("attributes.{field}");
            let special = i >= ATTRIBUTES.len();
            let Some(value) = attribute(&self.draft.attributes, field) else {
                if self.adjusted(field) + self.karma(field) > 0 {
                    out.error(
                        &place,
                        format!("{name} was raised, but the character has none"),
                    );
                }
                continue;
            };
            let value = i32::from(value);
            let (least, most) = self.traits.attribute_range(self.limits, field);
            let least = least.max(self.start(field));
            if value < least || value > most {
                out.error(&place, format!("{name} must be from {least} to {most}"));
            }
            if self.adjusted(field) > 0 && !adjustable(self.limits, field) {
                out.error(
                    &place,
                    format!("Adjustment points can't raise {name} for this metatype"),
                );
            }
            let points = self.points(field);
            if points < 0 {
                out.error(
                    &place,
                    format!("{name}: more levels were bought than it has"),
                );
            }
            if special && points > 0 {
                out.error(
                    &place,
                    format!("{name} is raised with adjustment points or karma only"),
                );
            }
            if !special && value >= most {
                highest.push(*name);
            }
        }
        // p. 65
        let allowed = self.traits.at_maximum().0;
        if highest.len() > allowed {
            let names = highest.join(", ");
            out.error(
                "attributes",
                at_highest(allowed, "physical or mental attribute", &names),
            );
        }
        let talent = self.draft.magic_tradition;
        let a = &self.draft.attributes;
        if talent.is_none() && (a.magic.is_some() || a.resonance.is_some()) {
            out.error("attributes.magic", "The mundane have no Magic or Resonance");
        }
    }

    fn check_skills(&self, out: &mut Report) {
        let mut highest = vec![];
        let mut seen: Vec<&str> = vec![];
        for s in &self.draft.skills {
            let name = s.name.as_str();
            let place = format!("skills.{name}");
            let mut error = |message: String| out.error(&place, format!("{name}: {message}"));
            if seen.contains(&name) {
                error("listed twice".to_string());
            }
            seen.push(name);
            let tradition = self.draft.magic_tradition;
            let blocked = skill_blocked(tradition, &self.traits, name, &s.linked_attribute);
            if let Some(reason) = blocked {
                error(reason);
            }
            let rating = i32::from(s.rating);
            let most = self.traits.skill_maximum(name, MOST_AT_CREATION);
            if rating < 1 || rating > most {
                error(format!("the rank must be from 1 to {most}"));
            }
            if s.karma > s.rating {
                error("more ranks were bought than it has".to_string());
            }
            if rating >= most {
                highest.push(name);
            }
            // p. 66
            if s.specializations.len() > 1 && !s.exotic {
                error("only one specialization to start with".to_string());
            }
            if s.exotic && s.specializations.is_empty() {
                error("say which weapon it is for".to_string());
            }
            if s.specializations.iter().any(|s| s.bonus >= EXPERT) {
                error("nobody starts as an expert".to_string());
            }
        }
        let allowed = self.traits.at_maximum().1;
        if highest.len() > allowed {
            let names = highest.join(", ");
            out.error("skills", at_highest(allowed, "skill", &names));
        }
        let native = self.draft.knowledge_skills.iter().filter(|k| k.native);
        if native.count() > 1 {
            out.warning(
                "knowledge_skills",
                "One native language is free. Only a quality gives another",
            );
        }
        for k in &self.draft.knowledge_skills {
            if k.category == LANGUAGE && k.rating > self.traits.languages().1 {
                out.error(
                    "knowledge_skills",
                    format!("{}: there is no such level", k.name),
                );
            }
        }
    }

    fn check_qualities(&self, out: &mut Report) {
        for problem in &self.traits.problems {
            out.error("qualities", problem.clone());
        }
        let number = self.paid_qualities().count();
        if number > QUALITIES {
            out.error(
                "qualities",
                format!("At most {QUALITIES} qualities to start with, not {number}"),
            );
        }
        let gained = -self.paid_qualities().map(|q| q.cost).sum::<i32>();
        let limit = self.build.quality_limit;
        if gained > limit {
            out.error(
                "qualities",
                format!("Qualities can give {limit} karma more than they cost, not {gained}"),
            );
        }
        for problem in sr6_traits::picks(&self.draft.qualities) {
            out.error("qualities", problem);
        }
        // Racial qualities can clash too.
        let chosen = |q: &Quality| q.data.as_ref().map(|d| (d["id"].clone(), q.choice.clone()));
        let all = &self.draft.qualities;
        for (i, q) in all.iter().enumerate() {
            let same = |o: &Quality| o.name == q.name && chosen(o) == chosen(q);
            if all[..i].iter().any(same) {
                out.error("qualities", format!("{} is there twice", q.label()));
            }
        }
    }

    fn check_contacts(&self, out: &mut Report) {
        let most = self.draft.attributes.charisma;
        let loyalty = self.traits.loyalty_maximum();
        let loyal = |c: &&Contact| loyalty.is_some_and(|most| c.loyalty > most);
        for c in self.draft.contacts.iter().filter(loyal) {
            let most = loyalty.unwrap_or_default();
            let message = format!("{}: a quality keeps Loyalty at {most} or less", c.name);
            out.error("contacts", message);
        }
        for c in &self.draft.contacts {
            // p. 67
            for (what, value) in [("Connection", c.connection), ("Loyalty", c.loyalty)] {
                if value < 1 || value > most {
                    out.error(
                        "contacts",
                        format!(
                            "{}: {what} must be from 1 to {most}, as Charisma is",
                            c.name
                        ),
                    );
                }
            }
        }
    }

    fn check_gear(&self, out: &mut Report) {
        let items = &self.draft.items;
        for problem in self.draft.gear_account().problems {
            out.error("resources", format!("No price for {problem}"));
        }
        for problem in availability::problems(self.draft) {
            out.error("availability", problem);
        }
        for problem in fit::problems(items) {
            out.error("items", problem);
        }
        for problem in essence::problems(items) {
            out.error("essence", problem);
        }
        // p. 38
        if self.draft.essence().essence.0 <= 0 {
            out.error("essence", "No Essence left: the character would be dead");
        }
    }

    fn check_budget(&self, out: &mut Report) {
        for line in self.budget() {
            let (spent, available) = (line.spent, line.available.unwrap_or(0));
            if line.is_over() && !line.soft {
                let what = match line.key.as_str() {
                    "attributes" => "attribute points",
                    "adjustment" => "adjustment points",
                    "skills" => "skill points",
                    "contacts" => "contact points",
                    "resources" => "nuyen",
                    "forms" => "complex forms",
                    _ => "karma",
                };
                let place = &line.key;
                out.error(place, format!("{spent} {what} used, of {available}"));
                continue;
            }
            let left = available - spent;
            match line.key.as_str() {
                "attributes" | "adjustment" | "skills" | "contacts" | "forms" if left > 0 => {
                    let what = match line.key.as_str() {
                        "attributes" => "Attribute points",
                        "adjustment" => "Adjustment points",
                        "skills" => "Skill points",
                        "forms" => "Complex forms",
                        _ => "Contact points",
                    };
                    out.warning(&line.key, format!("{what} left: {left}. They will be lost"));
                }
                "karma" if left > KARMA_KEPT => out.warning(
                    "karma",
                    format!("{left} karma left: only {KARMA_KEPT} can be kept"),
                ),
                "resources" if left > NUYEN_KEPT => out.error(
                    "resources",
                    format!(
                        "{left} nuyen left: spend all but {NUYEN_KEPT}, on gear or a lifestyle"
                    ),
                ),
                _ => {}
            }
        }
    }
}

/// Collects what is wrong.
#[derive(Default)]
struct Report(Vec<ValidationError>);

impl Report {
    fn add(&mut self, severity: ValidationSeverity, field: &str, message: String) {
        self.0.push(ValidationError {
            severity,
            field: field.to_string(),
            message,
        });
    }

    fn error(&mut self, field: &str, message: impl Into<String>) {
        self.add(ValidationSeverity::Error, field, message.into());
    }

    fn warning(&mut self, field: &str, message: impl Into<String>) {
        self.add(ValidationSeverity::Warning, field, message.into());
    }
}

pub fn budget(draft: &CharacterDraft) -> Vec<Budget> {
    creation(draft).map(|c| c.budget()).unwrap_or_default()
}

pub fn validate(draft: &CharacterDraft) -> Vec<ValidationError> {
    let mut out = Report::default();
    match creation(draft) {
        None => out.error(
            "priority",
            "SR6 characters need game data made from your own books",
        ),
        Some(c) => {
            c.check_priorities(&mut out);
            c.check_attributes(&mut out);
            c.check_skills(&mut out);
            c.check_qualities(&mut out);
            c.check_contacts(&mut out);
            c.check_gear(&mut out);
            c.check_resonance(&mut out);
            let magic = sr6_magic::creation::check(draft);
            for (field, problem) in magic.errors {
                out.error(field, problem);
            }
            for (field, note) in magic.warnings {
                out.warning(field, note);
            }
            c.check_budget(&mut out);
        }
    }
    out.0
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::engine::sr6_magic::tradition::tests::belief;
    use crate::model::{
        attributes::Metatype,
        contacts::Contact,
        items::OwnedItem,
        magic::MagicTradition,
        priority::{PriorityLevel, PrioritySelection},
        qualities::QualityType,
        skills::Specialization,
        sr6::Sr6Talent,
    };
    use PriorityLevel::{A, B, C, D, E};
    use serde_json::json;

    /// Someone with invented limits, under an invented priority table.
    pub(crate) fn blank() -> CharacterDraft {
        let mut draft = base(Edition::SR6).as_draft();
        let limits = json!({
            "metatype": "Mole", "edition": "SR6",
            "body": [1, 8], "agility": [1, 6], "reaction": [1, 6], "strength": [1, 7],
            "willpower": [1, 6], "logic": [1, 6], "intuition": [1, 6], "charisma": [1, 6],
            "edge": [1, 5],
            "priority": [
                {"level": "B", "special_points": 8, "karma": 0},
                {"level": "D", "special_points": 3, "karma": 0},
            ],
        });
        draft.racial_limits = Some(serde_json::from_value(limits).unwrap());
        for value in [
            &mut draft.attributes.body,
            &mut draft.attributes.agility,
            &mut draft.attributes.reaction,
            &mut draft.attributes.strength,
            &mut draft.attributes.willpower,
            &mut draft.attributes.logic,
            &mut draft.attributes.intuition,
            &mut draft.attributes.charisma,
            &mut draft.attributes.edge,
        ] {
            *value = 1;
        }
        let talent = |tradition, rating| Sr6Talent { tradition, rating };
        let table = Sr6Priorities {
            attribute_points: [(A, 19), (B, 13), (C, 7), (D, 5), (E, 1)].into(),
            skill_points: [(A, 23), (B, 17), (C, 11), (D, 6), (E, 3)].into(),
            talents: [
                (A, vec![talent(MagicTradition::Magician, 3)]),
                (
                    C,
                    vec![
                        talent(MagicTradition::Magician, 1),
                        talent(MagicTradition::AspectedSorcery, 2),
                    ],
                ),
                (E, vec![]),
            ]
            .into(),
        };
        draft.build = Some(BuildSettings {
            sr6: Some(table),
            resources: PriorityLevel::ALL.map(|l| (l, 3_000)).into(),
            ..BuildSettings::standard(Edition::SR6)
        });
        draft.priority_selection = Some(PrioritySelection {
            metatype: B,
            attributes: A,
            skills: C,
            magic_or_resonance: E,
            resources: D,
        });
        draft
    }

    fn errors(draft: &CharacterDraft) -> Vec<String> {
        let all = validate(draft).into_iter();
        let errors = all.filter(|e| e.severity == ValidationSeverity::Error);
        errors.map(|e| e.message).collect()
    }

    fn line(draft: &CharacterDraft, key: &str) -> (i64, i64) {
        let line = budget(draft).into_iter().find(|b| b.key == key).unwrap();
        (line.spent, line.available.unwrap())
    }

    fn skill(name: &str, rating: u8, karma: u8) -> Skill {
        Skill {
            name: name.to_string(),
            linked_attribute: "AGI".to_string(),
            rating,
            karma,
            ..Default::default()
        }
    }

    fn quality(name: &str, cost: i32, choice: &str, effects: serde_json::Value) -> Quality {
        Quality {
            name: name.to_string(),
            quality_type: match cost < 0 {
                true => QualityType::Negative,
                false => QualityType::Positive,
            },
            cost,
            choice: choice.to_string(),
            data: Some(json!({"id": name, "effects": effects})),
            ..Default::default()
        }
    }

    #[test]
    fn a_blank_character_only_has_points_left() {
        assert_eq!(errors(&blank()), Vec::<String>::new());
        assert_eq!(line(&blank(), "attributes"), (0, 19));
        assert_eq!(line(&blank(), "adjustment"), (0, 8));
        assert_eq!(line(&blank(), "skills"), (0, 11));
        assert_eq!(line(&blank(), "karma"), (0, 50));
        assert_eq!(line(&blank(), "resources"), (0, 3_000));
    }

    #[test]
    fn needs_the_tables() {
        let mut draft = blank();
        draft.build = None;
        assert_eq!(errors(&draft).len(), 1);
        assert!(budget(&draft).is_empty());
    }

    #[test]
    fn attributes_are_paid_three_ways() {
        let mut draft = blank();
        // 1 + 2 with points + 3 adjusted + 1 with karma
        draft.attributes.body = 7;
        draft.purchases.attribute_adjusted = [("body".to_string(), 3)].into();
        draft.purchases.attribute_karma = [("body".to_string(), 1)].into();
        assert_eq!(errors(&draft), Vec::<String>::new());
        assert_eq!(line(&draft, "attributes").0, 2);
        assert_eq!(line(&draft, "adjustment").0, 3);
        assert_eq!(line(&draft, "karma").0, 35);
    }

    #[test]
    fn adjustment_points_only_raise_some() {
        let mut draft = blank();
        draft.attributes.agility = 3;
        draft.purchases.attribute_adjusted = [("agility".to_string(), 2)].into();
        assert_eq!(errors(&draft).len(), 1);
        draft.attributes.agility = 1;
        draft.attributes.edge = 3;
        draft.purchases.attribute_adjusted = [("edge".to_string(), 2)].into();
        assert!(errors(&draft).is_empty());
        // Edge isn't paid with attribute points.
        draft.purchases.attribute_adjusted.clear();
        assert_eq!(errors(&draft).len(), 1);
    }

    #[test]
    fn one_attribute_and_one_skill_at_the_highest() {
        let mut draft = blank();
        draft.attributes.agility = 6;
        draft.skills = vec![skill("Dig", 6, 1), skill("Sniff", 5, 0)];
        assert!(errors(&draft).is_empty());
        draft.attributes.logic = 6;
        draft.skills = vec![skill("Dig", 6, 0), skill("Sniff", 6, 6)];
        assert_eq!(line(&draft, "karma").0, 105);
        draft.skills[1].karma = 0;
        draft.priority_selection.as_mut().unwrap().skills = A;
        draft.priority_selection.as_mut().unwrap().attributes = C;
        assert!(
            errors(&draft)
                .iter()
                .any(|e| e.contains("attribute can start"))
        );
        assert!(errors(&draft).iter().any(|e| e.contains("skill can start")));
        let effects = json!({"attributesAtMaximum": 2, "skillsAtMaximum": 2});
        draft.qualities = vec![quality("Gifted", 4, "", effects)];
        assert!(!errors(&draft).iter().any(|e| e.contains("can start")));
        draft
            .qualities
            .push(quality("Plain", -4, "", json!({"skillsAtMaximum": 0})));
        assert!(
            errors(&draft)
                .iter()
                .any(|e| e.contains("No skill can start"))
        );
    }

    #[test]
    fn qualities_move_the_limits() {
        let mut draft = blank();
        draft.skills = vec![skill("Dig", 7, 0)];
        assert_eq!(errors(&draft).len(), 1);
        draft.qualities = vec![quality("Digger", 3, "Dig", json!({"skillMaximum": 1}))];
        assert!(errors(&draft).is_empty());
        draft.qualities = vec![quality("Pawless", -3, "Dig", json!({"noRanks": true}))];
        assert!(errors(&draft)[0].contains("rules it out"));
        draft.skills.clear();
        draft.attributes.agility = 7;
        let stronger = quality("Swift", 3, "Agility", json!({"attributeMaximum": 1}));
        draft.qualities = vec![stronger];
        assert!(errors(&draft).is_empty());
        // The metatype can't have it above 6, so adjustment points still can't raise it.
        draft.purchases.attribute_adjusted = [("agility".to_string(), 1)].into();
        assert_eq!(errors(&draft).len(), 1);
    }

    #[test]
    fn specializations_cost_a_point_or_karma() {
        let mut draft = blank();
        let special = |karma| Specialization {
            name: "Sand".to_string(),
            bonus: 2,
            karma,
            free: false,
        };
        draft.skills = vec![skill("Dig", 3, 1)];
        draft.skills[0].specializations = vec![special(false)];
        assert_eq!(line(&draft, "skills").0, 3);
        assert_eq!(line(&draft, "karma").0, 15);
        draft.skills[0].specializations = vec![special(true)];
        assert_eq!(line(&draft, "skills").0, 2);
        assert_eq!(line(&draft, "karma").0, 20);
        draft.skills[0].specializations.push(special(true));
        assert_eq!(errors(&draft).len(), 1);
        draft.skills[0].exotic = true;
        assert!(errors(&draft).is_empty());
    }

    #[test]
    fn magic_starts_at_what_the_talent_gives() {
        let mut draft = blank();
        let chosen = draft.priority_selection.as_mut().unwrap();
        (chosen.magic_or_resonance, chosen.skills) = (C, E);
        draft.items = vec![belief(json!({"traditionAttribute": "INT"}))];
        assert!(errors(&draft)[0].contains("choose a talent"));
        draft.magic_tradition = Some(MagicTradition::AspectedSorcery);
        draft.attributes.magic = Some(4);
        assert_eq!(errors(&draft).len(), 1);
        draft.purchases.attribute_adjusted = [("magic".to_string(), 2)].into();
        assert!(errors(&draft).is_empty());
        let mut sorcery = skill("Sorcery", 1, 0);
        sorcery.linked_attribute = "MAG".to_string();
        draft.skills = vec![sorcery.clone()];
        assert!(errors(&draft).is_empty());
        sorcery.name = "Conjuring".to_string();
        draft.skills = vec![sorcery];
        assert_eq!(errors(&draft).len(), 1);
        draft.magic_tradition = Some(MagicTradition::Adept);
        assert!(errors(&draft).iter().any(|e| e.contains("isn't available")));
    }

    #[test]
    fn the_metatype_decides_which_priorities_it_can_have() {
        let mut draft = blank();
        let chosen = draft.priority_selection.as_mut().unwrap();
        (chosen.metatype, chosen.attributes) = (A, B);
        draft.metatype = Metatype::from("Mole");
        assert!(errors(&draft)[0].contains("Mole isn't available"));
        draft.racial_limits.as_mut().unwrap().priority = vec![PriorityGrant {
            level: A,
            special_points: 4,
            karma: 6,
        }];
        assert_eq!(line(&draft, "karma").0, 6);
    }

    #[test]
    fn qualities_are_limited_in_number_and_in_gain() {
        let mut draft = blank();
        let some = |n: i32, cost| {
            let all = (0..n).map(|i| quality(&i.to_string(), cost, "", json!({})));
            all.collect::<Vec<_>>()
        };
        draft.qualities = some(6, 2);
        assert!(errors(&draft).is_empty());
        draft.qualities = some(7, 0);
        assert_eq!(errors(&draft).len(), 1);
        draft.qualities[0].free = true;
        assert!(errors(&draft).is_empty());
        draft.qualities = some(3, -7);
        assert!(errors(&draft)[0].contains("not 21"));
        draft.qualities.push(quality("Nice", 1, "", json!({})));
        assert!(errors(&draft).is_empty());
        draft.qualities.push(quality("Nice", 1, "", json!({})));
        assert!(errors(&draft)[0].contains("twice"));
    }

    #[test]
    fn knowledge_beyond_logic_and_contacts() {
        let mut draft = blank();
        let know = |category: &str, name: &str, rating, native| KnowledgeSkill {
            name: name.to_string(),
            category: category.to_string(),
            rating,
            native,
            ..Default::default()
        };
        draft.knowledge_skills = vec![
            know(LANGUAGE, "Mole", 0, true),
            know(LANGUAGE, "Badger", 3, false),
            know("Knowledge", "Worms", 1, false),
        ];
        assert_eq!(line(&draft, "knowledge"), (4, 1));
        assert_eq!(line(&draft, "karma").0, 9);
        assert!(errors(&draft).is_empty());
        draft.attributes.charisma = 2;
        let contact = |connection, loyalty| Contact {
            connection,
            loyalty,
            ..Default::default()
        };
        draft.contacts = vec![contact(2, 2), contact(2, 1)];
        assert_eq!(line(&draft, "contacts"), (7, 12));
        assert!(errors(&draft).is_empty());
        draft.contacts.push(contact(3, 1));
        assert_eq!(errors(&draft).len(), 1);
    }

    #[test]
    fn karma_buys_nuyen_and_little_is_kept() {
        let mut draft = blank();
        draft.purchases.nuyen_points = Some(3);
        assert_eq!(line(&draft, "resources"), (0, 9_000));
        let warned = |d: &CharacterDraft, field| validate(d).iter().any(|e| e.field == field);
        assert!(warned(&draft, "karma") && warned(&draft, "resources"));
        draft.qualities = vec![quality("Owing", -2, "", json!({"nuyenPerKarma": 4_000}))];
        assert_eq!(line(&draft, "resources"), (0, 15_000));
        draft.purchases.nuyen_points = None;
        assert!(!warned(&draft, "resources"));
    }

    fn thing(kind: &str, data: serde_json::Value) -> OwnedItem {
        OwnedItem {
            kind: kind.to_string(),
            name: "Spade".to_string(),
            data,
            ..Default::default()
        }
    }

    #[test]
    fn gear_is_paid_with_nuyen_and_too_much_can_not_be_left() {
        let mut draft = blank();
        draft.purchases.nuyen_points = Some(3);
        let left = |d: &CharacterDraft| errors(d).iter().any(|e| e.contains("nuyen left"));
        assert!(left(&draft));
        draft.items = vec![thing("gear/gears", json!({"cost": 4_000}))];
        assert_eq!(line(&draft, "resources"), (4_000, 9_000));
        assert!(!left(&draft));
        draft.items[0].quantity = 3.0;
        assert!(errors(&draft).iter().any(|e| e.contains("nuyen used")));
    }

    #[test]
    fn gear_a_new_character_can_not_have_is_an_error() {
        let refused = |item: OwnedItem| {
            let draft = CharacterDraft {
                items: vec![item],
                ..blank()
            };
            errors(&draft).len()
        };
        assert_eq!(
            refused(thing("gear/gears", json!({"cost": 1, "availability": 6}))),
            0
        );
        assert_eq!(
            refused(thing("gear/gears", json!({"cost": 1, "availability": 7}))),
            1
        );
        assert_eq!(refused(thing("gear/gears", json!({}))), 1);
        let ware = |essence| thing("bioware/biowares", json!({"cost": 1, "ess": essence}));
        assert_eq!(refused(ware(json!(5.9))), 0);
        assert_eq!(refused(ware(json!(6))), 1);
        assert_eq!(refused(ware(json!(null))), 1);
        let mut crate_ = thing("gear/gears", json!({"cost": 1}));
        crate_.children = vec![thing("gear/gears", json!({"cost": 1}))];
        assert_eq!(refused(crate_), 1);
    }

    #[test]
    fn a_technomancer_starts_with_forms_from_the_table() {
        let mut draft = blank();
        let tradition = MagicTradition::Technomancer;
        let build = draft.build.as_mut().unwrap().sr6.as_mut().unwrap();
        let talent = Sr6Talent {
            tradition,
            rating: 2,
        };
        build.talents.insert(E, vec![talent]);
        draft.magic_tradition = Some(tradition);
        // Raised: that gives no more forms.
        draft.attributes.resonance = Some(3);
        draft.purchases.attribute_adjusted = [("resonance".to_string(), 1)].into();
        let form = |name: &str| {
            let data = json!({"name": name, "fadeValue": 1});
            crate::model::magic::ComplexForm::sr6(name.to_string(), data).unwrap()
        };
        draft.complex_forms = ["a", "b", "c", "d"].map(form).to_vec();
        assert_eq!(line(&draft, "forms"), (4, 4));
        assert!(!errors(&draft).iter().any(|e| e.contains("forms")));
        draft.complex_forms.push(form("a"));
        draft.purchases.submersions = vec![Default::default()];
        let errors = errors(&draft);
        for wanted in ["complex forms used", "known already", "Submersion"] {
            assert!(errors.iter().any(|e| e.contains(wanted)), "{wanted}");
        }
        draft.magic_tradition = None;
        assert!(budget(&draft).iter().all(|b| b.key != "forms"));
        let errors = validate(&draft).into_iter().map(|e| e.message);
        assert!(errors.into_iter().any(|e| e.contains("Only technomancers")));
    }
}
