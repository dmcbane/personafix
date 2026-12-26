use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::improvements::Improvement;
use super::said::{Arg, IntoArg, Joint, Said, list, name};
use crate::say;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum QualityType {
    #[default]
    Positive,
    Negative,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Quality {
    pub id: String,
    pub name: String,
    pub quality_type: QualityType,
    /// BP cost (SR4) or karma cost (SR5).
    pub cost: i32,
    pub source: String,
    pub page: String,
    pub improvements: Vec<Improvement>,
    /// Quality IDs that are incompatible with this one.
    pub incompatible_with: Vec<String>,
    /// Came with something else, such as the metatype. Costs nothing.
    #[serde(default)]
    pub free: bool,
    /// Paid for, but not counted against the limit on qualities.
    #[serde(default)]
    pub outside_limit: bool,
    /// SR5: a mutation. Those of a changeling are balanced against each other, not paid for.
    #[serde(default)]
    pub metagenic: bool,
    /// SR5: free spells can pay for it, 5 karma each.
    #[serde(default)]
    pub spell_points: bool,
    /// The catalogue entry it came from, which has its effects. None: saved before this was kept.
    #[serde(default)]
    #[ts(type = "Record<string, unknown> | null")]
    pub data: Option<serde_json::Value>,
    /// What the player picked for it, such as an attribute.
    #[serde(default)]
    pub choice: String,
    /// SR6: what its price was for, such as how bad an allergy is.
    #[serde(default)]
    pub option: String,
    /// SR6: 0 if it has no levels. `cost` is for all of them.
    #[serde(default)]
    pub level: u8,
}

impl Quality {
    /// Its name with its level and what was picked for it.
    pub fn label(&self) -> String {
        let level = (self.level > 0).then(|| self.level.to_string());
        let choice = (!self.choice.is_empty()).then(|| self.choice.clone());
        let details: Vec<String> = level.into_iter().chain(choice).collect();
        match details.is_empty() {
            true => self.name.clone(),
            false => format!("{} ({})", self.name, details.join(", ")),
        }
    }

    /// The label, for a sentence that is translated.
    pub fn said(&self) -> Said {
        let own = name("qualities/qualities", &self.name);
        let level = (self.level > 0).then(|| self.level.into_arg());
        let choice = (!self.choice.is_empty()).then(|| name("", &self.choice));
        let details: Vec<Arg> = level.into_iter().chain(choice).collect();
        match details.is_empty() {
            true => say!("{name}", name = own),
            false => say!(
                "{name} ({details})",
                name = own,
                details = list(details, Joint::Comma)
            ),
        }
    }
}

/// How the ids of qualities start that came with something else: then the id of that, and a number.
pub const GRANTED: &str = "granted:";

/// Takes away one quality, and what it brought.
pub fn remove(qualities: &mut Vec<Quality>, id: &str) -> bool {
    // Older files can hold two with one id; only one is meant.
    let Some(at) = qualities.iter().position(|q| q.id == id) else {
        return false;
    };
    qualities.remove(at);
    remove_from(qualities, id);
    true
}

/// Takes away the qualities that came with the thing with this id.
pub fn remove_from(qualities: &mut Vec<Quality>, id: &str) {
    let start = format!("{GRANTED}{id}:");
    while let Some(q) = qualities.iter().find(|q| q.id.starts_with(&start)) {
        let id = q.id.clone();
        remove(qualities, &id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_label_can_be_translated() {
        let mut q = Quality {
            name: "Tall".to_string(),
            ..Default::default()
        };
        assert_eq!(q.said(), q.label());
        q.level = 2;
        assert_eq!(q.said(), "Tall (2)");
        q.choice = "Hats".to_string();
        assert_eq!(q.said(), "Tall (2, Hats)");
        assert_eq!(q.said(), q.label());
        assert_eq!(q.said().args()["name"], name("qualities/qualities", "Tall"));
    }

    #[test]
    fn what_a_quality_brought_goes_with_it() {
        let ids = [
            "a",
            "granted:a:1",
            "granted:granted:a:1:2",
            "granted:ab:1",
            "a",
        ];
        let mut all: Vec<Quality> = ids
            .iter()
            .map(|id| Quality {
                id: id.to_string(),
                ..Default::default()
            })
            .collect();
        assert!(remove(&mut all, "a"));
        let left: Vec<&str> = all.iter().map(|q| q.id.as_str()).collect();
        assert_eq!(left, ["granted:ab:1", "a"]);
        assert!(!remove(&mut all, "b"));
    }
}
