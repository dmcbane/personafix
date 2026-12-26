//! Programs that an A.I. can learn.

use personafix_core::{
    engine::{
        ai::{self, PROGRAM},
        requirements::{Facts, check},
    },
    model::character::CharacterDraft,
};
use serde::Serialize;
use sqlx::SqlitePool;

use crate::{DataResult, shop};

#[derive(Debug, Clone, Serialize)]
pub struct ProgramOffer {
    pub name: String,
    pub category: String,
    pub karma: i32,
    /// Why it can't be learned.
    pub blocked: Vec<String>,
}

pub async fn programs(pool: &SqlitePool, draft: &CharacterDraft) -> DataResult<Vec<ProgramOffer>> {
    let facts = Facts::from_draft(draft, draft.essence().essence.as_f64());
    let known = ai::known(draft);
    let all = shop::catalogue(pool, draft.edition, PROGRAM).await?;
    let offers = all.into_iter().map(|(listing, data)| {
        let blocked = check(&data, "program", &facts).blocked;
        let mut blocked: Vec<_> = blocked.into_iter().map(String::from).collect();
        if known.contains(&listing.name) {
            blocked.push("It knows that already".to_string());
        }
        ProgramOffer {
            karma: ai::karma(&listing.category, draft.rules()),
            name: listing.name,
            category: listing.category,
            blocked,
        }
    });
    Ok(offers.collect())
}
