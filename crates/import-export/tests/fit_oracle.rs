//! What Chummer let its sample characters fit in their belongings must fit by our count too.

mod common;

use common::{sr4_saves, sr5_saves};
use personafix_core::engine::fit;

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn everything_in_the_samples_fits() {
    let mut wrong = vec![];
    let mut parts = 0;
    let (sr4, sr5) = (sr4_saves("").await, sr5_saves().await);
    for (file, _, base) in sr4.into_iter().chain(sr5) {
        parts += base.items.iter().map(|i| i.children.len()).sum::<usize>();
        for problem in fit::problems(&base.items, base.edition) {
            wrong.push(format!("{file}: {problem}"));
        }
    }
    assert!(parts > 1000, "{parts}");
    // By the slots in each of these files, the mods of this weapon take 7.
    let crowded = [
        ("Bravo Company/Adept Operator", "Colt M23"),
        ("Bravo Company/Augmented Operator", "Colt M23"),
        ("Bravo Company/Rifleman", "Colt M23"),
        ("New Assets/Azadeh", "Ares Alpha"),
        ("New Assets/Quicksilver", "Ares Alpha"),
    ];
    for (file, weapon) in crowded {
        let line =
            format!("10 Mercs/{file}.chum: {weapon} has 6 modification slots, but its mods take 7");
        let before = wrong.len();
        wrong.retain(|w| *w != line);
        assert_eq!(before - wrong.len(), 1, "{line}");
    }
    // These NPCs are saved with more than fits, by the numbers in their own files.
    let overloaded = wrong.len();
    wrong.retain(|w| !w.starts_with("10 Mercs/"));
    assert_eq!(overloaded - wrong.len(), 14);
    let known = [
        // Saved when drone upgrades took their full rating in slots. By the game data now, they
        // take 3 and 1, and it is exactly full.
        "Mittens Chargen: Saeder-Krupp Direktionssekretar has 5 slots, but its mods take 13",
        // The file has a second weapon in the mount it was sold with.
        "Serpent: Heavy [SR5] holds one weapon, not 2",
    ];
    for exception in known {
        assert!(wrong.iter().any(|w| w == exception), "{exception}");
    }
    wrong.retain(|w| !known.contains(&w.as_str()));
    assert!(wrong.is_empty(), "{}\n{}", wrong.len(), wrong.join("\n"));
}
