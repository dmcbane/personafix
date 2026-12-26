//! Drugs: what the catalogue says beyond their own entry, and SR5's home-made ones.

use personafix_core::engine::drugs::{self, Component, DRUG};
use personafix_core::model::{edition::Edition, items::OwnedItem, said::Said};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult, critter,
    shop::{self, text},
};

const COMPONENT: &str = "drugcomponents/drugcomponents";

/// Its rating says how addictive it is, and can't be changed.
pub(crate) fn is_dose(item: &OwnedItem) -> bool {
    item.kind == DRUG
}

/// What a home-made drug is made of.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Recipe {
    /// Names of components, each with its level from 0.
    pub parts: Vec<(String, usize)>,
    pub grade: String,
}

/// A component to choose from.
#[derive(Debug, Clone, Serialize)]
pub struct ComponentListing {
    pub name: String,
    pub category: String,
    /// What each level does.
    pub levels: Vec<Said>,
    /// How many times it can be used.
    pub most: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Lab {
    pub components: Vec<ComponentListing>,
    pub grades: Vec<String>,
}

/// What drugs are made of. Empty before SR5.
pub async fn lab(pool: &SqlitePool, edition: Edition) -> DataResult<Lab> {
    let mut components = vec![];
    for (listing, data) in shop::catalogue(pool, edition, COMPONENT).await? {
        let whole = Component { data, level: 0 };
        let levels = (0..whole.levels()).map(|level| whole.describe(level));
        components.push(ComponentListing {
            levels: levels.collect(),
            most: whole.most().map_err(DataError::Invalid)?,
            name: listing.name,
            category: listing.category,
        });
    }
    let grades = shop::catalogue(pool, edition, "drugs/grades").await?;
    Ok(Lab {
        components,
        grades: grades.into_iter().map(|(l, _)| l.name).collect(),
    })
}

/// The data of a home-made drug.
pub async fn make(
    pool: &SqlitePool,
    edition: Edition,
    name: &str,
    recipe: &Recipe,
) -> DataResult<Value> {
    let mut parts = vec![];
    for (name, level) in &recipe.parts {
        parts.push(Component {
            data: shop::entry(pool, edition, COMPONENT, name).await?.1,
            level: *level,
        });
    }
    let grade = shop::entry(pool, edition, "drugs/grades", &recipe.grade).await?;
    drugs::combine(name, &parts, &grade.1).map_err(DataError::Invalid)
}

/// Puts the bonuses of the qualities a drug gives with it.
pub async fn complete(pool: &SqlitePool, edition: Edition, data: &mut Value) -> DataResult<()> {
    let powers = critter::of_drug(pool, edition, &data["bonus"]).await?;
    if !powers.is_empty() {
        data["powers"] = powers.into();
    }
    let named = match &data["bonus"]["quality"] {
        Value::Null => return Ok(()),
        Value::Array(all) => all.clone(),
        one => vec![one.clone()],
    };
    let mut brings = vec![];
    for quality in named {
        let name = quality.as_str().unwrap_or_else(|| text(&quality, "$text"));
        let rating: i64 = text(&quality, "@rating").parse().unwrap_or(1);
        let own = shop::entry(pool, edition, "qualities/qualities", name).await?;
        brings.push(json!({"name": name, "rating": rating, "bonus": own.1["bonus"]}));
    }
    data["brings"] = brings.into();
    Ok(())
}

/// Fills in what a character file doesn't say of its drugs. What can't be is noted.
pub async fn complete_all(
    pool: &SqlitePool,
    edition: Edition,
    items: &mut [OwnedItem],
    notes: &mut Vec<String>,
) -> DataResult<()> {
    for item in items.iter_mut().filter(|i| i.kind == DRUG) {
        let parts = match item.data.pointer("/drugcomponents/drugcomponent") {
            Some(Value::Array(all)) => all.clone(),
            Some(one) => vec![one.clone()],
            None => vec![],
        };
        let known = match parts.is_empty() {
            true => shop::entry(pool, edition, DRUG, &item.name)
                .await
                .map(|e| e.1),
            false => {
                let parts: Vec<Component> = (parts.into_iter())
                    .map(|data| Component {
                        level: text(&data, "level").parse().unwrap_or(0),
                        data,
                    })
                    .collect();
                let grade = match item.field("grade") {
                    "" => "Standard",
                    grade => grade,
                };
                let grade = shop::entry(pool, edition, "drugs/grades", grade).await?;
                drugs::combine(&item.name, &parts, &grade.1).map_err(DataError::Invalid)
            }
        };
        match known {
            Ok(data) => item.data = data,
            Err(e) => notes.push(format!("{}: {e}", item.name)),
        }
        complete(pool, edition, &mut item.data).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shop::tests::{ask, game, human, order};
    use personafix_core::model::said::Said;
    use personafix_core::rules::{sr5::SR5Rules, traits::CharacterRules};

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn every_drug_can_be_bought_taken_and_described() {
        let (pool, draft) = (game().await, human(Edition::SR5));
        let mut with_effect = 0;
        for listing in shop::list(&pool, Edition::SR5, DRUG).await.unwrap() {
            let mut order = order(DRUG, &listing.name, 1);
            order.id = listing.id;
            order.quantity = 2.0;
            let offer = ask(&pool, &draft, &order, None).await.unwrap();
            let mut item = offer.item;
            let each: f64 = item.field("cost").parse().unwrap();
            assert_eq!(offer.cost, each * 2.0, "{}", listing.name);
            item.active = true;
            let effects = !item.data["bonus"].is_null();
            let mut base = draft.as_base();
            base.items = vec![item];
            let sheet = personafix_core::engine::sheet::compute(&base, None);
            let known = drugs::of(&SR5Rules.apply_improvements(&base, &[]));
            assert!(
                !known[0].facts.concat().contains('{'),
                "{:?}",
                known[0].facts
            );
            if effects {
                with_effect += 1;
                let powers = |p: &&Said| !p.contains("'critterpowers'");
                let left: Vec<_> = sheet.unapplied.iter().filter(powers).collect();
                assert!(left.is_empty(), "{left:?}");
            } else {
                assert!(
                    sheet.unapplied[0].contains("no effects"),
                    "{}",
                    listing.name
                );
            }
        }
        assert_eq!(with_effect, 50);
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn the_black_market_sells_drugs_for_less() {
        let (pool, mut draft) = (game().await, human(Edition::SR5));
        draft.qualities = vec![personafix_core::model::qualities::Quality {
            choice: "Drugs".to_string(),
            data: Some(json!({"bonus": {"blackmarketdiscount": ""}})),
            ..Default::default()
        }];
        let mut jazz = order(DRUG, "Jazz", 1);
        let offer = ask(&pool, &draft, &jazz, None).await.unwrap();
        assert_eq!(offer.dealers.len(), 1);
        jazz.dealer = offer.dealers[0].clone();
        let offer = ask(&pool, &draft, &jazz, None).await.unwrap();
        assert_eq!(offer.cost, 67.5);
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn drugs_can_be_made() {
        let (pool, draft) = (game().await, human(Edition::SR5));
        let lab = lab(&pool, Edition::SR5).await.unwrap();
        assert_eq!((lab.components.len(), lab.grades.len()), (22, 4));
        let mut mix = order(DRUG, "Night Shift", 1);
        mix.recipe = Some(Recipe {
            parts: vec![
                ("Genius".to_string(), 0),
                ("Brute".to_string(), 1),
                ("Duration Enhancer".to_string(), 0),
            ],
            grade: "Street Cooked".to_string(),
        });
        let offer = ask(&pool, &draft, &mix, None).await.unwrap();
        assert_eq!((offer.cost, offer.availability.as_str()), (72.5, "6R")); // (75+20+50) / 2
        assert_eq!(offer.item.name, "Night Shift");
        assert_eq!(offer.item.field("rating"), "7");
        mix.recipe
            .as_mut()
            .unwrap()
            .parts
            .push(("Genius".to_string(), 0));
        assert!(ask(&pool, &draft, &mix, None).await.is_err());
        // Every level of every component works.
        for c in &lab.components {
            for level in 0..c.levels.len() {
                let mut parts = vec![(c.name.clone(), level)];
                if c.category != "Foundation" {
                    let base = ["Tank", "Genius"].map(|name| {
                        let mut parts = parts.clone();
                        parts.push((name.to_string(), 0));
                        parts
                    });
                    parts = match c.name.as_str() {
                        "Brute" => base[1].clone(),
                        _ => base[0].clone(),
                    };
                }
                let recipe = Recipe {
                    parts,
                    grade: "Standard".to_string(),
                };
                if let Err(e) = make(&pool, Edition::SR5, "x", &recipe).await {
                    assert!(e.to_string().contains("level 3"), "{}: {e}", c.name);
                }
                assert!(!c.levels[level].is_empty(), "{}", c.name);
            }
        }
    }
}
