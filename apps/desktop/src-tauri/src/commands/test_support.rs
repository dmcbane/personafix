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

    // Seed sample skills
    for (id, name, attr, group, edition) in [
        ("s1", "Pistols", "AGI", Some("Firearms"), "SR4"),
        ("s2", "Automatics", "AGI", Some("Firearms"), "SR4"),
        ("s3", "Perception", "INT", None, "SR4"),
        ("s4", "Pistols", "AGI", Some("Firearms"), "SR5"),
        ("s5", "Sneaking", "AGI", Some("Stealth"), "SR5"),
    ] {
        sqlx::query(
            "INSERT INTO skills_data (id, name, linked_attribute, skill_group, edition, source, page) VALUES (?, ?, ?, ?, ?, 'SR', '1')"
        )
        .bind(id).bind(name).bind(attr).bind(group).bind(edition)
        .execute(&pool).await.unwrap();
    }

    // Seed sample qualities
    for (id, name, qtype, cost, edition) in [
        ("q1", "Ambidextrous", "Positive", 5, "SR4"),
        ("q2", "Toughness", "Positive", 10, "SR4"),
        ("q3", "SINner", "Negative", 5, "SR4"),
        ("q4", "Analytical Mind", "Positive", 5, "SR5"),
        ("q5", "Bad Luck", "Negative", 20, "SR5"),
    ] {
        sqlx::query(
            "INSERT INTO qualities (id, name, quality_type, cost, edition, source, page) VALUES (?, ?, ?, ?, ?, 'SR', '1')"
        )
        .bind(id).bind(name).bind(qtype).bind(cost).bind(edition)
        .execute(&pool).await.unwrap();
    }

    // Seed sample weapons
    sqlx::query(
        "INSERT INTO weapons (id, name, category, damage, ap, mode, recoil_comp, ammo, availability, cost, edition, source, page) \
         VALUES ('w1', 'Ares Predator V', 'Heavy Pistols', '8P', '-1', 'SA', '0', '15(c)', '5R', '725', 'SR5', 'SR5', '425')"
    ).execute(&pool).await.unwrap();

    // Seed sample augmentation
    sqlx::query(
        "INSERT INTO augmentations (id, name, augmentation_type, essence_cost, capacity, availability, cost, edition, source, page) \
         VALUES ('a1', 'Wired Reflexes 1', 'Cyberware', '2', '[0]', '8R', '39000', 'SR4', 'SR4', '340')"
    ).execute(&pool).await.unwrap();

    pool
}

pub(super) fn dryad() -> RacialLimits {
    let mut limits = get_racial_limits_for(&Edition::SR4, &Metatype::Elf).unwrap();
    limits.metavariant = Some("Dryad".to_string());
    limits.agility = (3, 8);
    limits.cost = 45;
    limits
}
