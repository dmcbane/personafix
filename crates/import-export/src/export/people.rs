//! Contacts and what happened in a career, as Chummer writes them.

use std::hash::{DefaultHasher, Hash, Hasher};

use personafix_core::ledger::{
    accounts::{self, Accounts},
    events::LedgerEvent,
};
use personafix_core::model::contacts::Contact;
use personafix_core::model::{people::Standing, qualities::Quality};

use super::sr5::escape_xml;
use crate::people::STANDINGS;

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

pub(super) fn contact(c: &Contact) -> String {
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
    format!("    <contact>{fields}</contact>\n")
}

/// The id of a quality in the file: its own if it came from one, and always the same.
pub(super) fn guid(q: &Quality) -> String {
    let own = q.data.as_ref().and_then(|d| d["guid"].as_str());
    if let Some(own) = own.filter(|g| !g.is_empty()) {
        return own.to_string();
    }
    let half = |part: u8| {
        let mut hasher = DefaultHasher::new();
        (part, &q.id).hash(&mut hasher);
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

pub(super) fn career(career: &Career) -> String {
    let events = career.events;
    let Accounts { lines, .. } = accounts::of(events, career.written);
    let (karma, nuyen) = lines
        .last()
        .map_or((0, 0), |l| (l.karma_left, l.nuyen_left));
    let mut burned = 0;
    let mut standings = STANDINGS.map(|(tag, what)| (tag, what, 0));
    let mut weeks = std::collections::BTreeMap::new();
    for (_, event) in accounts::effective(events) {
        match event {
            LedgerEvent::StreetCredBurned { points } => burned += points,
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
    let played = !lines.is_empty() || burned > 0;
    let mut out = format!(
        "  <created>{}</created>\n  <karma>{karma}</karma>\n  <nuyen>{nuyen}</nuyen>\n  \
         <totalkarma>{}</totalkarma>\n  <burntstreetcred>{burned}</burntstreetcred>\n",
        flag(played),
        accounts::career_karma(events),
    );
    for (tag, _, total) in standings {
        out.push_str(&format!("  <{tag}>{total}</{tag}>\n"));
    }
    out.push_str("  <expenses>\n");
    for l in &lines {
        let mut expense = |kind: &str, amount: i64| {
            if amount == 0 {
                return;
            }
            let fields = [
                ("guid", uuid::Uuid::new_v4().to_string()),
                ("date", moment(&l.date)),
                ("amount", amount.to_string()),
                ("reason", l.reason.clone()),
                ("type", kind.to_string()),
                ("refund", flag(l.refund).to_string()),
                ("forcecareervisible", flag(l.earned).to_string()),
            ];
            let fields = fields.map(|(tag, value)| element(tag, &value)).concat();
            out.push_str(&format!("    <expense>{fields}</expense>\n"));
        };
        expense("Karma", l.karma.into());
        expense("Nuyen", l.nuyen);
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
