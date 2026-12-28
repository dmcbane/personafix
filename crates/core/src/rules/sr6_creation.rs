//! Making an SR6 character with priorities. Page numbers are those of the core rulebook.
//!
//! Ratings in a draft are final. The levels bought with adjustment points and with karma are
//! recorded beside them; the rest was bought with attribute or skill points.

use crate::engine::availability;
use crate::engine::sr6::{
    ATTRIBUTES, EXPERT, LANGUAGE, SPECIAL, Traits, adjustable, attribute, skill_blocked,
};
use crate::engine::sr6_arts::{brought, data::rules as arts_rules, infected, requirements};
use crate::engine::sr6_fighting;
use crate::engine::sr6_gear::{self, essence, fit};
use crate::engine::sr6_magic;
use crate::engine::sr6_matrix::{
    emerged::{ECHO, SPRITE},
    learning::check_form,
};
use crate::engine::sr6_traits;
use crate::model::rule_table::Rule;
use crate::model::said::{Arg, Joint, Said, k, list, name, names, skill_name, word};
use crate::model::{
    attributes::RacialLimits,
    build::{Budget, BuildSettings},
    character::CharacterDraft,
    contacts::Contact,
    edition::Edition,
    magic::MagicTradition,
    qualities::Quality,
    skills::{KnowledgeSkill, Skill},
    validation::{ValidationError, ValidationSeverity},
};
use crate::say;

use super::{
    sr6_life_path::{Given, knowledge_karma, starts_path},
    sr6_start::Start,
};

/// Highest rank a skill can start at (p. 65).
pub const MOST_AT_CREATION: i32 = 6;
pub const SPECIALIZATION: i32 = 5;
pub const EXPERTISE: i32 = 5;
pub const KNOWLEDGE: i32 = 3;
/// Most qualities (p. 66).
const QUALITIES: usize = 6;
/// Most karma and nuyen taken into play (p. 66 and 68).
pub const KARMA_KEPT: i64 = 5;
pub const NUYEN_KEPT: i64 = 5_000;

/// A spell, ritual or complex form where the method lets them be bought (Companion p. 29 and 31).
const LEARNED: i32 = 5;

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
    start: Start,
    traits: Traits,
}

/// None: without the game data's tables there is nothing to check against.
fn creation(draft: &CharacterDraft) -> Option<Creation<'_>> {
    let build = draft.build.clone();
    let build = build.unwrap_or_else(|| BuildSettings::standard(Edition::SR6));
    Some(Creation {
        draft,
        limits: draft.racial_limits.as_ref()?,
        start: Start::of(draft)?,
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

fn at_highest(allowed: usize, what: &str, names: Arg) -> Said {
    let what = word(what);
    match allowed {
        0 => say!("No {what} can start at its highest: {names}", what, names),
        1 => say!(
            "Only one {what} can start at its highest, not {names}",
            what,
            names
        ),
        _ => say!(
            "Only {allowed} of these can start at their highest: {names}",
            allowed,
            names
        ),
    }
}

/// Of a group.
const MOST_CONNECTION: u8 = 12;

impl Creation<'_> {
    /// Where an attribute starts: at the metatype's lowest, or at what the talent or a life gives.
    fn start(&self, field: &str) -> i32 {
        if let Some(life) = &self.start.life {
            return life.attribute(field);
        }
        let talent = self.start.talent.unwrap_or(0);
        let emerged = self.draft.magic_tradition == Some(MagicTradition::Technomancer);
        match field {
            // Some species have a little of their own.
            "magic" => {
                let innate = i32::from(infected::innate_magic(self.limits));
                if emerged { innate } else { talent.max(innate) }
            }
            "resonance" => talent,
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
        value - self.start(field) - self.adjusted(field) - self.karma(field) - self.change(field)
    }

    /// Levels that come from an infection or a quality, or go because of it.
    fn change(&self, field: &str) -> i32 {
        let infection = infected::change(&self.draft.qualities, self.limits, field);
        let by = brought::change(&self.draft.qualities, field);
        let value = attribute(&self.draft.attributes, field).map(i32::from);
        match value {
            // Nobody has less than 1, so not all of it had to go.
            Some(value) if by < 0 && value <= 1 => {
                let paid = self.start(field) + self.adjusted(field) + self.karma(field);
                infection + (value - paid - infection).clamp(by, 0)
            }
            _ => infection + by,
        }
    }

    /// Whether it came with a quality that the character has.
    fn is_brought(&self, k: &KnowledgeSkill) -> bool {
        brought::is_there(&self.draft.qualities, &k.brought_by)
    }

    fn paid_qualities(&self) -> impl Iterator<Item = &Quality> {
        self.draft.qualities.iter().filter(|q| !q.free)
    }

    fn life(&self) -> Option<&Given> {
        self.start.life.as_ref()
    }

    /// What qualities cost. A life can give more than counts (Companion p. 31).
    fn quality_karma(&self) -> i32 {
        let cost = self.paid_qualities().map(|q| q.cost).sum::<i32>();
        match self.life() {
            Some(_) => cost.max(-self.build.quality_limit),
            None => cost,
        }
    }

    /// From qualities.
    fn more_contact_points(&self) -> i32 {
        let all = self.draft.qualities.iter();
        // What can't be read is reported with the qualities.
        all.filter_map(|q| arts_rules(q).ok())
            .fold(0, |sum, r| sum.saturating_add(r.contact_points))
    }

    fn accounts(&self) -> Accounts {
        let draft = self.draft;
        let fields = || ATTRIBUTES.iter().chain(&SPECIAL).map(|a| a.0);
        let attribute_karma = fields().filter_map(|field| {
            let value = i32::from(attribute(&draft.attributes, field)?);
            Some(levels(value - self.karma(field), value))
        });
        let own =
            |k: &&KnowledgeSkill| !self.is_brought(k) && (self.life().is_none() || !k.granted);
        let knowledge = draft.knowledge_skills.iter().filter(own);
        let knowledge = knowledge.map(knowledge_picks);
        let knowledge = knowledge.sum::<i32>();
        let contacts = brought::points(&draft.contacts, &draft.qualities);
        let life_skill = |s: &Skill| self.life().map_or(0, |life| life.skill(&s.name));
        let karma = attribute_karma.sum::<i32>()
            + draft.skills.iter().map(skill_karma).sum::<i32>()
            + self.quality_karma()
            + self.knowledge_karma()
            + self.start.metatype_karma
            + self.learned_karma()
            // Points for contacts pay for what a life path takes karma for.
            + self.life().map_or(0, |life| {
                (life.contact_karma - self.more_contact_points()).max(0)
            })
            + sr6_magic::foci::karma(&draft.items)
            + sr6_fighting::karma(&draft.items, &draft.qualities)
            + draft.purchases.nuyen_points.unwrap_or(0);
        Accounts {
            attribute_points: ATTRIBUTES.iter().map(|a| self.points(a.0)).sum(),
            adjustment_points: fields().map(|f| self.adjusted(f)).sum(),
            skill_points: draft
                .skills
                .iter()
                .map(|s| skill_points(s) - life_skill(s))
                .sum(),
            knowledge,
            contact_points: match self.life() {
                Some(_) => 0,
                None => contacts.iter().sum(),
            },
            karma,
        }
    }

    /// For what is beyond the free picks. Those go to the dearest.
    fn knowledge_karma(&self) -> i32 {
        let ((new, level), _) = self.traits.languages();
        if self.life().is_some() {
            let known = self.draft.knowledge_skills.iter();
            let known = known.filter(|k| !self.is_brought(k));
            let all = known.map(|k| knowledge_karma(k, (new, level))).sum::<i32>();
            return (all - self.free_knowledge() * KNOWLEDGE).max(0);
        }
        let mut prices = vec![];
        let known = self.draft.knowledge_skills.iter();
        for k in known.filter(|k| !self.is_brought(k)) {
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
        let logic = match self.life() {
            Some(_) => 0,
            None => self.draft.attributes.logic,
        };
        i32::from(logic) + sr6_magic::mentors::knowledge(&self.draft.items)
    }

    fn nuyen(&self) -> i64 {
        let karma = i64::from(self.draft.purchases.nuyen_points.unwrap_or(0));
        self.start.nuyen + karma * self.traits.nuyen_per_karma()
    }

    fn budget(&self) -> Vec<Budget> {
        let spent = self.accounts();
        let start = &self.start;
        let charisma = i32::from(self.draft.attributes.charisma);
        let line = |key, label, spent: i32, most: i32| Budget::new(key, label, spent, most);
        let points = start.character_points.map(|points| {
            let pools = start.attributes.price(spent.attribute_points)
                + start.adjustment.price(spent.adjustment_points)
                + start.skills.price(spent.skill_points);
            line("points", k("CP"), points.spent + pools, points.total)
        });
        let knowledge = self.free_knowledge();
        let contacts = match self.life() {
            Some(_) => 0,
            None => charisma * self.build.contact_multiplier + self.more_contact_points(),
        };
        let rest = vec![
            line("karma", k("Karma"), spent.karma, self.build.points),
            line(
                "attributes",
                k("Attr"),
                spent.attribute_points,
                start.attributes.most(),
            ),
            line(
                "adjustment",
                k("Adjust"),
                spent.adjustment_points,
                start.adjustment.most(),
            ),
            line(
                "skills",
                k("Skills"),
                spent.skill_points,
                start.skills.most(),
            ),
            line("knowledge", k("Knowledge"), spent.knowledge, knowledge).soft(),
            line("contacts", k("Contacts"), spent.contact_points, contacts),
            Budget::new(
                "resources",
                k("Nuyen"),
                self.draft.gear_account().cost,
                self.nuyen(),
            ),
        ];
        let lines = points.into_iter().chain(rest).chain(self.forms());
        // A life path has no points of these kinds, unless something is wrong.
        let empty = |b: &Budget| b.key != "resources" && b.available == Some(0) && b.spent == 0;
        let shown = |b: &Budget| self.life().is_none() || !empty(b);
        lines.filter(shown).collect()
    }

    /// For spells and rituals, or complex forms, beyond those that cost none.
    fn learned_karma(&self) -> i32 {
        let known = self.draft.spells.len() + self.draft.complex_forms.len();
        // More than there can be is an error of its own.
        let known = count(known).min(self.start.learning.most);
        LEARNED * (known - self.start.learning.free).max(0)
    }

    /// None: not a technomancer.
    fn forms(&self) -> Option<Budget> {
        let emerged = self.draft.magic_tradition == Some(MagicTradition::Technomancer);
        let known = count(self.draft.complex_forms.len());
        emerged.then(|| Budget::new("forms", k("Forms"), known, self.start.learning.most))
    }

    fn check_resonance(&self, out: &mut Report) {
        let draft = self.draft;
        let forms = &draft.complex_forms;
        if !forms.is_empty() && self.forms().is_none() {
            out.error(
                "complex_forms",
                say!("Only technomancers have complex forms"),
            );
        }
        for (i, form) in forms.iter().enumerate() {
            if let Err(problem) = check_form(form, &forms[..i]) {
                out.error("complex_forms", problem);
            }
        }
        // The rules have no price for it before play.
        if !draft.purchases.submersions.is_empty() {
            out.error("submersion", say!("Submersion starts in play"));
        }
        if draft
            .items
            .iter()
            .any(|i| [ECHO, SPRITE].contains(&i.kind.as_str()))
        {
            out.error("resonance", say!("Echoes and sprites come in play"));
        }
    }

    // -- Checks --

    fn check_attributes(&self, out: &mut Report) {
        let mut highest = vec![];
        for (i, (field, _, name)) in ATTRIBUTES.iter().chain(&SPECIAL).enumerate() {
            let place = format!("attributes.{field}");
            let special = i >= ATTRIBUTES.len();
            let Some(value) = attribute(&self.draft.attributes, field) else {
                let innate = infected::innate_magic(self.limits) > 0;
                if innate && *field == "magic" && self.draft.magic_tradition.is_none() {
                    out.error(&place, say!("This species has Magic 1 at least"));
                }
                if self.adjusted(field) + self.karma(field) > 0 {
                    out.error(
                        &place,
                        say!(
                            "{name} was raised, but the character has none",
                            name = word(*name)
                        ),
                    );
                }
                continue;
            };
            let value = i32::from(value);
            let (least, most) = self.traits.attribute_range(self.limits, field);
            let infection = self.change(field);
            let least = match self.life() {
                Some(_) => least,
                None => least.max(self.start(field) + infection.min(0)),
            };
            let given = self.start(field) + infection;
            if self.life().is_some() && given > most {
                let problem = say!(
                    "the life path raises it to {given}, but {most} is the most",
                    given,
                    most
                );
                out.error(
                    &place,
                    say!("{name}: {problem}", name = word(*name), problem),
                );
            } else if value < least || value > most {
                out.error(
                    &place,
                    say!(
                        "{name} must be from {least} to {most}",
                        name = word(*name),
                        least,
                        most
                    ),
                );
            }
            if self.adjusted(field) > 0 && !adjustable(self.limits, field) {
                out.error(
                    &place,
                    say!(
                        "Adjustment points can't raise {name} for this metatype",
                        name = word(*name)
                    ),
                );
            }
            let points = self.points(field);
            if points < 0 {
                out.error(
                    &place,
                    say!(
                        "{name}: more levels were bought than it has",
                        name = word(*name)
                    ),
                );
            }
            if special && points > 0 {
                out.error(
                    &place,
                    say!(
                        "{name} is raised with adjustment points or karma only",
                        name = word(*name)
                    ),
                );
            }
            if !special && value >= most {
                highest.push(*name);
            }
        }
        // p. 65
        let allowed = self.traits.at_maximum().0;
        if highest.len() > allowed {
            let names = list(highest.into_iter().map(word), Joint::Comma);
            out.error(
                "attributes",
                at_highest(allowed, k("physical or mental attribute"), names),
            );
        }
        let talent = self.draft.magic_tradition;
        let a = &self.draft.attributes;
        let magical = infected::of(&self.draft.qualities).is_some()
            || infected::innate_magic(self.limits) > 0;
        let magic = a.magic.is_some() && !magical;
        if talent.is_none() && (magic || a.resonance.is_some()) {
            out.error(
                "attributes.magic",
                say!("The mundane have no Magic or Resonance"),
            );
        }
    }

    fn check_skills(&self, out: &mut Report) {
        let mut highest = vec![];
        let mut seen: Vec<&str> = vec![];
        for s in &self.draft.skills {
            let name = s.name.as_str();
            let place = format!("skills.{name}");
            let mut error = |problem: Said| {
                let name = skill_name(name);
                out.error(&place, say!("{name}: {problem}", name, problem));
            };
            if seen.contains(&name) {
                error(say!("listed twice"));
            }
            seen.push(name);
            let tradition = self.draft.magic_tradition;
            let blocked = skill_blocked(tradition, &self.traits, name, &s.linked_attribute);
            if let Some(reason) = blocked {
                error(reason);
            }
            let rating = i32::from(s.rating);
            if let Some(life) = &self.start.life
                && rating - i32::from(s.karma) != life.skill(name)
            {
                error(say!("the rank doesn't follow from the life path"));
            }
            let most = self.traits.skill_maximum(name, MOST_AT_CREATION);
            if rating < 1 || rating > most {
                error(say!("the rank must be from 1 to {most}", most));
            }
            if s.karma > s.rating {
                error(say!("more ranks were bought than it has"));
            }
            if rating >= most {
                highest.push(name);
            }
            // p. 66
            let free = self.draft.rules().on(Rule::FreeSpecializations);
            if s.specializations.len() > 1 && !s.exotic && !free {
                error(say!("only one specialization to start with"));
            }
            let unnamed = s.exotic && s.specializations.is_empty();
            // Only karma can add one there.
            if unnamed && self.start.life.is_none() {
                error(say!("say which weapon it is for"));
            } else if unnamed {
                let problem = say!("say which weapon it is for, as a specialization");
                out.warning(
                    &place,
                    say!("{name}: {problem}", name = skill_name(name), problem),
                );
            }
            let mut error = |problem: Said| {
                let name = skill_name(name);
                out.error(&place, say!("{name}: {problem}", name, problem));
            };
            if s.specializations.iter().any(|s| s.bonus >= EXPERT) {
                error(say!("nobody starts as an expert"));
            }
        }
        let allowed = self.traits.at_maximum().1;
        if highest.len() > allowed {
            let names = names("skills/skills", highest);
            out.error("skills", at_highest(allowed, k("skill"), names));
        }
        let native = self.draft.knowledge_skills.iter().filter(|k| k.native);
        let native = native.filter(|k| !self.is_brought(k));
        if native.count() > 1 {
            out.warning(
                "knowledge_skills",
                say!("One native language is free. Only a quality gives another"),
            );
        }
        for k in &self.draft.knowledge_skills {
            if k.category == LANGUAGE && k.rating > self.traits.languages().1 {
                out.error(
                    "knowledge_skills",
                    say!(
                        "{name}: there is no such level",
                        name = name("skills/knowledgeskills", &k.name)
                    ),
                );
            }
        }
    }

    fn check_qualities(&self, out: &mut Report) {
        for problem in &self.traits.problems {
            out.error("qualities", problem.clone());
        }
        let base = self.draft.as_base();
        let number = self.paid_qualities();
        let number = number.filter(|q| !starts_path(&base, q)).count();
        if number > QUALITIES {
            out.error(
                "qualities",
                say!(
                    "At most {most} qualities to start with, not {number}",
                    most = QUALITIES,
                    number
                ),
            );
        }
        let gained = -self.paid_qualities().map(|q| q.cost).sum::<i32>();
        let limit = self.build.quality_limit;
        if gained > limit && self.life().is_some() {
            let lost = gained - limit;
            let note = say!(
                "Qualities can give {limit} karma: {lost} more don't count",
                limit,
                lost
            );
            out.warning("qualities", note);
        } else if gained > limit {
            out.error(
                "qualities",
                say!(
                    "Qualities can give {limit} karma more than they cost, not {gained}",
                    limit,
                    gained
                ),
            );
        }
        for problem in sr6_fighting::problems(&self.draft.items) {
            out.error("martial_arts", problem);
        }
        for problem in sr6_traits::picks(&self.draft.qualities) {
            out.error("qualities", problem);
        }
        let found = requirements::check(&self.draft.as_base(), true);
        for problem in found.errors {
            out.error("qualities", problem);
        }
        for note in found.warnings {
            out.warning("qualities", note);
        }
        // Racial qualities can clash too, but not with what comes with another one.
        let chosen = |q: &Quality| q.data.as_ref().map(|d| (d["id"].clone(), q.choice.clone()));
        let all = &self.draft.qualities;
        for (i, q) in all.iter().enumerate() {
            let same =
                |o: &Quality| o.name == q.name && chosen(o) == chosen(q) && !(o.free && q.free);
            if all[..i].iter().any(same) {
                out.error(
                    "qualities",
                    say!(
                        "{quality} is there twice",
                        quality = name("qualities/qualities", q.label())
                    ),
                );
            }
        }
    }

    /// What the modules gave has to be there.
    fn check_life(&self, life: &Given, out: &mut Report) {
        for (field, note) in &life.warnings {
            out.warning(field, note.clone());
        }
        for (name, rank) in &life.skills {
            if *rank > 0 && !self.draft.skills.iter().any(|s| s.name == *name) {
                out.error(
                    "skills",
                    say!(
                        "{name}: the game data has no such skill",
                        name = skill_name(name)
                    ),
                );
            }
        }
        let known = |k: &KnowledgeSkill| (k.name.clone(), k.native, k.free);
        let given = |k: &&KnowledgeSkill| k.granted;
        let have = self.draft.knowledge_skills.iter().filter(given);
        // A quality that brings the same comes first.
        let brought = |name: &str| {
            let mut all = self.draft.knowledge_skills.iter();
            all.any(|b| self.is_brought(b) && b.name.eq_ignore_ascii_case(name))
        };
        let should = life.knowledge.iter().filter(|k| !brought(&k.name));
        let same = have.map(known).eq(should.map(known));
        let qualities = &self.draft.qualities;
        let raises = brought::raises(&self.draft.contacts, qualities);
        let people = self.draft.contacts.iter().zip(raises);
        let own = people.filter(|(c, _)| brought::given(c, qualities).is_none());
        let person = |c: &Contact, raise: u8| {
            let connection = i32::from(c.connection) - i32::from(raise);
            (c.id.clone(), connection, c.loyalty)
        };
        let own = own.map(|(c, raise)| person(c, raise));
        if !same || !own.eq(life.contacts.iter().map(|c| person(c, 0))) {
            out.error(
                "life",
                say!("Knowledge or contacts don't follow from the life path"),
            );
        }
    }

    fn check_contacts(&self, out: &mut Report) {
        let loyalty = self.traits.loyalty_maximum();
        let loyal = |c: &&Contact| loyalty.is_some_and(|most| c.loyalty > most);
        for c in self.draft.contacts.iter().filter(loyal) {
            let most = loyalty.unwrap_or_default();
            let message = say!(
                "{name}: a quality keeps Loyalty at {most} or less",
                name = &c.name,
                most
            );
            out.error("contacts", message);
        }
        let qualities = &self.draft.qualities;
        for problem in brought::without_contact(&self.draft.contacts, qualities) {
            out.error("contacts", problem);
        }
        let raises = brought::raises(&self.draft.contacts, qualities);
        let people = || self.draft.contacts.iter().zip(&raises);
        for (c, raise) in people() {
            let Some((connection, loyalty)) = brought::given(c, qualities) else {
                continue;
            };
            if (c.connection, c.loyalty) != (connection.saturating_add(*raise), loyalty) {
                let message = say!(
                    "{name}: comes with a quality, with Connection {connection} and Loyalty {loyalty}",
                    name = &c.archetype,
                    connection,
                    loyalty
                );
                out.error("contacts", message);
            }
        }
        // The life path has its own points and limits.
        if self.life().is_some() {
            return;
        }
        let most = self.draft.attributes.charisma;
        for (c, raise) in people() {
            if brought::given(c, qualities).is_some() {
                continue;
            }
            // p. 67. How big a group is has nothing to do with Charisma (Companion p. 175).
            let connection = match c.group {
                true => MOST_CONNECTION,
                false => most,
            };
            for (what, value, most, charisma) in [
                (
                    k("Connection"),
                    c.connection.saturating_sub(*raise),
                    connection,
                    !c.group,
                ),
                (k("Loyalty"), c.loyalty, most, true),
            ] {
                if value >= 1 && value <= most {
                    continue;
                }
                let (name, what) = (&c.name, word(what));
                let message = match charisma {
                    true => say!(
                        "{name}: {what} must be from 1 to {most}, as Charisma is",
                        name,
                        what,
                        most
                    ),
                    false => say!("{name}: {what} must be from 1 to {most}", name, what, most),
                };
                out.error("contacts", message);
            }
        }
    }

    fn check_gear(&self, out: &mut Report) {
        let items = &self.draft.items;
        for problem in self.draft.gear_account().problems {
            out.error("resources", say!("No price for {problem}", problem));
        }
        for problem in availability::problems(self.draft) {
            out.error("availability", problem);
        }
        if let Some(level) = self.build.sr6_level.as_ref().filter(|l| l.legal_only) {
            for problem in sr6_gear::availability::illegal(items, &level.illegal_allowed) {
                out.error("availability", problem);
            }
        }
        for problem in fit::problems(items) {
            out.error("items", problem);
        }
        for problem in essence::problems(items) {
            out.error("essence", problem);
        }
        // p. 38
        if self.draft.essence().essence.0 <= 0 {
            out.error(
                "essence",
                say!("No Essence left: the character would be dead"),
            );
        }
    }

    fn check_budget(&self, out: &mut Report) {
        for line in self.budget() {
            let (spent, available) = (line.spent, line.available.unwrap_or(0));
            if line.is_over() && !line.soft {
                let what = match line.key.as_str() {
                    "attributes" => k("attribute points"),
                    "adjustment" => k("adjustment points"),
                    "skills" => k("skill points"),
                    "contacts" => k("contact points"),
                    "resources" => k("nuyen"),
                    "forms" => k("complex forms"),
                    "points" => k("character points"),
                    _ => k("karma"),
                };
                let place = &line.key;
                out.error(
                    place,
                    say!(
                        "{spent} {what} used, of {available}",
                        spent,
                        what = word(what),
                        available
                    ),
                );
                continue;
            }
            // What can be bought beyond them doesn't have to be.
            let free = match line.key.as_str() {
                "attributes" => self.start.attributes.free.into(),
                "adjustment" => self.start.adjustment.free.into(),
                "skills" => self.start.skills.free.into(),
                "forms" => self.start.learning.free.into(),
                _ => available,
            };
            let left = free - spent;
            match line.key.as_str() {
                "attributes" | "adjustment" | "skills" | "contacts" | "forms" if left > 0 => {
                    let what = match line.key.as_str() {
                        "attributes" => k("Attribute points"),
                        "adjustment" => k("Adjustment points"),
                        "skills" => k("Skill points"),
                        "forms" => k("Complex forms"),
                        _ => k("Contact points"),
                    };
                    out.warning(
                        &line.key,
                        say!(
                            "{what} left: {left}. They will be lost",
                            what = word(what),
                            left
                        ),
                    );
                }
                "points" if left > 0 => out.error(
                    "points",
                    say!(
                        "{left} character points left: all of them have to be used",
                        left
                    ),
                ),
                "karma" if left > KARMA_KEPT => out.warning(
                    "karma",
                    say!(
                        "{left} karma left: only {most} can be kept",
                        left,
                        most = KARMA_KEPT
                    ),
                ),
                "resources" if left > NUYEN_KEPT => out.error(
                    "resources",
                    say!(
                        "{left} nuyen left: spend all but {most}, on gear or a lifestyle",
                        left,
                        most = NUYEN_KEPT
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
    fn add(&mut self, severity: ValidationSeverity, field: &str, message: Said) {
        self.0.push(ValidationError {
            severity,
            field: field.to_string(),
            message,
        });
    }

    fn error(&mut self, field: &str, message: Said) {
        self.add(ValidationSeverity::Error, field, message);
    }

    fn warning(&mut self, field: &str, message: Said) {
        self.add(ValidationSeverity::Warning, field, message);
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
            say!("SR6 characters need game data made from your own books"),
        ),
        Some(c) => {
            for (field, problem) in &c.start.problems {
                out.error(field, problem.clone());
            }
            if let Some(life) = c.life() {
                c.check_life(life, &mut out);
            }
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
    use crate::engine::habits::{self, HabitStep, Substance};
    use crate::engine::pools::SkillFacts;
    use crate::engine::sheet::tests::base;
    use crate::engine::sr6_magic::tradition::tests::belief;
    use crate::engine::{people, sr6::pools, sr6_change, sr6_learning, sr6_table};
    use crate::ledger::{events::LedgerEvent, projection::project};
    use crate::model::rule_table;
    use crate::model::{
        attributes::{Metatype, PriorityGrant},
        build::Sr6Level,
        items::OwnedItem,
        magic::MagicTradition,
        priority::{PriorityLevel, PrioritySelection},
        qualities::QualityType,
        skills::Specialization,
        sr6::{Sr6Priorities, Sr6Talent},
    };
    use crate::rules::{sr6::SR6Rules, traits::CharacterRules};
    use PriorityLevel::{A, B, C, D, E};
    use serde_json::json;
    use std::collections::BTreeMap;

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
        errors.map(|e| e.message.into()).collect()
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

    fn bringing(name: &str, cost: i32, arts: serde_json::Value) -> Quality {
        let mut q = quality(name, cost, "", json!([]));
        q.id = name.to_string();
        q.data = Some(json!({"id": name, "arts": arts}));
        q
    }

    #[test]
    fn a_contact_and_a_language_that_come_with_a_quality_cost_nothing() {
        let mut draft = blank();
        let own = |name: &str| KnowledgeSkill {
            name: name.to_string(),
            category: LANGUAGE.to_string(),
            native: true,
            ..Default::default()
        };
        draft.knowledge_skills = vec![own("Molish")];
        let before = ["contacts", "knowledge", "karma"].map(|k| line(&draft, k).0);
        let mut uncle = bringing(
            "Uncle",
            0,
            json!({"contact": {"archetype": "Digger", "loyalty": 1, "connection": 9,
                "connectionByOption": {"famous": 5}},
                "knowledge": [{"name": "Wormish", "category": "Language", "native": true},
                              {"name": "Worms", "category": "Knowledge"}]}),
        );
        uncle.option = "famous".to_string();
        draft.qualities = vec![uncle];
        brought::settle(&mut draft);
        brought::settle(&mut draft);
        let person = &draft.contacts[0];
        assert_eq!((person.connection, person.loyalty), (5, 1));
        assert_eq!((draft.contacts.len(), draft.knowledge_skills.len()), (1, 3));
        // Charisma 1 doesn't matter, and nobody warns of a second native language.
        assert_eq!(errors(&draft), Vec::<String>::new());
        let native = |d: &CharacterDraft| {
            let mut all = validate(d).into_iter();
            all.any(|e| e.message.contains("native language"))
        };
        assert!(!native(&draft));
        let now = ["contacts", "knowledge", "karma"].map(|k| line(&draft, k).0);
        assert_eq!(now, before);

        // Without the quality, that they came with one is just a claim.
        let mut claimed = draft.clone();
        claimed.qualities.clear();
        assert!(native(&claimed) && !errors(&claimed).is_empty());
        assert_eq!(line(&claimed, "contacts").0, before[0] + 6);
        // Nor is a contact free who only says so.
        let mut free = blank();
        free.contacts = vec![Contact {
            connection: 1,
            loyalty: 1,
            free: true,
            ..Default::default()
        }];
        assert_eq!(line(&free, "contacts").0, 2);
        // And better than the quality says isn't free either.
        let mut better = draft.clone();
        better.contacts[0].loyalty = 4;
        assert!(!errors(&better).is_empty());

        brought::settle(&mut claimed);
        assert_eq!(
            (claimed.contacts.len(), claimed.knowledge_skills.len()),
            (0, 1)
        );
    }

    #[test]
    fn a_quality_can_bring_points_for_contacts() {
        let mut draft = blank();
        let before = line(&draft, "contacts").1;
        draft.qualities = vec![bringing("Pals", 0, json!({"contactPoints": 4}))];
        assert_eq!(line(&draft, "contacts").1, before + 4);
    }

    /// Someone whom each optional rule treats another way.
    #[test]
    fn every_optional_rule_changes_something() {
        let mut draft = blank();
        draft.skills = vec![Skill {
            name: "Dig".to_string(),
            linked_attribute: "BOD".to_string(),
            rating: 3,
            specializations: ["Sand", "Clay"]
                .map(|name| Specialization {
                    name: name.to_string(),
                    bonus: 2,
                    karma: true,
                    free: false,
                })
                .to_vec(),
            ..Default::default()
        }];
        draft
            .priority_selection
            .as_mut()
            .unwrap()
            .magic_or_resonance = C;
        draft.magic_tradition = Some(MagicTradition::AlternateMystic);
        draft.attributes.magic = Some(4);
        draft.purchases.power_points = Some(2);
        draft.qualities = vec![bringing("Tag", 0, json!({"houseRule": "sin_kinds"}))];
        let table = draft.build.as_mut().unwrap().sr6.as_mut().unwrap();
        for talent in table.talents.values_mut().flatten() {
            talent.tradition = MagicTradition::MysticAdept;
        }
        let facts = [SkillFacts {
            name: "Dig".to_string(),
            attribute: "BOD".to_string(),
            ..Default::default()
        }];
        let outcome = |rules: BTreeMap<Rule, i32>| {
            let on: Vec<Rule> = rules.keys().copied().collect();
            let mut armed = sr6_table::sheet(&sr6_table::sample(), &on);
            armed.base.build = None;
            let mut draft = draft.clone();
            draft.build.as_mut().unwrap().house.rules = rules;
            let mut now = SR6Rules.apply_improvements(&draft.as_base(), &[]);
            now.pools = pools(&now, &facts);
            now.learning = sr6_learning::of(&now, &facts, false);
            now.people = people::of(&now, Default::default());
            let magic = sr6_magic::of(&now);
            now.base.build = None;
            let mut mundane = draft.as_base();
            mundane.magic_tradition = None;
            mundane.attributes.magic = None;
            let lost = LedgerEvent::EssenceLost {
                amount: 400,
                reason: String::new(),
            };
            let mut burned = project(&draft.as_base(), &[lost], &SR6Rules);
            burned.base.build = None;
            let mut enchanter = now.clone();
            enchanter.base.build = draft.build.clone();
            enchanter.base.magic_tradition = Some(MagicTradition::AspectedEnchanting);
            let used = HabitStep::Used {
                substance: Substance {
                    name: "Fizz".to_string(),
                    ..Default::default()
                },
            };
            let followed = habits::step(&mut draft.as_base(), &used, None).is_ok();
            json!([
                armed,
                sr6_change::sheet(&mundane),
                burned.base,
                SR6Rules.validate_creation(&draft),
                SR6Rules.budget(&draft),
                now,
                magic,
                sr6_magic::of(&enchanter),
                followed
            ])
        };
        for fact in rule_table::list(Edition::SR6) {
            let mut rules = BTreeMap::new();
            if matches!(fact.rule, Rule::KarmaToNuyen | Rule::NuyenToKarma) {
                rules.insert(Rule::WorkForKarma, 1);
            }
            let usual = outcome(rules.clone());
            rules.insert(fact.rule, fact.usual.unwrap() + 1);
            assert_ne!(outcome(rules), usual, "nothing comes of {:?}", fact.rule);
        }
    }

    #[test]
    fn a_quality_can_raise_the_connection_of_a_contact() {
        let mut draft = blank();
        draft.contacts = vec![Contact {
            name: "Bo".to_string(),
            connection: 1,
            loyalty: 1,
            ..Default::default()
        }];
        let mut pals = bringing("Pals", 0, json!({"raisesConnection": {"dear": 3}}));
        pals.option = "dear".to_string();
        pals.choice = "Bo".to_string();
        draft.qualities = vec![pals];
        brought::settle(&mut draft);
        brought::settle(&mut draft);
        assert_eq!(draft.contacts[0].connection, 4);
        assert_eq!(line(&draft, "contacts").0, 2);
        assert_eq!(errors(&draft), Vec::<String>::new());
        draft.qualities[0].choice = "Cy".to_string();
        brought::settle(&mut draft);
        assert_eq!(draft.contacts[0].connection, 1);
        let found = errors(&draft);
        assert!(found.iter().any(|e| e.contains("Cy")), "{found:?}");
    }

    #[test]
    fn a_quality_can_change_an_attribute_but_not_its_limits() {
        let mut draft = blank();
        draft.qualities = vec![bringing(
            "Stout",
            0,
            json!({"attributes": {"body": 1, "charisma": -1}}),
        )];
        // Charisma can't go below 1, and nobody pays for what they don't get.
        draft.attributes.body = 2;
        assert_eq!(line(&draft, "attributes").0, 0);
        assert_eq!(errors(&draft), Vec::<String>::new());
        draft.attributes.charisma = 3;
        assert_eq!(line(&draft, "attributes").0, 3);
        draft.attributes.body = 8;
        assert_eq!(errors(&draft), Vec::<String>::new());
        draft.attributes.body = 9;
        assert!(!errors(&draft).is_empty());
    }

    #[test]
    fn martial_arts_are_paid_for_with_karma_and_nuyen() {
        let entry = |kind: &str, karma: i32, cost: &str| OwnedItem {
            kind: kind.to_string(),
            catalog_id: kind.to_string(),
            data: json!({"cost": cost, "art": {"karma": karma, "categories": ["Mopping"]}}),
            ..Default::default()
        };
        let mut draft = blank();
        let mut style = entry(sr6_fighting::ART, 9, "300");
        style.children = vec![entry(sr6_fighting::TECHNIQUE, 4, "200")];
        let before = (line(&draft, "karma").0, line(&draft, "resources").0);
        let wrong = errors(&draft);
        draft.items = vec![style];
        assert_eq!(line(&draft, "karma").0, before.0 + 13);
        assert_eq!(line(&draft, "resources").0, before.1 + 500);
        assert_eq!(errors(&draft).len(), wrong.len());
        draft.items[0].data["art"]["categories"] = json!([]);
        let found = errors(&draft);
        assert!(
            found.iter().any(|e| e.contains("doesn't teach")),
            "{found:?}"
        );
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
    fn a_level_of_play_can_stand_for_lower_rows() {
        let mut draft = blank();
        let level = |level: Sr6Level, draft: &mut CharacterDraft| {
            draft.build.as_mut().unwrap().sr6_level = Some(level);
        };
        let lower = Sr6Level {
            rows_lower: 1,
            ..Default::default()
        };
        level(lower.clone(), &mut draft);
        assert_eq!(line(&draft, "attributes"), (0, 13));
        assert_eq!(line(&draft, "skills"), (0, 6));
        // The metatype isn't in the row below B.
        assert!(errors(&draft)[0].contains("isn't available"));
        let chosen = draft.priority_selection.as_mut().unwrap();
        (chosen.metatype, chosen.skills) = (C, B);
        assert_eq!(line(&draft, "adjustment"), (0, 3));
        // D gives what E says, so it is for the mundane.
        let chosen = draft.priority_selection.as_mut().unwrap();
        (chosen.magic_or_resonance, chosen.resources) = (D, E);
        assert_eq!(errors(&draft), Vec::<String>::new());
    }

    #[test]
    fn a_level_of_play_can_rule_out_letters_and_gear() {
        let mut draft = blank();
        draft.build.as_mut().unwrap().sr6_level = Some(Sr6Level {
            highest: Some(B),
            mundane_at: Some(C),
            legal_only: true,
            ..Default::default()
        });
        assert!(errors(&draft)[0].contains("highest priority"));
        let chosen = draft.priority_selection.as_mut().unwrap();
        (chosen.magic_or_resonance, chosen.skills) = (C, E);
        assert_eq!(errors(&draft).len(), 1);
        draft.items = vec![OwnedItem {
            name: "Bomb".to_string(),
            data: json!({"cost": 1, "legality": "illegal"}),
            quantity: 1.0,
            ..Default::default()
        }];
        assert!(errors(&draft).iter().any(|e| e.contains("Bomb is illegal")));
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
        let mut free = draft.clone();
        let build = free.build.as_mut().unwrap();
        build.house.rules.insert(Rule::FreeSpecializations, 1);
        let one = |d: &CharacterDraft| errors(d).iter().any(|e| e.contains("only one spec"));
        assert_eq!((one(&draft), one(&free)), (true, false));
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
        assert_eq!(line(&draft, "karma").0, 7);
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
        // Companion p. 175
        let group = |connection, loyalty| Contact {
            group: true,
            ..contact(connection, loyalty)
        };
        draft.contacts = vec![group(8, 2)];
        assert!(errors(&draft).is_empty());
        for wrong in [group(13, 2), group(8, 3)] {
            draft.contacts = vec![wrong];
            let all = errors(&draft);
            assert!(all.iter().any(|e| e.contains("must be from 1")));
        }
        draft.contacts = vec![contact(2, 2), contact(2, 1)];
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
