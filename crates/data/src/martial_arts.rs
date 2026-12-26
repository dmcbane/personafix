//! The martial arts there are, as items ready to be learned.

use personafix_core::model::{edition::Edition, items::OwnedItem};
use personafix_core::rules::martial_arts::{ART, MANEUVER, TECHNIQUE};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult,
    catalog::everything,
    shop::{catalogue, text},
};

/// The items have no ids; whoever learns one gives it an id.
#[derive(Debug, Clone, Serialize)]
pub struct MartialArts {
    pub arts: Vec<Art>,
    /// SR4 only.
    pub maneuvers: Vec<OwnedItem>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Art {
    pub item: OwnedItem,
    /// Its techniques, or its advantages in SR4.
    pub options: Vec<OwnedItem>,
}

fn item(kind: &str, data: Value) -> OwnedItem {
    let name = text(&data, "name").to_string();
    OwnedItem {
        kind: kind.to_string(),
        catalog_id: match text(&data, "id") {
            "" => name.clone(),
            id => id.to_string(),
        },
        name,
        data,
        ..Default::default()
    }
}

fn each(v: Option<&Value>) -> Vec<&Value> {
    match v {
        None => vec![],
        Some(Value::Array(all)) => all.iter().collect(),
        Some(one) => vec![one],
    }
}

pub async fn list(pool: &SqlitePool, edition: Edition) -> DataResult<MartialArts> {
    let of_kind = async |kind: &str| -> DataResult<Vec<OwnedItem>> {
        let all = catalogue(pool, edition, kind).await?;
        Ok(all.into_iter().map(|(_, data)| item(kind, data)).collect())
    };
    let techniques = of_kind(TECHNIQUE).await?;
    let known = everything(pool, edition, TECHNIQUE).await?;
    let mut arts = vec![];
    for mut art in of_kind(ART).await? {
        let options = if edition == Edition::SR4 {
            art.rating = 1;
            let all = each(art.data.pointer("/advantages/advantage")).into_iter();
            all.map(|a| item(TECHNIQUE, a.clone())).collect()
        } else if art.data.get("alltechniques").is_some() {
            techniques.clone()
        } else {
            let names = each(art.data.pointer("/techniques/technique")).into_iter();
            let find = |t: &Value| {
                let name = text(t, "name");
                let found = techniques.iter().find(|k| k.name == name).cloned();
                if found.is_none() && !known.iter().any(|k| k.name == name) {
                    let problem = format!("{}: there is no technique '{name}'", art.name);
                    return Err(DataError::Invalid(problem));
                }
                Ok(found)
            };
            // Without those of books that aren't in use.
            let found = names.map(find).collect::<DataResult<Vec<_>>>()?;
            found.into_iter().flatten().collect()
        };
        arts.push(Art { item: art, options });
    }
    Ok(MartialArts {
        arts,
        maneuvers: of_kind(MANEUVER).await?,
    })
}

/// Gives arts read from a file what the game data says about them, such as their bonuses. Says
/// which aren't in it.
pub async fn complete(
    pool: &SqlitePool,
    edition: Edition,
    items: &mut [OwnedItem],
) -> DataResult<Vec<String>> {
    if !items.iter().any(|i| i.file() == "martialarts") {
        return Ok(vec![]);
    }
    let known = list(pool, edition).await?;
    let mut missing = vec![];
    let mut fill = |item: &mut OwnedItem, entry: Option<&OwnedItem>| {
        let Some(entry) = entry else {
            missing.push(format!(
                "{}: not in the game data, so any bonus is missing",
                item.name
            ));
            return;
        };
        // What it cost, and whether a quality gave it, is as the file says.
        let paid = json!({ "cost": item.field("cost"), "isquality": item.field("isquality") });
        item.catalog_id.clone_from(&entry.catalog_id);
        item.data = entry.data.clone();
        for (field, value) in paid.as_object().into_iter().flatten() {
            if value != "" {
                item.data[field] = value.clone();
            }
        }
    };
    for item in items.iter_mut() {
        match item.kind.as_str() {
            MANEUVER => {
                let entry = known.maneuvers.iter().find(|m| m.name == item.name);
                fill(item, entry);
            }
            ART => {
                let entry = known.arts.iter().find(|a| a.item.name == item.name);
                for child in item.children.iter_mut().filter(|c| c.kind == TECHNIQUE) {
                    let options = entry.map_or(&[][..], |a| &a.options);
                    fill(child, options.iter().find(|o| o.name == child.name));
                }
                fill(item, entry.map(|a| &a.item));
            }
            _ => {}
        }
    }
    Ok(missing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shop::tests::game;

    fn art<'a>(all: &'a MartialArts, name: &str) -> &'a Art {
        all.arts.iter().find(|a| a.item.name == name).unwrap()
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn every_art_lists_what_it_teaches() {
        let pool = game().await;
        for (edition, arts, maneuvers) in [(Edition::SR4, 43, 22), (Edition::SR5, 53, 0)] {
            let all = list(&pool, edition).await.unwrap();
            assert_eq!((all.arts.len(), all.maneuvers.len()), (arts, maneuvers));
            let empty: Vec<&str> = all
                .arts
                .iter()
                .filter(|a| a.options.is_empty())
                .map(|a| a.item.name.as_str())
                .collect();
            assert!(empty.is_empty(), "{edition}: {empty:?}");
        }
        let sr4 = list(&pool, Edition::SR4).await.unwrap();
        let ninjutsu = art(&sr4, "Ninjutsu").options.iter();
        assert_eq!(ninjutsu.filter(|o| o.data["bonus"].is_object()).count(), 1);
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn arts_from_a_file_get_their_bonuses() {
        let read = |kind: &str, name: &str, data| OwnedItem {
            kind: kind.to_string(),
            name: name.to_string(),
            data,
            ..Default::default()
        };
        let mut mine = read(ART, "Ninjutsu", json!({"cost": "3"}));
        let advantages = ["+1 die on Infiltration Tests", "Nonsense"];
        mine.children = advantages.map(|a| read(TECHNIQUE, a, json!({}))).to_vec();
        let mut items = [mine];
        let missing = complete(&game().await, Edition::SR4, &mut items).await;
        assert_eq!(missing.unwrap().len(), 1);
        assert!(items[0].children[0].data["bonus"].is_object());
        assert_eq!(items[0].field("cost"), "3");
    }
}
