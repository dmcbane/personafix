//! The options an SR4 complex form can have.

use personafix_core::model::{edition::Edition, magic::FormOption};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{DataError, DataResult, catalog};

/// Those for a category of forms that the books in use have, by name.
pub async fn list(pool: &SqlitePool, category: &str) -> DataResult<Vec<FormOption>> {
    let mut out = vec![];
    for item in catalog::listed(pool, Edition::SR4, "programs/options").await? {
        let types = &item.data["programtypes"]["programtype"];
        let one = std::slice::from_ref(types);
        let mut types = types.as_array().map_or(one, Vec::as_slice).iter();
        let named = |t: &Value| t.as_str().or(t["$text"].as_str()) == Some(category);
        if !types.any(named) {
            continue;
        }
        let most = match item.data["maxrating"].as_str().unwrap_or_default() {
            "" => 0,
            text => text.parse().map_err(|_| {
                DataError::Invalid(format!("{}: the highest rating is '{text}'", item.name))
            })?,
        };
        out.push(FormOption {
            rating: most.min(1),
            most,
            name: item.name,
            source: item.source,
            page: item.page,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn options_are_those_of_the_category() {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        crate::MIGRATOR.run(&pool).await.unwrap();
        let tagged = json!({"$text": "Hacking", "@tags": "Combat"});
        for (name, data) in [
            (
                "Sharp",
                json!({"maxrating": "3", "programtypes": {"programtype": tagged}}),
            ),
            (
                "Late",
                json!({"maxrating": "", "programtypes": {"programtype": ["Simsense", "Hacking"]}}),
            ),
            (
                "Other",
                json!({"maxrating": "0", "programtypes": {"programtype": "Simsense"}}),
            ),
        ] {
            sqlx::query(
                "INSERT INTO catalog (edition, kind, id, name, category, source, page, data_json) \
                 VALUES ('SR4', 'programs/options', ?, ?, '', 'UN', '1', ?)",
            )
            .bind(name)
            .bind(name)
            .bind(data.to_string())
            .execute(&pool)
            .await
            .unwrap();
        }
        let found = list(&pool, "Hacking").await.unwrap();
        let found: Vec<_> = found.iter().map(|o| (&*o.name, o.rating, o.most)).collect();
        assert_eq!(found, [("Late", 0, 0), ("Sharp", 1, 3)]);
    }
}
