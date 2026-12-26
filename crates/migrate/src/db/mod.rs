use std::path::Path;

use personafix_data::catalog::CatalogItem;
use sqlx::SqlitePool;

use crate::error::MigrateResult;
use crate::names::Name;
use crate::xml::ParsedGameData;

/// Seed a SQLite database with parsed game data.
/// Runs migrations first, then inserts all data in a transaction.
pub async fn seed(db_path: &Path, datasets: &[ParsedGameData]) -> MigrateResult<()> {
    // Create parent directory if needed
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let db_url = format!("sqlite:{}?mode=rwc", db_path.display());
    let pool = SqlitePool::connect(&db_url).await?;

    personafix_data::MIGRATOR.run(&pool).await?;

    for data in datasets {
        seed_edition(&pool, data).await?;
    }

    pool.close().await;
    Ok(())
}

async fn seed_edition(pool: &SqlitePool, data: &ParsedGameData) -> MigrateResult<()> {
    let edition = &data.edition;

    // Use a transaction for bulk inserts
    let mut tx = pool.begin().await?;

    // Sourcebooks
    for book in &data.books {
        sqlx::query(
            "INSERT OR REPLACE INTO sourcebooks (id, name, abbreviation, edition) VALUES (?, ?, ?, ?)",
        )
        .bind(&book.id)
        .bind(&book.name)
        .bind(&book.abbreviation)
        .bind(edition)
        .execute(&mut *tx)
        .await?;
    }

    // Metatypes
    for m in &data.metatypes {
        sqlx::query(
            "INSERT OR REPLACE INTO metatypes (id, name, edition, body_min, body_max, agility_min, agility_max, reaction_min, reaction_max, strength_min, strength_max, willpower_min, willpower_max, logic_min, logic_max, intuition_min, intuition_max, charisma_min, charisma_max, edge_min, edge_max, source, page) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&m.id)
        .bind(&m.name)
        .bind(edition)
        .bind(m.body_min)
        .bind(m.body_max)
        .bind(m.agility_min)
        .bind(m.agility_max)
        .bind(m.reaction_min)
        .bind(m.reaction_max)
        .bind(m.strength_min)
        .bind(m.strength_max)
        .bind(m.willpower_min)
        .bind(m.willpower_max)
        .bind(m.logic_min)
        .bind(m.logic_max)
        .bind(m.intuition_min)
        .bind(m.intuition_max)
        .bind(m.charisma_min)
        .bind(m.charisma_max)
        .bind(m.edge_min)
        .bind(m.edge_max)
        .bind(&m.source)
        .bind(&m.page)
        .execute(&mut *tx)
        .await?;
    }

    // Skills
    for s in &data.skills {
        sqlx::query(
            "INSERT OR REPLACE INTO skills_data (id, name, linked_attribute, skill_group, edition, source, page) VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&s.id)
        .bind(&s.name)
        .bind(&s.linked_attribute)
        .bind(&s.skill_group)
        .bind(edition)
        .bind(&s.source)
        .bind(&s.page)
        .execute(&mut *tx)
        .await?;
    }

    // Qualities
    for q in &data.qualities {
        sqlx::query(
            "INSERT OR REPLACE INTO qualities (id, name, quality_type, cost, edition, source, page) VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&q.id)
        .bind(&q.name)
        .bind(&q.quality_type)
        .bind(q.cost)
        .bind(edition)
        .bind(&q.source)
        .bind(&q.page)
        .execute(&mut *tx)
        .await?;
    }

    // Weapons
    for w in &data.weapons {
        sqlx::query(
            "INSERT OR REPLACE INTO weapons (id, name, category, damage, ap, mode, recoil_comp, ammo, availability, cost, edition, source, page) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&w.id)
        .bind(&w.name)
        .bind(&w.category)
        .bind(&w.damage)
        .bind(&w.ap)
        .bind(&w.mode)
        .bind(&w.recoil_comp)
        .bind(&w.ammo)
        .bind(&w.availability)
        .bind(&w.cost)
        .bind(edition)
        .bind(&w.source)
        .bind(&w.page)
        .execute(&mut *tx)
        .await?;
    }

    // Armor
    for a in &data.armor {
        sqlx::query(
            "INSERT OR REPLACE INTO armor (id, name, armor_value, availability, cost, edition, source, page) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&a.id)
        .bind(&a.name)
        .bind(&a.armor_value)
        .bind(&a.availability)
        .bind(&a.cost)
        .bind(edition)
        .bind(&a.source)
        .bind(&a.page)
        .execute(&mut *tx)
        .await?;
    }

    // Augmentations
    for aug in &data.augmentations {
        sqlx::query(
            "INSERT OR REPLACE INTO augmentations (id, name, augmentation_type, essence_cost, capacity, availability, cost, edition, source, page) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&aug.id)
        .bind(&aug.name)
        .bind(&aug.augmentation_type)
        .bind(&aug.essence_cost)
        .bind(&aug.capacity)
        .bind(&aug.availability)
        .bind(&aug.cost)
        .bind(edition)
        .bind(&aug.source)
        .bind(&aug.page)
        .execute(&mut *tx)
        .await?;
    }

    // Spells
    for s in &data.spells {
        sqlx::query(
            "INSERT OR REPLACE INTO spells (id, name, category, spell_type, range, damage, duration, drain, edition, source, page) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&s.id)
        .bind(&s.name)
        .bind(&s.category)
        .bind(&s.spell_type)
        .bind(&s.range)
        .bind(&s.damage)
        .bind(&s.duration)
        .bind(&s.drain)
        .bind(edition)
        .bind(&s.source)
        .bind(&s.page)
        .execute(&mut *tx)
        .await?;
    }

    // Adept Powers
    for p in &data.adept_powers {
        // Store cost as decimal string (e.g. "0.25") for human readability
        let cost_str = format!("{:.2}", p.cost as f64 / 100.0);
        sqlx::query(
            "INSERT OR REPLACE INTO adept_powers (id, name, cost, levels, edition, source, page) VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&p.id)
        .bind(&p.name)
        .bind(&cost_str)
        .bind(p.levels as i32)
        .bind(edition)
        .bind(&p.source)
        .bind(&p.page)
        .execute(&mut *tx)
        .await?;
    }

    // Complex Forms
    for f in &data.complex_forms {
        sqlx::query(
            "INSERT OR REPLACE INTO complex_forms (id, name, target, duration, fading, edition, source, page) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&f.id)
        .bind(&f.name)
        .bind(&f.target)
        .bind(&f.duration)
        .bind(&f.fading)
        .bind(edition)
        .bind(&f.source)
        .bind(&f.page)
        .execute(&mut *tx)
        .await?;
    }

    for v in &data.vehicles {
        sqlx::query(
            "INSERT OR REPLACE INTO vehicles (id, name, handling, speed, acceleration, body, armor, pilot, sensor, availability, cost, edition, source, page) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&v.id)
        .bind(&v.name)
        .bind(&v.handling)
        .bind(&v.speed)
        .bind(&v.acceleration)
        .bind(&v.body)
        .bind(&v.armor)
        .bind(&v.pilot)
        .bind(&v.sensor)
        .bind(&v.availability)
        .bind(&v.cost)
        .bind(edition)
        .bind(&v.source)
        .bind(&v.page)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok(())
}

/// Replace one edition's names in a language.
pub async fn seed_names(
    db_path: &Path,
    edition: &str,
    language: &str,
    names: &[Name],
) -> MigrateResult<()> {
    let pool = SqlitePool::connect(&format!("sqlite:{}?mode=rw", db_path.display())).await?;
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM names WHERE edition = ? AND language = ?")
        .bind(edition)
        .bind(language)
        .execute(&mut *tx)
        .await?;
    for name in names {
        sqlx::query(
            "INSERT INTO names (language, edition, kind, english, shown) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(language)
        .bind(edition)
        .bind(&name.kind)
        .bind(&name.english)
        .bind(&name.shown)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    pool.close().await;
    Ok(())
}

/// Replace one edition's catalogue. Items removed upstream disappear here too.
pub async fn seed_catalog(
    db_path: &Path,
    edition: &str,
    items: &[CatalogItem],
) -> MigrateResult<()> {
    let pool = SqlitePool::connect(&format!("sqlite:{}?mode=rw", db_path.display())).await?;
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM catalog WHERE edition = ?")
        .bind(edition)
        .execute(&mut *tx)
        .await?;
    for item in items {
        sqlx::query(
            "INSERT INTO catalog (edition, kind, id, name, category, source, page, data_json) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(edition)
        .bind(&item.kind)
        .bind(&item.id)
        .bind(&item.name)
        .bind(&item.category)
        .bind(&item.source)
        .bind(&item.page)
        .bind(item.data.to_string())
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    pool.close().await;
    Ok(())
}
