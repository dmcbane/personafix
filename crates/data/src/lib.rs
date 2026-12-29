pub mod actions;
pub mod ai;
pub mod alter;
pub mod arms;
pub mod book_files;
pub mod book_text;
pub mod build;
pub mod catalog;
pub mod choices;
pub mod critter;
pub mod critters;
pub mod custom;
pub mod drugs;
pub mod editor;
pub mod form_options;
pub mod grants;
pub mod homes;
pub mod house_shop;
pub mod ic;
pub mod layer;
pub mod life_modules;
pub mod magic;
pub mod martial_arts;
pub mod matrix;
pub mod metatypes;
pub mod names;
pub mod opponents;
pub mod packs;
pub mod people;
mod presents;
mod preset_rules;
pub mod propose;
pub mod settings_file;
pub mod shop;
pub mod skills;
pub mod sr6;
pub mod sr6_arts;
pub mod sr6_critters;
pub mod sr6_edge;
pub mod sr6_levels;
pub mod sr6_life;
pub mod sr6_magic;
pub mod sr6_matrix;
pub mod sr6_methods;
pub mod sr6_objects;
pub mod sr6_refresh;
pub mod sr6_shop;
pub mod suites;
pub mod surroundings;
pub mod tactics;
pub mod vehicles;
mod xml;

use personafix_core::model::{
    augmentations::Augmentation, edition::Edition, gear::*, magic::*, qualities::Quality,
    said::Said, skills::Skill,
};
use thiserror::Error;

/// Schema migrations, embedded so installed apps don't need the source tree.
pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

#[derive(Debug, Error)]
pub enum DataError {
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("not found: {entity} with id {id}")]
    NotFound { entity: String, id: String },
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Invalid(String),
    /// The same with its parts, for what a player can meet: `say!("…").into()`.
    #[error("{0}")]
    Refused(Box<Said>),
}

impl From<Said> for DataError {
    fn from(said: Said) -> Self {
        DataError::Refused(Box::new(said))
    }
}

impl DataError {
    /// What is wrong with what was asked for or with the data. Other errors stay errors.
    pub fn problem(self) -> Result<Said, DataError> {
        match self {
            DataError::Invalid(text) => Ok(Said::untranslated(text)),
            DataError::Refused(said) => Ok(*said),
            other => Err(other),
        }
    }

    pub fn is_problem(&self) -> bool {
        matches!(self, DataError::Invalid(_) | DataError::Refused(_))
    }
}

pub type DataResult<T> = Result<T, DataError>;

/// Trait for querying game data. Implemented for SQLite (desktop) and Postgres (web).
#[allow(async_fn_in_trait)]
pub trait GameDataRepository {
    async fn get_metatypes(&self, edition: Edition) -> DataResult<Vec<String>>;
    async fn get_skills(&self, edition: Edition) -> DataResult<Vec<Skill>>;
    async fn get_qualities(&self, edition: Edition) -> DataResult<Vec<Quality>>;
    async fn get_weapons(&self, edition: Edition) -> DataResult<Vec<Weapon>>;
    async fn get_armor(&self, edition: Edition) -> DataResult<Vec<Armor>>;
    async fn get_gear(&self, edition: Edition) -> DataResult<Vec<GearItem>>;
    async fn get_augmentations(&self, edition: Edition) -> DataResult<Vec<Augmentation>>;
    async fn get_spells(&self, edition: Edition) -> DataResult<Vec<Spell>>;
    async fn get_adept_powers(&self, edition: Edition) -> DataResult<Vec<AdeptPower>>;
    async fn get_complex_forms(&self, edition: Edition) -> DataResult<Vec<ComplexForm>>;
    async fn get_vehicles(&self, edition: Edition) -> DataResult<Vec<Vehicle>>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use personafix_core::say;

    /// Git can give them other line endings on Windows. Then they have other checksums, and a
    /// campaign made there can't be opened elsewhere.
    #[test]
    fn migrations_are_the_same_on_every_computer() {
        for one in MIGRATOR.iter() {
            assert!(!one.sql.contains('\r'), "{}", one.version);
        }
    }

    #[test]
    fn what_is_refused_keeps_its_parts_and_other_errors_stay_errors() {
        let refused = DataError::from(say!("{name} has a fixed price", name = "Rope"));
        assert!(refused.is_problem());
        assert_eq!(refused.to_string(), "Rope has a fixed price");
        let said = refused.problem().unwrap();
        assert_eq!(said.template(), "{name} has a fixed price");
        let plain = DataError::Invalid("no such thing".to_string());
        assert_eq!(plain.problem().unwrap(), "no such thing");
        let other = DataError::from(sqlx::Error::RowNotFound);
        assert!(!other.is_problem());
        assert!(matches!(other.problem(), Err(DataError::Database(_))));
    }

    #[tokio::test]
    async fn what_the_game_data_lacks_is_a_problem_with_parts() {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        MIGRATOR.run(&pool).await.unwrap();
        let missing = shop::entry(&pool, Edition::SR5, "gear/gears", "Rope").await;
        let problem = missing.unwrap_err().problem().unwrap();
        assert_eq!(problem, "no SR5 item 'Rope' in gear/gears");
        assert_eq!(problem.args().len(), 3);
    }
}
