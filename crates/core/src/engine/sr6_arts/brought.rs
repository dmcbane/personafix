//! What a quality brings besides dice: a contact, a language, levels of attributes.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use super::data::rules;
use crate::engine::sr6::{ATTRIBUTES, Traits};
use crate::model::said::{self, Said, word};
use crate::model::{
    character::{CharacterBase, CharacterDraft},
    contacts::Contact,
    qualities::Quality,
    skills::KnowledgeSkill,
};
use crate::say;

/// A contact who comes with a quality.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct BroughtContact {
    /// Until the player gives another.
    pub name: String,
    pub archetype: String,
    pub connection: u8,
    /// Instead of that, by the price that was paid.
    pub connection_by_option: BTreeMap<String, u8>,
    pub loyalty: u8,
}

/// A knowledge skill or a language.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct BroughtKnowledge {
    pub name: String,
    /// "Knowledge" or "Language".
    pub category: String,
    pub native: bool,
}

/// The character still has the quality that brought something.
pub fn is_there(qualities: &[Quality], brought_by: &str) -> bool {
    !brought_by.is_empty() && qualities.iter().any(|q| q.id == brought_by)
}

/// Levels that qualities add to an attribute, or take. What can't be read is reported elsewhere.
pub fn change(qualities: &[Quality], field: &str) -> i32 {
    let own = |q| rules(q).ok()?.attributes.get(field).copied();
    let all = qualities.iter().filter_map(own);
    all.fold(0, |sum, n| sum.saturating_add(n))
}

/// How much qualities add to the Connection of each contact.
pub fn raises(contacts: &[Contact], qualities: &[Quality]) -> Vec<u8> {
    let mut out = vec![0; contacts.len()];
    for q in qualities {
        let by = rules(q).unwrap_or_default().raises_connection;
        let whose = contacts.iter().position(|c| is_for(q, c));
        if let (Some(by), Some(i)) = (by.get(&q.option), whose) {
            out[i] = by.saturating_add(out[i]);
        }
    }
    out
}

fn is_for(q: &Quality, contact: &Contact) -> bool {
    let choice = q.choice.trim();
    !choice.is_empty() && contact.name.trim() == choice
}

/// Qualities taken for a contact who isn't there.
pub fn without_contact(contacts: &[Contact], qualities: &[Quality]) -> Vec<Said> {
    let raising = |q: &&Quality| !rules(q).unwrap_or_default().raises_connection.is_empty();
    let lonely = |q: &&Quality| !contacts.iter().any(|c| is_for(q, c));
    let all = qualities.iter().filter(raising).filter(lonely);
    all.map(|q| {
        say!(
            "{name}: there is no contact named {contact}",
            name = said::name("qualities/qualities", &q.name),
            contact = q.choice.trim()
        )
    })
    .collect()
}

/// Connection and Loyalty of the contact who comes with a quality.
fn ratings(q: &Quality) -> Option<(u8, u8)> {
    let person = rules(q).ok()?.contact?;
    let connection = person.connection_by_option.get(&q.option);
    Some((*connection.unwrap_or(&person.connection), person.loyalty))
}

/// The same, for a contact. None: no quality of the character brought it.
pub fn given(contact: &Contact, qualities: &[Quality]) -> Option<(u8, u8)> {
    let mut all = qualities.iter();
    ratings(all.find(|q| !q.id.is_empty() && q.id == contact.brought_by)?)
}

/// What a new character pays for each contact.
pub fn points(contacts: &[Contact], qualities: &[Quality]) -> Vec<i32> {
    let price = |(c, raise): (&Contact, u8)| match given(c, qualities) {
        Some(_) => 0,
        None => i32::from(c.connection) - i32::from(raise) + i32::from(c.loyalty),
    };
    let all = contacts.iter().zip(raises(contacts, qualities));
    all.map(price).collect()
}

fn person(q: &Quality) -> Option<Contact> {
    let (connection, loyalty) = ratings(q)?;
    let person = rules(q).ok()?.contact?;
    Some(Contact {
        id: format!("{}:contact", q.id),
        name: person.name,
        archetype: person.archetype,
        connection,
        loyalty,
        free: true,
        brought_by: q.id.clone(),
        ..Default::default()
    })
}

/// Instead of what the character knew of it.
fn teach(known: &mut Vec<KnowledgeSkill>, q: &Quality) {
    for new in rules(q).unwrap_or_default().knowledge {
        known.retain(|k| !k.name.trim().eq_ignore_ascii_case(&new.name));
        known.push(KnowledgeSkill {
            name: new.name,
            category: new.category,
            rating: 1,
            native: new.native,
            brought_by: q.id.clone(),
            ..Default::default()
        });
    }
}

/// Of a new character: adds what its qualities bring, and takes away what others brought. What the
/// player wrote about a contact stays.
pub fn settle(draft: &mut CharacterDraft) {
    let CharacterDraft {
        contacts,
        knowledge_skills: known,
        qualities,
        ..
    } = draft;
    contacts.retain(|c| c.brought_by.is_empty() || given(c, qualities).is_some());
    for new in qualities.iter().filter_map(person) {
        match contacts.iter_mut().find(|c| c.brought_by == new.brought_by) {
            None => contacts.push(new),
            Some(old) => {
                (old.connection, old.loyalty) = (new.connection, new.loyalty);
                (old.raised, old.free) = (0, true);
            }
        }
    }
    let raises = raises(contacts, qualities);
    for (contact, raise) in contacts.iter_mut().zip(raises) {
        let own = contact.connection.saturating_sub(contact.raised);
        (contact.connection, contact.raised) = (own.saturating_add(raise), raise);
    }
    known.retain(|k| k.brought_by.is_empty());
    qualities.iter().for_each(|q| teach(known, q));
}

fn attribute<'a>(base: &'a mut CharacterBase, field: &str) -> Option<&'a mut u8> {
    let a = &mut base.attributes;
    Some(match field {
        "body" => &mut a.body,
        "agility" => &mut a.agility,
        "reaction" => &mut a.reaction,
        "strength" => &mut a.strength,
        "willpower" => &mut a.willpower,
        "logic" => &mut a.logic,
        "intuition" => &mut a.intuition,
        "charisma" => &mut a.charisma,
        _ => return None,
    })
}

/// How much each attribute really changed when the quality came in play: `changed` in its data.
const CHANGED: &str = "changed";

/// The highest an attribute can be for this character.
fn most(base: &CharacterBase, field: &str) -> i32 {
    let limits = base.racial_limits.as_ref();
    let range = |limits| Traits::of(&base.qualities).attribute_range(limits, field).1;
    limits.map_or(u8::MAX.into(), range)
}

/// Why it can't come in play.
pub fn check(base: &CharacterBase, q: &Quality) -> Result<(), Said> {
    let mut own = base.clone();
    for (field, by) in rules(q)?.attributes {
        let most = most(base, &field);
        let now = attribute(&mut own, &field).map(|v| i32::from(*v));
        if by > 0 && now.is_some_and(|now| now.saturating_add(by) > most) {
            let (_, _, name) = ATTRIBUTES
                .iter()
                .find(|a| a.0 == field)
                .copied()
                .unwrap_or_default();
            return Err(say!(
                "{name} can't be above {most}",
                name = word(name),
                most
            ));
        }
    }
    Ok(())
}

/// In play: what a new quality brings.
pub fn begin(base: &mut CharacterBase, q: &Quality) {
    base.contacts.extend(person(q));
    teach(&mut base.knowledge_skills, q);
    let mut changed = serde_json::Map::new();
    for (field, by) in rules(q).unwrap_or_default().attributes {
        let most = most(base, &field);
        if let Some(value) = attribute(base, &field) {
            let was = i32::from(*value);
            // One that is above the highest already isn't lowered to it.
            let now = was.saturating_add(by).min(most.max(was)).clamp(1, 255);
            *value = now as u8;
            changed.insert(field, (now - was).into());
        }
    }
    let own = base.qualities.iter_mut().find(|own| own.id == q.id);
    if let (false, Some(Value::Object(data))) =
        (changed.is_empty(), own.and_then(|own| own.data.as_mut()))
    {
        data.insert(CHANGED.to_string(), changed.into());
    }
}

/// In play: what goes with a quality. Its contact goes too.
pub fn end(base: &mut CharacterBase, q: &Quality) {
    base.knowledge_skills.retain(|k| k.brought_by != q.id);
    let changed = q.data.as_ref().and_then(|d| d.get(CHANGED));
    for (field, by) in rules(q).unwrap_or_default().attributes {
        let by = match changed.and_then(|c| c[&field].as_i64()) {
            Some(by) => by as i32,
            None => by,
        };
        if let Some(value) = attribute(base, &field) {
            *value = (i32::from(*value).saturating_sub(by)).clamp(1, 255) as u8;
        }
    }
}
