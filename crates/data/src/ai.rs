//! Programs that an A.I. can learn.

use personafix_core::{
    engine::{
        ai::{self, PROGRAM},
        requirements::{Facts, check},
    },
    model::{character::CharacterDraft, said::Said},
    say,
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
    pub blocked: Vec<Said>,
}

pub async fn programs(pool: &SqlitePool, draft: &CharacterDraft) -> DataResult<Vec<ProgramOffer>> {
    let facts = Facts::from_draft(draft, draft.essence().essence.as_f64());
    let known = ai::known(draft);
    let all = shop::catalogue(pool, draft.edition, PROGRAM).await?;
    let offers = all.into_iter().map(|(listing, data)| {
        let mut blocked = check(&data, "program", &facts).blocked;
        if known.contains(&listing.name) {
            blocked.push(say!("It knows that already"));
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
