use serde_json::json;
use sqlx::SqlitePool;

use personafix_core::model::{
    attributes::{Metatype, RacialLimits},
    edition::Edition,
};

use super::metatypes::get_racial_limits_for;

pub(super) async fn setup_test_db() -> SqlitePool {
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    personafix_data::MIGRATOR.run(&pool).await.unwrap();
    pool
}

pub(super) async fn setup_game_data_db() -> SqlitePool {
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    personafix_data::MIGRATOR.run(&pool).await.unwrap();

    for (edition, kind, name, category, data) in [
        (
            "SR4",
            "skills/skills",
            "Pistols",
            "Combat",
            json!({"attribute": "AGI", "skillgroup": "Firearms"}),
        ),
        (
            "SR4",
            "skills/skills",
            "Automatics",
            "Combat",
            json!({"attribute": "AGI", "skillgroup": "Firearms"}),
        ),
        (
            "SR4",
            "skills/skills",
            "Perception",
            "Technical",
            json!({"attribute": "INT", "skillgroup": ""}),
        ),
        (
            "SR5",
            "skills/skills",
            "Pistols",
            "Combat",
            json!({"attribute": "AGI", "skillgroup": "Firearms"}),
        ),
        (
            "SR5",
            "skills/skills",
            "Sneaking",
            "Physical",
            json!({"attribute": "AGI", "skillgroup": "Stealth"}),
        ),
        (
            "SR4",
            "qualities/qualities",
            "Ambidextrous",
            "Positive",
            json!({"bp": "5"}),
        ),
        (
            "SR4",
            "qualities/qualities",
            "Toughness",
            "Positive",
            json!({"bp": "10"}),
        ),
        (
            "SR4",
            "qualities/qualities",
            "SINner",
            "Negative",
            json!({"bp": "5"}),
        ),
        (
            "SR5",
            "qualities/qualities",
            "Analytical Mind",
            "Positive",
            json!({"karma": "5"}),
        ),
        (
            "SR5",
            "qualities/qualities",
            "Bad Luck",
            "Negative",
            json!({"karma": "20"}),
        ),
    ] {
        sqlx::query(
            "INSERT INTO catalog (edition, kind, id, name, category, source, page, data_json) \
             VALUES (?, ?, ?, ?, ?, 'SR', '1', ?)",
        )
        .bind(edition)
        .bind(kind)
        .bind(format!("sample {name}"))
        .bind(name)
        .bind(category)
        .bind(data.to_string())
        .execute(&pool)
        .await
        .unwrap();
    }
    pool
}

pub(super) fn dryad() -> RacialLimits {
    let mut limits = get_racial_limits_for(&Edition::SR4, &Metatype::Elf).unwrap();
    limits.metavariant = Some("Dryad".to_string());
    limits.agility = (3, 8);
    limits.cost = 45;
    limits
}

/// Game data in a file, which can be copied. It has one piece of gear.
pub(super) async fn game_file(folder: &std::path::Path) -> SqlitePool {
    let url = format!("sqlite:{}?mode=rwc", folder.join("game.db").display());
    let pool = SqlitePool::connect(&url).await.unwrap();
    personafix_data::MIGRATOR.run(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO catalog (edition, kind, id, name, category, source, page, data_json) \
         VALUES ('SR5', 'gear/gears', 'tent', 'Tent', '', 'SR5', '', '{\"name\": \"Tent\"}')",
    )
    .execute(&pool)
    .await
    .unwrap();
    pool
}
