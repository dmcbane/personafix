//! Projection logic: replays a sequence of LedgerEvents against a CharacterBase
//! to produce a ComputedCharacter representing the current state.
//!
//! This is the core of the append-only ledger model: the character's current
//! sheet is always a projection of the creation base + all career events.

use crate::engine::habits::HabitStep;
use crate::engine::sr6_change;
use crate::engine::{
    allies, changed, downtime, feeding, habits, magic, people, quickening, resonance,
    sr6_arts::{brought, infected, paths},
    sr6_magic, two_forms,
};
use crate::model::said::{Said, name, word};
use crate::model::{
    build::BuildSettings,
    character::{CharacterBase, ComputedCharacter},
    condition::Condition,
    contacts::Contact,
    edition::Edition,
    gear::GearItem,
    items,
    items::OwnedItem,
    magic::MagicTradition,
    qualities::{self, GRANTED, Quality, QualityType},
    validation::{ValidationError, ValidationSeverity},
};
use crate::rules::traits::CharacterRules;
use crate::say;

use super::{accounts, events::LedgerEvent, skills};

/// Project a character's current state by replaying all ledger events against
/// the creation base, then computing derived stats via the rules engine.
pub fn project(
    base: &CharacterBase,
    events: &[LedgerEvent],
    rules: &dyn CharacterRules,
) -> ComputedCharacter {
    let mut working = base.clone();
    let mut karma_earned: i32 = 0;
    let mut karma_spent: i32 = 0;
    let mut nuyen: i64 = 0;
    let mut condition = Condition::default();
    // As many as the powers needed when play started; powers learned since don't add to them.
    let mystic = base.magic_tradition == Some(MagicTradition::MysticAdept);
    let mystic = mystic && matches!(base.edition, Edition::SR4 | Edition::SR5);
    if mystic && base.purchases.power_points.is_none() && !events.is_empty() {
        let start = rules.apply_improvements(base, &[]);
        working.purchases.power_points = Some(magic::points_needed(&start));
    }

    if !events.is_empty() {
        two_forms::part(&mut working);
    }

    // Events that don't fit the character. What they cost still counts.
    let mut problems: Vec<Said> = vec![];
    let mut career = people::Career {
        karma: accounts::career_karma(events),
        ..Default::default()
    };
    let sixth = base.edition == Edition::SR6;
    for (_, event) in accounts::effective(events) {
        let at_stake = sixth.then(|| sr6_change::at_stake(&working)).flatten();
        match event {
            LedgerEvent::RunCompleted { .. } => {
                // Informational only — karma/nuyen come from separate events
            }

            LedgerEvent::KarmaReceived { amount, .. } => {
                karma_earned += amount;
            }

            LedgerEvent::KarmaSpent { amount, .. } => {
                karma_spent += amount;
            }

            LedgerEvent::NuyenReceived { amount, .. } => {
                nuyen += amount;
            }

            LedgerEvent::NuyenSpent { amount, .. } => {
                nuyen -= amount;
            }

            LedgerEvent::SkillImproved {
                skill_name,
                to,
                karma_cost,
                linked_attribute,
                subject,
                ..
            } => {
                let attribute = linked_attribute.as_deref().unwrap_or_default();
                skills::raise(&mut working, skill_name, subject, *to, attribute);
                karma_spent += karma_cost;
            }

            LedgerEvent::SkillLearned { skill, karma_cost } => {
                skills::learn(&mut working, skill);
                karma_spent += karma_cost;
            }

            LedgerEvent::SkillGroupImproved {
                group_name,
                members,
                to,
                karma_cost,
                ..
            } => {
                skills::raise_group(&mut working, group_name, members, *to);
                karma_spent += karma_cost;
            }

            LedgerEvent::KnowledgeSkillLearned { skill, karma_cost } => {
                working.knowledge_skills.push(skill.as_ref().clone());
                karma_spent += karma_cost;
            }

            LedgerEvent::KnowledgeSkillImproved {
                skill_name,
                to,
                karma_cost,
                ..
            } => {
                let mut known = working.knowledge_skills.iter_mut();
                match known.find(|k| k.name == *skill_name) {
                    Some(skill) => skill.rating = *to,
                    None => problems.push(say!(
                        "{skill_name} was raised, but isn't known",
                        skill_name = name("skills/skills", skill_name)
                    )),
                }
                karma_spent += karma_cost;
            }

            LedgerEvent::SpecializationLearned {
                skill_name,
                knowledge,
                specialization,
                karma_cost,
            } => {
                if !skills::specialize(&mut working, skill_name, *knowledge, specialization) {
                    problems.push(say!(
                        "{skill_name} was specialized in {specialization}, but isn't known",
                        skill_name = name("skills/skills", skill_name),
                        specialization
                    ));
                }
                karma_spent += karma_cost;
            }

            LedgerEvent::ExpertiseLearned {
                skill_name,
                specialization,
                karma_cost,
            } => {
                if !skills::become_expert(&mut working, skill_name, specialization) {
                    problems.push(say!(
                        "{skill_name} ({specialization}) became an expertise, but isn't known",
                        skill_name = name("skills/skills", skill_name),
                        specialization
                    ));
                }
                karma_spent += karma_cost;
            }

            LedgerEvent::AttributeImproved {
                attribute,
                to,
                karma_cost,
                ..
            } => {
                if !apply_attribute_change(&mut working, attribute, *to) {
                    problems.push(say!(
                        "{attribute} was raised, but isn't an attribute",
                        attribute = word(attribute)
                    ));
                }
                karma_spent += karma_cost;
            }

            LedgerEvent::GearAcquired {
                item_id,
                item_name,
                cost,
            } => {
                working.gear.push(GearItem {
                    id: item_id.clone(),
                    name: item_name.clone(),
                    category: String::new(),
                    rating: None,
                    availability: String::new(),
                    cost: *cost,
                    source: String::new(),
                    page: String::new(),
                });
                nuyen -= cost;
            }

            LedgerEvent::GearLost { item_id, item_name } => {
                let essence = essence_left(&working);
                let before = working.gear.len();
                working.gear.retain(|g| g.id != *item_id);
                let listed = working.gear.len() < before;
                if !listed && !lose_item(&mut working, item_id) {
                    problems.push(say!(
                        "{item_name} was lost, but wasn't there",
                        item_name = name("", item_name)
                    ));
                }
                keep_essence_loss(&mut working, essence);
            }

            LedgerEvent::ContactAdded {
                contact_id,
                name,
                connection,
                loyalty,
            } => {
                working.contacts.push(Contact {
                    id: contact_id.clone(),
                    name: name.clone(),
                    connection: *connection,
                    loyalty: *loyalty,
                    archetype: String::new(),
                    notes: String::new(),
                    ..Default::default()
                });
            }

            LedgerEvent::ContactChanged {
                contact_id,
                new_connection,
                new_loyalty,
            } => {
                if let Some(contact) = working.contacts.iter_mut().find(|c| c.id == *contact_id) {
                    contact.connection = *new_connection;
                    contact.loyalty = *new_loyalty;
                } else {
                    problems.push(say!("a contact who isn't there was changed"));
                }
            }

            LedgerEvent::ContactLost { contact_id, .. } => {
                working.contacts.retain(|c| c.id != *contact_id);
            }

            LedgerEvent::Initiated {
                new_grade,
                karma_cost,
                step,
                nuyen: paid,
            } => {
                let grades = &mut working.purchases.initiations;
                if grades.len() < usize::from(*new_grade) {
                    grades.resize(usize::from(*new_grade), *step);
                }
                nuyen -= paid;
                if let Some(ref mut mag) = working.attributes.magic {
                    *mag = (*mag).max(*new_grade);
                }
                karma_spent += karma_cost;
            }

            LedgerEvent::Transhumanized {
                new_grade,
                karma_cost,
            } => {
                sr6_change::train(&mut working, *new_grade);
                karma_spent += karma_cost;
            }

            LedgerEvent::Awakened { talent, karma_cost } => {
                sr6_change::awaken(&mut working, *talent);
                karma_spent += karma_cost;
            }

            LedgerEvent::SpellLearned { spell, karma_cost } => {
                working.spells.push(spell.as_ref().clone());
                karma_spent += karma_cost;
            }

            LedgerEvent::PowerChanged { power } => {
                let power = power.as_ref().clone();
                let mut known = working.adept_powers.iter_mut();
                match known.find(|p| p.id == power.id) {
                    Some(old) => *old = power,
                    None => working.adept_powers.push(power),
                }
            }

            LedgerEvent::PowerRemoved {
                power_id,
                power_name,
            } => {
                let before = working.adept_powers.len();
                working.adept_powers.retain(|p| p.id != *power_id);
                if working.adept_powers.len() == before {
                    problems.push(say!(
                        "{power_name} was given up, but wasn't there",
                        power_name = name("powers/powers", power_name)
                    ));
                }
            }

            LedgerEvent::PowerPointsChanged { points, karma_cost } => {
                working.purchases.power_points = Some(*points);
                karma_spent += karma_cost;
            }

            LedgerEvent::GroupMembershipChanged { member, karma_cost } => {
                working.purchases.group_member = *member;
                karma_spent += karma_cost;
            }

            LedgerEvent::FormChanged { form, karma_cost } => {
                let form = form.as_ref().clone();
                let mut known = working.complex_forms.iter_mut();
                match known.find(|f| f.id == form.id) {
                    Some(old) => *old = form,
                    None => working.complex_forms.push(form),
                }
                karma_spent += karma_cost;
            }

            LedgerEvent::Submerged {
                new_grade,
                karma_cost,
                step,
                nuyen: paid,
            } => {
                let grades = &mut working.purchases.submersions;
                if grades.len() < usize::from(*new_grade) {
                    grades.resize(usize::from(*new_grade), *step);
                }
                nuyen -= paid;
                if let Some(ref mut res) = working.attributes.resonance {
                    *res = (*res).max(*new_grade);
                }
                karma_spent += karma_cost;
            }

            LedgerEvent::QualityAdded {
                quality_id,
                quality_name,
                karma_cost,
                quality,
            } => {
                let before = essence_left(&working);
                let known = quality.as_deref().cloned();
                working.qualities.push(known.unwrap_or_else(|| Quality {
                    id: quality_id.clone(),
                    name: quality_name.clone(),
                    quality_type: QualityType::Positive,
                    cost: *karma_cost,
                    source: String::new(),
                    page: String::new(),
                    improvements: vec![],
                    incompatible_with: vec![],
                    ..Default::default()
                }));
                if let (Some(q), Edition::SR6) = (quality, base.edition)
                    && infected::read(q).is_some()
                {
                    infected::begin(&mut working, q);
                } else if working.edition == Edition::SR6 {
                    // Even one that makes room for augmentations gives nothing back.
                    keep_essence_loss(&mut working, before);
                    quality.iter().for_each(|q| brought::begin(&mut working, q));
                }
                karma_spent += karma_cost;
            }

            LedgerEvent::PathStepped { step } => {
                let before = essence_left(&working);
                if let Err(problem) = paths::take(&mut working, step) {
                    problems.push(problem);
                }
                if let Err(problem) = career.step(step) {
                    problems.push(problem);
                }
                if working.edition == Edition::SR6 {
                    keep_essence_loss(&mut working, before);
                }
                nuyen -= step.nuyen;
                match step.karma {
                    given if given < 0 => karma_earned -= given,
                    paid => karma_spent += paid,
                }
            }

            LedgerEvent::EssenceDrained { now, .. } => {
                let done = match working.edition {
                    Edition::SR6 => infected::drain(&mut working, *now),
                    _ => feeding::drain(&mut working, *now),
                };
                if let Err(problem) = done {
                    problems.push(problem);
                }
            }

            LedgerEvent::Fed { step } => match feeding::step(&mut working, step) {
                Ok(karma) => karma_spent += karma,
                Err(problem) => problems.push(problem),
            },

            LedgerEvent::Habit { step } => {
                let now = career.now().map(habits::week);
                match (habits::step(&mut working, step, now), step) {
                    (Err(problem), _) => problems.push(problem),
                    (Ok(()), HabitStep::Eased { karma_cost, .. }) => karma_spent += karma_cost,
                    (Ok(()), _) => {}
                }
            }

            LedgerEvent::Quickening { step } => match quickening::step(&mut working, step) {
                Ok(karma) => karma_spent += karma,
                Err(problem) => problems.push(problem),
            },

            LedgerEvent::Ally { step } => match allies::step(&mut working, step) {
                Ok(karma) => karma_spent += karma,
                Err(problem) => problems.push(problem),
            },

            LedgerEvent::CyberzombieMade { items } => {
                if let Err(problem) = changed::become_zombie(&mut working, items) {
                    problems.push(problem);
                }
            }

            LedgerEvent::EssenceLost { amount, .. } => {
                working.essence_hole = working.essence_hole.saturating_add((*amount).max(0));
            }

            LedgerEvent::ItemAcquired {
                item,
                parent_id,
                nuyen: paid,
                karma,
            } => {
                let item = item.as_ref().clone();
                let before = essence_left(&working);
                match parent_id {
                    None => match items::find_mut(&mut working.items, &item.id) {
                        Some(old) => *old = item,
                        None => working.items.push(item),
                    },
                    Some(id) => match items::find_mut(&mut working.items, id) {
                        Some(parent) => parent.children.push(item),
                        None => {
                            // Keep it, so what was paid for isn't lost.
                            problems.push(say!(
                                "what {name} was fitted in is gone",
                                name = name(&item.kind, &item.name)
                            ));
                            working.items.push(item);
                        }
                    },
                }
                keep_essence_loss(&mut working, before);
                nuyen -= paid;
                karma_spent += karma;
            }

            LedgerEvent::ItemChanged {
                item_id,
                item_name,
                change,
                nuyen: paid,
                karma,
            } => {
                let before = essence_left(&working);
                habits::taking(
                    &mut working,
                    item_id,
                    change.active,
                    career.now().map(habits::week),
                );
                match items::find_mut(&mut working.items, item_id) {
                    Some(item) => {
                        change.apply(item);
                        if let Some(pirated) = change.pirated {
                            crate::engine::programs::patch(
                                item,
                                pirated,
                                career.now().map(habits::week),
                            );
                        }
                    }
                    None => problems.push(say!(
                        "{item_name} was changed, but isn't there",
                        item_name = name("", item_name)
                    )),
                }
                keep_essence_loss(&mut working, before);
                nuyen -= paid;
                karma_spent += karma;
            }

            LedgerEvent::ItemMoved {
                item_id,
                item_name,
                parent_id,
            } => {
                let before = essence_left(&working);
                if let Err(problem) = items::move_to(&mut working.items, item_id, parent_id) {
                    problems.push(say!(
                        "{item_name} was moved, but {problem}",
                        item_name = name("", item_name),
                        problem
                    ));
                }
                keep_essence_loss(&mut working, before);
            }

            LedgerEvent::ItemRemoved {
                item_id,
                item_name,
                nuyen: received,
                ..
            } => {
                let before = essence_left(&working);
                if !lose_item(&mut working, item_id) {
                    problems.push(say!(
                        "{item_name} was removed, but wasn't there",
                        item_name = name("", item_name)
                    ));
                }
                keep_essence_loss(&mut working, before);
                nuyen += received;
            }

            LedgerEvent::ConditionChanged { now } => condition.clone_from(&**now),

            LedgerEvent::HouseRulesChanged { house } => {
                let standard = || BuildSettings::standard(base.edition);
                working.build.get_or_insert_with(standard).house = house.as_ref().clone();
            }

            LedgerEvent::ContactSaved {
                contact,
                karma,
                nuyen: paid,
                ..
            } => {
                let mut known = working.contacts.iter_mut();
                match known.find(|c| c.id == contact.id) {
                    Some(old) => {
                        if *karma > 0 || *paid > 0 || contact.favors < old.favors {
                            career.contact(old, contact);
                        }
                        old.clone_from(contact);
                    }
                    None => working.contacts.push(contact.as_ref().clone()),
                }
                nuyen -= paid;
                karma_spent += karma;
            }

            LedgerEvent::EntryRecorded { entry } => {
                karma_earned += entry.karma.max(0);
                karma_spent -= entry.karma.min(0);
                nuyen += entry.nuyen;
            }

            LedgerEvent::ReputationChanged {
                karma,
                nuyen: paid,
                helper,
                ..
            } => {
                career.apply(event);
                nuyen -= paid;
                karma_spent += karma;
                if !helper.is_empty() {
                    match working.contacts.iter_mut().find(|c| c.id == *helper) {
                        Some(contact) => contact.loyalty = contact.loyalty.saturating_sub(1),
                        None => problems.push(say!("the contact who helped isn't there")),
                    }
                }
            }

            LedgerEvent::StreetCredBurned { .. }
            | LedgerEvent::WeekSaved { .. }
            | LedgerEvent::WeekRemoved { .. } => career.apply(event),

            LedgerEvent::Undone { what, .. } => {
                problems.push(say!("{what} can't be taken back alone", what));
            }

            LedgerEvent::QualityRemoved {
                quality_id,
                quality_name,
                karma_cost,
            } => {
                let before = essence_left(&working);
                let gone = working.qualities.iter().find(|q| q.id == *quality_id);
                let gone = gone.filter(|_| working.edition == Edition::SR6).cloned();
                if !qualities::remove(&mut working.qualities, quality_id) {
                    problems.push(say!(
                        "{quality_name} was removed, but wasn't there",
                        quality_name = name("qualities/qualities", quality_name)
                    ));
                }
                if working.edition == Edition::SR6 {
                    keep_essence_loss(&mut working, before);
                    gone.iter().for_each(|q| brought::end(&mut working, q));
                }
                forget_magic(&mut working, quality_id);
                working.contacts.retain(|c| c.brought_by != *quality_id);
                karma_spent += karma_cost;
            }
        }
        if base.edition == Edition::SR6 {
            sr6_magic::grades::lose(&mut working);
        }
        feeding::settle(&mut working);
        sr6_change::burn_out(&mut working, at_stake);
    }

    // Compute derived stats using the rules engine
    let mut computed = rules.apply_improvements(&working, &[]);
    let errors = problems.into_iter().map(|p| ValidationError {
        severity: ValidationSeverity::Warning,
        field: "ledger".to_string(),
        message: say!("Career history: {problem}", problem = p),
    });
    computed.validation_errors.extend(errors);
    computed.total_karma_earned = karma_earned;
    computed.total_karma_spent = karma_spent;
    computed.nuyen = nuyen;
    if let Some(animal) = &mut computed.as_animal {
        animal.condition = condition.clone();
    }
    computed.condition = condition;
    let now = career.now().map(habits::week);
    computed.people = people::of(&computed, career);
    computed.people.habits = habits::of(&computed, now);
    computed.people.downtime = downtime::of(&computed, events);
    computed.initiation_grade = working.purchases.initiations.len() as u8;
    computed.submersion_grade = working.purchases.submersions.len() as u8;
    let magical = match computed.base.edition {
        Edition::SR4 | Edition::SR5 => magic::problems(&computed)
            .into_iter()
            .chain(magic::too_strong(&computed, false))
            .chain(resonance::problems(&computed, false))
            .collect(),
        // Its rules check that themselves.
        Edition::SR6 => vec![],
    };
    computed
        .validation_errors
        .extend(magical.into_iter().map(|(field, message)| ValidationError {
            severity: ValidationSeverity::Warning,
            field: field.to_string(),
            message,
        }));

    computed
}

/// For the Infected who drain it, the most there can be: what they have comes and goes.
fn essence_left(base: &CharacterBase) -> i32 {
    if base.edition == Edition::SR6
        && let Some(most) = infected::most_now(base)
    {
        return most;
    }
    base.essence().essence.0
}

/// Essence never comes back: what an augmentation took stays lost when it is taken out.
fn keep_essence_loss(base: &mut CharacterBase, before: i32) {
    base.essence_hole = 0;
    base.essence_hole = (essence_left(base) - before).max(0);
}

/// False if there is no such attribute.
fn apply_attribute_change(base: &mut CharacterBase, attribute: &str, new_value: u8) -> bool {
    match attribute.to_lowercase().as_str() {
        "body" | "bod" => base.attributes.body = new_value,
        "agility" | "agi" => base.attributes.agility = new_value,
        "reaction" | "rea" => base.attributes.reaction = new_value,
        "strength" | "str" => base.attributes.strength = new_value,
        "willpower" | "wil" => base.attributes.willpower = new_value,
        "logic" | "log" => base.attributes.logic = new_value,
        "intuition" | "int" => base.attributes.intuition = new_value,
        "charisma" | "cha" => base.attributes.charisma = new_value,
        "edge" | "edg" => base.attributes.edge = new_value,
        "magic" | "mag" => base.attributes.magic = Some(new_value),
        "resonance" | "res" => base.attributes.resonance = Some(new_value),
        "depth" | "dep" => base.attributes.depth = Some(new_value),
        name => return two_forms::raise(base, name, new_value),
    }
    true
}

/// Takes an item away, with what is in it and what they brought. Or a spell that something else
/// brought and no longer does.
fn lose_item(working: &mut CharacterBase, id: &str) -> bool {
    fn forget(working: &mut CharacterBase, item: &OwnedItem) {
        qualities::remove_from(&mut working.qualities, &item.id);
        forget_magic(working, &item.id);
        for part in &item.children {
            forget(working, part);
        }
    }
    let Some(item) = items::take(&mut working.items, id) else {
        let before = working.spells.len();
        working
            .spells
            .retain(|s| s.id != id || !id.starts_with(GRANTED));
        return working.spells.len() < before;
    };
    forget(working, &item);
    true
}

/// Metamagics and spells that came with something go with it.
fn forget_magic(working: &mut CharacterBase, source: &str) {
    let came_with = format!("{GRANTED}{source}:");
    working.items.retain(|i| !i.id.starts_with(&came_with));
    working.spells.retain(|s| !s.id.starts_with(&came_with));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::events::ItemChange;
    use crate::model::{
        attributes::{Attributes, Metatype},
        edition::Edition,
        skills::Skill,
    };
    use crate::rules::sr4::SR4Rules;

    fn make_base() -> CharacterBase {
        CharacterBase {
            id: "char1".to_string(),
            campaign_id: "camp1".to_string(),
            name: "Test Runner".to_string(),
            edition: Edition::SR4,
            metatype: Metatype::Human,
            racial_limits: None,
            build: None,
            purchases: Default::default(),
            attributes: Attributes {
                body: 4,
                agility: 5,
                reaction: 4,
                strength: 3,
                willpower: 3,
                logic: 3,
                intuition: 4,
                charisma: 2,
                edge: 3,
                essence: 600,
                magic: None,
                resonance: None,
                depth: None,
            },
            skills: vec![
                Skill {
                    id: "pistols".to_string(),
                    name: "Pistols".to_string(),
                    linked_attribute: "AGI".to_string(),
                    group: None,
                    rating: 4,
                    specializations: vec![],
                    ..Default::default()
                },
                Skill {
                    id: "dodge".to_string(),
                    name: "Dodge".to_string(),
                    linked_attribute: "REA".to_string(),
                    group: None,
                    rating: 3,
                    specializations: vec![],
                    ..Default::default()
                },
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
            tradition_name: None,
            notes: String::new(),
            priority_selection: None,
            magic_tradition: None,
            essence_hole: 0,
        }
    }

    #[test]
    fn raises_logged_twice_are_charged_once() {
        let raise = LedgerEvent::AttributeImproved {
            attribute: "body".to_string(),
            from: 3,
            to: 4,
            karma_cost: 20,
        };
        let spent = |description: &str| LedgerEvent::KarmaSpent {
            amount: 20,
            description: description.to_string(),
        };
        let total =
            |events: &[LedgerEvent]| project(&make_base(), events, &SR4Rules).total_karma_spent;
        assert_eq!(total(&[raise.clone(), spent("body 3 → 4")]), 20);
        // Real expenses still count.
        assert_eq!(total(&[raise.clone(), spent("Bought off a quality")]), 40);
        assert_eq!(
            total(&[raise, spent("body 3 → 4"), spent("body 3 → 4")]),
            40
        );
    }

    #[test]
    fn the_last_condition_counts() {
        let hurt = |physical, edge_spent| LedgerEvent::ConditionChanged {
            now: Box::new(Condition {
                physical,
                edge_spent,
                ..Default::default()
            }),
        };
        let computed = project(&make_base(), &[hurt(3, 1), hurt(5, 0)], &SR4Rules);
        assert_eq!(
            (computed.condition.physical, computed.condition.edge_spent),
            (5, 0)
        );
        // The monitor itself doesn't change.
        assert_eq!(computed.physical_condition_monitor, 10);
    }

    #[test]
    fn project_empty_ledger() {
        let base = make_base();
        let rules = SR4Rules;
        let computed = project(&base, &[], &rules);
        assert_eq!(computed.total_karma_earned, 0);
        assert_eq!(computed.total_karma_spent, 0);
        assert_eq!(computed.nuyen, 0);
        assert_eq!(computed.computed_attributes.body, 4);
    }

    #[test]
    fn project_karma_earned_and_spent() {
        let base = make_base();
        let events = vec![
            LedgerEvent::KarmaReceived {
                amount: 10,
                reason: "Run reward".to_string(),
                run_id: Some("run1".to_string()),
            },
            LedgerEvent::KarmaSpent {
                amount: 6,
                description: "Bought stuff".to_string(),
            },
        ];
        let computed = project(&base, &events, &SR4Rules);
        assert_eq!(computed.total_karma_earned, 10);
        assert_eq!(computed.total_karma_spent, 6);
    }

    #[test]
    fn project_nuyen_flow() {
        let base = make_base();
        let events = vec![
            LedgerEvent::NuyenReceived {
                amount: 20_000,
                reason: "Run payment".to_string(),
                run_id: None,
            },
            LedgerEvent::NuyenSpent {
                amount: 5_000,
                description: "Ammo".to_string(),
            },
        ];
        let computed = project(&base, &events, &SR4Rules);
        assert_eq!(computed.nuyen, 15_000);
    }

    #[test]
    fn project_skill_improved() {
        let base = make_base();
        let events = vec![LedgerEvent::SkillImproved {
            skill_name: "Pistols".to_string(),
            from: 4,
            to: 5,
            karma_cost: 10,
            linked_attribute: None,
            subject: String::new(),
        }];
        let computed = project(&base, &events, &SR4Rules);
        // The working base's Pistols skill should now be 5
        let pistols = computed
            .base
            .skills
            .iter()
            .find(|s| s.name == "Pistols")
            .unwrap();
        assert_eq!(pistols.rating, 5);
        assert_eq!(computed.total_karma_spent, 10);
    }

    #[test]
    fn project_attribute_improved() {
        let base = make_base();
        let events = vec![LedgerEvent::AttributeImproved {
            attribute: "body".to_string(),
            from: 4,
            to: 5,
            karma_cost: 25,
        }];
        let computed = project(&base, &events, &SR4Rules);
        assert_eq!(computed.computed_attributes.body, 5);
        assert_eq!(computed.total_karma_spent, 25);
        // Body 5 → physical CM = 8 + ceil(5/2) = 11
        assert_eq!(computed.physical_condition_monitor, 11);
    }

    #[test]
    fn project_gear_acquired_and_lost() {
        let base = make_base();
        let events = vec![
            LedgerEvent::GearAcquired {
                item_id: "g1".to_string(),
                item_name: "Medkit".to_string(),
                cost: 500,
            },
            LedgerEvent::GearAcquired {
                item_id: "g2".to_string(),
                item_name: "Ammo".to_string(),
                cost: 100,
            },
            LedgerEvent::GearLost {
                item_id: "g1".to_string(),
                item_name: "Medkit".to_string(),
            },
        ];
        let computed = project(&base, &events, &SR4Rules);
        assert_eq!(computed.base.gear.len(), 1);
        assert_eq!(computed.base.gear[0].name, "Ammo");
        assert_eq!(computed.nuyen, -600); // Spent 500 + 100, no income
    }

    #[test]
    fn project_contact_lifecycle() {
        let base = make_base();
        let events = vec![
            LedgerEvent::ContactAdded {
                contact_id: "c1".to_string(),
                name: "Fixer".to_string(),
                connection: 3,
                loyalty: 2,
            },
            LedgerEvent::ContactChanged {
                contact_id: "c1".to_string(),
                new_connection: 4,
                new_loyalty: 3,
            },
            LedgerEvent::ContactAdded {
                contact_id: "c2".to_string(),
                name: "Street Doc".to_string(),
                connection: 2,
                loyalty: 1,
            },
            LedgerEvent::ContactLost {
                contact_id: "c2".to_string(),
                reason: "Burned".to_string(),
            },
        ];
        let computed = project(&base, &events, &SR4Rules);
        assert_eq!(computed.base.contacts.len(), 1);
        let fixer = &computed.base.contacts[0];
        assert_eq!(fixer.name, "Fixer");
        assert_eq!(fixer.connection, 4);
        assert_eq!(fixer.loyalty, 3);
    }

    #[test]
    fn project_full_career_three_runs() {
        let base = make_base();
        let events = vec![
            // Run 1: milk run
            LedgerEvent::RunCompleted {
                run_id: "run1".to_string(),
                name: "Milk Run".to_string(),
                date: "2078-01-15".to_string(),
                notes: "Quick courier job".to_string(),
            },
            LedgerEvent::KarmaReceived {
                amount: 5,
                reason: "Run reward".to_string(),
                run_id: Some("run1".to_string()),
            },
            LedgerEvent::NuyenReceived {
                amount: 8_000,
                reason: "Run payment".to_string(),
                run_id: Some("run1".to_string()),
            },
            // Spend karma: improve Dodge 3→4
            LedgerEvent::SkillImproved {
                skill_name: "Dodge".to_string(),
                from: 3,
                to: 4,
                karma_cost: 8,
                linked_attribute: None,
                subject: String::new(),
            },
            // Run 2: wetwork
            LedgerEvent::RunCompleted {
                run_id: "run2".to_string(),
                name: "Wetwork".to_string(),
                date: "2078-02-10".to_string(),
                notes: "Messy".to_string(),
            },
            LedgerEvent::KarmaReceived {
                amount: 8,
                reason: "Run reward".to_string(),
                run_id: Some("run2".to_string()),
            },
            LedgerEvent::NuyenReceived {
                amount: 15_000,
                reason: "Run payment".to_string(),
                run_id: Some("run2".to_string()),
            },
            // Buy gear
            LedgerEvent::NuyenSpent {
                amount: 3_000,
                description: "Armor vest".to_string(),
            },
            // Add a contact
            LedgerEvent::ContactAdded {
                contact_id: "c1".to_string(),
                name: "Fixer".to_string(),
                connection: 3,
                loyalty: 2,
            },
            // Improve Body 4→5
            LedgerEvent::AttributeImproved {
                attribute: "body".to_string(),
                from: 4,
                to: 5,
                karma_cost: 25,
            },
            // Run 3: heist
            LedgerEvent::RunCompleted {
                run_id: "run3".to_string(),
                name: "Heist".to_string(),
                date: "2078-03-20".to_string(),
                notes: "Big score".to_string(),
            },
            LedgerEvent::KarmaReceived {
                amount: 10,
                reason: "Run reward".to_string(),
                run_id: Some("run3".to_string()),
            },
            LedgerEvent::NuyenReceived {
                amount: 25_000,
                reason: "Run payment".to_string(),
                run_id: Some("run3".to_string()),
            },
        ];

        let computed = project(&base, &events, &SR4Rules);

        // Karma: earned 5+8+10=23, spent 8 (skill) + 25 (attr) = 33
        assert_eq!(computed.total_karma_earned, 23);
        assert_eq!(computed.total_karma_spent, 33);

        // Nuyen: earned 8k+15k+25k=48k, spent 3k
        assert_eq!(computed.nuyen, 45_000);

        // Skills: Dodge should be 4
        let dodge = computed
            .base
            .skills
            .iter()
            .find(|s| s.name == "Dodge")
            .unwrap();
        assert_eq!(dodge.rating, 4);

        // Attributes: Body should be 5 → physical CM = 11
        assert_eq!(computed.computed_attributes.body, 5);
        assert_eq!(computed.physical_condition_monitor, 11);

        // Contact
        assert_eq!(computed.base.contacts.len(), 1);
        assert_eq!(computed.base.contacts[0].name, "Fixer");

        // Initiative: REA 4 + INT 4 = 8
        assert_eq!(computed.initiative, 8);
    }

    fn item(id: &str, children: Vec<OwnedItem>) -> OwnedItem {
        OwnedItem {
            id: id.to_string(),
            kind: "gear/gears".to_string(),
            name: id.to_string(),
            children,
            ..Default::default()
        }
    }

    #[test]
    fn items_are_bought_changed_and_sold() {
        let mut base = make_base();
        base.items = vec![item("link", vec![])];
        let acquired = LedgerEvent::ItemAcquired {
            item: Box::new(item("module", vec![item("chip", vec![])])),
            parent_id: Some("link".to_string()),
            nuyen: 300,
            karma: 0,
        };
        let changed = LedgerEvent::ItemChanged {
            item_id: "chip".to_string(),
            item_name: "chip".to_string(),
            change: Box::new(ItemChange {
                rating: Some(4),
                equipped: Some(false),
                ..Default::default()
            }),
            nuyen: 50,
            karma: 2,
        };
        let computed = project(&base, &[acquired.clone(), changed], &SR4Rules);
        let chip = &computed.base.items[0].children[0].children[0];
        assert_eq!((chip.rating, chip.equipped), (4, false));
        assert_eq!((computed.nuyen, computed.total_karma_spent), (-350, 2));
        assert!(computed.validation_errors.is_empty());

        let removed = LedgerEvent::ItemRemoved {
            item_id: "module".to_string(),
            item_name: "module".to_string(),
            nuyen: 100,
            reason: "Sold".to_string(),
        };
        let twice = [acquired, removed.clone(), removed];
        let computed = project(&base, &twice, &SR4Rules);
        assert!(computed.base.items[0].children.is_empty());
        assert_eq!(computed.nuyen, -100);
        assert_eq!(computed.validation_errors.len(), 1);
    }

    #[test]
    fn an_item_with_an_id_that_is_there_takes_its_place() {
        let mut base = make_base();
        base.items = vec![item("car", vec![item("mod", vec![])])];
        let mut better = item("mod", vec![]);
        better.name = "Retrofit".to_string();
        let work = LedgerEvent::ItemAcquired {
            item: Box::new(better),
            parent_id: None,
            nuyen: 300,
            karma: 0,
        };
        let now = project(&base, &[work], &SR4Rules);
        assert_eq!((now.base.items.len(), now.nuyen), (1, -300));
        let mods = &now.base.items[0].children;
        assert_eq!((mods.len(), mods[0].name.as_str()), (1, "Retrofit"));
        assert!(now.validation_errors.is_empty());
    }

    #[test]
    fn losing_gear_finds_items_too() {
        let mut base = make_base();
        base.items = vec![item("link", vec![item("module", vec![])])];
        let lost = LedgerEvent::GearLost {
            item_id: "module".to_string(),
            item_name: "module".to_string(),
        };
        let computed = project(&base, &[lost], &SR4Rules);
        assert!(computed.base.items[0].children.is_empty());
        assert!(computed.validation_errors.is_empty());
    }

    #[test]
    fn new_skills_and_magic_are_not_charged_for_nothing() {
        let mut base = make_base();
        base.attributes.magic = Some(4);
        let learned = LedgerEvent::SkillImproved {
            skill_name: "Diving".to_string(),
            from: 0,
            to: 1,
            karma_cost: 4,
            linked_attribute: Some("BOD".to_string()),
            subject: String::new(),
        };
        let raised = |attribute: &str| LedgerEvent::AttributeImproved {
            attribute: attribute.to_string(),
            from: 4,
            to: 5,
            karma_cost: 25,
        };
        let computed = project(
            &base,
            &[learned, raised("magic"), raised("luck")],
            &SR4Rules,
        );
        let diving = computed.base.skills.iter().find(|s| s.name == "Diving");
        assert_eq!(diving.unwrap().linked_attribute, "BOD");
        assert_eq!(computed.base.attributes.magic, Some(5));
        assert_eq!(computed.validation_errors.len(), 1);
    }

    /// Ledgers can't be edited, so entries as every released version wrote them must still read,
    /// and come to the same totals.
    #[test]
    fn old_ledgers_still_come_to_the_same() {
        let old = r#"[
            {"RunCompleted": {"run_id": "r", "name": "n", "date": "d", "notes": ""}},
            {"KarmaReceived": {"amount": 60, "reason": "", "run_id": null}},
            {"KarmaSpent": {"amount": 1, "description": ""}},
            {"NuyenReceived": {"amount": 1000, "reason": "", "run_id": null}},
            {"NuyenSpent": {"amount": 10, "description": ""}},
            {"GearAcquired": {"item_id": "g", "item_name": "Rope", "cost": 100}},
            {"GearLost": {"item_id": "g", "item_name": "Rope"}},
            {"ContactAdded": {"contact_id": "c", "name": "Fixer", "connection": 2, "loyalty": 1}},
            {"ContactChanged": {"contact_id": "c", "new_connection": 3, "new_loyalty": 1}},
            {"ContactLost": {"contact_id": "c", "reason": ""}},
            {"SkillImproved": {"skill_name": "Pistols", "from": 1, "to": 2, "karma_cost": 4}},
            {"AttributeImproved": {"attribute": "body", "from": 4, "to": 5, "karma_cost": 25}},
            {"Initiated": {"new_grade": 1, "karma_cost": 13}},
            {"Submerged": {"new_grade": 1, "karma_cost": 13}},
            {"QualityAdded": {"quality_id": "q", "quality_name": "Guts", "karma_cost": 5}},
            {"QualityRemoved": {"quality_id": "q", "quality_name": "Guts", "karma_cost": 2}}
        ]"#;
        let events: Vec<LedgerEvent> = serde_json::from_str(old).unwrap();
        let computed = project(&make_base(), &events, &SR4Rules);
        assert_eq!(computed.total_karma_earned, 60);
        assert_eq!(computed.total_karma_spent, 63);
        assert_eq!(computed.nuyen, 890);
        assert_eq!(computed.base.attributes.body, 5);
        assert!(computed.base.qualities.is_empty() && computed.base.contacts.is_empty());
        let accounts = accounts::of(&events, &[]);
        let last = accounts.lines.last().unwrap();
        assert_eq!((last.karma_left, last.nuyen_left), (-3, 890));
        assert!(computed.validation_errors.is_empty());
    }

    #[test]
    fn qualities_leave_with_the_implant_that_brought_them() {
        let mut base = make_base();
        base.items = vec![item("arm", vec![item("chip", vec![])])];
        let named = |id: &str| Quality {
            id: id.to_string(),
            ..Default::default()
        };
        base.qualities = vec![named("granted:chip:1"), named("lucky")];
        let sold = LedgerEvent::ItemRemoved {
            item_id: "arm".to_string(),
            item_name: "arm".to_string(),
            nuyen: 0,
            reason: "Sold".to_string(),
        };
        let computed = project(&base, &[sold], &SR4Rules);
        assert_eq!(computed.base.qualities, vec![named("lucky")]);
    }

    #[test]
    fn essence_stays_lost_when_an_augmentation_is_taken_out() {
        let ware = |id: &str, essence: &str| {
            let mut ware = item(id, vec![]);
            ware.kind = "cyberware/cyberwares".to_string();
            ware.data = serde_json::json!({"ess": essence});
            ware
        };
        let mut base = make_base();
        base.attributes.magic = Some(5);
        base.items = vec![ware("eyes", "0.5")];
        let removed = |id: &str| LedgerEvent::ItemRemoved {
            item_id: id.to_string(),
            item_name: id.to_string(),
            nuyen: 0,
            reason: "Sold".to_string(),
        };
        let acquired = |id: &str, essence: &str| LedgerEvent::ItemAcquired {
            item: Box::new(ware(id, essence)),
            parent_id: None,
            nuyen: 0,
            karma: 0,
        };
        let essence = |events: &[LedgerEvent]| {
            let computed = project(&base, events, &SR4Rules);
            let attributes = computed.computed_attributes;
            (attributes.essence, attributes.magic)
        };
        // Bought and sold: 2.0 stays lost, and the Magic it burned.
        let mut events = vec![acquired("arm", "1.5"), removed("arm")];
        assert_eq!(essence(&events), (400, Some(3)));
        // What was there from the start leaves a hole too.
        assert_eq!(essence(&[removed("eyes")]), (550, Some(4)));
        // New ones use the hole up first, then cost more.
        events.push(acquired("leg", "1.0"));
        assert_eq!(essence(&events), (400, Some(3)));
        events.push(acquired("skull", "0.75"));
        assert_eq!(essence(&events), (375, Some(2)));
    }

    #[test]
    fn items_move_with_what_is_in_them() {
        let mut base = make_base();
        base.items = vec![
            item("bag", vec![item("torch", vec![])]),
            item("coat", vec![]),
        ];
        let bought = |id: &str, name: &str| LedgerEvent::ItemAcquired {
            item: Box::new(OwnedItem {
                name: name.to_string(),
                ..item(id, vec![])
            }),
            parent_id: None,
            nuyen: 0,
            karma: 0,
        };
        // One with a known id takes that one's place.
        let events = [bought("coat", "Cape"), bought("hat", "Hat")];
        let items = project(&base, &events, &SR4Rules).base.items;
        let names: Vec<_> = items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(names, ["bag", "coat", "hat"]);
        assert_eq!(items[1].name, "Cape");

        let moved = |id: &str, to: Option<&str>| LedgerEvent::ItemMoved {
            item_id: id.to_string(),
            item_name: id.to_string(),
            parent_id: to.map(str::to_string),
        };
        let after = |events: &[LedgerEvent]| {
            let computed = project(&base, events, &SR4Rules);
            let ids = |items: &[OwnedItem]| -> Vec<String> {
                items.iter().map(|i| i.id.clone()).collect()
            };
            let (items, problems) = (computed.base.items, computed.validation_errors);
            (ids(&items), items, problems)
        };
        let (top, items, problems) = after(&[moved("bag", Some("coat"))]);
        assert_eq!((top, problems.len()), (vec!["coat".to_string()], 0));
        assert_eq!(items[0].children[0].children[0].id, "torch");
        let (top, ..) = after(&[moved("torch", None)]);
        assert_eq!(
            top,
            ["bag", "coat"]
                .map(str::to_string)
                .into_iter()
                .chain(["torch".to_string()])
                .collect::<Vec<_>>()
        );
        // In itself, or into something that's gone: it stays where it was, and that's reported.
        for (id, to) in [("bag", "torch"), ("bag", "bag"), ("bag", "sold")] {
            let (top, items, problems) = after(&[moved(id, Some(to))]);
            assert_eq!((top.len(), problems.len()), (2, 1), "{to}");
            assert_eq!(items[0].children.len(), 1);
        }
    }

    #[test]
    fn sr6_characters_are_not_checked_against_sr5_magic() {
        use crate::rules::sr5::SR5Rules;
        let complains = |edition| {
            let mut base = crate::engine::sheet::tests::base(edition);
            base.magic_tradition = Some(MagicTradition::Technomancer);
            base.attributes.resonance = Some(1);
            let form = |n: i32| serde_json::json!({"id": n.to_string(), "name": n.to_string(), "data": {}});
            base.complex_forms = (0..9)
                .map(|n| crate::model::magic::ComplexForm::new(n.to_string(), form(n)).unwrap())
                .collect();
            !project(&base, &[], &SR5Rules).validation_errors.is_empty()
        };
        assert!(complains(Edition::SR5));
        assert!(!complains(Edition::SR6));
    }
}
