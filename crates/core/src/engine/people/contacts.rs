//! What contacts cost, and how good they can be.

use std::collections::HashMap;

use serde_json::Value;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::engine::effects::{Effect, EffectKind, total};
use crate::engine::learning;
use crate::engine::sr6_arts::brought;
use crate::model::rule_table::{Rule, Rules};
use crate::model::said::{Said, name};
use crate::model::{
    character::{CharacterBase, CharacterDraft, ComputedCharacter},
    contacts::Contact,
    edition::Edition,
    qualities::Quality,
};
use crate::rules::sr4_bp;
use crate::say;

/// SR5: the most a contact can cost at creation.
pub const MOST_POINTS: i32 = 7;
/// SR6: Companion p. 175.
const MOST_GROUP_LOYALTY: u8 = 8;

/// SR5: points for a contact at creation.
pub fn points(contact: &Contact, effects: &[Effect]) -> i32 {
    if contact.free || contact.pet || contact.enemy {
        return 0;
    }
    let sum = |kind| total(effects, kind, Edition::SR5) as i32;
    let full = i32::from(contact.connection)
        + i32::from(contact.loyalty)
        + i32::from(contact.family)
        + 2 * i32::from(contact.blackmail);
    let least = 2 + sum(EffectKind::ContactMinimum);
    (full + sum(EffectKind::ContactPoints)).max(least).max(0)
}

/// SR5: karma for enemies, where the table has them.
pub fn enemy_karma(all: &[Contact], rules: Rules) -> i32 {
    if !rules.on(Rule::Enemies) {
        return 0;
    }
    let enemies = all.iter().filter(|c| c.enemy && !c.free);
    let points = enemies.map(|c| i32::from(c.connection) + i32::from(c.loyalty));
    points.sum::<i32>() * rules.get(Rule::EnemyKarma)
}

/// What each contact of a draft costs, by its id: points or karma. An enemy gives them back.
pub fn costs(draft: &CharacterDraft) -> HashMap<String, i32> {
    if draft.edition == Edition::SR6 {
        let points = brought::points(&draft.contacts, &draft.qualities);
        let ids = draft.contacts.iter().map(|c| c.id.clone());
        return ids.zip(points).collect();
    }
    let effects = learning::effects_of(draft);
    let cost = |c: &Contact| match draft.edition {
        Edition::SR4 => sr4_bp::cost_contact(draft, c),
        Edition::SR5 if c.enemy => -enemy_karma(std::slice::from_ref(c), draft.rules()),
        Edition::SR5 => points(c, &effects),
        Edition::SR6 => 0, // counted above
    };
    let all = draft.contacts.iter();
    all.map(|c| (c.id.clone(), cost(c))).collect()
}

/// SR5: contacts that cost more than one may. `friends`: those with high Connection may.
pub fn too_dear<'a>(
    all: &'a [Contact],
    effects: &'a [Effect],
    friends: bool,
) -> impl Iterator<Item = &'a Contact> {
    all.iter().filter(move |c| {
        points(c, effects) > MOST_POINTS && !(friends && c.connection >= HIGH_CONNECTION)
    })
}

/// SR5: from here on Friends in High Places pays for a contact.
pub const HIGH_CONNECTION: u8 = 8;

pub const HIGH_PLACES: &str = "Friends in High Places";

/// The highest Connection and Loyalty.
pub fn most(edition: Edition) -> (u8, u8) {
    match edition {
        Edition::SR4 => (6, 6),
        Edition::SR5 => (12, 6),
        Edition::SR6 => (12, 12),
    }
}

/// Karma for one more point in play. The books only have contacts earned; this is the price of a
/// point at creation, for groups that let players buy them.
pub(super) fn karma_in_play(rules: Rules) -> Option<i32> {
    let has = rules.has(Rule::ContactKarma);
    has.then(|| rules.get(Rule::ContactKarma))
}

/// The quality that brought a contact, if the character still has it.
pub fn is_brought(base: &CharacterBase, contact: &Contact) -> bool {
    !contact.brought_by.is_empty() && base.qualities.iter().any(|q| q.id == contact.brought_by)
}

pub(super) fn check(c: &ComputedCharacter, new: &Contact, karma: i32) -> Result<(), Said> {
    let edition = c.base.edition;
    let mut known = c.base.contacts.iter();
    let old = known.find(|k| k.id == new.id);
    if new.name.trim().is_empty() && new.archetype.trim().is_empty() {
        return Err(say!("Name the contact"));
    }
    let (connection, loyalty) = most(edition);
    let was = |f: fn(&Contact) -> u8| old.map_or(0, f);
    if edition == Edition::SR6 && new.group && new.loyalty > MOST_GROUP_LOYALTY {
        return Err(say!(
            "The Loyalty of a group can't be above {most}",
            most = MOST_GROUP_LOYALTY
        ));
    }
    // Characters from files can be over the limit already.
    if new.connection > connection.max(was(|o| o.connection)) {
        return Err(say!("Connection can't be above {most}", most = connection));
    }
    if new.loyalty > loyalty.max(was(|o| o.loyalty)) {
        return Err(say!("Loyalty can't be above {most}", most = loyalty));
    }
    if !new.pet && (new.connection == 0 || new.loyalty == 0) {
        return Err(say!("Connection and Loyalty are at least 1"));
    }
    if let Some(old) = old.filter(|o| o.fixed_loyalty > 0)
        && (new.loyalty != old.fixed_loyalty || new.fixed_loyalty != old.fixed_loyalty)
    {
        return Err(say!(
            "The Loyalty of {name} can't change",
            name = old.name.as_str()
        ));
    }
    let raised = |now: u8, was: u8| i32::from(now.saturating_sub(was));
    let raised = raised(new.connection, was(|o| o.connection))
        + raised(new.loyalty, was(|o| o.loyalty))
        + raised(new.group_rating, was(|o| o.group_rating));
    // SR6: a point of karma buys a favour (Companion p. 173).
    let price = match edition {
        Edition::SR6 => (new.favors - old.map_or(0, |o| o.favors)).max(0),
        _ => karma_in_play(c.base.rules()).unwrap_or(0) * raised,
    };
    match karma {
        0 => Ok(()),
        _ if karma == price => Ok(()),
        _ if price == 0 => Err(say!("That costs no karma")),
        _ => Err(say!("That costs {price} karma, or none as a reward", price)),
    }
}

/// SR6: what helping a contact to one more point of Connection takes (Companion p. 162).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Helping {
    /// The new Connection. It is also the karma, the weeks and the favours gained.
    pub connection: u8,
    #[ts(type = "number")]
    pub nuyen: i64,
}

/// None: a group has the Connection of its parts, and nobody is above the highest.
pub fn helping(contact: &Contact) -> Option<Helping> {
    let connection = contact.connection.saturating_add(1);
    if contact.group || contact.pet || connection > most(Edition::SR6).0 {
        return None;
    }
    let each = match connection {
        0..=3 => 1000,
        4..=6 => 3000,
        7..=9 => 5000,
        _ => 10_000,
    };
    let nuyen = each * i64::from(connection);
    Some(Helping { connection, nuyen })
}

/// SR6: what a group asks for every month (Companion p. 175).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Dues {
    #[ts(type = "number")]
    pub nuyen: i64,
    /// Can end in a half.
    pub days: f64,
}

/// A level asks for all that the lower ones do.
pub fn dues(contact: &Contact) -> Dues {
    let connection = contact.connection;
    let from = |level: u8| contact.loyalty >= level;
    let paid = [(3, 50), (5, 150), (7, 300)];
    let paid = paid.into_iter().filter(|(level, _)| from(*level));
    let half = f64::from(connection) / 2.0;
    let days = [(2, 1.0), (4, half), (6, half), (8, 2.0 * half)];
    let days = days.into_iter().filter(|(level, _)| from(*level));
    Dues {
        nuyen: paid.map(|(_, each)| each * i64::from(connection)).sum(),
        days: days.map(|(_, days)| days).sum(),
    }
}

/// Connection that is paid for has its price, in karma and nuyen together.
pub(super) fn check_helping(
    c: &ComputedCharacter,
    new: &Contact,
    karma: i32,
    nuyen: i64,
) -> Result<(), Said> {
    let old = c.base.contacts.iter().find(|k| k.id == new.id);
    let paid = karma != 0 || nuyen != 0;
    let Some(old) = old.filter(|o| paid && new.connection > o.connection) else {
        return Ok(());
    };
    if c.base.edition != Edition::SR6 {
        return Ok(());
    }
    let Some(price) = helping(old).filter(|p| p.connection == new.connection) else {
        return Err(say!("Connection is raised one point at a time"));
    };
    let gained = i32::from(price.connection);
    if (karma, nuyen, new.favors - old.favors) != (gained, price.nuyen, gained) {
        return Err(say!(
            "That costs {karma} karma and {nuyen}¥, or nothing as a reward",
            karma = gained,
            nuyen = price.nuyen
        ));
    }
    Ok(())
}

/// SR5: what a quality says about the contacts it brings, or about one the player picks.
fn asks<'a>(quality: &'a Quality, tag: &str) -> Option<&'a Value> {
    quality.data.as_ref()?.get("bonus")?.get(tag)
}

/// Adds the contacts that qualities bring, sets what they fix, and takes away those of qualities
/// that are gone. What the player wrote about them stays.
pub fn settle(contacts: &mut Vec<Contact>, qualities: &[Quality]) {
    contacts.retain(|c| c.brought_by.is_empty() || qualities.iter().any(|q| q.id == c.brought_by));
    for quality in qualities {
        let nodes = match asks(quality, "addcontact") {
            None => continue,
            Some(Value::Array(all)) => all.iter().collect(),
            Some(one) => vec![one],
        };
        let theirs = |c: &&mut Contact| c.brought_by == quality.id;
        let known = contacts.iter_mut().filter(theirs).count();
        for n in known..nodes.len() {
            contacts.push(Contact {
                id: format!("{}:contact:{n}", quality.id),
                archetype: quality.name.clone(),
                brought_by: quality.id.clone(),
                ..Default::default()
            });
        }
        for (contact, node) in contacts.iter_mut().filter(theirs).zip(nodes) {
            let number = |tag: &str| node.get(tag)?.as_str()?.parse::<u8>().ok();
            let has = |tag: &str| node.get(tag).is_some();
            contact.fixed_loyalty = number("forcedloyalty").unwrap_or(0);
            let loyalty = number("loyalty").unwrap_or(1).max(contact.fixed_loyalty);
            contact.connection = contact.connection.max(number("connection").unwrap_or(1));
            contact.loyalty = match contact.fixed_loyalty {
                0 => contact.loyalty.max(loyalty),
                fixed => fixed,
            };
            contact.free |= has("free");
            contact.group |= has("group") || has("forcegroup");
        }
    }
}

/// The contact a quality was taken for: its choice, or the first part of it.
fn picked<'a>(all: &'a [Contact], quality: &Quality) -> Option<&'a Contact> {
    let choice = quality.choice.trim();
    let first = choice.split(", ").next().unwrap_or(choice);
    let named = |name: &str| all.iter().find(|c| !name.is_empty() && c.name == name);
    named(choice).or_else(|| named(first))
}

/// Qualities taken for a contact who isn't there.
pub fn missing(contacts: &[Contact], qualities: &[Quality]) -> Vec<Said> {
    let asking = qualities
        .iter()
        .filter(|q| asks(q, "selectcontact").is_some());
    // One without a choice is reported already.
    asking
        .filter(|q| !q.choice.is_empty() && picked(contacts, q).is_none())
        .map(|q| {
            say!(
                "{name}: there is no contact named {contact}",
                name = name("qualities/qualities", &q.name),
                contact = &q.choice
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::rules::{sr5::SR5Rules, sr6::SR6Rules, traits::CharacterRules};
    use serde_json::json;

    fn contact(connection: u8, loyalty: u8) -> Contact {
        Contact {
            id: "c".to_string(),
            name: "Finn".to_string(),
            connection,
            loyalty,
            ..Default::default()
        }
    }

    fn cheaper(points: f64, least: f64) -> [Effect; 2] {
        [
            Effect::new(EffectKind::ContactPoints, "", points),
            Effect::new(EffectKind::ContactMinimum, "", least),
        ]
    }

    #[test]
    fn qualities_make_contacts_cheaper_down_to_a_least() {
        let known = Contact {
            family: true,
            blackmail: true,
            ..contact(3, 1)
        };
        assert_eq!(points(&known, &[]), 7);
        assert_eq!(points(&known, &cheaper(-2.0, 0.0)), 5);
        assert_eq!(points(&contact(1, 1), &cheaper(-2.0, 0.0)), 2);
        assert_eq!(points(&contact(1, 1), &cheaper(-1.0, -1.0)), 1);
        let pet = Contact {
            pet: true,
            ..contact(3, 3)
        };
        assert_eq!(points(&pet, &[]), 0);
    }

    #[test]
    fn a_contact_costs_seven_points_at_most_but_for_friends_in_high_places() {
        let all = [contact(8, 1), contact(4, 4), contact(4, 3)];
        assert_eq!(too_dear(&all, &[], false).count(), 2);
        assert_eq!(too_dear(&all, &[], true).count(), 1);
    }

    #[test]
    fn swc_p162_a_contact_is_helped_to_more_connection() {
        let price = |connection| helping(&contact(connection, 1)).map(|p| (p.connection, p.nuyen));
        assert_eq!(price(2), Some((3, 3000)));
        assert_eq!(price(3), Some((4, 12_000)));
        assert_eq!(price(6), Some((7, 35_000)));
        assert_eq!(price(9), Some((10, 100_000)));
        assert_eq!(price(12), None);
        let group = Contact {
            group: true,
            ..contact(3, 1)
        };
        assert_eq!(helping(&group), None);

        let mut c = base(Edition::SR6);
        c.contacts = vec![contact(3, 2)];
        let now = SR6Rules.apply_improvements(&c, &[]);
        let better = |connection, favors| Contact {
            favors,
            ..contact(connection, 2)
        };
        let try_it = |new: &Contact, karma, nuyen| check_helping(&now, new, karma, nuyen).is_ok();
        assert!(try_it(&better(4, 4), 4, 12_000));
        // As a reward it is free, but there are no favours for less than the price.
        assert!(try_it(&better(4, 0), 0, 0));
        assert!(!try_it(&better(4, 4), 4, 0));
        assert!(!try_it(&better(4, 4), 0, 12_000));
        assert!(!try_it(&better(4, 0), 4, 12_000));
        assert!(!try_it(&better(5, 5), 5, 15_000));
        // Favours have their own price.
        assert!(try_it(&better(3, 1), 1, 0));
    }

    #[test]
    fn swc_p175_a_group_asks_for_more_at_every_level() {
        let at = |loyalty| {
            let dues = dues(&contact(5, loyalty));
            (dues.nuyen, dues.days)
        };
        assert_eq!(at(1), (0, 0.0));
        assert_eq!(at(2), (0, 1.0));
        assert_eq!(at(3), (250, 1.0));
        assert_eq!(at(4), (250, 3.5));
        assert_eq!(at(5), (1000, 3.5));
        assert_eq!(at(6), (1000, 6.0));
        assert_eq!(at(7), (2500, 6.0));
        assert_eq!(at(8), (2500, 11.0));
    }

    #[test]
    fn contacts_are_raised_as_a_reward_or_for_their_price() {
        let mut c = base(Edition::SR5);
        c.contacts = vec![contact(3, 2)];
        let now = SR5Rules.apply_improvements(&c, &[]);
        assert!(check(&now, &contact(4, 3), 0).is_ok());
        assert!(check(&now, &contact(4, 3), 2).is_ok());
        assert!(check(&now, &contact(4, 3), 1).is_err());
        assert!(check(&now, &contact(3, 7), 0).is_err());
        assert!(check(&now, &contact(3, 0), 0).is_err());
        c.contacts[0].fixed_loyalty = 2;
        let now = SR5Rules.apply_improvements(&c, &[]);
        assert!(check(&now, &contact(3, 3), 0).is_err());

        let now = SR6Rules.apply_improvements(&base(Edition::SR6), &[]);
        assert!(check(&now, &contact(4, 9), 0).is_ok());
        assert!(check(&now, &contact(4, 9), 13).is_err());
        let group = |loyalty| Contact {
            group: true,
            ..contact(12, loyalty)
        };
        assert!(check(&now, &group(8), 0).is_ok());
        assert!(check(&now, &group(9), 0).is_err());
        // A favour for a point of karma.
        let owing = Contact {
            favors: 1,
            ..contact(4, 4)
        };
        assert!(check(&now, &owing, 1).is_ok());
        assert!(check(&now, &owing, 2).is_err());
    }

    #[test]
    fn a_quality_taken_for_a_contact_needs_that_contact() {
        let quality = |choice: &str| Quality {
            name: "Pipeline".to_string(),
            choice: choice.to_string(),
            data: Some(json!({"bonus": {"selectcontact": "", "selecttext": ""}})),
            ..Default::default()
        };
        let known = [contact(1, 1)];
        let mut c = base(Edition::SR5);
        c.qualities = vec![quality("Molly")];
        assert_eq!(SR5Rules.apply_improvements(&c, &[]).unapplied.len(), 1);
        assert!(missing(&known, &[quality("Finn"), quality("Finn, Kung Fu")]).is_empty());
        assert_eq!(missing(&known, &[quality(""), quality("Molly")]).len(), 1);
    }

    #[test]
    fn a_quality_brings_contacts_and_takes_them_along() {
        let made = Quality {
            id: "q".to_string(),
            name: "Family".to_string(),
            data: Some(json!({"bonus": {"addcontact":
                {"connection": "4", "forcedloyalty": "3", "free": "", "group": ""}}})),
            ..Default::default()
        };
        let mut all = vec![contact(1, 1)];
        settle(&mut all, std::slice::from_ref(&made));
        assert_eq!((all[1].connection, all[1].loyalty), (4, 3));
        assert!(all[1].free && all[1].group);
        // The player names it, and someone raised it.
        all[1].name = "Aunt".to_string();
        all[1].connection = 5;
        // One from a file has an id of its own.
        all[1].id = "other".to_string();
        let before = all.clone();
        settle(&mut all, std::slice::from_ref(&made));
        assert_eq!(all, before);
        settle(&mut all, &[]);
        assert_eq!(all.len(), 1);
    }

    #[test]
    fn refusals_have_parts_to_translate() {
        let now = SR5Rules.apply_improvements(&base(Edition::SR5), &[]);
        let refused = |c: Contact, karma| check(&now, &c, karma).unwrap_err();
        let high = refused(contact(3, 7), 0);
        assert_eq!(high, "Loyalty can't be above 6");
        assert_eq!(high.template(), "Loyalty can't be above {most}");
        let nobody = refused(Contact::default(), 0);
        assert_eq!(nobody.template(), "Name the contact");
    }

    #[test]
    fn swc_p173_and_p174_favours_are_counted_by_month_and_week() {
        use crate::ledger::{events::LedgerEvent, projection::project};
        use crate::model::people::Week;
        let mut c = base(Edition::SR6);
        c.contacts = vec![Contact {
            favors: 9,
            ..contact(4, 3)
        }];
        let week = |week: u8, notes: &str| LedgerEvent::WeekSaved {
            week: Week {
                year: 2085,
                week,
                notes: notes.to_string(),
            },
        };
        let saved = |favors: i32, loyalty: u8, karma: i32| LedgerEvent::ContactSaved {
            contact: Box::new(Contact {
                favors,
                ..contact(4, loyalty)
            }),
            karma,
            nuyen: 0,
            reason: String::new(),
        };
        let lately = |events: &[LedgerEvent]| {
            let all = project(&c, events, &SR6Rules).people.favors;
            let one = all.get("c").copied().unwrap_or_default();
            (one.used, one.bought)
        };
        // Without a calendar nobody knows when it was.
        assert_eq!(lately(&[saved(7, 3, 0)]), (0, 0));
        assert_eq!(
            lately(&[week(1, ""), saved(7, 3, 0), saved(6, 3, 0)]),
            (3, 0)
        );
        // Weeks 1 to 5 are the first month.
        let month = [week(1, ""), saved(7, 3, 0), week(5, ""), saved(6, 3, 0)];
        assert_eq!(lately(&month), (3, 0));
        assert_eq!(
            lately(&[month.to_vec(), vec![week(6, "")]].concat()),
            (0, 0)
        );
        // A note on an earlier week doesn't turn back time.
        let noted = [week(6, ""), week(1, "later"), saved(8, 3, 0)];
        assert_eq!(lately(&noted), (1, 0));
        // More Loyalty for favours isn't a favour asked for (p. 175).
        assert_eq!(lately(&[week(1, ""), saved(5, 4, 0)]), (0, 0));
        assert_eq!(lately(&[week(1, ""), saved(10, 3, 1)]), (0, 1));
        let next = [week(1, ""), saved(10, 3, 1), week(2, "")];
        assert_eq!(lately(&next), (0, 0));
        // One that was earned wasn't bought.
        assert_eq!(lately(&[week(1, ""), saved(10, 3, 0)]), (0, 0));
    }
}
