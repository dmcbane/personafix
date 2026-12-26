//! What the game data has for the SR6 Matrix and for technomancers.

use personafix_core::{
    engine::{
        sr6_gear::data::rules_of,
        sr6_matrix::{
            Facts,
            actions::ActionFacts,
            data::{AutosoftFacts, MatrixEffect, autosoft, effect},
            emerged::{ECHO, SPRITE},
        },
    },
    model::{edition::Edition, items::OwnedItem, magic::ComplexForm},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{DataError, DataResult, choices::Pick, shop};

const SR6: Edition = Edition::SR6;
const FORM: &str = "complexforms/complexforms";
const PROGRAM: &str = "programs/programs";
const AUTOSOFT: &str = "programs/autosofts";

/// Every Matrix action and program. No action at all: the data was made without them.
pub async fn facts(pool: &SqlitePool) -> DataResult<Facts> {
    Ok(Facts {
        actions: actions(pool).await?,
        programs: programs(pool).await?,
        autosofts: autosofts(pool).await?,
    })
}

async fn autosofts(pool: &SqlitePool) -> DataResult<Vec<(String, AutosoftFacts)>> {
    let mut out = vec![];
    for (listing, data) in shop::catalogue(pool, SR6, AUTOSOFT).await? {
        let facts = autosoft(&data, &listing.name).map_err(DataError::Invalid)?;
        out.extend(facts.map(|f| (listing.name, f)));
    }
    Ok(out)
}

async fn programs(pool: &SqlitePool) -> DataResult<Vec<(String, MatrixEffect)>> {
    let mut out = vec![];
    for (listing, data) in shop::catalogue(pool, SR6, PROGRAM).await? {
        let does = effect(&data, &listing.name).map_err(DataError::Invalid)?;
        out.extend(does.map(|e| (listing.name, e)));
    }
    Ok(out)
}

async fn actions(pool: &SqlitePool) -> DataResult<Vec<ActionFacts>> {
    let mut out = vec![];
    for (listing, data) in shop::catalogue(pool, SR6, "matrix/actions").await? {
        let facts = ActionFacts::deserialize(&data["action"]);
        let facts = facts.map_err(|e| DataError::Invalid(format!("{}: {e}", listing.name)))?;
        out.push(ActionFacts {
            page: shop::text(&data, "page").to_string(),
            name: listing.name,
            ..facts
        });
    }
    Ok(out)
}

/// Something to choose, without an id or a choice yet.
#[derive(Debug, Serialize)]
pub struct Choosable<T> {
    pub entry: T,
    /// None: there is nothing to pick for it.
    pub pick: Option<Pick>,
}

/// Everything a technomancer can learn or compile.
#[derive(Debug, Default, Serialize)]
pub struct ResonanceList {
    pub forms: Vec<Choosable<ComplexForm>>,
    pub echoes: Vec<Choosable<OwnedItem>>,
    pub sprites: Vec<OwnedItem>,
}

async fn pick(pool: &SqlitePool, data: &Value, name: &str) -> DataResult<Option<Pick>> {
    let Some(wanted) = rules_of(data, name).map_err(DataError::Invalid)?.pick else {
        return Ok(None);
    };
    let mut options = wanted.options;
    if !wanted.kind.is_empty() {
        let all = shop::catalogue(pool, SR6, &wanted.kind).await?;
        options.extend(all.into_iter().map(|(l, _)| l.name));
    }
    let open = wanted.open;
    Ok(Some(Pick {
        options,
        open,
        parts: vec![],
        ..Default::default()
    }))
}

async fn items(pool: &SqlitePool, kind: &str) -> DataResult<Vec<OwnedItem>> {
    let all = shop::catalogue(pool, SR6, kind).await?.into_iter();
    let item = |(listing, data): (shop::Listing, Value)| OwnedItem {
        kind: kind.to_string(),
        catalog_id: listing.id,
        name: listing.name,
        data,
        ..Default::default()
    };
    Ok(all.map(item).collect())
}

pub async fn resonance(pool: &SqlitePool) -> DataResult<ResonanceList> {
    let mut out = ResonanceList {
        sprites: items(pool, SPRITE).await?,
        ..Default::default()
    };
    for (listing, data) in shop::catalogue(pool, SR6, FORM).await? {
        out.forms.push(Choosable {
            pick: pick(pool, &data, &listing.name).await?,
            entry: ComplexForm::sr6(String::new(), data).map_err(DataError::Invalid)?,
        });
    }
    for entry in items(pool, ECHO).await? {
        // The table of echoes also names what submersion itself does.
        if entry.data.get("most").is_some() {
            out.echoes.push(Choosable {
                pick: pick(pool, &entry.data, &entry.name).await?,
                entry,
            });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    async fn with(action: Value) -> SqlitePool {
        let data = json!({"page": "12", "action": action});
        filled(&[("matrix/actions", "Poke", data)]).await
    }

    async fn filled(entries: &[(&str, &str, Value)]) -> SqlitePool {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        crate::MIGRATOR.run(&pool).await.unwrap();
        for (kind, name, data) in entries {
            let mut data = data.clone();
            data["name"] = json!(name);
            sqlx::query(
                "INSERT INTO catalog (edition, kind, id, name, category, source, page, data_json) \
                 VALUES ('SR6', ?, ?, ?, '', '', '12', ?)",
            )
            .bind(kind)
            .bind(name)
            .bind(name)
            .bind(data.to_string())
            .execute(&pool)
            .await
            .unwrap();
        }
        pool
    }

    #[tokio::test]
    async fn what_a_technomancer_can_choose() {
        let program = json!({"matrix": {"noise": 2, "summary": "quiet"}});
        let pick = json!({"pick": {"kind": "programs/programs", "options": ["Tea"]}});
        let pool = filled(&[
            ("programs/programs", "Hush", program),
            (
                "complexforms/complexforms",
                "Hum",
                json!({"rules": pick, "fadeValue": 2}),
            ),
            ("echoes/echoes", "Ringing", json!({"most": 1})),
            ("echoes/echoes", "A heading", json!({})),
            ("streams/spirits", "Gnat", json!({})),
        ])
        .await;
        let all = resonance(&pool).await.unwrap();
        let form = &all.forms[0];
        assert_eq!((form.entry.name.as_str(), form.entry.rating), ("Hum", 0));
        assert_eq!(form.pick.as_ref().unwrap().options, ["Tea", "Hush"]);
        assert_eq!(all.echoes.len(), 1);
        assert!(all.echoes[0].pick.is_none());
        assert_eq!(all.sprites[0].kind, "streams/spirits");
        let programs = facts(&pool).await.unwrap().programs;
        assert_eq!((programs[0].0.as_str(), programs[0].1.noise), ("Hush", 2));
    }

    #[tokio::test]
    async fn actions_come_from_the_catalogue() {
        let pool = with(json!({"skill": "Poking", "threshold": 2})).await;
        let all = actions(&pool).await.unwrap();
        assert_eq!((all[0].name.as_str(), all[0].page.as_str()), ("Poke", "12"));
        assert_eq!(
            (all[0].skill.as_str(), all[0].threshold),
            ("Poking", Some(2))
        );
        let odd = with(json!({"colour": "red"})).await;
        assert!(actions(&odd).await.is_err());
    }
}
