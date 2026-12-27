//! What to suggest for a contact.

use personafix_core::model::{contacts::GroupReach, edition::Edition};
use serde::Serialize;
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{DataError, DataResult, magic, shop};

#[derive(Debug, Clone, Default, Serialize)]
pub struct Suggestions {
    pub known: Vec<Known>,
    pub relations: Vec<String>,
    pub payments: Vec<String>,
    pub hobbies: Vec<String>,
    pub lives: Vec<String>,
    pub ages: Vec<String>,
    pub genders: Vec<String>,
}

/// Somebody to know: a sort of person or, in SR6, also a group with its ratings.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Known {
    pub name: String,
    pub page: String,
    /// 0: up to the player.
    pub connection: u8,
    /// SR6: its type.
    pub relation: String,
    /// SR6: types it can have as well, or a rule for them.
    pub also: String,
    pub reach: Option<GroupReach>,
}

/// What a score does while it is in a range.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Band {
    pub what: String,
    pub from: Option<i64>,
    pub to: Option<i64>,
    pub effect: String,
    pub page: String,
}

/// SR6's reputation and heat. The other editions have no such table.
pub async fn bands(pool: &SqlitePool, edition: Edition) -> DataResult<Vec<Band>> {
    if edition != Edition::SR6 {
        return Ok(vec![]);
    }
    let text = |data: &Value, field: &str| data[field].as_str().unwrap_or_default().to_string();
    let all = shop::catalogue(pool, edition, "people/bands").await?;
    if all.is_empty() {
        return Err(DataError::Invalid(
            "the game data doesn't say what reputation and heat do: read the books again and \
             run `make migrate`"
                .to_string(),
        ));
    }
    let band = |(_, data): (shop::Listing, Value)| Band {
        what: text(&data, "category"),
        from: data["from"].as_i64(),
        to: data["to"].as_i64(),
        effect: text(&data, "effect"),
        page: format!("{} p. {}", text(&data, "source"), text(&data, "page")),
    };
    Ok(all.into_iter().map(band).collect())
}

/// SR4's data has none but what the user added from the book.
pub async fn suggestions(pool: &SqlitePool, edition: Edition) -> DataResult<Suggestions> {
    let names = async |list: &str| {
        let mut all = magic::names(pool, edition, &format!("contacts/{list}")).await?;
        all.dedup();
        DataResult::Ok(all)
    };
    let mut known = vec![];
    match edition {
        Edition::SR4 => {
            let all = shop::catalogue(pool, edition, "contacts/contacts").await?;
            known.extend(all.into_iter().map(|(_, data)| described(&data)));
        }
        Edition::SR5 => {
            let all = names("contacts").await?.into_iter();
            known.extend(all.map(|name| Known {
                name,
                ..Default::default()
            }));
        }
        Edition::SR6 => {
            for kind in ["contacts/contacts", "contacts/groups"] {
                let all = shop::catalogue(pool, edition, kind).await?;
                known.extend(all.into_iter().map(|(_, data)| described(&data)));
            }
        }
    }
    Ok(Suggestions {
        known,
        relations: names("types").await?,
        payments: names("preferredpayments").await?,
        hobbies: names("hobbiesvices").await?,
        lives: names("personallives").await?,
        ages: names("ages").await?,
        genders: names("genders").await?,
    })
}

/// What an entry of its own says about a contact, which SR5 has only names of.
fn described(data: &Value) -> Known {
    let text = |field: &str| data[field].as_str().unwrap_or_default().to_string();
    let number = |field: &str| data[field].as_u64().and_then(|n| u8::try_from(n).ok());
    let also = data["alsoTypes"].as_array().into_iter().flatten();
    let also: Vec<&str> = also.filter_map(Value::as_str).collect();
    let reach = number("membership").map(|members| GroupReach {
        members,
        area: number("scope").unwrap_or(0),
        resources: number("resources").unwrap_or(0),
        magic: number("magic").unwrap_or(0),
        matrix: number("matrix").unwrap_or(0),
    });
    Known {
        name: text("name"),
        page: format!("{} {}", text("source"), text("page")),
        connection: number("connection").unwrap_or(0),
        relation: text("type"),
        also: match also.is_empty() {
            true => text("alsoTypesText"),
            false => also.join(", "),
        },
        reach,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn sr6_says_what_reputation_and_heat_do() {
        let pool = shop::tests::game().await;
        let all = bands(&pool, Edition::SR6).await.unwrap();
        for what in ["Reputation", "Heat"] {
            let of = || all.iter().filter(|b| b.what == what);
            assert!(of().count() > 3);
            assert!(of().all(|b| !b.effect.is_empty() && (b.from.is_some() || b.to.is_some())));
        }
        assert!(bands(&pool, Edition::SR5).await.unwrap().is_empty());
    }

    #[test]
    fn a_group_brings_its_ratings() {
        let group = described(&json!({"name": "Book Club", "source": "X", "page": "1",
            "connection": 3, "type": "Odd", "membership": 1, "scope": 2}));
        assert_eq!(group.reach.unwrap().total(), group.connection);
        let person = described(&json!({"name": "Baker", "source": "X", "page": "1",
            "connection": 2, "type": "Odd", "alsoTypes": ["Even", "Prime"]}));
        assert_eq!((person.reach, person.also.as_str()), (None, "Even, Prime"));
    }
}
