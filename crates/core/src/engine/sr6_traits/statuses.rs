//! Statuses that anyone can get into (core p. 51-53, Firing Squad p. 106). The player switches them
//! on; what is on is saved in the condition, by id, with its level or number.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::play::Sr6State;
use crate::model::rule_table::{Rule, Rules};
use crate::model::said::{Said, k};
use crate::say;

/// Names that go with a weapon's test, besides its skill.
pub const ATTACKS: &str = "Attacks";
pub const MELEE: &str = "Melee";
pub const BOW: &str = "Bow";
pub const SHOT: &str = "Shot";
pub const THROWN: &str = "Thrown";
/// Goes with tests against drain, powers and hacking.
pub const RESISTING: &str = "Resisting";
const DAMAGE: &str = "Resist damage";
const DEFENSE: &str = "Defense";

/// Tests that are no action of the character's own.
const NO_ACTION: [&str; 8] = [
    RESISTING,
    DEFENSE,
    DAMAGE,
    "Surprise",
    "Composure",
    "Toxin resistance",
    "Healing: Stun",
    "Healing: Physical",
];

/// The highest number a status can be given here. The book has no limit.
const MOST: u32 = 30;

/// What a status does besides forbidding Edge.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Status {
    pub dice: Vec<Sr6StatusDice>,
    /// On the Initiative Score.
    pub initiative: i32,
    /// For each level.
    pub defense_rating: i32,
    pub attack_rating: i32,
    /// The kinds of weapon whose Attack Rating it changes. Empty: all.
    pub attack_with: Vec<String>,
    /// Metres of a Move and of a Sprint, if it changes them. 0: impossible.
    pub walk: Option<i32>,
    pub sprint: Option<i32>,
    /// Half of every way on foot, rounded up.
    pub halved: bool,
    /// Reaction doesn't count in Defense tests.
    pub no_reaction: bool,
    /// "Physical" or "Stun", for one that does its number in damage at the end of each round.
    pub damage: String,
    /// Nothing resists that damage.
    #[serde(default)]
    pub unresisted: bool,
    /// The number falls by 1 each round.
    pub fades: bool,
    pub test: Option<Sr6StatusTest>,
    /// Ids of those that end when this one begins.
    pub cancels: Vec<String>,
    /// While it lasts, those that it cancels can't begin.
    pub keeps_off: bool,
}

/// Dice that it gives or takes, by its level.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6StatusDice {
    /// The first level that does it.
    pub from: u32,
    pub dice: i32,
    /// More for each level after the first.
    pub step: i32,
    /// Codes of attributes, names of skills and tests, and kinds of weapon. Empty: all.
    pub only: Vec<String>,
    pub except: Vec<String>,
    /// It depends on the situation, so the player says for each test whether it counts.
    pub ask: bool,
    /// From this level on there is nothing to roll.
    pub fails: Option<u32>,
    pub on: Said,
}

/// A test that it asks for.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6StatusTest {
    pub attributes: Vec<String>,
    pub hits: u32,
    /// Whether passing it ends the status.
    pub ends: bool,
}

fn names(all: &[&str]) -> Vec<String> {
    all.iter().map(|n| n.to_string()).collect()
}

fn dice(dice: i32, step: i32, only: &[&str], on: Said) -> Sr6StatusDice {
    Sr6StatusDice {
        from: 1,
        dice,
        step,
        only: names(only),
        on,
        ..Default::default()
    }
}

fn except(but: &[&str], line: Sr6StatusDice) -> Sr6StatusDice {
    Sr6StatusDice {
        except: names(but),
        ..line
    }
}

fn asked(line: Sr6StatusDice) -> Sr6StatusDice {
    Sr6StatusDice { ask: true, ..line }
}

fn test(attributes: &[&str], hits: u32, ends: bool) -> Option<Sr6StatusTest> {
    Some(Sr6StatusTest {
        attributes: names(attributes),
        hits,
        ends,
    })
}

fn one(id: &str, page: u32, label: &str, most: u32, text: Said, does: Sr6Status) -> Sr6State {
    Sr6State {
        id: id.to_string(),
        source: format!("p. {page}"),
        label: label.to_string(),
        most,
        text,
        status: Some(does),
        ..Default::default()
    }
}

/// Each round this much damage, at its end.
fn harm(kind: &str) -> Sr6Status {
    Sr6Status {
        damage: kind.to_string(),
        ..Default::default()
    }
}

const HARMFUL: [&str; 4] = ["burning", "corrosive", "poisoned", "poisoned-stun"];

fn core() -> Vec<Sr6State> {
    let nothing = Said::default;
    let plain = Sr6Status::default;
    let failing = |line| Sr6StatusDice {
        fails: Some(3),
        ..asked(line)
    };
    let everything_but_damage = |by, step| {
        except(
            &[DAMAGE],
            dice(by, step, &[], say!("on everything but Damage Resistance")),
        )
    };
    let actions = |by, step| except(&NO_ACTION, dice(by, step, &[], say!("on all actions")));
    vec![
        one(
            "blinded",
            51,
            k("Blinded"),
            3,
            nothing(),
            Sr6Status {
                dice: vec![failing(dice(-3, -3, &[], say!("if it takes sight")))],
                ..plain()
            },
        ),
        one(
            "burning",
            51,
            k("Burning"),
            MOST,
            say!("water ends it, and so does a Major Action with this test"),
            Sr6Status {
                test: test(&["AGI", "REA"], 2, true),
                cancels: names(&["wet", "chilled"]),
                ..harm("Physical")
            },
        ),
        one(
            "chilled",
            51,
            k("Chilled"),
            1,
            nothing(),
            Sr6Status {
                dice: vec![everything_but_damage(-1, 0)],
                initiative: -4,
                cancels: names(&["burning"]),
                ..plain()
            },
        ),
        one(
            "confused",
            51,
            k("Confused"),
            MOST,
            nothing(),
            Sr6Status {
                dice: vec![actions(-1, -1)],
                ..plain()
            },
        ),
        one(
            "corrosive",
            52,
            k("Corrosive"),
            MOST,
            say!("the right gear ends it; water may"),
            harm("Physical"),
        ),
        one(
            "cover",
            52,
            k("Cover"),
            4,
            say!("attacking from it takes one more Minor Action and gains no Edge"),
            Sr6Status {
                dice: vec![
                    dice(1, 1, &[DEFENSE], say!("on Defense")),
                    Sr6StatusDice {
                        from: 4,
                        ..dice(-2, 0, &[ATTACKS], say!("on attacks"))
                    },
                ],
                defense_rating: 1,
                ..plain()
            },
        ),
        Sr6State {
            no_edge: true,
            ..one(
                "dazed",
                52,
                k("Dazed"),
                1,
                say!("Edge can still be burned"),
                Sr6Status {
                    initiative: -4,
                    ..plain()
                },
            )
        },
        one(
            "deafened",
            52,
            k("Deafened"),
            3,
            nothing(),
            Sr6Status {
                dice: vec![failing(dice(-3, -3, &[], say!("if it takes hearing")))],
                ..plain()
            },
        ),
        one(
            "fatigued",
            52,
            k("Fatigued"),
            3,
            nothing(),
            Sr6Status {
                dice: vec![everything_but_damage(-2, -2)],
                walk: Some(5),
                sprint: Some(10),
                ..plain()
            },
        ),
        one(
            "frightened",
            52,
            k("Frightened"),
            1,
            nothing(),
            Sr6Status {
                dice: vec![asked(dice(
                    -4,
                    0,
                    &[],
                    say!("against what causes the fear"),
                ))],
                ..plain()
            },
        ),
        one(
            "hazed",
            52,
            k("Hazed"),
            1,
            say!("no astral projection and no manifesting; astral perception still works"),
            plain(),
        ),
        one(
            "hobbled",
            52,
            k("Hobbled"),
            1,
            say!("this goes for Avoid Incoming too"),
            Sr6Status {
                halved: true,
                ..plain()
            },
        ),
        one(
            "immobilized",
            52,
            k("Immobilized"),
            1,
            nothing(),
            Sr6Status {
                dice: vec![dice(-3, 0, &[ATTACKS], say!("on attacks"))],
                attack_rating: -3,
                walk: Some(0),
                sprint: Some(0),
                no_reaction: true,
                ..plain()
            },
        ),
        one(
            "invisible",
            52,
            k("Invisible"),
            MOST,
            say!("the number is the threshold to notice it, for living eyes only"),
            plain(),
        ),
        one(
            "invisible-improved",
            52,
            k("Invisible (Improved)"),
            MOST,
            say!("the number is the threshold to notice it, for cameras too"),
            plain(),
        ),
        one(
            "nauseated",
            52,
            k("Nauseated"),
            1,
            say!(
                "at the start of each round: whoever fails can't act in it, others have one Minor Action less"
            ),
            Sr6Status {
                test: test(&["BOD", "WIL"], 2, false),
                ..plain()
            },
        ),
        one(
            "panicked",
            52,
            k("Panicked"),
            1,
            say!("the only actions are those to get away from the cause"),
            plain(),
        ),
        one(
            "petrified",
            53,
            k("Petrified"),
            1,
            say!("no actions at all"),
            Sr6Status {
                defense_rating: 10,
                walk: Some(0),
                sprint: Some(0),
                cancels: names(&HARMFUL),
                ..plain()
            },
        ),
        one(
            "poisoned",
            53,
            k("Poisoned, Physical"),
            MOST,
            say!("an antidote ends it"),
            Sr6Status {
                fades: true,
                ..harm("Physical")
            },
        ),
        one(
            "poisoned-stun",
            53,
            k("Poisoned, Stun"),
            MOST,
            say!("an antidote ends it"),
            Sr6Status {
                fades: true,
                ..harm("Stun")
            },
        ),
        one(
            "prone",
            53,
            k("Prone"),
            1,
            nothing(),
            Sr6Status {
                dice: vec![
                    asked(dice(
                        2,
                        0,
                        &[DEFENSE],
                        say!("against ranged attacks from Medium range or farther"),
                    )),
                    asked(dice(
                        -2,
                        0,
                        &[DEFENSE],
                        say!("against attacks from Close or Near range"),
                    )),
                    dice(
                        -4,
                        0,
                        &[MELEE, BOW],
                        say!("on attacks in melee and with bows"),
                    ),
                ],
                attack_rating: 2,
                attack_with: names(&[SHOT]),
                walk: Some(2),
                sprint: Some(0),
                ..plain()
            },
        ),
        one(
            "silent",
            53,
            k("Silent"),
            MOST,
            say!("the number is the threshold to notice it, for living ears only"),
            plain(),
        ),
        one(
            "silent-improved",
            53,
            k("Silent (Improved)"),
            MOST,
            say!("the number is the threshold to notice it, for microphones too"),
            plain(),
        ),
        one(
            "stilled",
            53,
            k("Stilled"),
            1,
            say!(
                "no actions but Perception and speaking by thought; whatever else goes on in the body stops"
            ),
            Sr6Status {
                dice: vec![Sr6StatusDice {
                    fails: Some(1),
                    ..dice(0, 0, &[DEFENSE], say!("no Defense tests"))
                }],
                defense_rating: -10,
                walk: Some(0),
                sprint: Some(0),
                cancels: names(&HARMFUL),
                keeps_off: true,
                ..plain()
            },
        ),
        one(
            "wet",
            53,
            k("Wet"),
            1,
            nothing(),
            Sr6Status {
                dice: vec![asked(dice(
                    -6,
                    0,
                    &[DAMAGE],
                    say!("against cold and electricity"),
                ))],
                cancels: names(&["burning"]),
                ..plain()
            },
        ),
        one(
            "zapped",
            53,
            k("Zapped"),
            1,
            nothing(),
            Sr6Status {
                dice: vec![actions(-1, 0)],
                initiative: -2,
                sprint: Some(0),
                ..plain()
            },
        ),
    ]
}

fn firing_squad() -> Vec<Sr6State> {
    let plain = Sr6Status::default;
    let more = |id, label, most, text, does| Sr6State {
        source: "Firing Squad p. 106".to_string(),
        ..one(id, 0, label, most, text, does)
    };
    vec![
        more(
            "disabled-arm",
            k("Disabled arm"),
            3,
            say!("I: its Minor Actions cost 2; II: its Major Actions cost a Minor Action more"),
            Sr6Status {
                dice: vec![Sr6StatusDice {
                    from: 3,
                    ..asked(dice(-4, 0, &[], say!("with that arm")))
                }],
                ..plain()
            },
        ),
        more(
            "disabled-leg",
            k("Disabled leg"),
            3,
            say!(
                "I: its Minor Actions cost 2; II: its Major Actions cost a Minor Action more; III: Hobbled"
            ),
            plain(),
        ),
        more(
            "muted",
            k("Muted"),
            1,
            say!("can't speak, but can still make signs or write"),
            plain(),
        ),
        Sr6State {
            no_edge: true,
            only: names(&["BOD", "AGI", "REA", "STR", DEFENSE]),
            ..more(
                "off-balance",
                k("Off-Balance"),
                1,
                say!("a glitch makes a fall likely; a Minor Action ends it"),
                plain(),
            )
        },
    ]
}

/// Those of optional rules (Companion p. 145).
fn by_rule(rules: Rules, body: i32) -> Vec<Sr6State> {
    let more = |id, label, most, text, does| Sr6State {
        source: "Sixth World Companion p. 145".to_string(),
        ..one(id, 0, label, most, text, does)
    };
    let mut all = vec![];
    if rules.on(Rule::Bleeding) {
        all.push(more(
            "bleeding",
            k("Bleeding"),
            1,
            say!(
                "any healing, a trauma patch, or Biotech + Logic (4, 1 round) ends it; 2 more hits without a kit"
            ),
            Sr6Status {
                unresisted: true,
                ..harm("Physical")
            },
        ));
    }
    if rules.on(Rule::DeathsDoor) {
        all.push(more(
            "deaths-door",
            k("At death's door"),
            body.clamp(1, 255) as u32,
            say!(
                "rounds since the overflow began; death after {body}, unless a box of it is healed or Edge is burned",
                body
            ),
            Sr6Status::default(),
        ));
    }
    all
}

pub fn all(rules: Rules, body: i32) -> Vec<Sr6State> {
    let mut all = core();
    all.extend(firing_squad());
    all.extend(by_rule(rules, body));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(id: &str) -> (Sr6State, Sr6Status) {
        let found = all(crate::model::edition::Edition::SR6.into(), 3)
            .into_iter()
            .find(|s| s.id == id)
            .unwrap();
        let does = found.status.clone().unwrap();
        (found, does)
    }

    /// Dice at a level, for a test with these names, without what the player has to say.
    fn dice_at(id: &str, level: u32, names: &[&str]) -> i32 {
        let has = |all: &[String]| all.iter().any(|n| names.contains(&n.as_str()));
        let (_, does) = status(id);
        let lines = does.dice.iter().filter(|d| {
            !d.ask && level >= d.from && (d.only.is_empty() || has(&d.only)) && !has(&d.except)
        });
        lines.map(|d| d.dice + d.step * (level - 1) as i32).sum()
    }

    #[test]
    fn every_status_has_its_own_id_and_cancels_known_ones() {
        let all = all(crate::model::edition::Edition::SR6.into(), 3);
        let ids: Vec<&str> = all.iter().map(|s| s.id.as_str()).collect();
        for (i, s) in all.iter().enumerate() {
            assert!(!ids[..i].contains(&s.id.as_str()), "{} twice", s.id);
            assert!(s.most > 0, "{}", s.id);
            for other in &s.status.as_ref().unwrap().cancels {
                assert!(ids.contains(&other.as_str()), "{}: {other}", s.id);
            }
        }
    }

    #[test]
    fn p51_senses_take_three_dice_a_level_and_then_fail() {
        for id in ["blinded", "deafened"] {
            let (state, does) = status(id);
            let line = &does.dice[0];
            assert_eq!(
                (line.dice, line.step, line.fails, state.most),
                (-3, -3, Some(3), 3)
            );
            assert!(line.ask);
        }
    }

    #[test]
    fn p51_fire_and_cold_or_water_end_each_other() {
        assert_eq!(status("burning").1.cancels, ["wet", "chilled"]);
        for id in ["wet", "chilled"] {
            assert_eq!(status(id).1.cancels, ["burning"]);
        }
        let way_out = status("burning").1.test.unwrap();
        assert_eq!(
            (way_out.attributes, way_out.hits, way_out.ends),
            (names(&["AGI", "REA"]), 2, true)
        );
    }

    #[test]
    fn p51_to_53_some_spare_damage_resistance_and_others_only_hinder_actions() {
        assert_eq!(dice_at("chilled", 1, &["Defense"]), -1);
        assert_eq!(dice_at("chilled", 1, &["Resist damage"]), 0);
        assert_eq!(dice_at("fatigued", 3, &["Juggling", "AGI"]), -6);
        assert_eq!(dice_at("fatigued", 3, &["Resist damage"]), 0);
        assert_eq!(dice_at("confused", 4, &["Juggling", "AGI"]), -4);
        assert_eq!(dice_at("confused", 4, &["Defense"]), 0);
        assert_eq!(dice_at("zapped", 1, &["Juggling"]), -1);
        assert_eq!(dice_at("zapped", 1, &["MAG", "Resisting"]), 0);
    }

    #[test]
    fn p52_cover_helps_by_level_and_only_the_highest_hinders_attacks() {
        assert_eq!(dice_at("cover", 3, &["Defense"]), 3);
        assert_eq!(dice_at("cover", 3, &["AGI", "Attacks"]), 0);
        assert_eq!(dice_at("cover", 4, &["AGI", "Attacks"]), -2);
        assert_eq!(status("cover").1.defense_rating, 1);
    }

    #[test]
    fn p51_to_53_some_make_slow() {
        let score = |id| status(id).1.initiative;
        assert_eq!(
            [score("chilled"), score("dazed"), score("zapped")],
            [-4, -4, -2]
        );
        assert!(status("dazed").0.no_edge);
        let ways = |id| (status(id).1.walk, status(id).1.sprint);
        assert_eq!(ways("fatigued"), (Some(5), Some(10)));
        assert_eq!(ways("prone"), (Some(2), Some(0)));
        assert_eq!(ways("zapped"), (None, Some(0)));
        for id in ["immobilized", "stilled", "petrified"] {
            assert_eq!(ways(id), (Some(0), Some(0)), "{id}");
        }
        assert!(status("hobbled").1.halved);
    }

    #[test]
    fn p52_the_immobilized_shoot_worse_and_dodge_without_reaction() {
        let (_, does) = status("immobilized");
        assert_eq!((does.attack_rating, does.no_reaction), (-3, true));
        assert!(does.attack_with.is_empty());
        assert_eq!(dice_at("immobilized", 1, &["AGI", "Attacks", "Shot"]), -3);
    }

    #[test]
    fn p53_the_prone_shoot_better_but_not_with_bows() {
        assert_eq!(dice_at("prone", 1, &["Attacks", "Melee"]), -4);
        assert_eq!(dice_at("prone", 1, &["Attacks", "Bow"]), -4);
        assert_eq!(dice_at("prone", 1, &["Attacks", "Shot"]), 0);
        let (_, does) = status("prone");
        assert_eq!(
            (does.attack_rating, does.attack_with),
            (2, names(&["Shot"]))
        );
        let asked: Vec<i32> = does.dice.iter().filter(|d| d.ask).map(|d| d.dice).collect();
        assert_eq!(asked, [2, -2]);
    }

    #[test]
    fn p53_damage_goes_on_until_something_stops_it() {
        let harm = |id| (status(id).1.damage, status(id).1.fades);
        assert_eq!(harm("burning"), ("Physical".to_string(), false));
        assert_eq!(harm("corrosive"), ("Physical".to_string(), false));
        assert_eq!(harm("poisoned"), ("Physical".to_string(), true));
        assert_eq!(harm("poisoned-stun"), ("Stun".to_string(), true));
        for id in ["petrified", "stilled"] {
            assert_eq!(status(id).1.cancels, HARMFUL);
        }
        assert_eq!(
            (
                status("petrified").1.keeps_off,
                status("stilled").1.keeps_off
            ),
            (false, true)
        );
        assert_eq!(status("petrified").1.defense_rating, 10);
        assert_eq!(status("stilled").1.defense_rating, -10);
    }

    #[test]
    fn firing_squad_p106_adds_some() {
        let arm = &status("disabled-arm").1.dice[0];
        assert_eq!((arm.from, arm.dice, arm.ask), (3, -4, true));
        let (off, _) = status("off-balance");
        assert!(off.no_edge && off.only.contains(&"Defense".to_string()));
    }
}
