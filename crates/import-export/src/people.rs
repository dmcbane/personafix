//! Contacts, and what happened in a career: entries of karma and nuyen, reputation, the calendar.

use personafix_core::ledger::events::LedgerEvent;
use personafix_core::model::{
    contacts::{Contact, GroupReach},
    people::{Entry, Standing, Week},
    qualities::Quality,
};
use serde_json::Value;

use crate::{
    error::{ImportError, ImportResult},
    items::{each, text},
};

fn whole(node: &Value, field: &str, of: &str) -> ImportResult<i64> {
    let value = text(node, field).trim();
    if value.is_empty() {
        return Ok(0);
    }
    let number: f64 = value
        .parse()
        .ok()
        .filter(|n: &f64| n.abs() < 1e15)
        .ok_or_else(|| ImportError::Invalid(format!("{field} of {of} is '{value}'")))?;
    Ok(number.floor() as i64)
}

fn small<T: TryFrom<i64>>(node: &Value, field: &str, of: &str) -> ImportResult<T> {
    let value = whole(node, field, of)?;
    value
        .try_into()
        .map_err(|_| ImportError::Invalid(format!("{field} of {of} is '{value}'")))
}

/// What the saved improvements say about a contact: the quality that brought it, and its flags.
struct Forced<'a>(Vec<&'a Value>);

impl<'a> Forced<'a> {
    fn find(&self, kind: &str, guid: &str) -> Option<&'a Value> {
        let mut all = self.0.iter();
        let found = all.find(|i| {
            !guid.is_empty()
                && text(i, "improvementttype") == kind
                && text(i, "improvedname") == guid
        });
        found.copied()
    }
}

pub(crate) fn contacts(root: &Value, qualities: &[Quality]) -> ImportResult<Vec<Contact>> {
    let forced = Forced(each(root, "improvements", "improvement"));
    let mut out = vec![];
    for c in each(root, "contacts", "contact") {
        let field = |names: &[&str]| {
            let mut all = names.iter().map(|n| text(c, n));
            all.find(|t| !t.is_empty()).unwrap_or_default().to_string()
        };
        let flag = |name: &str| text(c, name).eq_ignore_ascii_case("true");
        let guid = text(c, "guid");
        let who = match text(c, "name") {
            "" => "a contact without a name",
            name => name,
        };
        let reach = GroupReach {
            members: small(c, "membership", who)?,
            area: small(c, "areaofinfluence", who)?,
            resources: 0,
            magic: small(c, "magicalresources", who)?,
            matrix: small(c, "matrixresources", who)?,
        };
        let loyalty = forced.find("ContactForcedLoyalty", guid);
        let fixed_loyalty = match loyalty {
            Some(i) => small(i, "val", who)?,
            None => 0,
        };
        let brought = forced.find("AddContact", guid);
        let brought = brought.map_or("", |i| text(i, "sourcename"));
        let brought = qualities.iter().find(|q| {
            let guid = q.data.as_ref().map_or("", |d| text(d, "guid"));
            !brought.is_empty() && guid == brought
        });
        out.push(Contact {
            id: match guid {
                "" => uuid::Uuid::new_v4().to_string(),
                guid => guid.to_string(),
            },
            name: field(&["name"]),
            connection: small(c, "connection", who)?,
            loyalty: small::<u8>(c, "loyalty", who)?.max(fixed_loyalty),
            archetype: field(&["role"]),
            notes: field(&["notes"]),
            group_rating: reach.total(),
            enemy: text(c, "type") == "Enemy",
            free: flag("free") || forced.find("ContactMakeFree", guid).is_some(),
            family: flag("family"),
            blackmail: flag("blackmail"),
            // Older files say "made man" for a contact that stands for a whole group.
            group: flag("group")
                || flag("mademan")
                || forced.find("ContactForceGroup", guid).is_some(),
            pet: text(c, "type") == "Pet",
            metatype: field(&["metatype"]),
            gender: field(&["gender", "sex"]),
            age: field(&["age"]),
            relation: field(&["contacttype"]),
            payment: field(&["preferredpayment"]),
            hobby: field(&["hobbiesvice"]),
            personal_life: field(&["personallife"]),
            location: field(&["location"]),
            group_name: field(&["groupname"]),
            file: field(&["file", "relative"]),
            colour: field(&["colour"]),
            reach,
            brought_by: brought.map_or(String::new(), |q| q.id.clone()),
            raised: 0,
            fixed_loyalty,
            favors: 0,
        });
    }
    Ok(out)
}

/// Old files have "4/12/2012 9:52:22 AM", which can't be sorted. Other dates stay as they are.
pub fn iso(date: &str) -> String {
    let parts: Vec<&str> = date.split(['/', ' ', ':']).collect();
    let [month, day, year, hour, minute, second, half @ ("AM" | "PM")] = parts[..] else {
        return date.to_string();
    };
    let numbers = [month, day, year, hour, minute, second].map(str::parse::<u32>);
    let [
        Ok(month @ 1..=12),
        Ok(day),
        Ok(year),
        Ok(hour),
        Ok(minute),
        Ok(second),
    ] = numbers
    else {
        return date.to_string();
    };
    let hour = hour % 12 + if half == "PM" { 12 } else { 0 };
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}")
}

/// Where our files keep what factions think of an SR5 character.
pub(crate) const FACTIONS: &str = "personafixfactions";

/// What a character already in play has gone through, so that it has the karma and nuyen that the
/// file says. One still being created has neither.
pub fn career(root: &Value) -> ImportResult<Vec<LedgerEvent>> {
    let mut out = vec![];
    if text(root, "created") == "True" {
        let (mut karma, mut nuyen) = (0i64, 0i64);
        let mut dated = vec![];
        for e in each(root, "expenses", "expense") {
            let reason = text(e, "reason");
            let of = if reason.is_empty() {
                "an expense"
            } else {
                reason
            };
            let mut entry = Entry {
                date: iso(text(e, "date")),
                reason: reason.to_string(),
                refund: text(e, "refund") == "True",
                earned: text(e, "forcecareervisible") == "True",
                ..Default::default()
            };
            match text(e, "type") {
                "Karma" => {
                    entry.karma = small(e, "amount", of)?;
                    karma += i64::from(entry.karma);
                }
                "Nuyen" => {
                    entry.nuyen = whole(e, "amount", of)?;
                    nuyen = nuyen.saturating_add(entry.nuyen);
                }
                other => {
                    return Err(ImportError::Invalid(format!(
                        "{of} is an expense of '{other}'"
                    )));
                }
            }
            dated.push(entry);
        }
        // Files have the newest first or no order at all.
        dated.sort_by(|a, b| a.date.cmp(&b.date));
        let left = Entry {
            // Files can say less than their entries come to, or have none.
            reason: "Carried over from Chummer".to_string(),
            karma: (whole(root, "karma", "the file")? - karma)
                .try_into()
                .map_err(|_| ImportError::Invalid("the karma is out of range".to_string()))?,
            nuyen: whole(root, "nuyen", "the file")?.saturating_sub(nuyen),
            refund: true,
            ..Default::default()
        };
        let left = (left.karma != 0 || left.nuyen != 0).then_some(left);
        let entries = left.into_iter().chain(dated);
        out.extend(entries.map(|entry| LedgerEvent::EntryRecorded { entry }));
    }
    let burned = small(root, "burntstreetcred", "the file")?;
    if burned > 0 {
        out.push(LedgerEvent::StreetCredBurned { points: burned });
    }
    for (field, what) in STANDINGS {
        let by = small(root, field, "the file")?;
        if by != 0 {
            out.push(LedgerEvent::ReputationChanged {
                what,
                by,
                faction: String::new(),
                reason: "Carried over from Chummer".to_string(),
                karma: 0,
                nuyen: 0,
                helper: String::new(),
                spreads: false,
                spent: false,
            });
        }
    }
    // Chummer knows no factions, so these are ours.
    for f in each(root, FACTIONS, "faction") {
        out.push(LedgerEvent::ReputationChanged {
            what: Standing::Reputation,
            by: small(f, "reputation", "a faction")?,
            faction: text(f, "name").to_string(),
            reason: "Carried over from Chummer".to_string(),
            karma: 0,
            nuyen: 0,
            helper: String::new(),
            spreads: false,
            spent: false,
        });
    }
    for w in each(root, "calendar", "week") {
        out.push(LedgerEvent::WeekSaved {
            week: Week {
                year: small(w, "year", "a week")?,
                week: small(w, "week", "a week")?,
                notes: text(w, "notes").to_string(),
            },
        });
    }
    Ok(out)
}

/// What the player set by hand, by its field in the file.
pub(crate) const STANDINGS: [(&str, Standing); 5] = [
    ("streetcred", Standing::StreetCred),
    ("notoriety", Standing::Notoriety),
    ("publicawareness", Standing::PublicAwareness),
    ("baseastralreputation", Standing::Astral),
    ("basewildreputation", Standing::Wild),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_dates_can_be_sorted() {
        assert_eq!(iso("4/12/2012 9:52:22 AM"), "2012-04-12T09:52:22");
        assert_eq!(iso("4/2/2012 12:05:00 PM"), "2012-04-02T12:05:00");
        assert_eq!(iso("4/2/2012 12:05:00 AM"), "2012-04-02T00:05:00");
        for same in ["2079-01-05T10:00:00", "", "14/2/2012 1:02:03 AM"] {
            assert_eq!(iso(same), same);
        }
    }
}
