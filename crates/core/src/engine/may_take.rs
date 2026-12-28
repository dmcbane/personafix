//! Whether something can be bought or learned by this character, by what its catalogue entry needs,
//! rules out and limits. Asked for new things only: what a character has already stays.

use serde_json::Value;

use super::{
    critter, magic,
    requirements::{Check, Facts, Owned, check as judge},
    resonance,
};
use crate::ledger::events::LedgerEvent;
use crate::model::{
    character::{CharacterBase, CharacterDraft},
    edition::Edition,
    items::{OwnedItem, find},
    qualities::GRANTED,
    rule_table::Rule,
    said::{Joint, Said, list, name},
};
use crate::rules::martial_arts;
use crate::say;

const SPELL: &str = "spells/spells";
const ADEPT_POWER: &str = "powers/powers";
const QUALITY: &str = "qualities/qualities";
/// SR5; those of SR4 are programs.
const FORM: &str = "complexforms/complexforms";

/// Conditions about the thing it goes in, which the lists of parts look at.
const OF_THE_HOLDER: [&str; 5] = [
    "parentdetails",
    "geardetails",
    "weapondetails",
    "vehicledetails",
    "weaponmountdetails",
];

/// What conditions call things of this kind. None: they aren't looked at here, as parts of weapons
/// and vehicles have rules of their own.
fn tag(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "cyberware/cyberwares" => "cyberware",
        "bioware/biowares" => "bioware",
        "gear/gears" => "gear",
        SPELL => "spell",
        ADEPT_POWER => "power",
        "powers/enhancements" => "enhancement",
        "metamagic/metamagics" => "metamagic",
        "metamagic/arts" => "art",
        resonance::ECHO => "echo",
        FORM => "complexform",
        magic::MENTOR => "mentor",
        resonance::PARAGON => "paragon",
        magic::TRADITION => "tradition",
        critter::POWER => "critterpower",
        super::ai::PROGRAM => "program",
        QUALITY => "quality",
        martial_arts::ART => "martialart",
        _ => return None,
    })
}

/// Ware in the same limb, or of the rest of the body. What plugs into a joint can be swapped, so
/// it isn't counted.
fn in_place<'a>(items: &'a [OwnedItem], out: &mut Vec<&'a OwnedItem>) {
    for item in items {
        if item.is_ware() && item.field("modularmount").is_empty() {
            out.push(item);
        }
        if item.file() != "vehicles" && item.field("limbslot").is_empty() {
            in_place(&item.children, out);
        }
    }
}

/// The limb the item with this id is, or is in.
fn limb<'a>(
    items: &'a [OwnedItem],
    id: &str,
    around: Option<&'a OwnedItem>,
) -> Option<&'a OwnedItem> {
    items.iter().find_map(|item| {
        let around = match item.field("limbslot").is_empty() {
            true => around,
            false => Some(item),
        };
        match item.id == id {
            true => around,
            false => limb(&item.children, id, around),
        }
    })
}

/// What decides about one kind of thing for one character.
pub struct Gate {
    /// None: everything passes.
    facts: Option<(&'static str, Facts)>,
}

impl Gate {
    /// `holder`: id of the item it would go in. `career`: in play.
    pub fn new(draft: &CharacterDraft, kind: &str, holder: Option<&str>, career: bool) -> Gate {
        // SR6 has checks of its own.
        let open = draft.edition == Edition::SR6 || draft.rules().on(Rule::IgnoreRequirements);
        let Some(tag) = tag(kind).filter(|_| !open) else {
            return Gate { facts: None };
        };
        let ware = matches!(tag, "cyberware" | "bioware");
        let drone = |id: &str| {
            let mut all = draft.items.iter().filter(|i| i.file() == "vehicles");
            all.any(|v| find(std::slice::from_ref(v), id).is_some())
        };
        // The body has no say in what a drone gets.
        if ware && holder.is_some_and(drone) {
            return Gate { facts: None };
        }
        let mut facts = Facts::from_draft(draft, draft.essence().essence.as_f64());
        facts.career = career;
        if ware {
            let within = holder.and_then(|id| limb(&draft.items, id, None));
            let mut near = vec![];
            in_place(within.map_or(&draft.items, |l| &l.children), &mut near);
            let near = near.into_iter().map(|i| Owned::named(&i.name));
            facts.counted = Some(near.collect());
            if within.is_some() {
                // The other arm isn't here.
                facts.limits.insert("arm", 1.0);
                facts.limits.insert("leg", 1.0);
            }
        }
        Gate {
            facts: Some((tag, facts)),
        }
    }

    /// Why the character can't have one more of what this entry describes, and what couldn't be
    /// told.
    pub fn check(&self, data: &Value) -> Check {
        let Some((tag, facts)) = &self.facts else {
            return Check::default();
        };
        // The core rulebook teaches its own metamagics without arts (p. 325-326). Those are from a
        // later book, where the first metamagic comes with the art (Street Grimoire p. 139).
        let core = *tag == "metamagic" && data["source"] == "SR5";
        let mut found = match core {
            true => judge(
                data,
                tag,
                &Facts {
                    ignore_arts: true,
                    ..facts.clone()
                },
            ),
            false => judge(data, tag, facts),
        };
        found
            .unknown
            .retain(|t| !OF_THE_HOLDER.contains(&t.as_str()));
        found
    }
}

/// The same for a single thing.
pub fn reasons(
    draft: &CharacterDraft,
    kind: &str,
    data: &Value,
    holder: Option<&str>,
    career: bool,
) -> Check {
    Gate::new(draft, kind, holder, career).check(data)
}

/// Refuses an event that brings something new the character can't have.
pub fn check(base: &CharacterBase, event: &LedgerEvent) -> Result<(), Said> {
    let (kind, data, called, holder) = match event {
        LedgerEvent::ItemAcquired {
            item, parent_id, ..
        } => (
            item.kind.as_str(),
            Some(&item.data),
            &item.name,
            parent_id.as_deref(),
        ),
        LedgerEvent::SpellLearned { spell, .. } if !spell.id.starts_with(GRANTED) => {
            (SPELL, spell.data.as_ref(), &spell.name, None)
        }
        LedgerEvent::PowerChanged { power }
            if !power.granted && base.adept_powers.iter().all(|p| p.id != power.id) =>
        {
            (ADEPT_POWER, power.data.as_ref(), &power.name, None)
        }
        LedgerEvent::FormChanged { form, .. }
            if base.complex_forms.iter().all(|f| f.id != form.id) =>
        {
            (FORM, form.data.as_ref(), &form.name, None)
        }
        LedgerEvent::QualityAdded {
            quality: Some(q), ..
        } => (QUALITY, q.data.as_ref(), &q.name, None),
        _ => return Ok(()),
    };
    // Things written in by hand have no rules.
    let Some(data) = data else { return Ok(()) };
    let blocked = reasons(&base.as_draft(), kind, data, holder, true).blocked;
    match blocked.is_empty() {
        true => Ok(()),
        false => Err(say!(
            "{name} can't be taken: {why}",
            name = name(kind, called),
            why = list(blocked, Joint::Comma)
        )),
    }
}
