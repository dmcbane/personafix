//! Nothing the characters that come with Chummer have may be refused, had they to take it now.
//! Judged by the catalogue's entries, as a file doesn't have the rules of a thing.

mod common;

use std::collections::HashMap;

use personafix_core::engine::{may_take::reasons, requirements::Check};
use personafix_core::model::{character::CharacterBase, edition::Edition, items::OwnedItem};
use personafix_data::catalog;
use serde_json::Value;

/// Entries by kind and by id, and by kind and name.
type Entries = HashMap<(String, String), Value>;

/// The kinds with rules of this sort.
const KINDS: [&str; 14] = [
    "cyberware/cyberwares",
    "bioware/biowares",
    "gear/gears",
    "spells/spells",
    "powers/powers",
    "powers/enhancements",
    "metamagic/metamagics",
    "metamagic/arts",
    "echoes/echoes",
    "complexforms/complexforms",
    "mentors/mentors",
    "traditions/traditions",
    "programs/programs",
    "critterpowers/powers",
];

async fn entries(edition: Edition) -> Entries {
    let pool = common::pool().await;
    let mut out = Entries::new();
    for kind in KINDS {
        for item in catalog::everything(&pool, edition, kind).await.unwrap() {
            out.entry((item.kind.clone(), item.name))
                .or_insert_with(|| item.data.clone());
            out.insert((item.kind, item.id), item.data);
        }
    }
    out
}

/// None: written in by hand, or from a file of the player's own.
fn entry<'a>(all: &'a Entries, kind: &str, id: &str, name: &str) -> Option<&'a Value> {
    let by = |key: &str| all.get(&(kind.to_string(), key.to_string()));
    by(id).or_else(|| by(name))
}

/// Refused in these files, and rightly: file, thing.
const RIGHTLY: &[(&str, &str)] = &[
    // An old entry, which can't be bought any more.
    ("Fuzzy-chargen", "X-Ray"),
];

fn without(items: &[OwnedItem], id: &str) -> Vec<OwnedItem> {
    let rest = items.iter().filter(|i| i.id != id);
    rest.map(|i| OwnedItem {
        children: without(&i.children, id),
        ..i.clone()
    })
    .collect()
}

fn items(
    known: &Entries,
    file: &str,
    base: &CharacterBase,
    all: &[OwnedItem],
    holder: Option<&str>,
    out: &mut Vec<String>,
) -> usize {
    let mut count = 0;
    for item in all.iter().filter(|i| !i.included && i.file() != "vehicles") {
        if let Some(data) = entry(known, &item.kind, &item.catalog_id, &item.name) {
            let mut rest = base.as_draft();
            rest.items = without(&base.items, &item.id);
            let found = reasons(&rest, &item.kind, data, holder, true);
            report(file, &item.name, found, out);
            count += 1;
        }
        count += items(known, file, base, &item.children, Some(&item.id), out);
    }
    count
}

fn report(file: &str, name: &str, found: Check, out: &mut Vec<String>) {
    if RIGHTLY.contains(&(file, name)) {
        assert!(!found.blocked.is_empty(), "{file}: {name} is fine now");
        return;
    }
    out.extend(found.blocked.iter().map(|b| format!("{file}: {name}: {b}")));
    out.extend(
        found
            .unknown
            .iter()
            .map(|u| format!("{file}: {name}: can't tell {u}")),
    );
}

async fn all_allowed(edition: Edition, saves: Vec<common::Save>, least: usize) {
    let known = entries(edition).await;
    let mut out = vec![];
    let mut count = 0;
    for (file, _, base) in &saves {
        count += items(&known, file, base, &base.items, None, &mut out);
        let mut learned = vec![];
        for i in 0..base.spells.len() {
            let mut rest = base.as_draft();
            learned.push(("spells/spells", rest.spells.remove(i).name, rest));
        }
        for i in 0..base.adept_powers.len() {
            let mut rest = base.as_draft();
            learned.push(("powers/powers", rest.adept_powers.remove(i).name, rest));
        }
        for i in 0..base.complex_forms.len() {
            let mut rest = base.as_draft();
            let name = rest.complex_forms.remove(i).name;
            learned.push(("complexforms/complexforms", name, rest));
        }
        for (kind, name, rest) in learned {
            if let Some(data) = entry(&known, kind, "", &name) {
                report(
                    file,
                    &name,
                    reasons(&rest, kind, data, None, true),
                    &mut out,
                );
                count += 1;
            }
        }
    }
    assert!(count > least, "only {count}");
    assert!(out.is_empty(), "{count} things\n{}", out.join("\n"));
}

#[tokio::test]
#[ignore = "requires vendor data; run with: cargo test -- --ignored"]
async fn what_sr5_characters_have_is_allowed() {
    all_allowed(Edition::SR5, common::sr5_saves().await, 500).await;
}

#[tokio::test]
#[ignore = "requires vendor data; run with: cargo test -- --ignored"]
async fn what_sr4_characters_have_is_allowed() {
    all_allowed(Edition::SR4, common::sr4_saves("").await, 500).await;
}
