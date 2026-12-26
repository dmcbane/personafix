//! What magicians roll besides their spells: spirits, artifacts and defending against magic.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    foci::{Awake, Use},
    spells::pool,
};
use crate::engine::pools::Pools;
use crate::model::said::{Said, k, name, word};
use crate::say;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MagicRoll {
    pub name: String,
    pub pool: i32,
    /// More dice that foci give for one kind of spell or spirit.
    pub by_kind: Vec<(String, i32)>,
    /// What it is rolled against, and what else counts sometimes.
    pub notes: Vec<Said>,
}

/// Name, skill, specialization, what helps, and what it is rolled against. p. 143-153.
type Kind = (&'static str, &'static str, &'static str, Use, &'static str);
const KINDS: [Kind; 7] = [
    (
        k("Boosted defense"),
        "Sorcery",
        "Counterspelling",
        Use::Counterspelling,
        k("Dice for everyone within 2 metres against spells"),
    ),
    (
        k("Dispel"),
        "Sorcery",
        "Counterspelling",
        Use::Counterspelling,
        k("Against twice the drain of the spell"),
    ),
    (
        k("Summon"),
        "Conjuring",
        "Summoning",
        Use::Summoning,
        k("Against twice the Force of the spirit"),
    ),
    (
        k("Banish"),
        "Conjuring",
        "Banishing",
        Use::Banishing,
        k("Against twice the Force of the spirit; the drain is twice its hits"),
    ),
    (
        k("Make a preparation"),
        "Enchanting",
        "Alchemy",
        Use::Preparations,
        k("Against the drain of the preparation"),
    ),
    (
        k("Make a focus"),
        "Enchanting",
        "Artificing",
        Use::Magic,
        k("Against its Force and Object Resistance"),
    ),
    (
        k("Disenchant"),
        "Enchanting",
        "Disenchanting",
        Use::Disenchanting,
        k("Against its Force or Potency and the Magic of its owner or maker"),
    ),
];

/// Those the character has the skill for.
pub fn all(pools: &Pools, foci: &Awake, grade_shield: i32) -> Vec<MagicRoll> {
    let roll =
        |(called, skill, special, what, against): &Kind| {
            // They add no dice.
            let banishing = *what == Use::Banishing;
            let by_kind = if banishing {
                vec![]
            } else {
                foci.by_kind(*what)
            };
            let mut notes = vec![say!("{what}", what = word(*against))];
            notes.extend(by_kind.iter().map(|(kind, dice)| {
                say!("+{dice} for {kind}", dice, kind = name("", kind.as_str()))
            }));
            if banishing {
                notes.extend(foci.banishing());
            }
            let more = match *called {
                "Boosted defense" => grade_shield,
                _ => 0,
            };
            Some(MagicRoll {
                name: called.to_string(),
                pool: pool(pools, skill, special)? + foci.dice(*what, "") + more,
                by_kind,
                notes,
            })
        };
    KINDS.iter().filter_map(roll).collect()
}

#[cfg(test)]
mod tests {
    use super::super::{foci::tests::focus, spells::tests::skilled};
    use super::*;
    use serde_json::json;

    #[test]
    fn a_banishing_focus_gives_edge_and_no_dice() {
        let pools = skilled("Conjuring", 4, 9, "Banishing");
        let items = [focus(3, "Ending: Soup", json!({"Ending": "banishing"}))];
        let all = all(&pools, &Awake::of(&items), 0);
        let banish = all.iter().find(|r| r.name == "Banish").unwrap();
        assert_eq!((banish.pool, banish.by_kind.len()), (11, 0));
        assert_eq!(banish.notes[1], "1 Edge against Soup below Force 3");
    }

    #[test]
    fn foci_and_metamagic_help() {
        let pools = skilled("Sorcery", 4, 9, "Counterspelling");
        let uses = json!({"Ending": "counterspelling"});
        let items = [
            focus(3, "Ending: Soup", uses),
            focus(1, "", json!({"": "magic"})),
        ];
        let all = all(&pools, &Awake::of(&items), 2);
        let pools: Vec<i32> = all.iter().map(|r| r.pool).collect();
        assert_eq!(pools, [14, 12]);
        assert_eq!(all[1].by_kind, [("Soup".to_string(), 2)]);
        assert_eq!(all[1].notes[1], "+2 for Soup");
    }
}
