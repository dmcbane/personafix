//! Measures how much of the game data's `<bonus>` content the effects engine understands, and
//! keeps `docs/parity/coverage.md` in step with it.
//!
//! After improving the engine, refresh the report with:
//! `UPDATE_COVERAGE=1 cargo test -p personafix-data --test effect_coverage -- --ignored`

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::{Path, PathBuf};

use personafix_core::engine::effects::{Context, Support, compile, support};
use personafix_core::model::edition::Edition;
use personafix_data::catalog::{CatalogItem, Filter, load_dir};
use serde_json::Value;

const BLOCKS: [&str; 5] = [
    "bonus",
    "wirelessbonus",
    "pairbonus",
    "wirelesspairbonus",
    "firstlevelbonus",
];

/// Tags the effects engine only stores, and the file that reads them from the entry itself.
const READ_ELSEWHERE: [(&str, &str); 16] = [
    ("adapsin", "crates/core/src/engine/market.rs"),
    ("addattribute", "crates/core/src/engine/sheet.rs"),
    ("burnoutsway", "crates/core/src/engine/market.rs"),
    ("disablebioware", "crates/core/src/engine/market.rs"),
    ("disablebiowaregrade", "crates/core/src/engine/market.rs"),
    ("disablecyberwaregrade", "crates/core/src/engine/market.rs"),
    ("enableattribute", "crates/core/src/engine/sheet.rs"),
    ("enabletab", "crates/core/src/engine/sheet.rs"),
    ("excon", "crates/core/src/engine/people/mod.rs"),
    ("mademan", "crates/import-export/src/people.rs"),
    ("selectcontact", "crates/data/src/choices.rs"),
    ("selectcyberware", "crates/data/src/choices.rs"),
    ("selectrestricted", "crates/data/src/house_shop.rs"),
    ("selectside", "crates/data/src/choices.rs"),
    ("selecttext", "crates/data/src/choices.rs"),
    ("selectweapon", "crates/data/src/shop.rs"),
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every bonus block anywhere inside an item.
fn blocks<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
    match v {
        Value::Object(map) => {
            for (key, child) in map {
                if BLOCKS.contains(&key.as_str()) && child.is_object() {
                    out.push(child);
                } else {
                    blocks(child, out);
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|i| blocks(i, out)),
        _ => {}
    }
}

/// Report text, and problems in tags the engine claims to support.
fn measure(edition: Edition, items: &[CatalogItem]) -> (String, BTreeSet<String>) {
    let vars: Vec<(&str, f64)> = [
        "BOD", "AGI", "REA", "STR", "CHA", "INT", "LOG", "WIL", "EDG", "MAG", "RES", "ESS",
    ]
    .into_iter()
    .map(|a| (a, 3.0))
    .chain([("Rating", 1.0)])
    .collect();

    let mut uses: BTreeMap<String, usize> = BTreeMap::new();
    let (mut with_bonus, mut full) = (0, 0);
    let mut broken = BTreeSet::new();
    let counted = items.iter();
    for item in counted.filter(|i| !i.kind.starts_with("lifemodules/")) {
        let mut found = Vec::new();
        blocks(&item.data, &mut found);
        if found.is_empty() {
            continue;
        }
        with_bonus += 1;
        let mut understood = true;
        for block in found {
            let tags = block.as_object().unwrap().iter();
            for (tag, payload) in tags.filter(|(t, _)| !t.starts_with(['@', '$'])) {
                *uses.entry(tag.clone()).or_default() += payload.as_array().map_or(1, Vec::len);
                understood &= support(tag, edition) != Support::Unsupported;
            }
            let picks = block
                .pointer("/selectattributes/selectattribute")
                .map_or(1, |p| p.as_array().map_or(1, Vec::len));
            let choice = match block.get("actiondicepool") {
                Some(_) => "Data Spike".to_string(),
                None if block.get("limitspellcategory").is_some() => "Health".to_string(),
                None if block.get("selectlimit").is_some() => "Mental".to_string(),
                None => format!("BOD ({picks})"),
            };
            let ctx = Context {
                edition,
                vars: vars.as_slice(),
                choice: Some(&choice),
            };
            for problem in compile(block, &ctx).problems {
                if !problem.ends_with("is not supported yet") {
                    broken.insert(format!("{edition:?} {}: {problem}", item.name));
                }
            }
        }
        full += usize::from(understood);
    }

    let total: usize = uses.values().sum();
    let of = |s: Support| -> usize {
        let matching = uses.iter().filter(|(t, _)| support(t, edition) == s);
        matching.map(|(_, n)| n).sum()
    };
    let mut out = format!("## {edition:?}\n\n");
    writeln!(out, "| | count |\n|---|---|").unwrap();
    writeln!(out, "| Items with bonuses | {with_bonus} |").unwrap();
    writeln!(out, "| Items whose every bonus is understood | {full} |").unwrap();
    writeln!(out, "| Bonus tags in the data | {total} |").unwrap();
    writeln!(
        out,
        "| Applied to a computed value | {} |",
        of(Support::Applied)
    )
    .unwrap();
    let recorded = uses.iter();
    let recorded = recorded.filter(|(t, _)| support(t, edition) == Support::Recorded);
    let (elsewhere, unused): (Vec<_>, Vec<_>) =
        recorded.partition(|(t, _)| READ_ELSEWHERE.iter().any(|(tag, _)| tag == t));
    let count = |all: &[(&String, &usize)]| all.iter().map(|(_, n)| **n).sum::<usize>();
    writeln!(out, "| Read elsewhere | {} |", count(&elsewhere)).unwrap();
    writeln!(out, "| Stored, not used yet | {} |", count(&unused)).unwrap();
    writeln!(out, "| Unsupported | {} |", of(Support::Unsupported)).unwrap();
    let named = |mut all: Vec<(&String, &usize)>| match all.is_empty() {
        true => "none".to_string(),
        false => {
            all.sort_by_key(|(t, n)| (std::cmp::Reverse(**n), t.as_str()));
            let all = all.iter().map(|(t, n)| format!("`{t}` ({n})"));
            all.collect::<Vec<_>>().join(", ")
        }
    };
    let missing = uses.iter();
    let missing = missing.filter(|(t, _)| support(t, edition) == Support::Unsupported);
    writeln!(out, "\nNot used yet: {}\n", named(unused)).unwrap();
    writeln!(out, "Unsupported tags: {}\n", named(missing.collect())).unwrap();
    (out, broken)
}

/// The app's SR6 entries: those of the user's books and what the fork has besides.
async fn sixth_edition() -> Vec<CatalogItem> {
    let url = format!("sqlite:{}?mode=ro", root().join("game_data.db").display());
    let pool = sqlx::SqlitePool::connect(&url).await.unwrap();
    let query = "SELECT kind, id, name, data_json FROM catalog WHERE edition = 'SR6'";
    let rows: Vec<(String, String, String, String)> =
        sqlx::query_as(query).fetch_all(&pool).await.unwrap();
    let items = rows.into_iter().map(|(kind, id, name, data)| CatalogItem {
        kind,
        id,
        name,
        category: String::new(),
        source: String::new(),
        page: String::new(),
        data: serde_json::from_str(&data).unwrap(),
    });
    items.collect()
}

/// A tag counts as read elsewhere only while that file names it.
#[test]
fn what_is_read_elsewhere_is_read_there() {
    for (tag, file) in READ_ELSEWHERE {
        let code = std::fs::read_to_string(root().join(file)).expect(file);
        let named = ['"', '/'].map(|before| format!("{before}{tag}\""));
        assert!(named.iter().any(|n| code.contains(n)), "{file}: {tag}");
    }
}

#[tokio::test]
#[ignore = "requires vendor data; run with: cargo test -- --ignored"]
async fn coverage_report_is_current() {
    let mut report = String::from(
        "# Bonus coverage\n\nGenerated by `crates/data/tests/effect_coverage.rs`; don't edit. \
         Counts what the effects engine understands. Life modules are left out: \
         `crates/data/src/life_modules.rs` reads all of theirs.\n\n\
         *Read elsewhere*: another part of the app takes it from the entry itself, such as what a \
         player picks; `READ_ELSEWHERE` in the test says which.\n\n",
    );
    let mut broken = BTreeSet::new();
    for (edition, data) in [
        (Edition::SR4, "vendor/ChummerGenSR4/bin/data"),
        (Edition::SR5, "vendor/chummer5a/Chummer/data"),
    ] {
        let catalog = load_dir(&root().join(data), Filter::Everything).expect("vendor data");
        let (text, problems) = measure(edition, &catalog.items);
        report += &text;
        broken.extend(problems);
    }
    let sixth = sixth_edition().await;
    let (text, problems) = measure(Edition::SR6, &sixth);
    report += &text;
    broken.extend(problems);
    let own = sixth.iter().filter(|i| i.data.get("effects").is_some());
    writeln!(
        report,
        "Entries of the books say what they do in `effects`, which {} have. Every field of those is \
         applied or an error (`crates/data/tests/sr6_unapplied.rs`).\n",
        own.count()
    )
    .unwrap();
    report += "## Supported tags with values the engine can't use\n\n";
    for problem in &broken {
        writeln!(report, "- {problem}").unwrap();
    }

    let path = root().join("docs/parity/coverage.md");
    if std::env::var_os("UPDATE_COVERAGE").is_some() {
        std::fs::write(&path, &report).unwrap();
    }
    let committed = std::fs::read_to_string(&path).expect("docs/parity/coverage.md");
    assert!(
        committed == report,
        "coverage changed; rerun with UPDATE_COVERAGE=1 and review the diff:\n{report}"
    );
}
