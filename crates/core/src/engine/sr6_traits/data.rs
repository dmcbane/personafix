//! An entry's `play`: what it does in play that is up to the situation.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::engine::expr;
use crate::model::items::OwnedItem;
use crate::model::said::{self, Said};
use crate::say;

/// When a line or a state counts. Empty: always.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Play {
    pub lines: Vec<Line>,
    pub states: Vec<State>,
}

/// Something to remember with some tests.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Line {
    /// Skills, attributes, other tests, or places such as "Edge". "choice": what was picked.
    pub at: Vec<String>,
    /// Edge the character gets then.
    pub edge: i32,
    /// No Edge can be gained or spent then.
    pub no_edge: bool,
    /// More or fewer dice then, for each level.
    pub dice: i32,
    pub per_level: bool,
    /// For each die of Initiative.
    pub per_initiative_die: bool,
    /// One of the dice of an attack is a wild die (core rulebook p. 48).
    pub wild: bool,
    /// The dice always count, not only then.
    pub always: bool,
    /// In braces: "choice", "option", or a formula with "Rating", or "NuyenKarma" for the karma that was
    /// turned into nuyen.
    pub text: String,
    /// Only at these levels.
    pub levels: Vec<i32>,
    /// Only for this kind of it, such as how bad an allergy is.
    pub option: String,
}

/// A state that lasts, such as being ill. The player says when it starts and ends.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct State {
    pub label: String,
    /// Dice more or fewer, for all tests or those with these attributes, by code.
    pub dice: i32,
    pub only: Vec<String>,
    /// Tests that it isn't for.
    pub except: Vec<String>,
    pub per_level: bool,
    /// Added for each step after the first.
    pub step: i32,
    /// How many steps there are.
    pub most: u32,
    /// What each step adds to attributes, by code.
    pub attributes: BTreeMap<String, i32>,
    pub no_edge: bool,
    pub text: String,
    pub levels: Vec<i32>,
    pub option: String,
}

fn fits(item: &OwnedItem, levels: &[i32], option: &str) -> bool {
    // Either can say more than one thing: "Dust, bad".
    let own = item.data["option"].as_str().unwrap_or_default().split(',');
    let mut own = own.chain(item.choice.split(',')).map(str::trim);
    (levels.is_empty() || levels.contains(&item.rating))
        && (option.is_empty() || own.any(|o| o.eq_ignore_ascii_case(option)))
}

/// Some of what it says is for one kind only, and nothing tells which kind this is. Characters saved
/// by an earlier version can have such qualities.
pub fn kind_missing(item: &OwnedItem) -> bool {
    // What can't be read is reported where it is used.
    let play = Play::deserialize(&item.data["play"]).unwrap_or_default();
    let lines = play.lines.iter().map(|l| &l.option);
    let mut kinds = lines.chain(play.states.iter().map(|s| &s.option));
    let own = item.data["option"].as_str().unwrap_or_default();
    own.is_empty() && kinds.any(|k| !k.is_empty() && !fits(item, &[], k))
}

/// What an entry says for this character. Its numbers are for the level it has.
pub fn play(item: &OwnedItem) -> Result<Play, Said> {
    let Some(play) = item.data.get("play") else {
        return Ok(Play::default());
    };
    let mut play = Play::deserialize(play).map_err(|e| {
        say!(
            "{name}: what it does in play can't be read: {problem}",
            name = said::name(&item.kind, &item.name),
            problem = e.to_string()
        )
    })?;
    play.lines.retain(|l| fits(item, &l.levels, &l.option));
    play.states.retain(|s| fits(item, &s.levels, &s.option));
    let times = |each| if each { item.rating.clamp(0, 100) } else { 1 };
    for line in &mut play.lines {
        line.dice = line.dice.saturating_mul(times(line.per_level));
        line.text = filled(item, &line.text)?;
    }
    for state in &mut play.states {
        state.dice = state.dice.saturating_mul(times(state.per_level));
        state.most = state.most.clamp(1, 100);
        state.text = filled(item, &state.text)?;
        state.label = filled(item, &state.label)?;
    }
    Ok(play)
}

fn filled(item: &OwnedItem, text: &str) -> Result<String, Said> {
    let mut out = String::new();
    let mut parts = text.split('{');
    out.push_str(parts.next().unwrap_or_default());
    for part in parts {
        let wrong = || {
            say!(
                "{name}: '{text}' has braces that don't match",
                name = said::name(&item.kind, &item.name),
                text
            )
        };
        let (inside, after) = part.split_once('}').ok_or_else(wrong)?;
        if let "choice" | "option" = inside {
            let choice = match inside {
                "choice" => item.choice.as_str(),
                _ => item.data["option"].as_str().unwrap_or_default(),
            };
            out.push_str(if choice.is_empty() {
                "what was picked"
            } else {
                choice
            });
        } else {
            let rating = f64::from(item.rating);
            let karma = item.data["nuyenKarma"].as_f64().unwrap_or_default();
            let value = expr::evaluate(inside, &[("Rating", rating), ("NuyenKarma", karma)]);
            let value = value.map_err(|e| {
                say!(
                    "{name}: {problem}",
                    name = said::name(&item.kind, &item.name),
                    problem = e.to_string()
                )
            })?;
            out.push_str(&value.to_string());
        }
        out.push_str(after);
    }
    Ok(out)
}
