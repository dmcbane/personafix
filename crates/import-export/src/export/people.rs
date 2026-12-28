//! Contacts and what happened in a career, as Chummer writes them.

use std::hash::{DefaultHasher, Hash, Hasher};

use personafix_core::ledger::{
    accounts::{self, AccountLine, Accounts},
    events::LedgerEvent,
};
use personafix_core::model::said::Said;
use personafix_core::model::{contacts::Contact, details::Extras};
use personafix_core::model::{magic::AdeptPower, people::Standing, qualities::Quality};

use super::kept;
use super::sr5::escape_xml;
use crate::people::{FACTIONS, STANDINGS};

/// What a character has gone through, with the time each event was written down.
#[derive(Default)]
pub struct Career<'a> {
    pub events: &'a [LedgerEvent],
    pub written: &'a [String],
}

fn flag(on: bool) -> &'static str {
    if on { "True" } else { "False" }
}

fn element(tag: &str, value: &str) -> String {
    format!("<{tag}>{}</{tag}>", escape_xml(value))
}

/// `more` is what follows its fields.
pub(super) fn contact(c: &Contact, more: &str) -> String {
    let kind = match (c.enemy, c.pet) {
        (true, _) => "Enemy",
        (_, true) => "Pet",
        _ => "Contact",
    };
    let fields = [
        ("name", c.name.as_str()),
        ("role", &c.archetype),
        ("location", &c.location),
        ("connection", &c.connection.to_string()),
        ("loyalty", &c.loyalty.to_string()),
        ("metatype", &c.metatype),
        ("gender", &c.gender),
        ("age", &c.age),
        ("contacttype", &c.relation),
        ("preferredpayment", &c.payment),
        ("hobbiesvice", &c.hobby),
        ("personallife", &c.personal_life),
        ("type", kind),
        ("file", &c.file),
        (
            "colour",
            match c.colour.as_str() {
                "" => "0",
                own => own,
            },
        ),
        ("notes", &c.notes),
        ("groupname", &c.group_name),
        ("group", flag(c.group)),
        ("family", flag(c.family)),
        ("blackmail", flag(c.blackmail)),
        ("free", flag(c.free)),
        ("groupenabled", flag(c.brought_by.is_empty() || !c.group)),
        ("readonly", "False"),
        ("guid", &c.id),
    ]
    .map(|(tag, value)| element(tag, value))
    .concat();
    format!("    <contact>{fields}{more}</contact>\n")
}

/// The id of a quality in the file: its own if it came from one, and always the same.
pub(super) fn guid(q: &Quality) -> String {
    let own = q.data.as_ref().and_then(|d| d["guid"].as_str());
    match own.filter(|g| !g.is_empty()) {
        Some(own) => own.to_string(),
        None => uuid_of(&q.id),
    }
}

/// The id of a power: what gave it is part of ours.
pub(super) fn power_id(p: &AdeptPower) -> String {
    match p.field("guid") {
        "" => uuid_of(&p.id),
        own => own.to_string(),
    }
}

/// The id as Chummer needs it. Ones that aren't UUIDs always give the same one.
pub(crate) fn uuid_of(id: &str) -> String {
    if uuid::Uuid::parse_str(id).is_ok() {
        return id.to_string();
    }
    let half = |part: u8| {
        let mut hasher = DefaultHasher::new();
        (part, id).hash(&mut hasher);
        hasher.finish()
    };
    uuid::Uuid::from_u64_pair(half(0), half(1)).to_string()
}

/// Ties a contact to the quality that brought it.
pub(super) fn ties(c: &Contact, qualities: &[Quality]) -> String {
    let Some(quality) = qualities.iter().find(|q| q.id == c.brought_by) else {
        return String::new();
    };
    let fixed = i32::from(c.fixed_loyalty);
    [
        ("AddContact", true, 0),
        ("ContactForcedLoyalty", c.fixed_loyalty > 0, fixed),
        ("ContactMakeFree", c.free, 0),
        ("ContactForceGroup", c.group, 0),
    ]
    .into_iter()
    .filter(|(_, applies, _)| *applies)
    .map(|(kind, _, value)| {
        format!(
            "    <improvement>{}{}<val>{value}</val><improvementttype>{kind}</improvementttype>\
             <improvementsource>Quality</improvementsource><enabled>True</enabled></improvement>\n",
            element("improvedname", &c.id),
            element("sourcename", &guid(quality)),
        )
    })
    .collect()
}

/// "2079-01-05 10:00:00" and "2079-01-05" as "2079-01-05T10:00:00".
fn moment(date: &str) -> String {
    match date.len() {
        10 => format!("{date}T00:00:00"),
        _ => date.replacen(' ', "T", 1),
    }
}

pub(super) fn career(career: &Career, extras: &Extras) -> String {
    let events = career.events;
    let Accounts { lines, .. } = accounts::of(events, career.written);
    let (karma, nuyen) = lines
        .last()
        .map_or((0, 0), |l| (l.karma_left, l.nuyen_left));
    let mut burned = 0;
    let mut standings = STANDINGS.map(|(tag, what)| (tag, what, 0));
    let mut weeks = std::collections::BTreeMap::new();
    let mut factions = std::collections::BTreeMap::new();
    for (_, event) in accounts::effective(events) {
        match event {
            LedgerEvent::StreetCredBurned { points } => burned += points,
            LedgerEvent::ReputationChanged { faction, by, .. } if !faction.is_empty() => {
                *factions.entry(faction.as_str()).or_insert(0i32) += by;
            }
            LedgerEvent::ReputationChanged { what, by, .. } => {
                let of = standings
                    .iter_mut()
                    .find(|(_, s, _): &&mut (_, Standing, i32)| s == what);
                if let Some((.., total)) = of {
                    *total += by;
                }
            }
            LedgerEvent::WeekSaved { week } => {
                weeks.insert((week.year, week.week), week.notes.as_str());
            }
            LedgerEvent::WeekRemoved { year, week } => {
                weeks.remove(&(*year, *week));
            }
            _ => {}
        }
    }
    // A character with accounts is in play; Chummer asks for creation points otherwise.
    let played = !lines.is_empty() || burned > 0 || kept::field(extras, "created") == "True";
    let mut out = format!(
        "  <created>{}</created>\n  <karma>{karma}</karma>\n  <nuyen>{nuyen}</nuyen>\n  \
         <totalkarma>{}</totalkarma>\n  <burntstreetcred>{burned}</burntstreetcred>\n",
        flag(played),
        accounts::career_karma(events),
    );
    for (tag, _, total) in standings {
        out.push_str(&format!("  <{tag}>{total}</{tag}>\n"));
    }
    factions.retain(|_, by| *by != 0);
    if !factions.is_empty() {
        out.push_str(&format!("  <{FACTIONS}>\n"));
        for (name, by) in factions {
            let fields = element("name", name) + &element("reputation", &by.to_string());
            out.push_str(&format!("    <faction>{fields}</faction>\n"));
        }
        out.push_str(&format!("  </{FACTIONS}>\n"));
    }
    out.push_str("  <expenses>\n");
    let mut expense = |kind: &str, amount: i64, l: &AccountLine| {
        let fields = [
            ("guid", uuid::Uuid::new_v4().to_string()),
            ("date", moment(&l.date)),
            ("amount", amount.to_string()),
            ("reason", l.reason.to_string()),
            ("type", kind.to_string()),
            ("refund", flag(l.refund).to_string()),
            ("forcecareervisible", flag(l.earned).to_string()),
        ];
        let fields = fields.map(|(tag, value)| element(tag, &value)).concat();
        out.push_str(&format!("    <expense>{fields}</expense>\n"));
    };
    for l in &lines {
        if l.karma != 0 {
            expense("Karma", l.karma.into(), l);
        }
        if l.nuyen != 0 {
            expense("Nuyen", l.nuyen, l);
        }
    }
    // The accounts leave out what was for free. Files of Chummer have it.
    for (_, event) in accounts::effective(events) {
        if let LedgerEvent::EntryRecorded { entry } = event
            && (entry.karma, entry.nuyen) == (0, 0)
        {
            let line = AccountLine {
                date: entry.date.clone(),
                reason: Said::untranslated(&entry.reason),
                refund: entry.refund,
                earned: entry.earned,
                ..Default::default()
            };
            expense("Nuyen", 0, &line);
        }
    }
    out.push_str("  </expenses>\n  <calendar>\n");
    for ((year, week), notes) in weeks {
        out.push_str(&format!(
            "    <week><guid>{}</guid><year>{year}</year><week>{week}</week>{}</week>\n",
            uuid::Uuid::new_v4(),
            element("notes", notes)
        ));
    }
    out.push_str("  </calendar>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chummer has no factions, so they are in a field of ours that comes back with the file.
    #[test]
    fn what_factions_think_comes_back() {
        let changed = |faction: &str, by| LedgerEvent::ReputationChanged {
            what: Standing::Reputation,
            by,
            faction: faction.to_string(),
            reason: String::new(),
            karma: 0,
            nuyen: 0,
            helper: String::new(),
            spreads: false,
            spent: false,
        };
        let events = [
            changed("Mops & Sons", 12),
            changed("Rags", 3),
            changed("Rags", -3),
        ];
        let career_of = |events: &[LedgerEvent]| {
            let career = Career {
                events,
                written: &vec!["2027-01-01 00:00:00".to_string(); events.len()],
            };
            let xml = super::career(&career, &Extras::default());
            personafix_data::catalog::xml_to_json(&format!("<character>{xml}</character>")).unwrap()
        };
        let file = career_of(&events);
        let back = crate::people::career(&file).unwrap();
        let mut factions = back.iter().filter_map(|e| match e {
            LedgerEvent::ReputationChanged { faction, by, .. } => Some((faction.as_str(), *by)),
            _ => None,
        });
        assert_eq!(factions.next(), Some(("Mops & Sons", 12)));
        assert_eq!(factions.next(), None);
        assert!(career_of(&[]).get(FACTIONS).is_none());
    }
}
