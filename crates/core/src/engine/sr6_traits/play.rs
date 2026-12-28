//! What to remember in play, and where it is shown.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    data::play,
    pace::{self, Sr6Pace},
    statuses::{self, Sr6Status},
};
use crate::engine::{
    pools::{Pools, Situational},
    sr6::{ATTRIBUTES, SPECIAL, tests_with},
    sr6_gear::bonuses::Bonuses,
};
use crate::model::items::OwnedItem;
use crate::model::said::{self, Said, k};
use crate::say;

/// Where a line can be shown besides skills, attributes and tests.
pub const PLACES: [&str; 15] = [
    "Edge",
    "Attacks",
    "Damage",
    "Healing",
    "Initiative",
    "Movement",
    "Matrix",
    "Magic",
    "Astral",
    "Drugs",
    "Vehicles",
    "Session",
    "Money",
    "Contacts",
    // What others roll against the character.
    "Others",
];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Play {
    pub reminders: Vec<Sr6Reminder>,
    pub states: Vec<Sr6State>,
    pub wounds: Sr6Wounds,
    /// Boxes beyond the physical monitor before death.
    pub overflow: i32,
    /// Twos count as ones when it comes to glitches.
    pub twos_glitch: bool,
    /// Every glitch is a critical one.
    pub glitches_critical: bool,
    /// How far it gets, first in the usual way. Empty: it has no body.
    #[serde(default)]
    pub paces: Vec<Sr6Pace>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Reminder {
    /// Names of skills and tests, codes of attributes, and places.
    pub at: Vec<String>,
    pub source: String,
    pub text: Said,
    pub edge: i32,
    /// By an optional rule its Edge is only for a skill test, and lost if it isn't used there.
    #[serde(default)]
    pub fleeting: bool,
    pub no_edge: bool,
}

/// A state that the player switches on. What is on is saved in the condition, by id.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6State {
    pub id: String,
    pub source: String,
    pub label: String,
    pub dice: i32,
    /// Codes of the attributes whose tests it is for, and names of tests. Empty: all.
    pub only: Vec<String>,
    /// Names of tests that it isn't for.
    pub except: Vec<String>,
    /// More dice for each step after the first.
    pub step: i32,
    pub most: u32,
    pub no_edge: bool,
    pub text: Said,
    pub shifts: Vec<Sr6Shift>,
    /// For the statuses of the rulebooks, which are chosen from a list.
    pub status: Option<Sr6Status>,
}

/// What each step of a state adds to an attribute while it lasts.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Shift {
    /// Its code, then the tests that count it.
    pub names: Vec<String>,
    pub by: i32,
}

/// How damage takes dice.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Wounds {
    /// It takes this many dice fewer.
    pub less: i32,
    /// Everything it takes counts twice.
    pub double: bool,
    pub ignored: bool,
    /// Boxes that don't count, shared between the monitors.
    pub boxes: i32,
}

/// Everything in use with what it says about play.
fn lines<'a>(
    bonuses: &'a Bonuses,
) -> impl Iterator<Item = (&'a OwnedItem, Result<super::data::Play, Said>)> {
    bonuses.used.iter().map(|item| (*item, play(item)))
}

/// Skills and tests that are meant, and what is left as it is. Err: nobody knows it.
fn targets(item: &OwnedItem, names: &[String], pools: &Pools) -> Result<Vec<String>, Said> {
    let mut out: Vec<String> = vec![];
    for at in names {
        let at = match at.as_str() {
            "choice" => item.choice.as_str(),
            at => at,
        };
        let mut names = ATTRIBUTES.iter().chain(&SPECIAL);
        if let Some((_, code, _)) = names.find(|a| [a.0, a.1, a.2].contains(&at)) {
            out.push(code.to_string());
            out.extend(tests_with(code).map(str::to_string));
        } else if PLACES.contains(&at)
            || pools.skills.iter().any(|s| s.name == at)
            || pools.tests.iter().any(|t| t.name == at)
        {
            out.push(at.to_string());
        } else {
            return Err(say!(
                "{name}: there is no test '{at}'",
                name = said::name(&item.kind, &item.name),
                at
            ));
        }
    }
    out.dedup();
    Ok(out)
}

/// Adds dice for some uses to the pools.
pub fn add_to(bonuses: &Bonuses, pools: &mut Pools) {
    // What can't be read is reported by `of`.
    let all = lines(bonuses).filter_map(|(item, play)| Some((item, play.ok()?)));
    for (item, play) in all {
        for line in play.lines.iter().filter(|l| l.dice != 0) {
            let Ok(targets) = targets(item, &line.at, pools) else {
                continue;
            };
            let dice = match line.per_initiative_die {
                true => line.dice.saturating_mul(1 + bonuses.initiative_dice()),
                false => line.dice,
            };
            let more = Situational {
                value: dice,
                when: Said::untranslated(&line.text),
                source: item.name.clone(),
            };
            let has = |name: &str| targets.iter().any(|t| t == name);
            for skill in &mut pools.skills {
                if !has(&skill.name) && !has(&skill.attribute) {
                    continue;
                }
                if line.always {
                    skill.bonus += dice;
                    skill.pool = skill.pool.map(|p| (p + dice).max(0));
                } else {
                    skill.situational.push(more.clone());
                }
            }
            for test in pools.tests.iter_mut().filter(|t| has(&t.name)) {
                if line.always {
                    test.bonus += dice;
                    test.value = (test.value + dice).max(0);
                } else {
                    test.situational.push(more.clone());
                }
            }
        }
    }
}

pub fn of(bonuses: &Bonuses, pools: &Pools, body: i32, notes: &mut Vec<Said>) -> Sr6Play {
    let mut out = Sr6Play {
        wounds: bonuses.wounds(),
        // p. 121
        overflow: (body * 2 + bonuses.overflow()).max(0),
        twos_glitch: bonuses.gives("glitches on twos"),
        glitches_critical: bonuses.gives("only critical glitches"),
        paces: vec![pace::usual()],
        ..Default::default()
    };
    for (item, play) in lines(bonuses) {
        let play = match play {
            Ok(play) => play,
            Err(e) => {
                notes.push(e);
                continue;
            }
        };
        for line in play.lines {
            let at = match targets(item, &line.at, pools) {
                Ok(at) => at,
                Err(e) => {
                    notes.push(e);
                    continue;
                }
            };
            // What a metatype or an entry of the critters says of how it moves.
            if line.at == ["Movement"] {
                if let Some(paces) = pace::read(&line.text) {
                    out.paces = paces;
                    continue;
                }
                // Its label has the numbers too.
                let own = item.name.starts_with("Movement (");
                if own && line.text.starts_with(|c: char| c.is_ascii_digit()) {
                    notes.push(say!(
                        "{name}: how far it gets can't be read: {text}",
                        name = said::name(&item.kind, &item.name),
                        text = &line.text
                    ));
                }
            }
            // Those with dice are shown with the pools.
            if line.dice == 0 {
                out.reminders.push(Sr6Reminder {
                    at,
                    source: item.name.clone(),
                    // From the game data, which has no translations.
                    text: Said::untranslated(line.text),
                    edge: line.edge,
                    fleeting: false,
                    no_edge: line.no_edge,
                });
            }
        }
        for (i, s) in play.states.into_iter().enumerate() {
            let only = targets(item, &s.only, pools);
            let except = targets(item, &s.except, pools);
            let (only, except) = match (only, except) {
                (Ok(only), Ok(except)) => (only, except),
                (Err(e), _) | (_, Err(e)) => {
                    notes.push(e);
                    continue;
                }
            };
            let shifts = s.attributes.iter().map(|(code, by)| shift(code, *by));
            let shifts = match shifts.collect::<Option<Vec<_>>>() {
                Some(shifts) => shifts,
                None => {
                    notes.push(say!(
                        "{name}: a state changes no known attribute",
                        name = said::name(&item.kind, &item.name)
                    ));
                    continue;
                }
            };
            out.states.push(Sr6State {
                shifts,
                id: format!("{}:{i}", item.id),
                source: item.name.clone(),
                label: s.label,
                dice: s.dice,
                only,
                except,
                step: s.step,
                most: s.most,
                no_edge: s.no_edge,
                // From the game data, which has no translations.
                text: Said::untranslated(s.text),
                status: None,
            });
        }
    }
    out
}

fn shift(code: &str, by: i32) -> Option<Sr6Shift> {
    let mut known = ATTRIBUTES.iter().chain(&SPECIAL);
    known.find(|a| a.1 == code)?;
    let mut names = vec![code.to_string()];
    names.extend(tests_with(code).map(str::to_string));
    Some(Sr6Shift { names, by })
}

/// Attributes that Essence is put into (p. 224): one state for each.
pub fn boosts() -> Vec<Sr6State> {
    /// The most points in one attribute.
    const MOST: u32 = 4;
    let all = [
        ("BOD", k("Body from Essence")),
        ("AGI", k("Agility from Essence")),
        ("REA", k("Reaction from Essence")),
        ("STR", k("Strength from Essence")),
        ("WIL", k("Willpower from Essence")),
        ("LOG", k("Logic from Essence")),
        ("INT", k("Intuition from Essence")),
        ("CHA", k("Charisma from Essence")),
        ("MAG", k("Magic from Essence")),
    ];
    let state = |(code, label): (&str, &str)| {
        Some(Sr6State {
            id: format!("boost:{code}"),
            source: "p. 224".to_string(),
            label: label.to_string(),
            most: MOST,
            shifts: vec![shift(code, 1)?],
            ..Default::default()
        })
    };
    all.into_iter().filter_map(state).collect()
}

/// States that anyone can get into.
pub fn common(rules: crate::model::rule_table::Rules, body: i32, willpower: i32) -> Vec<Sr6State> {
    let state = |id: &str, page: u32, label: &str, text: Said| Sr6State {
        id: id.to_string(),
        source: format!("p. {page}"),
        label: label.to_string(),
        most: 1,
        no_edge: true,
        text,
        ..Default::default()
    };
    // p. 176
    let minutes = (10 - willpower).max(0);
    let shock = state(
        "dumpshock",
        176,
        k("Dumpshock"),
        say!("for {minutes} minutes", minutes),
    );
    let spam = Sr6State {
        only: vec!["Matrix".to_string()],
        ..state("spam", 108, k("In high spam"), Said::default())
    };
    let mut all = vec![shock, spam];
    all.extend(statuses::all(rules, body));
    all
}

#[cfg(test)]
mod tests {
    use crate::engine::sr6_traits::tests::{quality, show};
    use crate::model::{character::ComputedCharacter, items::OwnedItem};
    use serde_json::{Value, json};

    use super::Sr6Play;

    fn play(c: &ComputedCharacter) -> &Sr6Play {
        &c.sr6.as_ref().unwrap().play
    }

    fn one(level: u8, choice: &str, data: Value) -> ComputedCharacter {
        show(vec![quality("Hum", level, choice, data)], vec![])
    }

    #[test]
    fn a_line_goes_to_the_tests_it_is_about() {
        let c = one(
            0,
            "Juggling",
            json!({"play": {"lines": [
            {"at": ["choice"], "edge": 1, "text": "with three balls"},
            {"at": ["charisma", "Session"], "noEdge": true, "text": "in public"}]}}),
        );
        let all = &play(&c).reminders;
        assert_eq!(
            (all[0].at.as_slice(), all[0].edge),
            (&["Juggling".to_string()][..], 1)
        );
        assert_eq!(all[1].at, ["CHA", "Composure", "Session"]);
        assert!(all[1].no_edge);
    }

    #[test]
    fn dice_for_some_uses_are_offered_with_the_pool() {
        let line = |at: &str| {
            json!({"play": {"lines": [
            {"at": [at], "dice": 2, "perLevel": true, "text": "on ice"}]}})
        };
        let c = one(3, "", line("agility"));
        let skills = &c.pools.skills;
        let dice = |name: &str| {
            let skill = skills.iter().find(|s| s.name == name).unwrap();
            skill.situational.iter().map(|s| s.value).sum::<i32>()
        };
        assert_eq!((dice("Juggling"), dice("Chatter")), (6, 0));
        assert!(play(&c).reminders.is_empty());
        let c = one(3, "", line("Memory"));
        let memory = c.pools.tests.iter().find(|t| t.name == "Memory").unwrap();
        assert_eq!(memory.situational[0].when, "on ice");
    }

    #[test]
    fn dice_can_always_count_or_go_with_the_initiative() {
        let line = |more: &str| {
            let mut line = json!({"at": ["AGI", "Composure"], "dice": -1, "text": "x"});
            line[more] = json!(true);
            json!({"play": {"lines": [line]}})
        };
        let value = |c: &ComputedCharacter| {
            let skill = c.pools.skills.iter().find(|s| s.name == "Juggling");
            let test = c.pools.tests.iter().find(|t| t.name == "Composure");
            (skill.unwrap().pool.unwrap(), test.unwrap().value)
        };
        let usual = value(&show(vec![], vec![]));
        let less = one(0, "", line("always"));
        assert_eq!(value(&less), (usual.0 - 1, usual.1 - 1));
        let mut data = line("perInitiativeDie");
        data["bonuses"] = json!({"initiativeDice": 2});
        let twitching = one(0, "", data);
        let composure = twitching.pools.tests.iter();
        let mut composure = composure.filter(|t| t.name == "Composure");
        assert_eq!(composure.next().unwrap().situational[0].value, -3);
    }

    #[test]
    fn texts_say_what_was_picked_and_at_which_level() {
        let data = |text: &str| {
            json!({"play": {"lines": [
            {"at": ["Money"], "text": text}, {"at": ["Money"], "levels": [1], "text": "low"}]}})
        };
        let c = one(2, "Cats", data("{choice} cost {Rating * 50}"));
        let texts: Vec<&str> = play(&c).reminders.iter().map(|r| &*r.text).collect();
        assert_eq!(texts, ["Cats cost 100"]);
        let before = c.unapplied.len();
        for wrong in ["{Rating", "{Rating +}"] {
            assert_eq!(one(2, "", data(wrong)).unapplied.len(), before + 1);
        }
    }

    #[test]
    fn what_nobody_knows_is_reported() {
        let before = show(vec![], vec![]).unapplied.len();
        let c = one(
            0,
            "",
            json!({"play": {"lines": [{"at": ["Whistling"], "text": "x"}]}}),
        );
        assert_eq!(c.unapplied[before..], ["Hum: there is no test 'Whistling'"]);
        assert_eq!(
            one(0, "", json!({"play": {"lines": [{"zeal": 1}]}}))
                .unapplied
                .len(),
            before + 1
        );
    }

    #[test]
    fn a_state_depends_on_how_bad_it_is() {
        let data = json!({"play": {"states": [
            {"label": "sneezing", "option": "mild", "dice": -1, "text": ""},
            {"label": "sneezing", "option": "bad", "dice": -3, "step": -1, "most": 4, "only": ["AGI"], "noEdge": true}]}});
        let mut q = quality("Hay", 0, "Dust", data);
        q.option = "Common, Bad".to_string();
        let c = show(vec![q], vec![]);
        let states = &play(&c).states;
        assert_eq!(
            states
                .iter()
                .filter(|s| !s.source.starts_with("p. ") && s.status.is_none())
                .count(),
            1
        );
        assert_eq!(
            (states[0].id.as_str(), states[0].dice, states[0].most),
            ("hay:0", -3, 4)
        );
        assert_eq!(states[0].only, ["AGI"]);
    }

    #[test]
    fn a_state_can_change_attributes() {
        let hungry = |code: &str| {
            let mut state = json!({"label": "hungry", "dice": -1, "step": -1, "most": 9});
            state["attributes"] = json!({code: -1});
            one(0, "", json!({"play": {"states": [state]}}))
        };
        let c = hungry("BOD");
        let shift = &play(&c).states[0].shifts[0];
        assert_eq!((shift.by, shift.names[0].as_str()), (-1, "BOD"));
        assert!(shift.names.iter().any(|n| n == "Resist damage"));
        let before = c.unapplied.len();
        assert_eq!(hungry("ZEN").unapplied.len(), before + 1);
        let boosts = super::boosts();
        assert_eq!((boosts.len(), boosts[8].id.as_str()), (9, "boost:MAG"));
    }

    #[test]
    fn dumpshock_lasts_longer_with_less_willpower() {
        let shock = |willpower| {
            super::common(crate::model::edition::Edition::SR6.into(), 3, willpower).remove(0)
        };
        assert_eq!(shock(3).text, "for 7 minutes");
        assert_eq!(shock(12).text, "for 0 minutes");
        assert!(shock(3).no_edge && shock(3).only.is_empty());
        let c = show(vec![], vec![]);
        let willpower = c.computed_attributes.willpower.into();
        assert!(play(&c).states.contains(&shock(willpower)));
        // p. 42, 44
        let pace = &play(&c).paces[..];
        assert!(matches!(pace, [p] if (p.walk, p.sprint, p.per_hit) == (10, 15, 100)));
        let dazed = play(&c).states.iter().filter(|s| s.id == "dazed");
        assert_eq!(dazed.count(), 1);
    }

    #[test]
    fn a_printed_pace_replaces_the_usual_one() {
        let moves = |text: &str| {
            let quality = crate::model::qualities::Quality {
                name: "Movement".to_string(),
                choice: text.to_string(),
                data: Some(json!({"play": {"lines": [{"at": ["Movement"], "text": text}]}})),
                ..Default::default()
            };
            let c = show(vec![quality], vec![]);
            let paces = play(&c).paces.iter().map(|p| (p.walk, p.sprint));
            let unread = c
                .unapplied
                .iter()
                .any(|n| n.to_string().contains("can't be read"));
            (paces.collect::<Vec<_>>(), play(&c).reminders.len(), unread)
        };
        assert_eq!(moves("7/9/+3"), (vec![(7, 9)], 0, false));
        assert_eq!(moves("7/9/+3 (8/88/+4 flying)").0, [(7, 9), (8, 88)]);
        assert_eq!(moves("as Ogre"), (vec![(10, 15)], 1, false));
        assert_eq!(moves("7/9"), (vec![(10, 15)], 1, true));
    }

    #[test]
    fn wounds_can_hurt_less_or_more() {
        let c = one(
            2,
            "",
            json!({"bonuses": [
            {"woundLess": 1, "doubleWounds": true, "overflow": 2, "perRating": true,
             "gives": ["glitches on twos"]}]}),
        );
        let now = play(&c);
        assert_eq!(
            (now.wounds.less, now.wounds.double, now.wounds.ignored),
            (2, true, false)
        );
        assert_eq!(now.overflow, 2 * i32::from(c.computed_attributes.body) + 4);
        assert!(now.twos_glitch && !now.glitches_critical);
    }

    #[test]
    fn things_that_are_off_say_nothing() {
        let pill = |active| OwnedItem {
            kind: "drugs/drugs".to_string(),
            name: "Pill".to_string(),
            quantity: 1.0,
            active,
            data: json!({"effects": {"ignoresWounds": true}, "play": {"lines": [{"at": ["Drugs"], "text": "sleepy"}]}}),
            ..Default::default()
        };
        let off = show(vec![], vec![pill(false)]);
        assert!(play(&off).reminders.is_empty() && !play(&off).wounds.ignored);
        let on = show(vec![], vec![pill(true)]);
        assert!(play(&on).reminders.len() == 1 && play(&on).wounds.ignored);
    }
}
