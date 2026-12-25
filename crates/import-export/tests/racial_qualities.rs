//! The qualities a metatype gives must be those Chummer marked as racial in its saves.

mod common;

use common::{Save, sr4_saves, sr5_saves};
use personafix_data::metatypes;
use serde_json::Value;

/// What a magic priority gives. Chummer marks these the same way.
const TALENTS: [&str; 6] = [
    "Adept",
    "Enchanter",
    "Explorer",
    "Magician",
    "Mystic Adept",
    "Technomancer",
];

/// File name, and the name and choice of each quality.
type Difference = (String, Vec<(String, String)>, Vec<(String, String)>);

/// How many qualities were compared, and each character whose saved ones aren't ours.
async fn compare(all: Vec<Save>) -> (usize, Vec<Difference>) {
    let pool = common::pool().await;
    let mut differ = vec![];
    let mut compared = 0;
    for (file, raw, base) in all {
        let text = |q: &Value, field: &str| q[field].as_str().unwrap_or_default().to_string();
        let all = match &raw["qualities"]["quality"] {
            Value::Array(all) => all.iter().collect(),
            Value::Object(_) => vec![&raw["qualities"]["quality"]],
            _ => vec![],
        };
        let mut saved: Vec<(String, String)> = all
            .into_iter()
            .filter(|q| text(q, "qualitysource").starts_with("Metatype"))
            .map(|q| (text(q, "name"), text(q, "extra")))
            .collect();
        let race = base.metatype.to_string();
        let limits = base.racial_limits.as_ref();
        let kin = limits.and_then(|l| l.metavariant.as_deref());
        let ours = metatypes::qualities(&pool, base.edition, &race, kin);
        let mut ours = ours.await.unwrap();
        saved.retain(|q| ours.contains(q) || !TALENTS.contains(&q.0.as_str()));
        saved.sort();
        ours.sort();
        compared += saved.len();
        if saved != ours {
            differ.push((file, saved, ours));
        }
    }
    (compared, differ)
}

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn sr4_racial_qualities_match_the_saves() {
    let (compared, mut differ) = compare(sr4_saves("").await).await;
    // Most were saved before Chummer listed these at all.
    differ.retain(|(_, saved, _)| !saved.is_empty());
    assert_eq!(compared, 49);
    assert!(differ.is_empty(), "{differ:#?}");
}

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn sr5_racial_qualities_match_the_saves() {
    let (compared, differ) = compare(sr5_saves().await).await;
    assert!(compared > 30, "{compared}");
    // The data has since dropped the note "Shapeshifter Form Only" from this one's qualities.
    let (shapeshifter, rest): (Vec<_>, Vec<_>) = differ
        .into_iter()
        .partition(|(file, ..)| file.starts_with("Mittens"));
    assert!(rest.is_empty(), "{rest:#?}");
    for (file, saved, ours) in shapeshifter {
        let names = |list: Vec<(String, String)>| -> Vec<String> {
            list.into_iter().map(|(name, _)| name).collect()
        };
        assert_eq!(names(saved), names(ours), "{file}");
    }
}
