//! Mentor spirits: what they give, and what they ask. p. 162-166.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{data::rules, has_powers, powers::Given, tradition::MENTOR};
use crate::model::said::{self, Said};
use crate::model::{
    attributes::Attributes,
    character::CharacterBase,
    items::OwnedItem,
    magic::{AdeptPower, MagicTradition},
};
use crate::{say, say_n};

/// Alternatives of which the player takes one are lists.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Mentor {
    /// Tests for which everybody pays less for Edge Boosts.
    pub edge: Vec<String>,
    /// Knowledge skills everybody gets.
    pub knowledge: i32,
    /// Anything else for everybody.
    pub more: String,
    /// Tests for which magicians pay less for Edge Boosts.
    pub magician: String,
    pub adept: Vec<Vec<Gift>>,
    pub drawback: String,
    /// Willpower and Charisma are rolled against the drawback.
    pub resisted: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Gift {
    pub name: String,
    pub choice: String,
    pub levels: i32,
}

/// One way to have a mentor.
#[derive(Debug, Clone, PartialEq)]
pub struct Way<'a> {
    /// What the player picks. "": there is nothing to pick.
    pub label: String,
    pub edge: Option<&'a String>,
    /// None: the advantage of a magician.
    pub gifts: Option<&'a Vec<Gift>>,
}

/// Both kinds of mystic adept.
pub fn is_mystic(talent: Option<MagicTradition>) -> bool {
    use MagicTradition::*;
    matches!(talent, Some(MysticAdept | AlternateMystic))
}

/// Every way to have it. Mystic adepts choose one side for good.
pub fn ways(mentor: &Mentor, talent: Option<MagicTradition>) -> Vec<Way<'_>> {
    let mystic = is_mystic(talent);
    let edges: Vec<Option<&String>> = match mentor.edge.is_empty() {
        true => vec![None],
        false => mentor.edge.iter().map(Some).collect(),
    };
    let mut sides = vec![];
    if mystic || !has_powers(talent) {
        sides.push(None);
    }
    if has_powers(talent) {
        sides.extend(mentor.adept.iter().map(Some));
    }
    let mut out = vec![];
    for edge in &edges {
        for gifts in &sides {
            let mut label = vec![];
            if edges.len() > 1 {
                label.extend(edge.cloned());
            }
            if mystic {
                let side = if gifts.is_some() { "adept" } else { "magician" };
                label.push(format!("as {side}"));
            }
            if let Some(gifts) = gifts.filter(|_| mentor.adept.len() > 1) {
                let choices: Vec<&str> = gifts.iter().map(|g| g.choice.as_str()).collect();
                label.push(choices.join(" and "));
            }
            out.push(Way {
                label: label.join(", "),
                edge: *edge,
                gifts: *gifts,
            });
        }
    }
    out
}

/// What the book says about it.
pub fn read(data: &Value, name: &str) -> Result<Mentor, Said> {
    let mentor = rules(Some(data), name)?.mentor;
    mentor.ok_or_else(|| {
        say!(
            "{name}: the data doesn't say what this mentor gives",
            name = said::name("mentors/mentors", name)
        )
    })
}

/// Powers given for nothing, with their levels.
pub fn gifts(item: &OwnedItem, talent: Option<MagicTradition>) -> Result<Vec<(Given, i32)>, Said> {
    if item.kind != MENTOR {
        return Ok(vec![]);
    }
    let name = &item.name;
    let mentor = read(&item.data, name)?;
    let ways = ways(&mentor, talent);
    let way = ways.iter().find(|w| w.label == item.choice);
    let way = way.ok_or_else(|| {
        say!(
            "{name}: choose its advantage",
            name = said::name("mentors/mentors", name)
        )
    })?;
    // The shop fills them in.
    let known: BTreeMap<String, Value> = match item.data.get("powers") {
        None => BTreeMap::new(),
        Some(powers) => BTreeMap::deserialize(powers).map_err(|e| {
            say!(
                "{name}: {problem}",
                name = said::name("mentors/mentors", name),
                problem = e.to_string()
            )
        })?,
    };
    let gifts = way.gifts.into_iter().flatten();
    let each = gifts.map(|g| {
        let data = known.get(&g.name);
        let data = data.ok_or_else(|| {
            say!(
                "{name}: {power} isn't known",
                name = said::name("mentors/mentors", name),
                power = said::name("powers/powers", &g.name)
            )
        })?;
        let given = Given {
            name: g.name.clone(),
            choice: g.choice.clone(),
            data: data.clone(),
        };
        Ok((given, g.levels.clamp(1, 50)))
    });
    each.collect()
}

fn own(base: &CharacterBase) -> impl Iterator<Item = &OwnedItem> {
    base.items.iter().filter(|i| i.kind == MENTOR)
}

/// The character has the quality that gives a mentor.
fn has_quality(base: &CharacterBase) -> bool {
    let mut all = base.qualities.iter();
    // What can't be read is reported with the qualities.
    all.any(|q| rules(q.data.as_ref(), &q.name).is_ok_and(|r| r.has_mentor))
}

pub fn problems(base: &CharacterBase) -> Vec<Said> {
    let mut out = vec![];
    if own(base).count() > 1 {
        out.push(say!("Only one mentor spirit can be had"));
    }
    for item in own(base) {
        if !has_quality(base) {
            out.push(say!(
                "{name} takes the quality for mentor spirits",
                name = said::name(&item.kind, &item.name)
            ));
        }
        out.extend(gifts(item, base.magic_tradition).err());
    }
    out
}

/// The quality is there, but nobody was chosen.
pub fn is_missing(base: &CharacterBase) -> bool {
    has_quality(base) && own(base).next().is_none()
}

/// Knowledge skills that come with it.
pub fn knowledge(items: &[OwnedItem]) -> i32 {
    let mentor = items.iter().find(|i| i.kind == MENTOR);
    // What can't be read is among the problems.
    let mentor = mentor.and_then(|i| read(&i.data, &i.name).ok());
    mentor.map_or(0, |m| m.knowledge.clamp(0, 10))
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MentorLine {
    pub name: String,
    pub advantages: Vec<Said>,
    pub drawback: String,
    /// Dice against it.
    pub resist: Option<i32>,
}

pub fn line(base: &CharacterBase, a: &Attributes) -> Option<MentorLine> {
    let item = own(base).next()?;
    // What can't be read is among the problems.
    let mentor = read(&item.data, &item.name).ok()?;
    let ways = ways(&mentor, base.magic_tradition);
    let way = ways.iter().find(|w| w.label == item.choice)?;
    let cheaper = |what: &str| {
        say!(
            "Edge Boosts cost 1 less: {what}",
            what = said::name("", what)
        )
    };
    let mut advantages = vec![];
    advantages.extend(way.edge.map(|e| cheaper(e)));
    if mentor.knowledge > 0 {
        advantages.push(say_n!(
            mentor.knowledge,
            "{n} free Knowledge skill about magic",
            "{n} free Knowledge skills about magic"
        ));
    }
    if !mentor.more.is_empty() {
        // From the game data, which has no translations.
        advantages.push(Said::untranslated(mentor.more.clone()));
    }
    match way.gifts {
        None => advantages.push(cheaper(&mentor.magician)),
        Some(gifts) => advantages.extend(gifts.iter().map(|g| {
            let power = AdeptPower {
                name: g.name.clone(),
                choice: g.choice.clone(),
                ..Default::default()
            };
            match g.levels {
                0 => say!("{power} for free", power = power.said()),
                level => say!("{power} {level} for free", power = power.said(), level),
            }
        })),
    }
    let dice = i32::from(a.willpower) + i32::from(a.charisma);
    Some(MentorLine {
        name: item.name.clone(),
        advantages,
        resist: mentor.resisted.then_some(dice),
        drawback: mentor.drawback,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::{grades::tests::initiate, powers};
    use super::*;
    use crate::model::qualities::Quality;
    use MagicTradition::*;
    use serde_json::json;

    pub(crate) fn walrus(choice: &str) -> OwnedItem {
        let give = |choice: &str| json!([{"name": "Hop", "choice": choice, "levels": 2}]);
        OwnedItem {
            kind: MENTOR.to_string(),
            name: "Walrus".to_string(),
            choice: choice.to_string(),
            data: json!({
                "powers": {"Hop": {"points": "0.5", "levels": "True"}},
                "magic": {"mentor": {
                    "edge": ["Dive", "Nap"], "magician": "Fish spells", "knowledge": 1,
                    "adept": [give("Ice"), give("Snow")], "drawback": "Lazy", "resisted": true,
                }},
            }),
            ..Default::default()
        }
    }

    fn labels(talent: MagicTradition) -> Vec<String> {
        let mentor = read(&walrus("").data, "Walrus").unwrap();
        let ways = ways(&mentor, Some(talent));
        ways.into_iter().map(|w| w.label).collect()
    }

    #[test]
    fn what_there_is_to_choose_depends_on_the_talent() {
        assert_eq!(labels(Magician), ["Dive", "Nap"]);
        assert_eq!(labels(Adept)[..2], ["Dive, Ice", "Dive, Snow"]);
        let mystic = labels(MysticAdept);
        assert_eq!(mystic.len(), 6);
        assert_eq!(mystic[..2], ["Dive, as magician", "Dive, as adept, Ice"]);
    }

    #[test]
    fn an_adept_gets_powers_from_it() {
        let mut c = initiate(3, 0);
        c.items = vec![walrus("Nap")];
        assert_eq!(
            problems(&c),
            ["Walrus takes the quality for mentor spirits"]
        );
        c.qualities = vec![Quality {
            data: Some(json!({"magic": {"hasMentor": true}})),
            ..Default::default()
        }];
        assert!(problems(&c).is_empty() && !is_missing(&c));
        assert!(powers::as_items(&c).is_empty());
        assert_eq!(knowledge(&c.items), 1);
        let line = line(&c, &c.attributes).unwrap();
        assert_eq!(line.advantages.len(), 3);
        assert_eq!(line.advantages[2], "Edge Boosts cost 1 less: Fish spells");
        assert!(line.resist.is_some());

        c.magic_tradition = Some(Adept);
        assert_eq!(problems(&c), ["Walrus: choose its advantage"]);
        c.items = vec![walrus("Nap, Snow")];
        assert!(problems(&c).is_empty());
        let hop = &powers::as_items(&c)[0];
        assert_eq!((hop.name.as_str(), hop.rating), ("Hop (Snow)", 2));
        assert_eq!(powers::points(&c).used, 0);
        c.items.clear();
        assert!(is_missing(&c));
    }
}
