//! What the books say about who may have a quality, and about quality paths and the Infected:
//! `arts` in the data of a quality. What isn't known here is an error.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use super::brought::{BroughtContact, BroughtKnowledge};
use super::infected::Infection;
use crate::model::qualities::Quality;
use crate::model::rule_table::Rule;
use crate::model::said::Said;
use crate::say;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct QualityRules {
    // -- Who may have it --
    /// Hundredths.
    pub essence_at_most: Option<i32>,
    pub needs: Vec<Need>,
    /// Ids of the qualities that don't go with it. One of the two has to say so.
    pub forbids: Vec<String>,
    /// Kinds, categories or ids of augmentations that don't go with it.
    pub forbids_ware: Vec<String>,
    /// Ids of those that do all the same.
    pub allows_ware: Vec<String>,
    /// The only grade of augmentations that goes with it.
    pub only_grade: String,
    /// The book rules out cyberware that changes the same part of the body.
    pub minds_cyberware: bool,
    pub creation_only: bool,
    pub play_only: bool,
    /// Only at tables that use this optional rule.
    pub house_rule: Option<Rule>,
    /// Only for those who work magic. Adepts alone don't.
    pub magic_users: bool,
    /// Not for those with Magic or Resonance.
    pub mundane: bool,
    /// It takes a specialization or an expertise.
    pub specialized: bool,
    pub minor_actions: i32,
    pub most_loyalty: Option<u8>,
    /// What some choices take: "magic" or "resonance".
    pub choice_needs: BTreeMap<String, String>,
    /// The chosen attribute can't get a lower maximum than this.
    pub least_maximum: i32,
    /// Metatypes that it was written for.
    pub suits: Vec<String>,
    // -- What it costs --
    /// It pays its karma later, on its path.
    pub pays_later: bool,
    /// Karma to be rid of it in play, instead of twice its price.
    pub buy_off: Option<i32>,
    /// Play doesn't double its price.
    pub not_doubled: bool,
    // -- What it does --
    /// Like the effects of an item.
    pub effects: Option<Value>,
    /// The same, for each thing that can be chosen for it.
    pub option_effects: BTreeMap<String, Value>,
    /// Id of the quality whose choice is the weapon it works with.
    pub weapon_of: String,
    /// Natural weapons, like entries of weapons.
    pub weapons: Vec<Value>,
    /// Reminders for play.
    pub notes: Vec<String>,
    /// More points for the contacts of a new character.
    pub contact_points: i32,
    /// A contact who comes with it.
    pub contact: Option<BroughtContact>,
    /// It raises the Connection of the contact it was taken for, by the price that was paid.
    pub raises_connection: BTreeMap<String, u8>,
    pub knowledge: Vec<BroughtKnowledge>,
    /// Levels it adds to attributes for good, or takes.
    pub attributes: BTreeMap<String, i32>,
    /// Added to each month of any lifestyle.
    pub monthly: i32,
    pub infection: Option<Infection>,
    /// One of the powers that the Infected can choose.
    pub infected_power: bool,
    /// Of a collective of changelings: the parts that the player picks.
    pub parts: Vec<PartPick>,
    /// What has to be named for it, if its name doesn't say so. "": nothing.
    pub asks: String,
    /// Empty: anything.
    pub answers: Vec<String>,
}

/// Another quality that has to be there.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Need {
    pub id: String,
    pub name: String,
    /// The lowest that will do. 0: any.
    #[serde(default)]
    pub level: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct PartPick {
    /// The name of the part in the book's table.
    pub part: String,
    /// Ids of the qualities it can be.
    pub options: Vec<String>,
}

pub fn rules(q: &Quality) -> Result<QualityRules, Said> {
    match q.data.as_ref().and_then(|d| d.get("arts")) {
        None => Ok(QualityRules::default()),
        Some(rules) => QualityRules::deserialize(rules).map_err(|e| {
            say!(
                "{name}: its rules can't be read: {problem}",
                name = q.said(),
                problem = e.to_string()
            )
        }),
    }
}

/// The id of its entry in the game data. The quality's own id can have more in it.
pub fn entry(q: &Quality) -> &str {
    let id = q.data.as_ref().and_then(|d| d["id"].as_str());
    id.unwrap_or(&q.id)
}

/// The entry says this of itself.
pub fn is(q: &Quality, field: &str) -> bool {
    q.data.as_ref().is_some_and(|d| d[field] == true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rules_that_are_not_known_are_errors() {
        let mut q = Quality {
            name: "Glow".to_string(),
            id: "granted:x:1".to_string(),
            ..Default::default()
        };
        assert_eq!(rules(&q), Ok(QualityRules::default()));
        assert_eq!(entry(&q), "granted:x:1");
        q.data = Some(json!({"id": "glow", "arts": {"sparkle": 1}}));
        assert!(rules(&q).unwrap_err().starts_with("Glow"));
        assert_eq!(entry(&q), "glow");
    }
}
