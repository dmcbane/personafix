//! Street cred, notoriety and public awareness, and what SR6 has instead.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::Career;
use crate::engine::{
    effects::{EffectKind, total},
    pools::Situational,
};
use crate::model::said::{Said, k};
use crate::model::{
    character::ComputedCharacter, edition::Edition, people::Standing, rule_table::Rule,
};
use crate::say;

/// Street cred that is burned at a time, for one point of notoriety.
pub const BURN: i32 = 2;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Score {
    pub what: Standing,
    /// SR6: whom it is with. Empty: everyone.
    pub faction: String,
    pub total: i32,
    pub parts: Vec<Part>,
    /// SR5: by how many steps the faction's members like the character better, or worse.
    #[serde(default)]
    pub attitude: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Part {
    pub label: String,
    pub value: i32,
}

/// A score from its parts, never below `least`.
fn score(what: Standing, least: i32, parts: Vec<(String, i32)>) -> Score {
    let sum = parts.iter().fold(0, |sum: i32, p| sum.saturating_add(p.1));
    let parts = parts.into_iter().filter(|p| p.1 != 0);
    Score {
        what,
        faction: String::new(),
        total: sum.max(least),
        parts: parts.map(|(label, value)| Part { label, value }).collect(),
        attitude: 0,
    }
}

/// How much heat the character has with everyone.
pub fn heat(c: &ComputedCharacter) -> i32 {
    let mut all = c.people.scores.iter();
    let own = all.find(|s| s.what == Standing::Heat && s.faction.is_empty());
    own.map_or(0, |s| s.total)
}

pub(super) fn can_burn(scores: &[Score]) -> bool {
    let mut cred = scores.iter().filter(|s| s.what == Standing::StreetCred);
    cred.any(|s| s.total >= BURN)
}

/// SR5 p. 368: street cred raises the limit of social tests where people know of the character. That
/// is for the players to say, so the limit itself stays.
pub fn known(c: &ComputedCharacter) -> Option<Situational> {
    let cred = c.people.scores.iter();
    let cred = cred
        .filter(|s| s.what == Standing::StreetCred)
        .map(|s| s.total);
    let cred: i32 = cred.sum();
    (cred > 0).then(|| Situational {
        value: cred,
        when: say!("where the character's reputation is known (p. 368)"),
        source: k("Street cred").to_string(),
    })
}

/// Steps on the table of attitudes (Cutting Aces p. 160). It gives 10 to 25 three steps and 15 to 19
/// two, so the first is read as 20 to 24, like its counterpart below nothing.
fn attitude(total: i32) -> i32 {
    (total.saturating_abs() / 5 - 1).clamp(0, 4) * total.signum()
}

/// SR5: what each faction thinks of the character, from what happened in play.
fn factions(career: &Career) -> impl Iterator<Item = Score> {
    let all = career.changes.iter();
    let all = all.filter(|((what, with), _)| *what == Standing::Reputation && !with.is_empty());
    all.map(|((what, with), by)| Score {
        faction: with.clone(),
        attitude: attitude(*by),
        ..score(*what, i32::MIN, vec![(k("From play").to_string(), *by)])
    })
}

/// Why these points can't be given up for a favour (Cutting Aces p. 159).
pub(super) fn spend(
    c: &ComputedCharacter,
    what: Standing,
    with: &str,
    by: i32,
) -> Result<(), Said> {
    let mut scores = c.people.scores.iter();
    let own = scores.find(|s| s.what == what && s.faction == with);
    let left = own.map_or(0, |s| s.total);
    if by >= 0 || left.saturating_add(by) < 0 {
        return Err(say!(
            "{faction}: only {left} reputation to spend",
            faction = with,
            left
        ));
    }
    Ok(())
}

pub(super) fn of(c: &ComputedCharacter, career: &Career) -> Vec<Score> {
    let edition = c.base.edition;
    if edition == Edition::SR6 {
        return sixth(career);
    }
    let bonus = |kind| total(&c.effects, kind, edition) as i32;
    let each = |kind: EffectKind| -> Vec<(String, i32)> {
        let all = c.effects.iter().filter(|e| e.kind == kind);
        let mut all: Vec<_> = all.map(|e| (e.source.clone(), e.value as i32)).collect();
        // Some don't add up.
        let shown: i32 = all.iter().map(|p| p.1).sum();
        if shown != bonus(kind) {
            all.push((k("Doesn't add up").to_string(), bonus(kind) - shown));
        }
        all
    };
    let given = |what: Standing| {
        let by = career.changes.get(&(what, String::new()));
        (k("From play").to_string(), by.copied().unwrap_or(0))
    };
    let label = |text: &str, value: i32| (text.to_string(), value);

    let earned = match edition {
        Edition::SR4 => (career.karma.saturating_add(5)).div_euclid(10),
        _ => career
            .karma
            .div_euclid((10 + bonus(EffectKind::StreetCredKarma)).max(1)),
    };
    let mut parts = vec![
        label(k("Karma earned"), earned),
        label(k("Burned"), career.burned.saturating_neg()),
        given(Standing::StreetCred),
    ];
    parts.extend(each(EffectKind::StreetCred));
    let cred = score(Standing::StreetCred, 0, parts);

    let mut parts = each(EffectKind::Notoriety);
    if edition == Edition::SR4 {
        let enemies = c.base.contacts.iter().filter(|c| c.enemy).count();
        parts.push(label(k("Enemies"), enemies as i32));
    }
    parts.push(label(k("Street cred burned"), -(career.burned / BURN)));
    parts.push(given(Standing::Notoriety));
    let notoriety = score(Standing::Notoriety, i32::MIN, parts);

    let mut parts = each(EffectKind::PublicAwareness);
    if c.base.rules().on(Rule::AwarenessFromName) {
        let both = cred.total.saturating_add(notoriety.total).div_euclid(3);
        parts.push(label(k("Street cred and notoriety"), both.max(0)));
    }
    parts.push(given(Standing::PublicAwareness));
    let mut awareness = score(Standing::PublicAwareness, 0, parts);
    let erased = c.effects.iter().find(|e| e.kind == EffectKind::Erased);
    if let Some(erased) = erased.filter(|_| awareness.total > 1) {
        awareness.parts.push(Part {
            label: erased.source.clone(),
            value: 1 - awareness.total,
        });
        awareness.total = 1;
    }

    let mut out = vec![cred, notoriety, awareness];
    if edition == Edition::SR5 {
        for (what, kind) in [
            (Standing::Astral, EffectKind::AstralReputation),
            (Standing::Wild, EffectKind::WildReputation),
        ] {
            let mut parts = each(kind);
            parts.push(given(what));
            out.push(score(what, 0, parts));
        }
        // Only those who have any to do with spirits.
        out.retain(|s| s.what != Standing::Wild || !s.parts.is_empty());
        out.extend(factions(career));
    }
    out
}

/// SR6 adds up what happened in play, with everyone and with each faction.
fn sixth(career: &Career) -> Vec<Score> {
    let mut out = vec![];
    for (what, least) in [(Standing::Reputation, i32::MIN), (Standing::Heat, 0)] {
        out.push(score(what, least, vec![]));
        for ((of, faction), by) in &career.changes {
            if *of != what {
                continue;
            }
            let own = score(what, least, vec![(k("From play").to_string(), *by)]);
            match faction.is_empty() {
                true => {
                    let all = out.iter_mut().rfind(|s| s.faction.is_empty());
                    if let Some(all) = all {
                        *all = own;
                    }
                }
                false => out.push(Score {
                    faction: faction.clone(),
                    ..own
                }),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::engine::sr6_learning::check;
    use crate::engine::{pools, sheet::tests::base};
    use crate::ledger::accounts;
    use crate::ledger::{events::LedgerEvent, projection::project};
    use crate::model::{
        character::ComputedCharacter,
        contacts::Contact,
        edition::Edition,
        people::{Entry, Standing},
        qualities::Quality,
    };
    use crate::rules::{sr4::SR4Rules, sr5::SR5Rules, sr6::SR6Rules, traits::CharacterRules};
    use serde_json::{Value, json};

    fn play(edition: Edition, bonus: Value, events: &[LedgerEvent]) -> ComputedCharacter {
        let mut c = base(edition);
        c.qualities = vec![Quality {
            name: "Known".to_string(),
            data: Some(json!({"bonus": bonus})),
            ..Default::default()
        }];
        c.contacts = vec![Contact {
            enemy: edition == Edition::SR4,
            ..Default::default()
        }];
        let rules: &dyn CharacterRules = match edition {
            Edition::SR4 => &SR4Rules,
            Edition::SR5 => &SR5Rules,
            Edition::SR6 => &SR6Rules,
        };
        project(&c, events, rules)
    }

    fn total(c: &ComputedCharacter, what: Standing, faction: &str) -> i32 {
        let mut all = c.people.scores.iter();
        let found = all.find(|s| s.what == what && s.faction == faction);
        found.unwrap().total
    }

    fn karma(karma: i32) -> LedgerEvent {
        LedgerEvent::EntryRecorded {
            entry: Entry {
                karma,
                ..Default::default()
            },
        }
    }

    fn by(what: Standing, by: i32, faction: &str) -> LedgerEvent {
        LedgerEvent::ReputationChanged {
            what,
            by,
            faction: faction.to_string(),
            reason: String::new(),
            karma: 0,
            nuyen: 0,
            helper: String::new(),
            spreads: false,
            spent: false,
        }
    }

    /// SR5 p. 368
    #[test]
    fn street_cred_counts_for_the_social_limit_where_it_is_known() {
        let social = |edition, earned| {
            let c = play(edition, json!({}), &[karma(earned)]);
            let limits = pools::of(&c, &[]).limits;
            let limit = limits.into_iter().find(|l| l.name == "Social");
            limit.map(|l| {
                (
                    l.value,
                    l.situational.iter().map(|s| s.value).collect::<Vec<_>>(),
                )
            })
        };
        let (plain, none) = social(Edition::SR5, 9).unwrap();
        assert!(none.is_empty());
        assert_eq!(social(Edition::SR5, 39), Some((plain, vec![3])));
        assert_eq!(social(Edition::SR4, 39), None);
    }

    /// Cutting Aces p. 156-160
    #[test]
    fn sr5_factions_have_their_own_opinion() {
        let gang = |n| by(Standing::Reputation, n, "Mops");
        let of = |events: &[LedgerEvent]| play(Edition::SR5, json!({}), events);
        let steps = |n| {
            let c = of(&[gang(n)]);
            let mut scores = c.people.scores.iter();
            let score = scores.find(|s| s.faction == "Mops").unwrap();
            assert_eq!(score.total, n);
            score.attitude
        };
        let all = [
            99, 25, 24, 20, 19, 15, 14, 10, 9, 1, -1, -9, -10, -15, -20, -24, -25, -99,
        ]
        .map(steps);
        assert_eq!(
            all,
            [4, 4, 3, 3, 2, 2, 1, 1, 0, 0, 0, 0, -1, -2, -3, -3, -4, -4]
        );
        assert!(check(&of(&[]), &by(Standing::Reputation, 1, "")).is_err());
        assert!(check(&play(Edition::SR4, json!({}), &[]), &gang(1)).is_err());

        // It never pays with more than it has, but can lose more.
        let mut pay = gang(-10);
        if let LedgerEvent::ReputationChanged { spent, .. } = &mut pay {
            *spent = true;
        }
        assert!(check(&of(&[gang(9)]), &pay).is_err());
        assert!(check(&of(&[gang(9)]), &gang(-10)).is_ok());
        let rich = of(&[gang(10)]);
        assert!(check(&rich, &pay).is_ok());
        assert_eq!(
            total(&of(&[gang(10), pay]), Standing::Reputation, "Mops"),
            0
        );
        // Others think nothing of it.
        assert_eq!(total(&rich, Standing::StreetCred, ""), 0);
    }

    #[test]
    fn a_quality_keeps_loyalty_down() {
        let contact = |loyalty| Contact {
            id: "cop".to_string(),
            name: "Cop".to_string(),
            loyalty,
            connection: 1,
            ..Default::default()
        };
        let save = |loyalty| LedgerEvent::ContactSaved {
            contact: Box::new(contact(loyalty)),
            karma: 0,
            nuyen: 0,
            reason: String::new(),
        };
        for rules in [
            json!({"effects": {"loyaltyMaximum": 2}}),
            json!({"arts": {"mostLoyalty": 2}}),
        ] {
            let mut c = base(Edition::SR6);
            c.qualities = vec![Quality {
                name: "Cold".to_string(),
                data: Some(rules),
                ..Default::default()
            }];
            let now = project(&c, &[], &SR6Rules);
            assert_eq!(check(&now, &save(2)), Ok(()));
            assert!(check(&now, &save(3)).is_err());
            // One who was closer before can still be described.
            c.contacts = vec![contact(3)];
            let now = project(&c, &[], &SR6Rules);
            assert_eq!(check(&now, &save(3)), Ok(()));
        }
    }

    #[test]
    fn swc_p191_heat_spreads_at_multiples_of_ten() {
        let heard = |spreads: bool, changes: &[(i32, &str)]| {
            let mut events = vec![
                by(Standing::Heat, 9, "Reds"),
                by(Standing::Heat, 9, "Blues"),
                by(Standing::Reputation, 1, "Greens"),
                by(Standing::Heat, 1, ""),
            ];
            for (n, faction) in changes {
                let mut event = by(Standing::Heat, *n, faction);
                if let LedgerEvent::ReputationChanged { spreads: s, .. } = &mut event {
                    *s = spreads;
                }
                events.push(event);
            }
            let c = project(&base(Edition::SR6), &events, &SR6Rules);
            let heat = |f| {
                let mut all = c.people.scores.iter();
                let one = all.find(|s| s.what == Standing::Heat && s.faction == f);
                one.map_or(0, |s| s.total)
            };
            [heat("Reds"), heat("Blues"), heat("Greens"), heat("")]
        };
        // Blues reach 10 by that too, but it goes no further.
        assert_eq!(heard(true, &[(1, "Reds")]), [10, 10, 1, 1]);
        assert_eq!(heard(false, &[(1, "Reds")]), [10, 9, 0, 1]);
        // Down doesn't count, and neither does staying above.
        assert_eq!(heard(true, &[(1, "Reds"), (1, "Reds")]), [11, 10, 1, 1]);
        assert_eq!(heard(true, &[(1, "Reds"), (-1, "Reds")]), [9, 10, 1, 1]);
        // What everyone thinks is no faction.
        assert_eq!(heard(true, &[(9, "")]), [9, 9, 0, 10]);
    }

    #[test]
    fn what_a_change_cost_comes_back_with_it() {
        let paid = |what, by, karma, nuyen, helper: &str| LedgerEvent::ReputationChanged {
            what,
            by,
            faction: String::new(),
            reason: "Favours".to_string(),
            karma,
            nuyen,
            helper: helper.to_string(),
            spreads: false,
            spent: false,
        };
        let mut c = base(Edition::SR6);
        c.contacts = vec![Contact {
            id: "cop".to_string(),
            loyalty: 2,
            ..Default::default()
        }];
        let earned = LedgerEvent::EntryRecorded {
            entry: Entry {
                karma: 1,
                nuyen: 5000,
                ..Default::default()
            },
        };
        let mut events = vec![earned, by(Standing::Heat, 5, "")];
        let play = |events: &[LedgerEvent]| project(&c, events, &SR6Rules);
        let state = |events: &[LedgerEvent]| {
            let c = play(events);
            let heat = total(&c, Standing::Heat, "");
            let karma = c.total_karma_earned - c.total_karma_spent;
            (heat, karma, c.nuyen, c.base.contacts[0].loyalty)
        };
        for (event, after) in [
            (paid(Standing::Heat, -2, 0, 2000, ""), (3, 1, 3000, 2)),
            (paid(Standing::Heat, -2, 0, 0, "cop"), (3, 1, 5000, 1)),
            (paid(Standing::Reputation, 1, 1, 1000, ""), (5, 0, 4000, 2)),
        ] {
            check(&play(&events), &event).unwrap();
            let before = state(&events);
            events.push(event);
            assert_eq!(state(&events), after);
            let last = accounts::last(&events).unwrap();
            events.push(LedgerEvent::Undone {
                position: last.position,
                what: last.what.to_string(),
            });
            assert_eq!(state(&events), before);
        }
        let now = play(&events);
        assert!(check(&now, &paid(Standing::Heat, -2, 0, 9000, "")).is_err());
        assert!(check(&now, &paid(Standing::Heat, -2, 0, 0, "nobody")).is_err());
        assert!(check(&now, &paid(Standing::Reputation, 1, 2, 0, "")).is_err());
    }

    #[test]
    fn sr4_rounds_street_cred_and_counts_enemies() {
        let burned = LedgerEvent::StreetCredBurned { points: 2 };
        let events = [karma(85), by(Standing::Notoriety, 3, "")];
        let c = play(Edition::SR4, json!({"notoriety": "2"}), &events);
        let all = [
            Standing::StreetCred,
            Standing::Notoriety,
            Standing::PublicAwareness,
        ];
        assert_eq!(all.map(|s| total(&c, s, "")), [9, 6, 5]);
        assert!(c.people.can_burn);
        let events = [karma(85), by(Standing::Notoriety, 3, ""), burned];
        let c = play(Edition::SR4, json!({"notoriety": "2"}), &events);
        assert_eq!(all.map(|s| total(&c, s, "")), [7, 5, 4]);
    }

    #[test]
    fn sr5_rounds_down_and_qualities_change_it() {
        let c = play(Edition::SR5, json!({}), &[karma(39)]);
        assert_eq!(total(&c, Standing::StreetCred, ""), 3);
        assert_eq!(total(&c, Standing::PublicAwareness, ""), 0);
        let bonus = json!({"streetcredmultiplier": "10", "publicawareness": "5",
            "erased": "", "astralreputation": "-1", "notoriety": "1"});
        let c = play(
            Edition::SR5,
            bonus,
            &[karma(39), by(Standing::Astral, 3, "")],
        );
        assert_eq!(total(&c, Standing::StreetCred, ""), 1);
        assert_eq!(total(&c, Standing::PublicAwareness, ""), 1);
        assert_eq!(total(&c, Standing::Astral, ""), 2);
        assert_eq!(total(&c, Standing::Notoriety, ""), 1);
        assert!(
            !c.people.can_burn && c.unapplied.is_empty(),
            "{:?}",
            c.unapplied
        );
    }

    #[test]
    fn sr6_has_reputation_and_heat_with_each_faction() {
        let events = [
            by(Standing::Heat, 4, ""),
            by(Standing::Heat, 3, "The Bay"),
            by(Standing::Heat, -9, ""),
            // From nothing again, not from below it.
            by(Standing::Heat, 1, ""),
            by(Standing::Reputation, -2, ""),
        ];
        let c = play(Edition::SR6, json!({}), &events);
        assert_eq!(total(&c, Standing::Heat, ""), 1);
        assert_eq!(total(&c, Standing::Heat, "The Bay"), 3);
        assert_eq!(total(&c, Standing::Reputation, ""), -2);
    }
}
