//! `docs/parity/house-rules.md` names every option of both Chummers.

use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");

/// The first quoted name after each of these calls.
fn names_after(source: &str, calls: &[&str], out: &mut BTreeSet<String>) {
    for call in calls {
        for rest in source.split(call).skip(1) {
            let Some(name) = rest.split('"').nth(1).filter(|_| {
                let before = rest.split('"').next().unwrap_or("");
                before.trim().trim_start_matches('(').trim().is_empty()
            }) else {
                continue;
            };
            let parts = name.split('/').map(|p| p.trim_start_matches('@'));
            let word = |p: &&str| {
                p.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            };
            out.extend(
                parts
                    .filter(word)
                    .filter(|p| !p.is_empty())
                    .map(String::from),
            );
        }
    }
}

/// Element names of a settings file.
fn elements(text: &str, out: &mut BTreeSet<String>) {
    let tags = text.split('<').skip(1);
    let names = tags.filter_map(|t| t.split(|c: char| !c.is_alphanumeric()).next());
    out.extend(names.filter(|n| !n.is_empty()).map(String::from));
}

fn read(path: &str) -> String {
    let bytes = std::fs::read(format!("{ROOT}{path}")).unwrap_or_else(|e| panic!("{path}: {e}"));
    match bytes.as_slice() {
        [0xFF, 0xFE, rest @ ..] => {
            let units = rest.as_chunks::<2>().0.iter();
            let units: Vec<u16> = units.map(|b| u16::from_le_bytes(*b)).collect();
            String::from_utf16(&units).unwrap()
        }
        _ => String::from_utf8_lossy(&bytes)
            .trim_start_matches('\u{feff}')
            .to_string(),
    }
}

#[test]
#[ignore = "needs vendor/"]
fn no_option_is_missing_from_the_list() {
    let mut found = BTreeSet::new();
    for (code, calls) in [
        (
            "vendor/ChummerGenSR4/Chummer/clsOptions.cs",
            ["SelectSingleNode", "WriteElementString"].as_slice(),
        ),
        (
            "vendor/chummer5a/Chummer/Backend/Character Settings/CharacterSettings.cs",
            &[
                "TryGetBoolFieldQuickly",
                "TryGetInt32FieldQuickly",
                "TryGetDecFieldQuickly",
                "TryGetStringFieldQuickly",
                "TryGetField",
                "WriteElementStringAsync",
                "WriteElementString",
            ],
        ),
    ] {
        names_after(&read(code), calls, &mut found);
    }
    for data in [
        "vendor/ChummerGenSR4/bin/settings/default.xml",
        "vendor/chummer5a/Chummer/data/settings.xml",
    ] {
        elements(&read(data), &mut found);
    }
    assert!(found.len() > 240, "only {} options found", found.len());
    let list = read("docs/parity/house-rules.md");
    // What holds the options, not one itself.
    let holders = ["chummer", "setting", "http", "customdatadirectoryname"];
    let missing: Vec<&String> = found
        .iter()
        .filter(|name| !holders.contains(&name.as_str()))
        .filter(|name| !list.contains(&format!("`{name}`")))
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}
