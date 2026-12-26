//! The skills there are, from the catalogue.

use std::collections::BTreeMap;

use personafix_core::{
    engine::pools::SkillFacts,
    model::{character::CharacterDraft, edition::Edition, rule_table::Rule, skills::SkillGroup},
};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{DataError, DataResult};

fn specializations(data: &Value) -> Vec<String> {
    match data.pointer("/specs/spec") {
        Some(Value::Array(all)) => {
            let names = all.iter().filter_map(Value::as_str);
            names.map(str::to_string).collect()
        }
        Some(Value::String(one)) => vec![one.clone()],
        _ => vec![],
    }
}

/// Every active skill, then every knowledge skill.
pub async fn facts(pool: &SqlitePool, edition: Edition) -> DataResult<Vec<SkillFacts>> {
    if edition == Edition::SR6 {
        return crate::sr6::skills(pool).await;
    }
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT kind, name, data_json FROM catalog
         WHERE edition = ? AND kind IN ('skills/skills', 'skills/knowledgeskills')
         ORDER BY kind DESC, name",
    )
    .bind(edition.to_string())
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(|(kind, name, json)| {
            let data: Value = serde_json::from_str(&json)
                .map_err(|e| DataError::Invalid(format!("skill {name}: {e}")))?;
            let text = |field: &str| data[field].as_str().unwrap_or_default().to_string();
            let yes = |field: &str| matches!(text(field).as_str(), "Yes" | "True");
            Ok(SkillFacts {
                attribute: text("attribute"),
                category: text("category"),
                group: text("skillgroup"),
                defaults: yes("default"),
                exotic: yes("exotic"),
                knowledge: kind == "skills/knowledgeskills",
                specializations: specializations(&data),
                name,
            })
        })
        .collect()
}

/// Notes what the prices of a draft's skills and groups depend on.
pub async fn complete(pool: &SqlitePool, draft: &mut CharacterDraft) -> DataResult<()> {
    fill_categories(pool, draft.edition, &mut draft.skill_groups).await?;
    if !draft.rules().on(Rule::EqualSkillsAsGroup) {
        return Ok(());
    }
    let mut sizes = BTreeMap::new();
    for fact in facts(pool, draft.edition).await? {
        if !fact.knowledge && !fact.group.is_empty() {
            let size: &mut u8 = sizes.entry(fact.group).or_default();
            *size = size.saturating_add(1);
        }
    }
    draft.purchases.group_sizes = sizes;
    Ok(())
}

/// Notes which categories the skills of each group are of; older characters don't have that.
pub async fn fill_categories(
    pool: &SqlitePool,
    edition: Edition,
    groups: &mut [SkillGroup],
) -> DataResult<()> {
    if groups.iter().all(|g| !g.categories.is_empty()) {
        return Ok(());
    }
    let facts = facts(pool, edition).await?;
    for group in groups.iter_mut().filter(|g| g.categories.is_empty()) {
        let members = facts
            .iter()
            .filter(|f| !f.knowledge && f.group == group.name);
        group.categories = members.map(|f| f.category.clone()).collect();
        group.categories.sort();
        group.categories.dedup();
    }
    Ok(())
}
