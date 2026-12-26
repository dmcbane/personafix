//! The settings files of both Chummers, for characters that were made with them. A saved character
//! only names its file.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use personafix_core::model::{
    build::BuildSettings,
    character::CharacterBase,
    edition::Edition,
    house_rules::HouseRules,
    rule_table::{Rule, Rules},
    said::{Joint, Said, list},
};
use personafix_core::say;
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult, build,
    catalog::xml_to_json,
    custom::folder::{BIGGEST_FILE, decode, read_limited},
    preset_rules,
};

/// A table's settings in our terms.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub edition: Edition,
    pub house: HouseRules,
    /// How characters are made there. None: the file doesn't say all of it.
    pub build: Option<BuildSettings>,
    /// What isn't taken over, worded for display.
    pub left_out: Vec<Said>,
}

/// The file itself, or the one with this name in a folder or in the folder "settings" inside it.
pub fn locate(path: &Path, name: &str) -> DataResult<PathBuf> {
    if !path.is_dir() {
        return Ok(path.to_path_buf());
    }
    // The name is from a character's file, and must not lead anywhere else.
    let name = Path::new(name).file_name().unwrap_or_default();
    let mut places = [path.join(name), path.join("settings").join(name)].into_iter();
    places.find(|p| p.is_file()).ok_or_else(|| {
        let (name, path) = (name.to_string_lossy(), path.display());
        let (name, path) = (name.to_string(), path.to_string());
        say!("There is no {name} in {path}", name, path).into()
    })
}

/// Where Chummer keeps the file, when the character is still in its folder.
pub fn nearby(character: &Path, name: &str) -> Option<PathBuf> {
    let above = character.ancestors().skip(1).take(4);
    above.filter_map(|folder| locate(folder, name).ok()).next()
}

pub async fn read(pool: &SqlitePool, edition: Edition, path: &Path) -> DataResult<Table> {
    let wrong = |what: Said| {
        let file = path.display().to_string();
        DataError::from(say!("{file}: {what}", file, what))
    };
    let odd = |e: String| wrong(Said::untranslated(e));
    let mut most = BIGGEST_FILE;
    let bytes = read_limited(path, &mut most).map_err(odd)?;
    let item = xml_to_json(&decode(&bytes).map_err(odd)?).map_err(|e| odd(e.to_string()))?;
    let name = item["name"].as_str().filter(|n| !n.is_empty());
    let (Some(name), true) = (name, item["karmacost"].is_object()) else {
        return Err(wrong(say!("it isn't a settings file of Chummer")));
    };
    table(pool, edition, &item, name).await
}

/// One of the settings that Chummer comes with, by its id or name.
pub async fn built_in(
    pool: &SqlitePool,
    edition: Edition,
    wanted: &str,
) -> DataResult<Option<Table>> {
    for item in build::load(pool, edition, "settings/settings").await? {
        let name = item["name"].as_str().unwrap_or_default();
        if !wanted.is_empty() && (name == wanted || item["id"].as_str() == Some(wanted)) {
            return Ok(Some(table(pool, edition, &item, name).await?));
        }
    }
    Ok(None)
}

async fn table(pool: &SqlitePool, edition: Edition, item: &Value, name: &str) -> DataResult<Table> {
    let mut house = HouseRules {
        name: name.to_string(),
        books: build::books(item, name)?,
        data: build::folders(item),
        ..Default::default()
    };
    let (read, unused) = match edition {
        Edition::SR4 => {
            let fields = item.as_object().into_iter().flatten();
            let changed = fields.filter(|(k, v)| {
                !preset_rules::sr4::known(k) && !matches!(v.as_str(), Some("" | "False"))
            });
            let names = changed.map(|(k, _)| k.clone()).collect();
            (preset_rules::sr4::read(item), names)
        }
        Edition::SR5 => {
            let standard = build::load(pool, edition, "settings/settings").await?;
            let unused = standard.first().map(|s| build::unapplied(item, s));
            let mut read = preset_rules::read_what_can_be(item);
            creation(&mut read, item);
            (read, unused.unwrap_or_default())
        }
        Edition::SR6 => {
            return Err(say!("Chummer has no settings for SR6").into());
        }
    };
    let build = match edition {
        Edition::SR5 => {
            let tables = build::load(pool, edition, "priorities/priorities").await?;
            let tables = build::resource_tables(&tables)?;
            let made = build::from_item(item, None, &tables).ok();
            made.map(|preset| preset.settings)
        }
        _ => None,
    };
    house.rules = read.out;
    Ok(Table {
        edition,
        house,
        build,
        left_out: (read.problems.into_iter())
            .chain(unused.into_iter().map(Said::untranslated))
            .collect(),
    })
}

/// What a preset keeps beside its rules.
fn creation(read: &mut preset_rules::Reader, item: &Value) {
    for (field, rule) in [
        ("qualitykarmalimit", Rule::QualityLimit),
        ("availability", Rule::Availability),
        ("nuyenmaxbp", Rule::MostForNuyen),
        ("limbcount", Rule::LimbCount),
    ] {
        read.numbers(item, &[(field, rule)]);
    }
    let contacts = item["contactpointsexpression"].as_str();
    if let Some(text) = contacts
        && let [natural, augmented] = preset_rules::CONTACTS
        && let before = if text.starts_with(augmented) {
            augmented
        } else {
            natural
        }
        && let Some(times) = read.within("contactpointsexpression", text, before, "")
    {
        read.set(Rule::FreeContacts, times);
    }
    if item["unrestrictednuyen"].as_str() == Some("True") {
        read.set(Rule::MostForNuyen, preset_rules::sr4::NO_LIMIT);
    }
}

impl Table {
    /// Makes them the rules of an imported character. How it was made stays as its file has it.
    pub fn give_to(&self, base: &mut CharacterBase) {
        let build = base.build.get_or_insert_with(|| {
            let own = self.build.clone();
            own.unwrap_or_else(|| BuildSettings::standard(self.edition))
        });
        build.rules = BTreeMap::new();
        build.house = HouseRules::default();
        let mut house = self.house.clone();
        let usual = Rules::new(self.edition, Some(build));
        house.rules.retain(|rule, value| usual.get(*rule) != *value);
        build.house = house;
        if let Some(text) = self.told() {
            note(base, &text);
        }
    }

    /// What isn't taken over, as a paragraph. None: it is all there.
    pub fn told(&self) -> Option<Said> {
        if self.left_out.is_empty() {
            return None;
        }
        let name = &self.house.name;
        let lines = list(&self.left_out, Joint::Lines);
        Some(say!(
            "Not taken over from the settings \"{name}\":\n- {lines}",
            name,
            lines
        ))
    }
}

/// Adds a paragraph to the character's notes.
pub fn note(base: &mut CharacterBase, text: &str) {
    if !base.notes.is_empty() {
        base.notes.push_str("\n\n");
    }
    base.notes.push_str(text);
}

#[cfg(test)]
mod tests;
