//! Kinds of IC that a host can run. Chummer lists those of the SR5 core rulebook among the actions; the
//! others are entries of the kind `hosts/ic`, from the user's own books.

use personafix_core::model::{edition::Edition, host::IcKind};
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult,
    catalog::{self, CatalogItem},
    metatypes::field,
};

const OWN: &str = "hosts/ic";
const ACTIONS: &str = "actions/actions";

/// What a target can roll: an attribute of its own, and one of its icon.
fn defense(text: &str) -> bool {
    let icons = ["Attack", "Sleaze", "Data Processing", "Firewall"];
    let own = ["CHA", "INT", "LOG", "WIL"];
    text.split_once(' ')
        .is_some_and(|(mental, icon)| own.contains(&mental) && icons.contains(&icon))
}

fn odd(item: &CatalogItem, what: &str, text: &str) -> DataError {
    DataError::Invalid(format!("{}: {what} is {text:?}", item.name))
}

fn of_action(item: CatalogItem) -> DataResult<IcKind> {
    let test = |key: &str| {
        let found = item.data.get("test").and_then(|t| field(t, key));
        found.unwrap_or_default().to_string()
    };
    let (dice, limit, effect) = (test("dice"), test("limit"), test("bonusstring"));
    let against = dice
        .strip_prefix("2 * {Icon: Rating} v. {Action: ")
        .and_then(|rest| rest.strip_suffix(" Defense}"))
        .filter(|text| defense(text))
        .ok_or_else(|| odd(&item, "its test", &dice))?;
    let limit = limit
        .strip_prefix("{Icon: ")
        .and_then(|rest| rest.strip_suffix('}'))
        .ok_or_else(|| odd(&item, "its limit", &limit))?;
    Ok(IcKind {
        name: item.name.trim_end_matches(" IC").to_string(),
        defense: against.to_string(),
        limit: limit.to_string(),
        effect,
        source: item.source.clone(),
        page: item.page.clone(),
    })
}

fn of_book(item: CatalogItem) -> DataResult<IcKind> {
    let text = |key: &str| field(&item.data, key).unwrap_or_default().to_string();
    let (against, effect) = (text("defense"), text("effect"));
    if against != "none" && !defense(&against) {
        return Err(odd(&item, "its defense", &against));
    }
    if effect.is_empty() {
        return Err(odd(&item, "its effect", &effect));
    }
    Ok(IcKind {
        name: item.name.clone(),
        defense: if against == "none" {
            String::new()
        } else {
            against
        },
        limit: text("limit"),
        effect,
        source: item.source.clone(),
        page: item.page.clone(),
    })
}

/// Empty: the game data has none, as in SR4, where IC is an agent with programs.
pub async fn kinds(pool: &SqlitePool, edition: Edition) -> DataResult<Vec<IcKind>> {
    let mut all = vec![];
    if edition == Edition::SR5 {
        let actions = catalog::everything(pool, edition, ACTIONS).await?;
        for item in actions.into_iter().filter(|a| a.name.ends_with(" IC")) {
            all.push(of_action(item)?);
        }
    }
    for item in catalog::everything(pool, edition, OWN).await? {
        all.push(of_book(item)?);
    }
    all.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(name: &str, data: serde_json::Value) -> CatalogItem {
        CatalogItem {
            kind: OWN.to_string(),
            id: "x".to_string(),
            name: name.to_string(),
            category: String::new(),
            source: "XX".to_string(),
            page: "7".to_string(),
            data,
        }
    }

    #[test]
    fn an_action_says_what_the_target_rolls() {
        let test = json!({ "test": {
            "dice": "2 * {Icon: Rating} v. {Action: CHA Sleaze Defense}",
            "limit": "{Icon: Firewall}",
            "bonusstring": "It honks {Icon: Attack} times.",
        }});
        let found = of_action(item("Goose IC", test)).unwrap();
        assert_eq!(
            (
                found.name.as_str(),
                found.defense.as_str(),
                found.limit.as_str()
            ),
            ("Goose", "CHA Sleaze", "Firewall")
        );
        assert_eq!(found.effect, "It honks {Icon: Attack} times.");
    }

    #[test]
    fn what_cannot_be_read_is_an_error() {
        let dice = |dice: &str| json!({ "test": { "dice": dice, "limit": "{Icon: Attack}" } });
        for odd in [
            json!({}),
            dice("2 * {Icon: Rating}"),
            dice("3 * {Icon: Rating} v. {Action: CHA Sleaze Defense}"),
            dice("2 * {Icon: Rating} v. {Action: Honk Defense}"),
        ] {
            assert!(of_action(item("Goose IC", odd.clone())).is_err(), "{odd}");
        }
        for defense in ["", "CHA", "CHA Feathers"] {
            let odd = json!({ "defense": defense, "effect": "It honks." });
            assert!(of_book(item("Goose", odd)).is_err(), "{defense}");
        }
        assert!(of_book(item("Goose", json!({ "defense": "CHA Sleaze" }))).is_err());
    }

    #[test]
    fn some_ic_attacks_nobody() {
        let quiet = of_book(item(
            "Duck",
            json!({ "defense": "none", "effect": "It looks." }),
        ));
        assert_eq!(quiet.unwrap().defense, "");
    }
}
