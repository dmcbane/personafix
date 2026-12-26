//! What a new character takes from creation into play.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    critters, sr4_bp,
    sr6_creation::{KARMA_KEPT, NUYEN_KEPT},
    traits::CharacterRules,
};
use crate::model::{character::CharacterDraft, edition::Edition, rule_table::Rule};

/// Nuyen to start with is `kept` plus (the roll plus `bonus`) times `multiplier`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StartingBalance {
    pub karma: i64,
    pub kept: i64,
    /// Six-sided dice to roll.
    pub dice: u32,
    pub bonus: i64,
    pub multiplier: i64,
    /// The lifestyle that decides the dice.
    pub lifestyle: String,
}

pub fn starting_balance(draft: &CharacterDraft, rules: &dyn CharacterRules) -> StartingBalance {
    if critters::is_one(draft) {
        return StartingBalance::default();
    }
    let budget = rules.budget(draft);
    let left = |key: &str| {
        let line = budget.iter().find(|l| l.key == key);
        line.map_or(0, |l| (l.available.unwrap_or(0) - l.spent).max(0))
    };
    let sr4 = match draft.edition {
        Edition::SR4 => true,
        Edition::SR5 => false,
        Edition::SR6 => return sr6_balance(left("karma"), left("resources")),
    };

    // The lifestyle that pays best counts. Without one it's the street.
    let homes = draft.items.iter().filter(|i| i.file() == "lifestyles");
    let whole = |text: &str| text.parse::<i64>().unwrap_or(0);
    let best = homes.max_by_key(|i| whole(i.field("multiplier")));
    let (lifestyle, dice, multiplier) = match best {
        Some(home) => (
            home.name.clone(),
            whole(home.field("dice")),
            whole(home.field("multiplier")),
        ),
        None => ("Street".to_string(), 1, if sr4 { 10 } else { 20 }),
    };
    let most = |rule| i64::from(draft.rules().get(rule));
    match sr4 {
        true => StartingBalance {
            karma: match sr4_bp::method(draft).karma {
                true => left("bp_total").min(most(Rule::KarmaKept)),
                false => 0,
            },
            kept: 0,
            dice: dice as u32,
            bonus: (left("nuyen") / 100).min(3 * dice),
            multiplier,
            lifestyle,
        },
        false => StartingBalance {
            karma: left("karma").min(most(Rule::KarmaKept)),
            kept: left("resources").min(most(Rule::NuyenKept)),
            dice: dice as u32,
            bonus: 0,
            multiplier,
            lifestyle,
        },
    }
}

/// No lifestyle or dice: it keeps what is left, up to a limit.
fn sr6_balance(karma: i64, nuyen: i64) -> StartingBalance {
    StartingBalance {
        karma: karma.min(KARMA_KEPT),
        kept: nuyen.min(NUYEN_KEPT),
        dice: 0,
        bonus: 0,
        multiplier: 0,
        lifestyle: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        build::{BuildMethod, BuildSettings, Purchases},
        items::OwnedItem,
    };
    use crate::rules::{sr4::SR4Rules, sr5::SR5Rules};
    use serde_json::json;

    fn draft(edition: Edition, items: Vec<OwnedItem>) -> CharacterDraft {
        let base = crate::engine::sheet::tests::base(edition);
        let mut json = serde_json::to_value(base).unwrap();
        json["creation_points_spent"] = json!(0);
        json["nuyen_spent"] = json!(0);
        let mut draft: CharacterDraft = serde_json::from_value(json).unwrap();
        draft.items = items;
        draft
    }

    fn home(name: &str, cost: &str, dice: &str, multiplier: &str) -> OwnedItem {
        OwnedItem {
            kind: "lifestyles/lifestyles".to_string(),
            name: name.to_string(),
            data: json!({"cost": cost, "dice": dice, "multiplier": multiplier}),
            ..Default::default()
        }
    }

    #[test]
    fn sr4_money_left_over_only_helps_the_roll() {
        let homes = vec![
            home("Squatter", "500", "2", "20"),
            home("Low", "2000", "3", "50"),
        ];
        let mut draft = draft(Edition::SR4, homes);
        draft.purchases = Purchases {
            nuyen_points: Some(1),
            ..Default::default()
        };
        let start = starting_balance(&draft, &SR4Rules);
        // 2,500 of 5,000 left: 25, but no more than 3 for each die.
        assert_eq!((start.kept, start.bonus), (0, 9));
        assert_eq!((start.dice, start.multiplier), (3, 50));
        assert_eq!((start.lifestyle.as_str(), start.karma), ("Low", 0));
        draft.build = Some(BuildSettings::sr4_karma());
        assert_eq!(starting_balance(&draft, &SR4Rules).karma, 5);
    }

    #[test]
    fn sr5_keeps_some_karma_and_nuyen() {
        let mut draft = draft(Edition::SR5, vec![]);
        draft.purchases = Purchases {
            nuyen_points: Some(5),
            ..Default::default()
        };
        draft.build = Some(BuildSettings {
            method: BuildMethod::Karma,
            points: 800,
            ..BuildSettings::sr4_karma()
        });
        let start = starting_balance(&draft, &SR5Rules);
        assert_eq!((start.kept, start.dice, start.multiplier), (5_000, 1, 20));
        assert_eq!(start.karma, 7);
    }

    #[test]
    fn sr6_rolls_for_nothing_and_loses_what_is_over_the_limit() {
        let some = sr6_balance(3, 400);
        assert_eq!((some.karma, some.kept, some.dice), (3, 400, 0));
        let most = sr6_balance(20, 90_000);
        assert_eq!((most.karma, most.kept, most.multiplier), (5, 5_000, 0));
    }
}
