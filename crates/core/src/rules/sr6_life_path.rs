//! Making an SR6 character from the modules of a life. Page numbers are those of the Companion.
//!
//! Attributes, skills, contacts and some knowledge follow from the modules. A draft keeps what was
//! chosen, and `apply` works out the rest; only what karma buys is entered on top.

use std::collections::BTreeMap;

use super::sr6_creation::{KNOWLEDGE, MOST_AT_CREATION};
use super::sr6_start::{LEARNED_PER_POINT, Learning, Start, first_talent, learns, raised};
use crate::engine::sr6_fighting::is_art;
use crate::engine::{
    pools::SkillFacts,
    sr6::{ATTRIBUTES, LANGUAGE, LANGUAGE_LEVELS, SPECIAL, Traits, range},
    sr6_arts::{brought, infected},
    sr6_magic::tradition,
};
use crate::model::said::{Arg, IntoArg, Joint, Said, k, list, name, skill_name, word};
use crate::model::{
    attributes::RacialLimits,
    character::{CharacterBase, CharacterDraft},
    contacts::Contact,
    magic::MagicTradition,
    qualities::{Quality, QualityType},
    skills::{KnowledgeSkill, Skill},
    sr6_life::{
        ANY_TYPE, ContactShare, LifeAny, LifeKnowledge, LifeMove, LifeNeed, LifeOption, LifePick,
        LifeStep, Sr6Life, Sr6LifePath,
    },
    sr6_methods::{Sr6Method, rating},
};
use crate::say;

/// Highest Connection or Loyalty (p. 31).
const CONTACT_MOST: i32 = 8;
/// Above this an attribute's highest rating counts as high (p. 32).
const USUAL_MOST: u8 = 6;

/// What a life gives, before karma.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Given {
    pub attributes: BTreeMap<String, i32>,
    pub skills: BTreeMap<String, i32>,
    pub knowledge: Vec<KnowledgeSkill>,
    pub contacts: Vec<Contact>,
    /// Spent on contacts.
    pub contact_karma: i32,
    pub nuyen: i64,
    pub errors: Vec<(&'static str, Said)>,
    pub warnings: Vec<(&'static str, Said)>,
}

impl Given {
    pub fn attribute(&self, field: &str) -> i32 {
        self.attributes.get(field).copied().unwrap_or(0)
    }

    pub fn skill(&self, name: &str) -> i32 {
        self.skills.get(name).copied().unwrap_or(0)
    }
}

struct Path<'a> {
    draft: &'a CharacterDraft,
    rules: &'a Sr6LifePath,
    life: &'a Sr6Life,
    limits: &'a RacialLimits,
    traits: Traits,
    given: Given,
    /// Qualities that a part of the life has brought already.
    named: Vec<&'a str>,
}

/// Entries of the books that no kind of the catalogue has, such as the types of contacts.
fn entry(called: &str) -> Arg {
    name("", called)
}

/// How a life refers to a quality: raising its level doesn't change it.
fn quality_name(q: &Quality) -> String {
    match q.choice.is_empty() {
        true => q.name.clone(),
        false => format!("{} ({})", q.name, q.choice),
    }
}

fn special(field: &str) -> bool {
    SPECIAL.iter().any(|a| a.0 == field)
}

fn standard(field: &str) -> bool {
    ATTRIBUTES.iter().any(|a| a.0 == field)
}

fn shown(pick: &LifePick) -> Arg {
    match pick {
        LifePick::Attribute(field) => {
            let known = ATTRIBUTES.iter().chain(&SPECIAL).find(|a| a.0 == field);
            known.map_or(field.into_arg(), |a| word(a.2))
        }
        LifePick::Skill(name) => skill_name(name),
        LifePick::Nuyen(amount) => say!("{amount} nuyen", amount = *amount).into_arg(),
    }
}

/// The same attribute with a small letter.
fn within_sentence(field: &str) -> Arg {
    let all = [
        k("body"),
        k("agility"),
        k("reaction"),
        k("strength"),
        k("willpower"),
        k("logic"),
        k("intuition"),
        k("charisma"),
    ];
    let known = all.into_iter().find(|a| *a == field);
    known.map_or(field.into_arg(), word)
}

/// What a tradition adds to Willpower, by its field.
fn drain_attribute(draft: &CharacterDraft) -> Option<&'static str> {
    let followed = tradition::of(&draft.items, &draft.attributes).ok()??;
    let known = ATTRIBUTES.iter().find(|a| a.2 == followed.attribute)?;
    Some(known.0)
}

impl<'a> Path<'a> {
    fn error(&mut self, message: Said) {
        self.given.errors.push(("life", message));
    }

    fn warning(&mut self, message: Said) {
        self.given.warnings.push(("life", message));
    }

    fn raise(&mut self, pick: &LifePick, by: i32) {
        let (all, name) = match pick {
            LifePick::Attribute(field) => (&mut self.given.attributes, field),
            LifePick::Skill(name) => (&mut self.given.skills, name),
            LifePick::Nuyen(amount) => {
                self.given.nuyen = self.given.nuyen.saturating_add(*amount);
                return;
            }
        };
        let value = all.entry(name.clone()).or_default();
        *value = value.saturating_add(by);
    }

    // -- The first three modules, p. 32-33 --

    fn born(&mut self) {
        let talent = first_talent(self.draft);
        let start = rating(&self.rules.talents, talent);
        for (field, _, _) in ATTRIBUTES.iter().chain(&SPECIAL) {
            let value = match *field {
                "magic" if talent != Some(MagicTradition::Technomancer) => {
                    let innate = i32::from(infected::innate_magic(self.limits));
                    start.max((innate > 0).then_some(innate))
                }
                "resonance" if talent == Some(MagicTradition::Technomancer) => start,
                "magic" | "resonance" => None,
                // Edge isn't left out, though it has another highest rating.
                _ => match self.high(field) {
                    true => Some(self.rules.high_attribute_start),
                    false => Some(self.rules.attribute_start),
                },
            };
            if let Some(value) = value {
                self.given.attributes.insert(field.to_string(), value);
            }
        }
        match talent {
            None => self.raise(&LifePick::Attribute("edge".into()), self.rules.mundane_edge),
            Some(_) if start.is_none() => self.error(say!("This talent isn't available")),
            _ => {}
        }
        let native = self.life.native_language.trim();
        match native.is_empty() {
            true => self.warning(say!("Choose a native language")),
            false => self.given.knowledge.push(KnowledgeSkill {
                name: native.to_string(),
                category: LANGUAGE.to_string(),
                native: true,
                granted: true,
                ..Default::default()
            }),
        }
        if self.life.nationality.trim().is_empty() {
            self.warning(say!("Choose a nationality"));
        }
        self.early_qualities(0, k("At birth"), true, true);
    }

    /// For the metatype: qualities don't change it.
    fn high(&self, field: &str) -> bool {
        range(self.limits, field).1 > USUAL_MOST
    }

    fn childhood(&mut self) {
        let (rules, life) = (self.rules, self.life);
        let picks = &life.childhood_skills;
        if picks.len() != usize::from(rules.childhood_picks) {
            let (have, need) = (picks.len(), rules.childhood_picks);
            self.error(say!(
                "Choose {need} childhood skills, not {have}",
                need,
                have
            ));
        }
        for (i, skill) in picks.iter().enumerate() {
            if !rules.childhood_skills.contains(skill) || picks[..i].contains(skill) {
                self.error(say!(
                    "{skill} can't be one of the childhood skills",
                    skill = skill_name(skill)
                ));
                continue;
            }
            self.raise(&LifePick::Skill(skill.clone()), rules.childhood_rank);
        }
        match life.home.trim() {
            "" => self.warning(say!("Say where the character grew up")),
            home => self.given.knowledge.push(KnowledgeSkill {
                name: format!("Area Knowledge: {home}"),
                category: "Knowledge".to_string(),
                rating: 1,
                granted: true,
                ..Default::default()
            }),
        }
        self.early_qualities(1, k("Growing up"), false, true);
    }

    fn coming_of_age(&mut self) {
        let (rules, life) = (self.rules, self.life);
        match life.strongest_skill.as_str() {
            "" => self.error(say!("Choose the strongest skill")),
            skill => {
                let rank = match self.given.skill(skill) {
                    0 => rules.strongest_rank,
                    _ => rules.strongest_childhood_rank,
                };
                self.given.skills.insert(skill.to_string(), rank);
            }
        }
        self.best_attribute();
        self.given.nuyen = rules.nuyen;
        self.early_qualities(2, k("Coming of age"), true, false);
        if life.first_contact.len() > 1 {
            self.error(say!("Coming of age gives one contact"));
        }
        let mut known = BTreeMap::new();
        self.share(
            &word(k("Coming of age")),
            &life.first_contact,
            rules.contact_points,
            &[ANY_TYPE.to_string()],
            false,
            &mut known,
        );
        self.adult_life(&mut known);
        self.contacts(known);
    }

    fn best_attribute(&mut self) {
        let (best, second) = (&self.life.best_attribute, &self.life.second_attribute);
        if !standard(best) {
            return self.error(say!("Choose the best attribute"));
        }
        let most = self.traits.attribute_range(self.limits, best).1;
        let raised = self.given.attribute(best);
        let raised = raised.saturating_add(self.rules.best_attribute);
        let over = (raised - most).max(0);
        self.given.attributes.insert(best.clone(), raised - over);
        if over == 0 {
            return;
        }
        if !standard(second) || second == best {
            let best = shown(&LifePick::Attribute(best.clone()));
            return self.error(say!(
                "{best} can't be raised that far: choose a second attribute",
                best
            ));
        }
        self.raise(&LifePick::Attribute(second.clone()), over);
    }

    // -- Qualities --

    /// Finds the qualities that a part of the life brought. None can come twice.
    fn qualities(&mut self, place: &Arg, names: &'a [String]) -> Vec<QualityType> {
        let mut types = vec![];
        for own in names {
            let quality = || name("qualities/qualities", own);
            let mut all = self.draft.qualities.iter().filter(|q| !q.free);
            let Some(found) = all.find(|q| quality_name(q) == *own) else {
                self.error(say!(
                    "{place}: the character doesn't have {name}",
                    place,
                    name = quality()
                ));
                continue;
            };
            types.push(found.quality_type);
            if self.named.contains(&own.as_str()) {
                self.error(say!(
                    "{place}: {name} came earlier",
                    place,
                    name = quality()
                ));
            }
            self.named.push(own);
        }
        types
    }

    /// One or two. `opposite`: two have to be a positive and a negative one.
    fn early_qualities(&mut self, part: usize, place: &'static str, needed: bool, opposite: bool) {
        let place = &word(place);
        let types = self.qualities(place, &self.life.early_qualities[part]);
        match types.as_slice() {
            [] if needed => self.warning(say!("{place}: choose one or two qualities", place)),
            [a, b] if opposite && a == b => self.error(say!(
                "{place}: of two qualities, one is positive and one negative",
                place
            )),
            [_, _, _, ..] => self.error(say!("{place}: at most two qualities", place)),
            _ => {}
        }
    }

    // -- Contacts, p. 31 --

    /// Spends contact points. `event`: they only improve contacts.
    fn share(
        &mut self,
        place: &Arg,
        shares: &[ContactShare],
        points: i32,
        types: &[String],
        event: bool,
        known: &mut BTreeMap<String, (i32, i32, Vec<String>)>,
    ) {
        let rules = self.rules;
        let any = event || types.iter().any(|t| t == ANY_TYPE);
        let fits = |kind: &String| match any {
            true => rules.contact_types.contains(kind),
            false => types.contains(kind),
        };
        let mut spent = 0;
        for share in shares {
            let (connection, loyalty) = (i32::from(share.connection), i32::from(share.loyalty));
            spent += connection + loyalty;
            let person = self.life.contacts.iter().find(|c| c.id == share.contact);
            let Some(name) = person.map(|c| &c.name) else {
                self.error(say!("{place}: contact points without a contact", place));
                continue;
            };
            let Some(contact) = known.get_mut(&share.contact) else {
                if event {
                    self.error(say!(
                        "{place}: {name} has to be a contact already",
                        place,
                        name
                    ));
                } else if connection < 1 || loyalty < 1 {
                    self.error(say!(
                        "{place}: {name} needs a point of Connection and one of Loyalty",
                        place,
                        name
                    ));
                } else if !fits(&share.kind) {
                    self.error(say!(
                        "{place}: say what type of contact {name} is",
                        place,
                        name
                    ));
                } else {
                    let new = (connection, loyalty, vec![share.kind.clone()]);
                    known.insert(share.contact.clone(), new);
                }
                continue;
            };
            contact.0 += connection;
            contact.1 += loyalty;
            let gains = !event && !share.kind.is_empty() && !contact.2.contains(&share.kind);
            if gains && fits(&share.kind) && contact.2.len() == 1 {
                contact.2.push(share.kind.clone());
            } else if gains {
                self.error(say!(
                    "{place}: {name} can't become {kind} too",
                    place,
                    name,
                    kind = entry(&share.kind)
                ));
            } else if !any && !contact.2.iter().any(fits) {
                self.error(say!("{place}: {name} is of another type", place, name));
            }
        }
        if spent > points {
            self.error(say!(
                "{place}: {spent} contact points used, of {points}",
                place,
                spent,
                points
            ));
        } else if spent < points {
            let left = points - spent;
            self.warning(say!("{place}: contact points left: {left}", place, left));
        }
    }

    fn contacts(&mut self, known: BTreeMap<String, (i32, i32, Vec<String>)>) {
        let charisma = i32::from(self.draft.attributes.charisma);
        for person in &self.life.contacts {
            let Some((connection, loyalty, types)) = known.get(&person.id) else {
                continue;
            };
            if person.name.trim().is_empty() {
                self.error(say!("Each contact needs a name"));
            }
            let mut value = |what: Arg, given: i32, karma: u8| {
                let rating = given + i32::from(karma);
                self.given.contact_karma += i32::from(karma);
                if rating > CONTACT_MOST {
                    self.error(say!(
                        "{name}: {what} can't be above {most}",
                        name = &person.name,
                        what,
                        most = CONTACT_MOST
                    ));
                } else if karma > 0 && rating > charisma {
                    self.error(say!(
                        "{name}: karma can't raise {what} above Charisma, which is {charisma}",
                        name = &person.name,
                        what,
                        charisma
                    ));
                }
                u8::try_from(rating).unwrap_or(u8::MAX)
            };
            let contact = Contact {
                id: person.id.clone(),
                name: person.name.clone(),
                connection: value(word(k("Connection")), *connection, person.connection_karma),
                loyalty: value(word(k("Loyalty")), *loyalty, person.loyalty_karma),
                archetype: types.join(", "),
                free: true,
                ..Default::default()
            };
            self.given.contacts.push(contact);
        }
    }

    // -- The modules of an adult life, p. 33-48 --

    fn adult_life(&mut self, known: &mut BTreeMap<String, (i32, i32, Vec<String>)>) {
        let steps = &self.life.steps;
        let need = usize::from(self.rules.modules);
        if steps.len() != need {
            let have = steps.len();
            self.error(say!(
                "An adult life has {need} modules, not {have}",
                need,
                have
            ));
        }
        let before = |i: usize, name: &str| steps[..i].iter().any(|s| s.module.name == name);
        let mut repeated = 0;
        for (i, step) in steps.iter().enumerate() {
            let name = &step.module.name;
            let place = say!("{number}. {name}", number = i + 1, name = entry(name));
            let place = place.into_arg();
            repeated += i32::from(before(i, name));
            let first = &step.module.preceded_by;
            if !first.is_empty() && !first.iter().any(|name| before(i, name)) {
                let first = list(first.iter().map(|name| entry(name)), Joint::Or);
                self.warning(say!("{place} should come after {first}", place, first));
            }
            self.step(&place, step);
            let m = &step.module;
            self.share(
                &place,
                &step.contacts,
                m.contact_points,
                &m.contact_types,
                m.event,
                known,
            );
        }
        if repeated > 1 {
            self.error(say!(
                "Only one module can be taken a second time, and none a third"
            ));
        }
    }

    fn step(&mut self, place: &Arg, step: &'a LifeStep) {
        let m = &step.module;
        let talent = first_talent(self.draft);
        use MagicTradition::{Adept, MysticAdept, Technomancer};
        let fits = match m.requires {
            None => true,
            Some(LifeNeed::Awakened) => talent.is_some_and(|t| t != Technomancer),
            Some(LifeNeed::Emerged) => talent == Some(Technomancer),
            Some(LifeNeed::Adept) => matches!(talent, Some(Adept | MysticAdept)),
        };
        if !fits {
            self.error(say!("{place} isn't open to this character", place));
        }
        self.given.nuyen = self.given.nuyen.saturating_add(m.nuyen);
        for (i, choice) in m.choices.iter().enumerate() {
            let picks = step.picks.get(i).map_or(&[][..], Vec::as_slice);
            let need = usize::from(choice.choose);
            if picks.len() != need {
                let left = need.abs_diff(picks.len());
                self.error(match picks.len() < need {
                    true => say!("{place}: choose {left} more", place, left),
                    false => say!("{place}: choose {left} fewer", place, left),
                });
            }
            let elsewhere = step.picks.iter().enumerate().filter(|(j, _)| *j != i);
            let elsewhere: Vec<&LifePick> = elsewhere.flat_map(|(_, p)| p).collect();
            for (j, pick) in picks.iter().enumerate() {
                if !choice.options.iter().any(|o| self.offers(o, pick)) {
                    self.error(say!(
                        "{place}: {pick} can't be chosen",
                        place,
                        pick = shown(pick)
                    ));
                    continue;
                }
                if picks[..j].contains(pick) || (choice.other && elsewhere.contains(&pick)) {
                    self.error(say!(
                        "{place}: {pick} is chosen twice",
                        place,
                        pick = shown(pick)
                    ));
                }
                self.raise(pick, choice.bonus);
            }
        }
        if step.picks.len() > m.choices.len() {
            self.error(say!("{place}: more was chosen than it offers", place));
        }
        self.learn(place, step);
        let types = self.qualities(place, &step.qualities);
        if types.iter().any(|t| !m.quality_types.contains(t)) || types.len() > 1 {
            self.error(say!("{place} doesn't give this quality", place));
        }
        if types.is_empty() && m.quality_needed {
            self.warning(say!(
                "{place}: choose the quality that comes with it",
                place
            ));
        }
        if !m.alignments.is_empty() && !m.alignments.contains(&step.alignment) {
            self.error(say!("{place}: choose an alignment", place));
        }
    }

    fn offers(&self, option: &LifeOption, pick: &LifePick) -> bool {
        // Only those who have Magic or Resonance can raise it.
        if let LifePick::Attribute(field) = pick
            && !self.given.attributes.contains_key(field)
        {
            return false;
        }
        match (option, pick) {
            (LifeOption::Pick(option), pick) => option == pick,
            (LifeOption::Any(LifeAny::Skill), LifePick::Skill(name)) => !name.is_empty(),
            (LifeOption::Any(any), LifePick::Attribute(field)) => match any {
                LifeAny::Skill => false,
                LifeAny::Attribute => standard(field),
                LifeAny::Physical => ATTRIBUTES[..4].iter().any(|a| a.0 == field),
                LifeAny::Mental => ATTRIBUTES[4..].iter().any(|a| a.0 == field),
                LifeAny::Special => special(field),
                LifeAny::Drain => drain_attribute(self.draft) == Some(field.as_str()),
            },
            _ => false,
        }
    }

    /// Knowledge is only suggested: anything can be chosen instead (p. 31).
    fn learn(&mut self, place: &Arg, step: &LifeStep) {
        let m = &step.module;
        let need = usize::from(m.knowledge) + usize::from(m.languages);
        let chosen: Vec<&LifeKnowledge> = step.knowledge.iter().collect();
        if chosen.len() > need {
            self.error(say!(
                "{place}: at most {need} knowledge skills",
                place,
                need
            ));
        } else if chosen.len() < need && !m.knowledge_optional {
            let left = need - chosen.len();
            self.error(say!(
                "{place}: knowledge skills to choose: {left}",
                place,
                left
            ));
        }
        let languages = chosen.iter().filter(|k| k.language).count();
        if chosen.len() == need && languages < usize::from(m.languages) {
            self.error(say!("{place}: choose a language", place));
        }
        for new in chosen {
            let name = new.name.trim();
            if name.is_empty() {
                self.error(say!("{place}: a knowledge skill without a name", place));
                continue;
            }
            let same = |k: &&mut KnowledgeSkill| k.name.eq_ignore_ascii_case(name);
            match self.given.knowledge.iter_mut().find(same) {
                Some(k) if new.language && !k.native && k.rating < LANGUAGE_LEVELS => {
                    k.rating += 1;
                    k.free = k.rating;
                }
                Some(_) => self.error(say!(
                    "{place}: {name} can't be learned any better",
                    place,
                    name
                )),
                None => self.given.knowledge.push(KnowledgeSkill {
                    name: name.to_string(),
                    category: if new.language { LANGUAGE } else { "Knowledge" }.to_string(),
                    rating: 1,
                    free: 1,
                    granted: true,
                    ..Default::default()
                }),
            }
        }
    }

    /// Those who can't start with anything at its highest move a point (p. 138).
    fn moves(&mut self) {
        let (attributes, skills) = self.traits.at_maximum();
        let mut wrong = vec![];
        let attribute_most = |name: &str| self.traits.attribute_range(self.limits, name).1;
        let skill_most = |name: &str| self.traits.skill_maximum(name, MOST_AT_CREATION);
        // Attributes are words of our own, skills are not.
        let mut go = |all: &mut BTreeMap<String, i32>,
                      step: &Option<LifeMove>,
                      may: bool,
                      most: &dyn Fn(&str) -> i32,
                      shown: &dyn Fn(&str) -> Arg| {
            let Some(LifeMove { from, to }) = step else {
                return;
            };
            let highest = all.get(from).is_some_and(|v| *v >= most(from));
            if !may || !highest || from == to || to.is_empty() || special(from) || special(to) {
                wrong.push(shown(from));
                return;
            }
            *all.entry(from.clone()).or_default() -= 1;
            *all.entry(to.clone()).or_default() += 1;
        };
        let given = &mut self.given;
        go(
            &mut given.attributes,
            &self.life.attribute_moved,
            attributes == 0,
            &attribute_most,
            &within_sentence,
        );
        go(
            &mut given.skills,
            &self.life.skill_moved,
            skills == 0,
            &skill_most,
            &|name| skill_name(name),
        );
        for name in wrong {
            self.error(say!("No point can be moved from {name}", name));
        }
    }
}

fn given(draft: &CharacterDraft, rules: &Sr6LifePath) -> Option<Given> {
    let empty = Sr6Life::default();
    let mut path = Path {
        draft,
        rules,
        life: draft.purchases.sr6.life.as_ref().unwrap_or(&empty),
        limits: draft.racial_limits.as_ref()?,
        traits: Traits::of(&draft.qualities),
        given: Given::default(),
        named: vec![],
    };
    path.born();
    path.childhood();
    path.coming_of_age();
    path.moves();
    Some(path.given)
}

/// p. 31. Spells, forms and powers count from Magic or Resonance as it is when play starts.
pub fn start(draft: &CharacterDraft, rules: &Sr6LifePath) -> Option<Start> {
    let given = given(draft, rules)?;
    let (value, lost) = raised(draft);
    let mystic = draft.magic_tradition == Some(MagicTradition::MysticAdept);
    let powers = i32::from(draft.purchases.power_points.unwrap_or(0));
    let free = match mystic {
        // What Essence takes, it takes of the power points first (core p. 158).
        true => value - powers.max(lost),
        false => value - lost,
    };
    let learning = match learns(draft.magic_tradition) {
        true => Learning {
            free: free.max(0),
            most: LEARNED_PER_POINT * (value - lost).max(0),
        },
        false => Learning::default(),
    };
    Some(Start {
        nuyen: given.nuyen,
        metatype_karma: draft.racial_limits.as_ref().map_or(0, |l| l.cost),
        talent: rating(&rules.talents, first_talent(draft)),
        learning,
        most_for_powers: if mystic { value } else { 0 },
        problems: given.errors.clone(),
        life: Some(given),
        ..Default::default()
    })
}

/// What karma pays for a knowledge skill beyond what the life gave.
pub fn knowledge_karma(k: &KnowledgeSkill, (new, level): (i32, i32)) -> i32 {
    let bought = i32::from(k.rating) - i32::from(k.free);
    match k.category.as_str() {
        _ if k.native => 0,
        LANGUAGE if k.granted => level * bought.max(0),
        LANGUAGE => new + level * (i32::from(k.rating) - 1).max(0),
        _ if k.granted => 0,
        _ => KNOWLEDGE,
    }
}

fn rules_of(draft: &CharacterDraft) -> Option<&Sr6LifePath> {
    match draft.build.as_ref()?.sr6_method.as_ref()? {
        Sr6Method::LifePath(rules) => Some(rules),
        _ => None,
    }
}

fn clamped(value: i32) -> u8 {
    value.clamp(0, u8::MAX.into()) as u8
}

/// Works out what the life gives, and adds what karma bought. None: this draft has no life path.
pub fn apply(draft: &mut CharacterDraft, facts: &[SkillFacts]) -> Option<LifeResult> {
    let rules = rules_of(draft)?.clone();
    forget_strays(draft);
    let given = given(draft, &rules)?;
    let mut attributes = serde_json::to_value(&draft.attributes).expect("plain numbers");
    for (field, _, _) in ATTRIBUTES.iter().chain(&SPECIAL) {
        let karma = draft.purchases.attribute_karma.get(*field).copied();
        // An infection adds to what the life gave, and can awaken someone.
        let limits = draft.racial_limits.as_ref()?;
        let infection = infected::change(&draft.qualities, limits, field);
        let value = given.attributes.get(*field).copied();
        let value = value.or((infection > 0).then_some(0));
        let by = brought::change(&draft.qualities, field);
        let more = infection.saturating_add(karma.unwrap_or(0).into());
        let more = more.saturating_add(by);
        // A quality takes nobody below 1.
        let least = i32::from(by < 0);
        let value = value.map(|v| clamped(v.saturating_add(more).max(least)));
        attributes[*field] = value.into();
    }
    draft.attributes = serde_json::from_value(attributes).expect("the same fields");
    apply_skills(draft, &given, facts);
    apply_knowledge(draft, &given);
    let (attributes, skills) = Traits::of(&draft.qualities).at_maximum();
    // They depend on Charisma, which is known only now.
    let mut contacts = self::given(draft, &rules)?.contacts;
    let brought = draft.contacts.drain(..);
    contacts.extend(brought.filter(|c| !c.brought_by.is_empty()));
    draft.contacts = contacts;
    brought::settle(draft);
    Some(LifeResult {
        attributes: draft.attributes.clone(),
        skills: draft.skills.clone(),
        knowledge_skills: draft.knowledge_skills.clone(),
        contacts: draft.contacts.clone(),
        life: draft.purchases.sr6.life.clone().unwrap_or_default(),
        drain_attribute: drain_attribute(draft).map(str::to_string),
        moves_attribute: attributes == 0,
        moves_skill: skills == 0,
    })
}

/// Qualities that were given up, and contacts that nothing pays for any more.
fn forget_strays(draft: &mut CharacterDraft) {
    let Some(life) = &mut draft.purchases.sr6.life else {
        return;
    };
    let chosen = draft.qualities.iter().filter(|q| !q.free);
    let names: Vec<String> = chosen.map(quality_name).collect();
    let steps = life.steps.iter_mut().map(|s| &mut s.qualities);
    for list in life.early_qualities.iter_mut().chain(steps) {
        list.retain(|name| names.contains(name));
    }
    let shares = life.steps.iter().flat_map(|s| &s.contacts);
    let paid: Vec<&String> = life
        .first_contact
        .iter()
        .chain(shares)
        .map(|s| &s.contact)
        .collect();
    life.contacts.retain(|c| paid.contains(&&c.id));
}

fn apply_skills(draft: &mut CharacterDraft, given: &Given, facts: &[SkillFacts]) {
    for name in given.skills.keys() {
        let known = draft.skills.iter().any(|s| s.name == *name);
        let fact = facts.iter().find(|f| f.name == *name && !f.knowledge);
        if let (false, Some(fact)) = (known, fact) {
            draft.skills.push(Skill {
                id: name.clone(),
                name: name.clone(),
                linked_attribute: fact.attribute.clone(),
                category: fact.category.clone(),
                exotic: fact.exotic,
                ..Default::default()
            });
        }
    }
    for skill in &mut draft.skills {
        skill.rating = clamped(given.skill(&skill.name).saturating_add(skill.karma.into()));
        for special in &mut skill.specializations {
            special.karma = true;
        }
    }
    draft.skills.retain(|s| s.rating > 0);
}

fn apply_knowledge(draft: &mut CharacterDraft, given: &Given) {
    let old = std::mem::take(&mut draft.knowledge_skills);
    let mut all = given.knowledge.clone();
    for k in &mut all {
        let before = old.iter().find(|o| o.granted && o.name == k.name);
        // Levels of a language that karma bought.
        let bought = before.map_or(0, |o| o.rating.saturating_sub(o.free));
        if k.category == LANGUAGE && !k.native {
            k.rating = k.rating.saturating_add(bought).min(LANGUAGE_LEVELS);
        }
    }
    let own = old.into_iter().filter(|o| !o.granted);
    let own = own.filter(|o| !given.knowledge.iter().any(|k| k.name == o.name));
    all.extend(own);
    draft.knowledge_skills = all;
}

/// What follows from a life, for the screen.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct LifeResult {
    pub attributes: crate::model::attributes::Attributes,
    pub skills: Vec<Skill>,
    pub knowledge_skills: Vec<KnowledgeSkill>,
    pub contacts: Vec<Contact>,
    pub life: Sr6Life,
    /// By its field.
    pub drain_attribute: Option<String>,
    /// Whether a point has to move from an attribute, or a skill, at its highest.
    pub moves_attribute: bool,
    pub moves_skill: bool,
}

/// A quality that starts a path which a module offers. It isn't one of the six qualities
/// that a character starts with at most (p. 47).
pub fn starts_path(base: &CharacterBase, q: &Quality) -> bool {
    let path = q.data.as_ref().and_then(|d| d["qualityPath"].as_str());
    let steps = base.purchases.sr6.life.iter().flat_map(|l| &l.steps);
    path.is_some_and(|path| {
        !path.is_empty() && steps.map(|s| &s.module.quality_path).any(|p| p == path)
    })
}

/// What was chosen and the app can't do yet.
pub fn unapplied(base: &CharacterBase) -> Vec<Said> {
    let steps = base.purchases.sr6.life.iter().flat_map(|l| &l.steps);
    let mut notes = vec![];
    for step in steps {
        let (book, page) = (&step.module.source, &step.module.page);
        let arts = step.martial_arts.trim();
        // Once one of them is learned, nobody needs to be told.
        let learned = base.items.iter().filter(|i| is_art(i));
        let mut names = learned.flat_map(|i| [i].into_iter().chain(&i.children));
        let done = names.any(|i| arts.to_lowercase().contains(&i.name.to_lowercase()));
        if step.module.martial_arts && !arts.is_empty() && !done {
            notes.push(say!(
                "Martial arts ({arts}): not bought, see {book} p. {page}",
                arts,
                book,
                page
            ));
        }
        let goal = step.quality_path.trim();
        let started = base.qualities.iter().any(|q| starts_path(base, q));
        if !step.module.quality_path.is_empty() && !goal.is_empty() && !started {
            notes.push(say!(
                "{path} ({goal}): not started, see {book} p. {page}",
                path = entry(&step.module.quality_path),
                goal,
                book,
                page
            ));
        }
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sr6_magic::spells;
    use crate::model::items::OwnedItem;
    use crate::model::{
        build::BuildMethod,
        sr6::Sr6Talent,
        sr6_life::{LifeContact, LifePathModule},
        validation::ValidationSeverity,
    };
    use crate::rules::sr6_creation::{budget, tests::blank, validate};
    use serde_json::json;

    const SKILLS: [&str; 5] = ["Dig", "Climb", "Hum", "Hide", "Juggle"];

    fn facts() -> Vec<SkillFacts> {
        let fact = |name: &str| SkillFacts {
            name: name.to_string(),
            attribute: "STR".to_string(),
            exotic: name == "Juggle",
            ..Default::default()
        };
        SKILLS.map(fact).to_vec()
    }

    fn module(data: serde_json::Value) -> LifePathModule {
        serde_json::from_value(data).unwrap()
    }

    /// Two choices, two contact points and a knowledge skill.
    fn miner() -> LifeStep {
        LifeStep {
            module: module(json!({
                "name": "Miner", "nuyen": 300, "contact_points": 2,
                "contact_types": ["Miner", "Cook"], "knowledge": 1,
                "choices": [
                    {"choose": 1, "bonus": 1,
                     "options": [{"attribute": "strength"}, {"attribute": "magic"}, "mental"]},
                    {"choose": 2, "bonus": 1, "options": ["skill"], "other": true},
                ],
            })),
            picks: vec![
                vec![attribute("strength")],
                vec![skill("Dig"), skill("Climb")],
            ],
            knowledge: vec![know("Ores", false)],
            contacts: vec![share("bo", 1, 1, "")],
            ..Default::default()
        }
    }

    fn attribute(name: &str) -> LifePick {
        LifePick::Attribute(name.to_string())
    }

    fn skill(name: &str) -> LifePick {
        LifePick::Skill(name.to_string())
    }

    fn know(name: &str, language: bool) -> LifeKnowledge {
        LifeKnowledge {
            name: name.to_string(),
            language,
        }
    }

    fn share(contact: &str, connection: u8, loyalty: u8, kind: &str) -> ContactShare {
        ContactShare {
            contact: contact.to_string(),
            connection,
            loyalty,
            kind: kind.to_string(),
        }
    }

    fn person(id: &str) -> LifeContact {
        LifeContact {
            id: id.to_string(),
            name: id.to_uppercase(),
            ..Default::default()
        }
    }

    /// Invented numbers. The metatype's Body and Strength go above 6.
    fn draft(talent: Option<MagicTradition>, steps: Vec<LifeStep>) -> CharacterDraft {
        let mut draft = blank();
        let build = draft.build.as_mut().unwrap();
        build.method = BuildMethod::LifeModules;
        build.sr6 = None;
        let talents = [
            (MagicTradition::Magician, 1),
            (MagicTradition::MysticAdept, 1),
            (MagicTradition::Technomancer, 2),
        ];
        build.sr6_method = Some(Sr6Method::LifePath(Sr6LifePath {
            talents: talents
                .map(|(tradition, rating)| Sr6Talent { tradition, rating })
                .to_vec(),
            attribute_start: 1,
            high_attribute_start: 3,
            mundane_edge: 2,
            childhood_skills: ["Dig", "Climb", "Hum"].map(String::from).to_vec(),
            childhood_picks: 2,
            childhood_rank: 1,
            strongest_rank: 3,
            strongest_childhood_rank: 5,
            best_attribute: 3,
            nuyen: 1_000,
            contact_types: ["Miner", "Cook", "Poet"].map(String::from).to_vec(),
            contact_points: 3,
            modules: steps.len() as u8,
        }));
        draft.priority_selection = None;
        draft.magic_tradition = talent;
        draft.purchases.sr6.life = Some(Sr6Life {
            nationality: "Below".to_string(),
            native_language: "Molish".to_string(),
            childhood_skills: vec!["Dig".to_string(), "Hum".to_string()],
            home: "Shaft 9".to_string(),
            strongest_skill: "Dig".to_string(),
            best_attribute: "strength".to_string(),
            contacts: vec![person("bo")],
            first_contact: vec![share("bo", 2, 1, "Miner")],
            steps,
            ..Default::default()
        });
        draft
    }

    fn life(draft: &mut CharacterDraft) -> &mut Sr6Life {
        draft.purchases.sr6.life.as_mut().unwrap()
    }

    fn settled(mut draft: CharacterDraft) -> CharacterDraft {
        apply(&mut draft, &facts()).unwrap();
        draft
    }

    fn errors(draft: &CharacterDraft) -> Vec<String> {
        let all = validate(draft).into_iter();
        let errors = all.filter(|e| e.severity == ValidationSeverity::Error);
        let errors = errors.map(|e| String::from(e.message));
        errors.filter(|e| !e.contains("nuyen left")).collect()
    }

    fn wrong(draft: CharacterDraft, what: &str) {
        let found = errors(&settled(draft));
        assert!(found.iter().any(|e| e.contains(what)), "{what}: {found:?}");
    }

    fn warned(draft: &CharacterDraft, what: &str) -> bool {
        validate(draft).iter().any(|e| e.message.contains(what))
    }

    fn karma(draft: &CharacterDraft) -> i64 {
        let line = budget(draft).into_iter().find(|b| b.key == "karma");
        line.unwrap().spent
    }

    fn rank(draft: &CharacterDraft, name: &str) -> u8 {
        let found = draft.skills.iter().find(|s| s.name == name);
        found.map_or(0, |s| s.rating)
    }

    #[test]
    fn what_a_quality_brings_goes_with_any_life() {
        let mut d = draft(None, vec![miner()]);
        let before = settled(d.clone());
        d.qualities = vec![crate::model::qualities::Quality {
            id: "pals".to_string(),
            name: "Pals".to_string(),
            choice: "BO".to_string(),
            data: Some(json!({"id": "pals", "arts": {
                "contact": {"archetype": "Digger", "connection": 5, "loyalty": 1},
                "raisesConnection": {"": 2},
                "attributes": {"body": 1, "charisma": -1},
                "knowledge": [{"name": "Wormish", "category": "Language", "native": true}],
            }})),
            ..Default::default()
        }];
        let mut d = settled(d);
        assert_eq!(errors(&d), Vec::<String>::new());
        assert_eq!(karma(&d), karma(&before));
        assert_eq!((d.contacts.len(), d.knowledge_skills.len()), (2, 4));
        assert_eq!(d.contacts[0].connection, before.contacts[0].connection + 2);
        assert_eq!(d.attributes.body, before.attributes.body + 1);
        // What the player wrote about them stays.
        d.contacts[1].name = "Cy".to_string();
        let d = settled(d);
        assert_eq!((d.contacts.len(), d.contacts[1].name.as_str()), (2, "Cy"));
        assert_eq!(errors(&d), Vec::<String>::new());
    }

    #[test]
    fn a_life_gives_attributes_skills_and_the_rest() {
        let d = settled(draft(None, vec![miner()]));
        assert_eq!(errors(&d), Vec::<String>::new());
        let a = &d.attributes;
        // Both start higher; the best attribute and the module raise one of them.
        assert_eq!((a.body, a.strength), (3, 7));
        assert_eq!((a.agility, a.edge, a.magic), (1, 3, None));
        // Learned as a child, chosen as the strongest, and the module.
        let ranks = SKILLS.map(|name| rank(&d, name));
        assert_eq!(ranks, [6, 1, 1, 0, 0]);
        let known = d.knowledge_skills.iter().map(|k| k.name.as_str());
        let known: Vec<&str> = known.collect();
        assert_eq!(known, ["Molish", "Area Knowledge: Shaft 9", "Ores"]);
        let contact = &d.contacts[0];
        assert_eq!((contact.connection, contact.loyalty), (3, 2));
        assert_eq!(contact.archetype, "Miner");
        assert_eq!(karma(&d), 0);
        let lines = budget(&d);
        let keys: Vec<&str> = lines.iter().map(|b| b.key.as_str()).collect();
        assert_eq!(keys, ["karma", "resources"]);
        assert_eq!(lines[1].available, Some(1_300));
        // Nothing changes when it is worked out again.
        let again = settled(d.clone());
        assert_eq!(again.attributes.strength, 7);
        assert_eq!(again.contacts, d.contacts);
    }

    #[test]
    fn what_the_modules_did_not_give_costs_karma() {
        let mut d = draft(None, vec![miner()]);
        d.purchases.attribute_karma = [("logic".to_string(), 2)].into();
        let bought = |name: &str, karma| Skill {
            name: name.to_string(),
            linked_attribute: "STR".to_string(),
            karma,
            ..Default::default()
        };
        d.skills = vec![bought("Hide", 1), bought("Hum", 1)];
        d.knowledge_skills = vec![
            KnowledgeSkill {
                name: "Songs".to_string(),
                category: "Knowledge".to_string(),
                rating: 1,
                ..Default::default()
            },
            KnowledgeSkill {
                name: "Batish".to_string(),
                category: LANGUAGE.to_string(),
                rating: 2,
                ..Default::default()
            },
        ];
        life(&mut d).contacts[0].loyalty_karma = 1;
        let mut d = settled(d);
        assert_eq!((d.attributes.logic, rank(&d, "Hum")), (3, 2));
        // Attribute, a new skill, a better one, two kinds of knowledge and the contact.
        assert_eq!(karma(&d), (10 + 15) + 5 + 10 + 3 + (3 + 2) + 1);
        // But not above Charisma.
        let found = errors(&d);
        assert!(found[0].contains("above Charisma, which is 1"), "{found:?}");
        // An attribute that nothing paid for is noticed.
        d.attributes.reaction += 1;
        assert!(errors(&d).iter().any(|e| e.contains("1 attribute points")));
        d.skills.retain(|s| s.name != "Dig");
        assert!(errors(&d).iter().any(|e| e.contains("no such skill")));
    }

    #[test]
    fn every_choice_has_to_be_made_as_the_module_offers_it() {
        let with = |change: fn(&mut LifeStep)| {
            let mut step = miner();
            change(&mut step);
            draft(None, vec![step])
        };
        wrong(with(|s| s.picks.clear()), "choose 1 more");
        wrong(with(|s| s.picks[0] = vec![attribute("body")]), "Body can't");
        wrong(
            with(|s| s.picks[0] = vec![attribute("magic")]),
            "Magic can't",
        );
        wrong(
            with(|s| s.picks[1][1] = skill("Dig")),
            "Dig is chosen twice",
        );
        wrong(
            with(|s| s.knowledge.clear()),
            "knowledge skills to choose: 1",
        );
        let same = |s: &mut LifeStep| s.knowledge[0].name = "area knowledge: shaft 9".to_string();
        wrong(with(same), "learned any better");
    }

    #[test]
    fn nothing_goes_above_its_highest() {
        let mut step = miner();
        step.module.choices[0].bonus = 9;
        wrong(
            draft(None, vec![step]),
            "raises it to 15, but 7 is the most",
        );
    }

    #[test]
    fn a_life_has_so_many_modules_and_one_can_come_twice() {
        let step = |name: &str| {
            let mut step = LifeStep::default();
            step.module.name = name.to_string();
            step
        };
        let twice = draft(None, vec![step("A"), step("A"), step("B")]);
        assert_eq!(errors(&settled(twice)), Vec::<String>::new());
        let names = ["A", "A", "B", "B"];
        wrong(draft(None, names.map(step).to_vec()), "a second time");
        wrong(draft(None, ["A"; 3].map(step).to_vec()), "a second time");
        let mut short = draft(None, vec![step("A"), step("B")]);
        life(&mut short).steps.pop();
        wrong(short, "has 2 modules, not 1");
        let mut late = step("A");
        late.module.preceded_by = vec!["B".to_string()];
        let d = settled(draft(None, vec![late, step("B")]));
        assert!(warned(&d, "should come after B"));
    }

    #[test]
    fn contacts_belong_to_the_types_of_a_module() {
        let spend = |shares: Vec<ContactShare>, event: bool| {
            let mut step = miner();
            step.contacts = shares;
            step.module.event = event;
            let mut d = draft(None, vec![step]);
            life(&mut d).contacts.push(person("cy"));
            d
        };
        let found = |d| {
            let d = settled(d);
            assert_eq!(errors(&d), Vec::<String>::new());
            let all = d.contacts.into_iter();
            all.map(|c| (c.connection, c.loyalty, c.archetype))
                .collect::<Vec<_>>()
        };
        let known = |c, l, t: &str| (c, l, t.to_string());
        let d = spend(vec![share("cy", 1, 1, "Cook")], false);
        assert_eq!(found(d), [known(2, 1, "Miner"), known(1, 1, "Cook")]);
        let d = spend(vec![share("bo", 2, 0, "Cook")], false);
        assert_eq!(found(d), [known(4, 1, "Miner, Cook")]);
        wrong(
            spend(vec![share("cy", 2, 0, "Cook")], false),
            "one of Loyalty",
        );
        wrong(spend(vec![share("cy", 1, 1, "Poet")], false), "what type");
        wrong(spend(vec![share("cy", 1, 1, "Cook")], true), "already");
        wrong(
            spend(vec![share("bo", 2, 1, "")], false),
            "3 contact points",
        );
        let mut poet = spend(vec![share("bo", 1, 1, "")], false);
        life(&mut poet).first_contact[0].kind = "Poet".to_string();
        wrong(poet.clone(), "of another type");
        // What happened to someone doesn't ask for a type.
        life(&mut poet).steps[0].module.event = true;
        assert_eq!(found(poet), [known(3, 2, "Poet")]);
        let mut high = spend(vec![share("bo", 1, 1, "")], false);
        life(&mut high).first_contact[0].connection = 9;
        wrong(high, "Connection can't be above 8");
    }

    #[test]
    fn what_the_best_attribute_has_no_room_for_goes_to_another() {
        let mut d = draft(None, vec![miner()]);
        let build = d.build.as_mut().unwrap();
        if let Some(Sr6Method::LifePath(rules)) = &mut build.sr6_method {
            rules.best_attribute = 7;
        }
        life(&mut d).best_attribute = "logic".to_string();
        wrong(d.clone(), "choose a second attribute");
        life(&mut d).second_attribute = "agility".to_string();
        let d = settled(d);
        assert_eq!((d.attributes.logic, d.attributes.agility), (6, 3));
    }

    fn quality(name: &str, cost: i32, effects: serde_json::Value) -> Quality {
        Quality {
            name: name.to_string(),
            quality_type: match cost < 0 {
                true => QualityType::Negative,
                false => QualityType::Positive,
            },
            cost,
            data: Some(json!({"id": name, "effects": effects})),
            ..Default::default()
        }
    }

    #[test]
    fn qualities_come_with_a_part_of_the_life() {
        let mut d = draft(None, vec![miner()]);
        d.qualities = vec![
            quality("Tall", 4, json!({})),
            quality("Loud", -30, json!({})),
            quality("Neat", 5, json!({})),
        ];
        let list = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        life(&mut d).early_qualities[0] = list(&["Tall", "Loud"]);
        let settled_draft = settled(d.clone());
        assert_eq!(errors(&settled_draft), Vec::<String>::new());
        assert!(warned(&settled_draft, "Coming of age: choose one or two"));
        // More than 20 karma isn't had.
        assert_eq!(karma(&settled_draft), -20);
        assert!(warned(&settled_draft, "1 more don't count"));

        life(&mut d).early_qualities[0] = list(&["Tall", "Neat"]);
        wrong(d.clone(), "one is positive and one negative");
        life(&mut d).early_qualities[0] = list(&["Tall"]);
        life(&mut d).steps[0].qualities = list(&["Neat"]);
        wrong(d.clone(), "doesn't give this quality");
        life(&mut d).steps[0].module.quality_types = vec![QualityType::Positive];
        assert_eq!(errors(&settled(d.clone())), Vec::<String>::new());
        life(&mut d).steps[0].qualities = list(&["Tall"]);
        wrong(d.clone(), "came earlier");
        // Given up: the life forgets it.
        d.qualities.remove(0);
        let d = settled(d);
        assert!(d.purchases.sr6.life.unwrap().steps[0].qualities.is_empty());
    }

    #[test]
    fn languages_grow_with_each_module() {
        let mut step = miner();
        step.module.knowledge = 2;
        step.module.languages = 1;
        step.knowledge = vec![
            know("Batish", true),
            know("Ores", false),
            know("Batish", true),
        ];
        let mut d = settled(draft(None, vec![step.clone()]));
        assert_eq!(errors(&d), Vec::<String>::new());
        assert_eq!((d.knowledge_skills[2].rating, karma(&d)), (2, 0));
        // One more level, for karma.
        d.knowledge_skills[2].rating = 3;
        let d = settled(d);
        assert_eq!((d.knowledge_skills[2].rating, karma(&d)), (3, 2));
        step.knowledge[0] = know("Molish", true);
        wrong(draft(None, vec![step.clone()]), "learned any better");
        step.knowledge = vec![know("Ores", false), know("Rust", false), know("Fog", false)];
        wrong(draft(None, vec![step]), "choose a language");
    }

    #[test]
    fn magic_brings_as_many_spells_and_powers() {
        let mut step = miner();
        step.picks[0] = vec![attribute("magic")];
        let mut d = draft(Some(MagicTradition::MysticAdept), vec![step.clone()]);
        d.purchases.attribute_karma = [("magic".to_string(), 2)].into();
        d.purchases.power_points = Some(3);
        let mut d = settled(d);
        assert_eq!(d.attributes.magic, Some(4));
        let start = spells::start(&d);
        assert_eq!((start.free, start.spells.available), (1, 8));
        assert_eq!(start.most_for_powers, 4);
        let before = karma(&d);
        d.spells = ["a", "b", "c"].map(spells::tests::hum).to_vec();
        assert_eq!(karma(&d) - before, 10);
        // It has no Resonance to raise, and some modules aren't for everyone.
        step.module.requires = Some(LifeNeed::Emerged);
        let d = draft(Some(MagicTradition::Magician), vec![step.clone()]);
        wrong(d, "isn't open");
        step.module.requires = None;
        let d = draft(Some(MagicTradition::Technomancer), vec![step]);
        wrong(d, "Magic can't be chosen");
    }

    #[test]
    fn those_without_anything_at_its_highest_move_a_point() {
        let mut d = draft(None, vec![miner()]);
        life(&mut d).skill_moved = Some(LifeMove {
            from: "Dig".to_string(),
            to: "Hide".to_string(),
        });
        wrong(d.clone(), "No point can be moved from Dig");
        d.qualities = vec![quality("Lazy", -3, json!({"skillsAtMaximum": 0}))];
        let d = settled(d);
        assert_eq!((rank(&d, "Dig"), rank(&d, "Hide")), (5, 1));
        // Only what is at its highest.
        let mut other = d.clone();
        life(&mut other).skill_moved.as_mut().unwrap().from = "Climb".to_string();
        wrong(other, "No point can be moved from Climb");
        assert_eq!(errors(&d), Vec::<String>::new());
    }

    /// The books' entries, our words and what the player wrote are different things in a sentence.
    #[test]
    fn its_problems_can_be_said_in_other_languages() {
        let mut step = miner();
        step.picks[0].clear();
        step.module.preceded_by = vec!["A".to_string(), "B".to_string()];
        let d = settled(draft(None, vec![step.clone()]));
        let all = validate(&d);
        let said = |what: &str| all.iter().find(|e| e.message.contains(what));
        let more = &said("choose 1 more").unwrap().message;
        assert_eq!(more.template(), "{place}: choose {left} more");
        let place = say!(
            "{number}. {name}",
            number = 1,
            name = name("", &step.module.name)
        );
        assert_eq!(more.args()["place"], place.into_arg());
        let after = &said("should come after A or B").unwrap().message;
        let either = list([name("", "A"), name("", "B")], Joint::Or);
        assert_eq!(after.args()["first"], either);
        let birth = &said("At birth").unwrap().message;
        assert_eq!(birth.args()["place"], word("At birth"));
        // The page and the player's own words go into the note.
        step.module.martial_arts = true;
        step.martial_arts = "Mole Kick".to_string();
        let note = &unapplied(&draft(None, vec![step]).as_base())[0];
        assert_eq!(
            note.template(),
            "Martial arts ({arts}): not bought, see {book} p. {page}"
        );
        assert_eq!(note.args()["arts"], "Mole Kick".into_arg());
    }

    #[test]
    fn exotic_weapons_wait_for_their_name() {
        let mut step = miner();
        step.picks[1][1] = skill("Juggle");
        let d = settled(draft(None, vec![step]));
        assert_eq!(errors(&d), Vec::<String>::new());
        assert!(warned(&d, "say which weapon"));
    }

    #[test]
    fn what_the_app_cannot_do_is_said() {
        let mut step = miner();
        step.module.martial_arts = true;
        step.module.quality_path = "Path of Dust".to_string();
        let mut d = draft(None, vec![step]);
        assert!(unapplied(&d.as_base()).is_empty());
        life(&mut d).steps[0].martial_arts = "Mole Kick".to_string();
        life(&mut d).steps[0].quality_path = "Dig deeper".to_string();
        let notes = unapplied(&d.as_base());
        assert!(notes[0].contains("Mole Kick"));
        let mut base = d.as_base();
        base.items = vec![OwnedItem {
            kind: "martialarts/martialarts".to_string(),
            name: "Mole kick".to_string(),
            data: serde_json::json!({"art": {}}),
            ..Default::default()
        }];
        assert_eq!(unapplied(&base).len(), notes.len() - 1);
        assert!(notes[1].contains("Path of Dust (Dig deeper): not started"));
    }

    fn plain(name: &str, data: serde_json::Value) -> Quality {
        Quality {
            id: name.to_string(),
            name: name.to_string(),
            data: Some(data),
            ..Default::default()
        }
    }

    /// p. 46-47
    #[test]
    fn a_path_that_the_life_starts_is_beyond_the_six_qualities() {
        let mut d = draft(None, vec![miner()]);
        d.qualities = (0..6)
            .map(|i| plain(&format!("Q{i}"), json!({"id": i.to_string()})))
            .collect();
        let start =
            json!({"id": "dusty", "qualityPath": "Path of Dust", "arts": {"paysLater": true}});
        d.qualities.push(plain("Dusty", start));
        let too_many =
            |d: &CharacterDraft| errors(d).iter().any(|e| e.contains("At most 6 qualities"));
        assert!(too_many(&settled(d.clone())));
        let module = &mut life(&mut d).steps[0];
        module.module.quality_path = "Path of Dust".to_string();
        module.quality_path = "Dig deeper".to_string();
        assert!(!too_many(&settled(d.clone())));
        assert!(unapplied(&d.as_base()).is_empty());
        d.qualities.push(plain("Q7", json!({"id": "7"})));
        assert!(too_many(&settled(d)));
    }

    /// p. 104-106
    #[test]
    fn an_infection_comes_on_top_of_the_life() {
        let before = settled(draft(None, vec![miner()]));
        let mut d = draft(None, vec![miner()]);
        d.qualities.push(plain(
            "Rot",
            json!({
                "id": "rot", "karma": "0",
                "infectedMaximums": {d.metatype.name(): {"bod": 11, "agi": 9, "rea": 9, "str": 9,
                    "wil": 9, "log": 9, "int": 9, "cha": 9}},
                "picks": {"physical": ["body", "body"], "mental": ["logic", "charisma"]},
                "arts": {"infection": {"strain": "II", "attributes": {"strength": -1},
                    "awakens": "Adept"}},
            }),
        ));
        d.magic_tradition = Some(MagicTradition::Adept);
        let d = settled(d);
        let (was, now) = (&before.attributes, &d.attributes);
        assert_eq!(now.body, was.body + 2);
        assert_eq!(now.strength, was.strength - 1);
        assert_eq!((now.logic, now.charisma), (was.logic + 1, was.charisma + 1));
        // It had no magic in life, so it got what the mundane get.
        assert_eq!((now.edge, now.magic), (was.edge, Some(1)));
        let talent = errors(&d)
            .into_iter()
            .filter(|e| e.contains("talent") || e.contains("Magic"));
        assert_eq!(talent.collect::<Vec<_>>(), Vec::<String>::new());
        assert_eq!(settled(d.clone()).attributes.body, d.attributes.body);
    }
}
