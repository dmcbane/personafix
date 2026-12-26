pub mod ai;
pub mod alter;
pub mod arms;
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
pub mod layer;
pub mod life_modules;
pub mod magic;
pub mod martial_arts;
pub mod matrix;
pub mod metatypes;
pub mod names;
pub mod packs;
pub mod people;
mod presents;
mod preset_rules;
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
pub mod vehicles;
mod xml;

use personafix_core::model::{
    augmentations::Augmentation, edition::Edition, gear::*, magic::*, qualities::Quality,
    skills::Skill,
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
