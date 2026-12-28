//! SR6: what karma can raise, at creation and in play. Core p. 68-69.

use super::downtime;
use super::habits;
use super::learning::{Learning, Raise};
use super::pools::SkillFacts;
use super::sr6::{
    ATTRIBUTES, EXPERT, LANGUAGE, SPECIAL, SPECIALIZED, Traits, attribute, skill_blocked,
};
use super::sr6_arts;
use super::sr6_change;
use super::sr6_fighting;
use super::sr6_magic::{self, foci, grades, tradition::is_magical};
use super::sr6_matrix::{emerged::raised_limit, learning as resonance};
use crate::ledger::events::LedgerEvent;
use crate::model::rule_table::Rule;
use crate::model::said::{self, Arg, Said, k, skill_name, word};
use crate::model::{
    character::ComputedCharacter,
    skills::{Skill, Specialization},
};
use crate::rules::{
    martial_arts::Prices,
    sr6_creation::{EXPERTISE, KNOWLEDGE, MOST_AT_CREATION, SPECIALIZATION, levels},
};
use crate::say;

/// Ranks it takes to become an expert.
const EXPERT_FROM: u8 = 5;

fn has(all: &[Specialization], bonus: u8) -> bool {
    all.iter().any(|s| s.bonus == bonus)
}

fn raise(name: &str, from: u8, most: i32, reason: Option<Said>) -> Raise {
    let at_most = i32::from(from) >= most;
    let at_most = at_most.then(|| say!("at its highest"));
    Raise {
        name: name.to_string(),
        from,
        most,
        karma: levels(from.into(), i32::from(from) + 1),
        blocked: reason.or(at_most).unwrap_or_default(),
        ..Default::default()
    }
}

fn skill(c: &ComputedCharacter, traits: &Traits, fact: &SkillFacts, creation: bool) -> Raise {
    let own = c.base.skills.iter().find(|s| s.name == fact.name);
    let from = own.map_or(0, |s| s.rating);
    let rules = c.base.rules();
    let usual = match creation {
        true => MOST_AT_CREATION,
        // Those of the Companion p. 153 are off unless the table wants them.
        false => rules.get(Rule::SkillInPlay),
    };
    let most = traits.skill_maximum(&fact.name, usual);
    let reason = skill_blocked(c.base.magic_tradition, traits, &fact.name, &fact.attribute);
    let special = own.map(|s| s.specializations.as_slice()).unwrap_or(&[]);
    // The first has to become an expertise before there can be another (p. 69).
    let room = match creation {
        _ if rules.on(Rule::FreeSpecializations) => true,
        true => special.is_empty(),
        false => !has(special, SPECIALIZED),
    };
    let expert = !creation
        && !fact.exotic
        && from >= EXPERT_FROM
        && has(special, SPECIALIZED)
        && !has(special, EXPERT);
    Raise {
        attribute: fact.attribute.clone(),
        category: fact.category.clone(),
        exotic: fact.exotic,
        specialization: (from > 0 && (room || fact.exotic)).then_some(SPECIALIZATION),
        expertise: expert.then_some(EXPERTISE),
        suggestions: fact.specializations.clone(),
        ..raise(&fact.name, from, most, reason)
    }
}

fn knowledge(c: &ComputedCharacter, traits: &Traits) -> Vec<Raise> {
    let ((_, karma), levels) = traits.languages();
    let all = c.base.knowledge_skills.iter();
    let languages = all.filter(|k| k.category == LANGUAGE && !k.native);
    let raises = languages.map(|k| Raise {
        category: k.category.clone(),
        karma,
        ..raise(&k.name, k.rating.max(1), levels.into(), None)
    });
    raises.collect()
}

pub fn of(c: &ComputedCharacter, facts: &[SkillFacts], creation: bool) -> Learning {
    let traits = Traits::of(&c.base.qualities);
    let limits = c.base.racial_limits.as_ref();
    let attributes = ATTRIBUTES.iter().chain(&SPECIAL);
    let attributes = attributes.filter_map(|(field, code, _)| {
        let value = attribute(&c.base.attributes, field)?;
        let mut most = traits.attribute_range(limits?, field).1;
        if *field == "resonance" {
            most += raised_limit(c);
        }
        if *field == "magic" && (!creation || sr6_arts::infected::of(&c.base.qualities).is_some()) {
            most += grades::more_magic(&c.base);
        }
        Some(Raise {
            attribute: code.to_string(),
            ..raise(field, value, most, None)
        })
    });
    let new = |category: &str, karma: i32| Raise {
        category: category.to_string(),
        most: 1,
        karma,
        ..Default::default()
    };
    let mut out = Learning {
        attributes: attributes.collect(),
        skills: facts
            .iter()
            .filter(|f| !f.knowledge)
            .map(|f| skill(c, &traits, f, creation))
            .collect(),
        knowledge: knowledge(c, &traits),
        new_knowledge: vec![
            new("Knowledge", KNOWLEDGE),
            new(LANGUAGE, traits.languages().0.0),
        ],
        martial_arts: Prices {
            less: sr6_fighting::less_karma(&c.base.qualities),
            ..Default::default()
        },
        ..Default::default()
    };
    if !creation {
        downtime::write(c, &mut out);
    }
    out
}

/// The name of a skill or an attribute.
fn called(name: &str) -> Arg {
    let all = [
        k("body"),
        k("agility"),
        k("reaction"),
        k("strength"),
        k("willpower"),
        k("logic"),
        k("intuition"),
        k("charisma"),
        k("edge"),
        k("magic"),
        k("resonance"),
    ];
    let known = all.into_iter().find(|a| *a == name);
    known.map_or_else(|| skill_name(name), word)
}

/// What an event may cost. None: it has no price in the rules.
fn price(c: &ComputedCharacter, event: &LedgerEvent) -> Result<Option<(i32, i32)>, Said> {
    let l = &c.learning;
    let find = |all: &[Raise], name: &str| -> Result<Raise, Said> {
        let found = all.iter().find(|r| r.name == name).cloned();
        found.ok_or_else(|| say!("{name} can't be raised", name = called(name)))
    };
    let next = |r: Raise, from: u8, to: u8| match () {
        _ if !r.blocked.is_empty() => Err(say!(
            "{name}: {blocked}",
            name = called(&r.name),
            blocked = &r.blocked
        )),
        _ if (from, to) != (r.from, r.from + 1) => Err(say!(
            "{name} goes from {from} to {to}",
            name = called(&r.name),
            from = r.from,
            to = r.from + 1
        )),
        _ => Ok(r.karma),
    };
    if let Some(paid) = sr6_magic::events::price(c, event)? {
        return Ok(Some(paid));
    }
    let paid = match event {
        // Burned for good (p. 48).
        LedgerEvent::AttributeImproved {
            attribute,
            from,
            to,
            karma_cost,
        } if attribute == "edge" && to < from => {
            let now = c.base.attributes.edge;
            if *from != now || *to + 1 != now {
                return Err(say!("Burning Edge takes one point of {now}", now));
            }
            (0, *karma_cost)
        }
        LedgerEvent::AttributeImproved {
            attribute,
            from,
            to,
            karma_cost,
        } => (
            next(find(&l.attributes, attribute)?, *from, *to)?,
            *karma_cost,
        ),
        LedgerEvent::SkillImproved {
            skill_name,
            from,
            to,
            karma_cost,
            ..
        } => (next(find(&l.skills, skill_name)?, *from, *to)?, *karma_cost),
        LedgerEvent::SkillLearned { skill, karma_cost } => {
            check_new_skill(skill)?;
            (
                next(find(&l.skills, &skill.name)?, 0, skill.rating)?,
                *karma_cost,
            )
        }
        LedgerEvent::KnowledgeSkillImproved {
            skill_name,
            from,
            to,
            karma_cost,
        } => (
            next(find(&l.knowledge, skill_name)?, *from, *to)?,
            *karma_cost,
        ),
        LedgerEvent::KnowledgeSkillLearned { skill, karma_cost } => {
            let name = skill.name.trim().to_lowercase();
            let mut known = c.base.knowledge_skills.iter();
            if name.is_empty() {
                return Err(say!("Name the skill"));
            }
            if known.any(|k| k.name.to_lowercase() == name) {
                return Err(say!(
                    "{name} is known already",
                    name = skill_name(&skill.name)
                ));
            }
            if skill.native {
                return Err(say!("Native languages are only learned as a child"));
            }
            if skill.rating != 1 || !skill.specializations.is_empty() {
                return Err(say!(
                    "{name} starts at its first level",
                    name = skill_name(&skill.name)
                ));
            }
            let new = l
                .new_knowledge
                .iter()
                .find(|n| n.category == skill.category);
            (new.map_or(KNOWLEDGE, |n| n.karma), *karma_cost)
        }
        LedgerEvent::SpecializationLearned {
            skill_name,
            knowledge,
            specialization,
            karma_cost,
        } => {
            if *knowledge {
                return Err(say!("Knowledge skills have no specializations"));
            }
            let price = find(&l.skills, skill_name)?.specialization;
            let price = price.ok_or_else(|| {
                say!(
                    "{name} can't have another specialization now",
                    name = said::skill_name(skill_name)
                )
            })?;
            if specialization.trim().is_empty() {
                return Err(say!("Name the specialization"));
            }
            let mut own = c.base.skills.iter().filter(|s| s.name == *skill_name);
            if own.any(|s| s.specializations.iter().any(|s| s.name == *specialization)) {
                return Err(say!(
                    "{name} ({specialization}) is known already",
                    name = said::skill_name(skill_name),
                    specialization = said::name("", specialization)
                ));
            }
            (price, *karma_cost)
        }
        LedgerEvent::ExpertiseLearned {
            skill_name,
            karma_cost,
            ..
        } => {
            let price = find(&l.skills, skill_name)?.expertise;
            let price = price.ok_or_else(|| {
                say!(
                    "An expertise in {name} needs a specialization and rank {rank}",
                    name = said::skill_name(skill_name),
                    rank = EXPERT_FROM
                )
            })?;
            (price, *karma_cost)
        }
        LedgerEvent::QualityAdded {
            quality: Some(q),
            karma_cost,
            ..
        } => (
            sr6_arts::price(&c.base, q, false)?.unwrap_or(0),
            *karma_cost,
        ),
        LedgerEvent::QualityRemoved {
            quality_id,
            karma_cost,
            ..
        } => {
            let mut all = c.base.qualities.iter();
            let q = all.find(|q| q.id == *quality_id);
            let q = q.ok_or_else(|| say!("The character doesn't have this quality"))?;
            if q.free {
                return Err(say!("{name} comes with the metatype", name = q.said()));
            }
            (sr6_arts::price(&c.base, q, true)?.unwrap_or(0), *karma_cost)
        }
        LedgerEvent::PathStepped { step } => sr6_arts::paths::price(&c.base, step)?,
        LedgerEvent::EssenceDrained { now, .. } => {
            sr6_arts::infected::drain(&mut c.base.clone(), *now)?;
            let most = sr6_arts::infected::most_now(&c.base).unwrap_or(0);
            if *now > most {
                let most = f64::from(most) / 100.0;
                return Err(say!("There can't be more than {most} Essence", most));
            }
            return Ok(None);
        }
        LedgerEvent::EssenceLost { amount, .. } => {
            let left = c.base.essence().essence.0;
            return match (1..=left.max(0)).contains(amount) {
                true => Ok(None),
                false => Err(say!(
                    "There are only {left} points of Essence left",
                    left = f64::from(left) / 100.0
                )),
            };
        }
        LedgerEvent::QualityAdded { quality: None, .. } => {
            return Err(say!("Choose the quality from the game data"));
        }
        LedgerEvent::RunCompleted { .. }
        | LedgerEvent::KarmaReceived { .. }
        | LedgerEvent::KarmaSpent { .. }
        | LedgerEvent::NuyenReceived { .. }
        | LedgerEvent::NuyenSpent { .. }
        | LedgerEvent::ContactLost { .. }
        | LedgerEvent::ConditionChanged { .. }
        | LedgerEvent::EntryRecorded { .. }
        | LedgerEvent::ReputationChanged { .. }
        | LedgerEvent::StreetCredBurned { .. }
        | LedgerEvent::WeekSaved { .. }
        | LedgerEvent::WeekRemoved { .. }
        | LedgerEvent::HouseRulesChanged { .. }
        | LedgerEvent::Undone { .. } => return Ok(None),
        LedgerEvent::Habit { .. } => match habits::check(c, event)?.unwrap_or(0) {
            0 => return Ok(None),
            karma => (karma, karma),
        },
        LedgerEvent::Quickening { .. } | LedgerEvent::Ally { .. } => {
            return Err(say!("That belongs to SR4 and SR5"));
        }
        LedgerEvent::Fed { .. } => {
            return Err(say!("That belongs to SR5"));
        }
        LedgerEvent::CyberzombieMade { .. } => {
            return Err(say!("Only SR4 has cyberzombies"));
        }
        LedgerEvent::ContactSaved { contact, .. } => {
            return loyal(c, &contact.id, contact.loyalty);
        }
        LedgerEvent::ContactAdded { loyalty, .. } => return loyal(c, "", *loyalty),
        LedgerEvent::ContactChanged {
            contact_id,
            new_loyalty,
            ..
        } => return loyal(c, contact_id, *new_loyalty),
        LedgerEvent::SkillGroupImproved { .. } => {
            return Err(say!("SR6 has no skill groups"));
        }
        LedgerEvent::GearAcquired { .. } | LedgerEvent::GearLost { .. } => {
            return Err(say!("SR6 gear is kept as items"));
        }
        LedgerEvent::ItemMoved { .. } => return Ok(None),
        LedgerEvent::ItemAcquired {
            item, nuyen, karma, ..
        } => {
            check_nuyen(*nuyen)?;
            if let Some(price) = sr6_fighting::learn(&c.base, event)? {
                return Ok(Some(price));
            }
            if is_magical(&item.kind) {
                return Err(say!(
                    "{name} is only for the Awakened",
                    name = said::name(&item.kind, &item.name)
                ));
            }
            if foci::has_bonded(item) {
                return Err(say!(
                    "{name}: bond it once you have it",
                    name = said::name(&item.kind, &item.name)
                ));
            }
            resonance::gain(c, item)?;
            (0, *karma)
        }
        LedgerEvent::ItemChanged {
            nuyen,
            karma,
            item_id,
            change,
            ..
        } => {
            check_nuyen(*nuyen)?;
            resonance::change(c, item_id, change)?;
            if change.bonded == Some(true) && !resonance::is_sprite(c, item_id) {
                return Err(say!("Only the Awakened bond foci"));
            }
            (0, *karma)
        }
        LedgerEvent::ItemRemoved { nuyen, item_id, .. } => {
            check_nuyen(*nuyen)?;
            resonance::lose(c, item_id)?;
            return Ok(None);
        }
        LedgerEvent::Transhumanized { .. } | LedgerEvent::Awakened { .. } => {
            return sr6_change::price(&c.base, event);
        }
        LedgerEvent::Submerged {
            new_grade,
            karma_cost,
            step,
            nuyen,
        } => (
            resonance::submersion(c, *new_grade, step, *nuyen)?,
            *karma_cost,
        ),
        LedgerEvent::FormChanged { form, karma_cost } => (resonance::form(c, form)?, *karma_cost),
        LedgerEvent::Initiated { .. }
        | LedgerEvent::SpellLearned { .. }
        | LedgerEvent::PowerChanged { .. }
        | LedgerEvent::PowerRemoved { .. }
        | LedgerEvent::GroupMembershipChanged { .. }
        | LedgerEvent::PowerPointsChanged { .. } => {
            return Err(say!("Magic isn't available for SR6 yet"));
        }
    };
    Ok(Some(paid))
}

/// Prices can be haggled over, but not to less than nothing.
fn check_nuyen(nuyen: i64) -> Result<(), Said> {
    match nuyen >= 0 {
        true => Ok(()),
        false => Err(say!("{nuyen} nuyen isn't a price", nuyen)),
    }
}

/// It is learned at its first rank, and specialized afterwards.
fn check_new_skill(skill: &Skill) -> Result<(), Said> {
    match skill.specializations.is_empty() {
        true => Ok(()),
        false => Err(say!(
            "{name}: learn the skill first",
            name = skill_name(&skill.name)
        )),
    }
}

/// Refuses to raise a contact's Loyalty above what a quality allows.
fn loyal(c: &ComputedCharacter, id: &str, loyalty: u8) -> Result<Option<(i32, i32)>, Said> {
    let most = Traits::of(&c.base.qualities).loyalty_maximum();
    let known = c.base.contacts.iter().find(|k| k.id == id);
    let had = known.map_or(0, |k| k.loyalty);
    match most.filter(|most| loyalty > *most && loyalty > had) {
        Some(most) => Err(say!("A quality keeps Loyalty at {most} or less", most)),
        None => Ok(None),
    }
}

/// Refuses what the rules don't allow, or at another price.
pub fn check(c: &ComputedCharacter, event: &LedgerEvent) -> Result<(), Said> {
    let left = c.total_karma_earned - c.total_karma_spent;
    if let Some(karma) = super::people::check(c, event)?.filter(|k| *k > left) {
        return Err(say!(
            "That costs {karma} karma, and {left} is left",
            karma,
            left
        ));
    }
    let price = price(c, event)?;
    sr6_arts::check(c, event)?;
    let Some((price, paid)) = price else {
        return Ok(());
    };
    if price != paid {
        return Err(say!("That costs {price} karma, not {paid}", price, paid));
    }
    if price > left && !sr6_arts::can_owe(event) {
        return Err(say!(
            "That costs {price} karma, and {left} is left",
            price,
            left
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sr6::pools;
    use crate::ledger::projection::project;
    use crate::model::items::OwnedItem;
    use crate::model::{character::CharacterBase, magic::MagicTradition, skills::KnowledgeSkill};
    use crate::rules::{sr6::SR6Rules, sr6_creation::tests::blank};
    use serde_json::json;

    fn facts() -> Vec<SkillFacts> {
        let fact = |name: &str, attribute: &str, defaults, exotic| SkillFacts {
            name: name.to_string(),
            attribute: attribute.to_string(),
            defaults,
            exotic,
            ..Default::default()
        };
        vec![
            fact("Dig", "BOD", true, false),
            fact("Sniff", "INT", false, false),
            fact("Sorcery", "MAG", false, false),
            fact("Exotic Tools", "AGI", false, true),
        ]
    }

    fn miner(rating: u8) -> CharacterBase {
        let mut draft = blank();
        draft.attributes.body = 4;
        draft.skills = vec![Skill {
            name: "Dig".to_string(),
            linked_attribute: "BOD".to_string(),
            rating,
            ..Default::default()
        }];
        draft.as_base()
    }

    /// Plays the events with 500 karma, each checked before it counts.
    fn play(base: &CharacterBase, new: &[LedgerEvent]) -> Result<ComputedCharacter, String> {
        let mut events = vec![LedgerEvent::KarmaReceived {
            amount: 500,
            reason: String::new(),
            run_id: None,
        }];
        let now = |events: &[LedgerEvent]| {
            let mut c = project(base, events, &SR6Rules);
            c.pools = pools(&c, &facts());
            c.learning = of(&c, &facts(), false);
            c
        };
        for event in new {
            crate::engine::learning::check(&now(&events), event)?;
            events.push(event.clone());
        }
        Ok(now(&events))
    }

    fn specialize(name: &str) -> LedgerEvent {
        LedgerEvent::SpecializationLearned {
            skill_name: "Dig".to_string(),
            knowledge: false,
            specialization: name.to_string(),
            karma_cost: 5,
        }
    }

    fn expert(name: &str) -> LedgerEvent {
        LedgerEvent::ExpertiseLearned {
            skill_name: "Dig".to_string(),
            specialization: name.to_string(),
            karma_cost: 5,
        }
    }

    #[test]
    fn only_an_expertise_makes_room_for_another_specialization() {
        let sand = specialize("Sand");
        assert!(play(&miner(4), &[sand.clone(), expert("Sand")]).is_err());
        assert!(play(&miner(5), &[expert("Sand")]).is_err());
        assert!(play(&miner(5), &[sand.clone(), specialize("Clay")]).is_err());
        let all = [sand, expert("Sand"), specialize("Clay")];
        let c = play(&miner(5), &all).unwrap();
        let bonuses = c.base.skills[0].specializations.iter().map(|s| s.bonus);
        assert_eq!(bonuses.collect::<Vec<_>>(), [3, 2]);
        assert_eq!(c.total_karma_spent, 15);
        let dig = &c.learning.skills[0];
        assert_eq!((dig.specialization, dig.expertise), (None, None));
    }

    #[test]
    fn swc_p153_tables_can_lift_the_limits_of_skills() {
        let house = |base: CharacterBase, rule, value| {
            let mut base = base;
            let build = base.build.as_mut().unwrap();
            build.house.rules.insert(rule, value);
            base
        };
        let higher = LedgerEvent::SkillImproved {
            skill_name: "Dig".to_string(),
            from: 9,
            to: 10,
            karma_cost: 50,
            linked_attribute: None,
            subject: String::new(),
        };
        assert!(play(&miner(9), std::slice::from_ref(&higher)).is_err());
        let free = house(miner(9), Rule::SkillInPlay, 99);
        let c = play(&free, &[higher]).unwrap();
        assert_eq!(c.pools.skills[0].pool, Some(14));

        let more = [specialize("Sand"), specialize("Clay"), specialize("Rock")];
        assert!(play(&miner(1), &more).is_err());
        let free = house(miner(1), Rule::FreeSpecializations, 1);
        let c = play(&free, &more).unwrap();
        assert_eq!(c.base.skills[0].specializations.len(), 3);

        assert_eq!(c.people.exchange, None);
        let trade = house(miner(1), Rule::WorkForKarma, 1);
        assert_eq!(play(&trade, &[]).unwrap().people.exchange, Some([2000; 2]));
    }

    #[test]
    fn essence_can_be_lost_for_good() {
        let mut base = miner(1);
        base.attributes.magic = Some(4);
        base.magic_tradition = Some(MagicTradition::Magician);
        let lose = |amount| LedgerEvent::EssenceLost {
            amount,
            reason: String::new(),
        };
        let c = play(&base, &[lose(100), lose(50)]).unwrap();
        assert_eq!(c.base.essence().essence.0, 450);
        assert_eq!(c.computed_attributes.magic, Some(2));
        for amount in [0, -100, 601] {
            assert!(play(&base, &[lose(amount)]).is_err());
        }
    }

    #[test]
    fn burned_edge_is_gone_and_can_be_bought_again() {
        let mut c = miner(1);
        c.attributes.edge = 2;
        let burn = |from: u8, to, karma_cost| LedgerEvent::AttributeImproved {
            attribute: "edge".to_string(),
            from,
            to,
            karma_cost,
        };
        let after = play(&c, &[burn(2, 1, 0), burn(1, 0, 0)]).unwrap();
        assert_eq!(after.base.attributes.edge, 0);
        assert_eq!(after.total_karma_spent, 0);
        assert!(play(&c, &[burn(2, 1, 0), burn(1, 2, 10)]).is_ok());
        for wrong in [burn(2, 0, 0), burn(3, 2, 0), burn(2, 1, -5)] {
            assert!(play(&c, &[wrong]).is_err());
        }
        c.attributes.edge = 0;
        assert!(play(&c, &[burn(1, 0, 0)]).is_err());
    }

    #[test]
    fn initiation_makes_room_for_more_magic() {
        let mut c = miner(1);
        c.magic_tradition = Some(MagicTradition::Magician);
        c.attributes.magic = Some(6);
        let raise = |from: u8| LedgerEvent::AttributeImproved {
            attribute: "magic".to_string(),
            from,
            to: from + 1,
            karma_cost: 5 * (i32::from(from) + 1),
        };
        let grade = LedgerEvent::Initiated {
            new_grade: 1,
            karma_cost: 11,
            step: Default::default(),
            nuyen: 0,
        };
        assert!(play(&c, &[raise(6)]).is_err());
        let now = play(&c, &[grade.clone(), raise(6)]).unwrap();
        assert_eq!(now.base.attributes.magic, Some(7));
        assert_eq!(now.total_karma_spent, 46);
        assert!(play(&c, &[grade, raise(6), raise(7)]).is_err());
    }

    #[test]
    fn attributes_and_skills_rise_to_their_limits() {
        let raise = |from, to, karma_cost| LedgerEvent::AttributeImproved {
            attribute: "body".to_string(),
            from,
            to,
            karma_cost,
        };
        let c = play(&miner(9), &[raise(4, 5, 25)]).unwrap();
        assert_eq!(c.computed_attributes.body, 5);
        assert_eq!(c.pools.skills[0].pool, Some(14));
        assert_eq!(c.learning.skills[0].blocked, "at its highest");
        assert!(play(&miner(1), &[raise(4, 5, 10)]).is_err());
        assert!(play(&miner(1), &[raise(4, 6, 55)]).is_err());
        assert_eq!(c.learning.attributes[0].most, 8);
        assert!(c.learning.attributes.iter().all(|r| r.name != "magic"));
    }

    #[test]
    fn untrained_skills_lose_a_die_or_cannot_be_tried() {
        let mut base = miner(1);
        base.skills.clear();
        let c = play(&base, &[]).unwrap();
        let pools: Vec<_> = c.pools.skills.iter().map(|s| s.pool).collect();
        assert_eq!(pools, [Some(3), None, None, None]);
        assert!(!c.learning.skills[2].blocked.is_empty());
        base.magic_tradition = Some(MagicTradition::AspectedSorcery);
        let c = play(&base, &[]).unwrap();
        assert!(c.learning.skills[2].blocked.is_empty());
    }

    #[test]
    fn languages_have_levels_and_other_knowledge_has_not() {
        let learn = |category: &str| LedgerEvent::KnowledgeSkillLearned {
            skill: Box::new(KnowledgeSkill {
                name: "Badger".to_string(),
                category: category.to_string(),
                rating: 1,
                ..Default::default()
            }),
            karma_cost: 3,
        };
        let next = |from, to| LedgerEvent::KnowledgeSkillImproved {
            skill_name: "Badger".to_string(),
            from,
            to,
            karma_cost: 2,
        };
        let all = [learn(LANGUAGE), next(1, 2), next(2, 3)];
        assert_eq!(play(&miner(1), &all).unwrap().total_karma_spent, 7);
        assert!(play(&miner(1), &[learn("Knowledge"), next(1, 2)]).is_err());
        let all = [learn(LANGUAGE), next(1, 2), next(2, 3), next(3, 4)];
        assert!(play(&miner(1), &all).is_err());
    }

    #[test]
    fn nothing_that_is_not_there_yet_can_be_bought() {
        let gear = LedgerEvent::GearAcquired {
            item_id: "x".to_string(),
            item_name: "Spade".to_string(),
            cost: 5,
        };
        assert!(play(&miner(1), &[gear]).unwrap_err().contains("gear"));
    }

    #[test]
    fn martial_arts_cost_karma_and_nuyen() {
        let item = |kind: &str, karma: i32| OwnedItem {
            id: kind.to_string(),
            catalog_id: kind.to_string(),
            kind: kind.to_string(),
            data: json!({"art": {"karma": karma, "categories": ["General"]}}),
            ..Default::default()
        };
        let buy = |item: OwnedItem, parent: Option<&str>, karma| LedgerEvent::ItemAcquired {
            item: Box::new(item),
            parent_id: parent.map(str::to_string),
            nuyen: 40,
            karma,
        };
        let style = item(sr6_fighting::ART, 9);
        let technique = item(sr6_fighting::TECHNIQUE, 4);
        let both = [
            buy(style.clone(), None, 9),
            buy(technique, Some(sr6_fighting::ART), 4),
        ];
        let c = play(&miner(1), &both).unwrap();
        assert_eq!((c.total_karma_spent, c.nuyen), (13, -80));
        assert_eq!(c.base.items[0].children.len(), 1);
        let cheap = play(&miner(1), &[buy(style, None, 0)]).unwrap_err();
        assert_eq!(cheap, "That costs 9 karma, not 0");
    }

    #[test]
    fn items_cost_what_was_agreed() {
        let buy = |nuyen, karma| LedgerEvent::ItemAcquired {
            item: Default::default(),
            parent_id: None,
            nuyen,
            karma,
        };
        let c = play(&miner(1), &[buy(12, 0)]).unwrap();
        assert_eq!((c.nuyen, c.base.items.len()), (-12, 1));
        assert!(play(&miner(1), &[buy(-1, 0)]).is_err());
        assert!(play(&miner(1), &[buy(0, 2)]).is_err());
        let sold = LedgerEvent::ItemRemoved {
            item_id: String::new(),
            item_name: String::new(),
            nuyen: 5,
            reason: String::new(),
        };
        let c = play(&miner(1), &[buy(12, 0), sold]).unwrap();
        assert_eq!((c.nuyen, c.base.items.len()), (-7, 0));
    }

    #[test]
    fn what_is_refused_can_be_said_in_other_languages() {
        let mut c = project(&miner(4), &[], &SR6Rules);
        c.pools = pools(&c, &facts());
        c.learning = of(&c, &facts(), false);
        let refused = |event: &LedgerEvent| super::check(&c, event).unwrap_err();
        let said = refused(&expert("Sand"));
        assert_eq!(
            said,
            "An expertise in Dig needs a specialization and rank 5"
        );
        assert_eq!(
            said.template(),
            "An expertise in {name} needs a specialization and rank {rank}"
        );
        // The ledger's own message is the same in English.
        let all = crate::engine::learning::check(&c, &expert("Sand"));
        assert_eq!(all.unwrap_err(), said.to_string());
    }
}
