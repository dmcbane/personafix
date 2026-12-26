//! The plugins on this computer, each in a folder with its id as name, and in which campaigns they
//! are switched on. That is kept here and not in the campaign, so that a campaign file from
//! someone else never switches one on.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use personafix_core::model::said::Said;
use personafix_core::say;
use serde::{Deserialize, Serialize};

use super::manifest::is_id;
use super::package::{self, Package};
use crate::commands::house_rules::{read_list, write_list};
use crate::error::AppError;

const SWITCHES: &str = "plugins_on.json";
const MOST_PLUGINS: usize = 50;

/// Of a plugin that is switched on in a campaign, or was until it failed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Switch {
    campaign: String,
    plugin: String,
    /// Of the files the player has seen. Others have to be switched on anew.
    print: String,
    /// Why the app has switched it off, in English.
    #[serde(default)]
    stopped: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", tag = "is", content = "why")]
pub enum State {
    Off,
    On,
    /// Its files aren't those that were switched on.
    Changed,
    Stopped(Said),
}

/// All in one place: the app's folder, or a test's.
#[derive(Clone)]
pub struct Plugins {
    home: PathBuf,
}

/// Two commands at once would lose what one of them writes.
fn alone() -> MutexGuard<'static, ()> {
    static BUSY: Mutex<()> = Mutex::new(());
    BUSY.lock().unwrap_or_else(|e| e.into_inner())
}

impl Plugins {
    pub fn at(home: PathBuf) -> Self {
        Plugins { home }
    }

    fn all(&self) -> PathBuf {
        self.home.join("plugins")
    }

    pub fn folder(&self, id: &str) -> Result<PathBuf, AppError> {
        match is_id(id) {
            true => Ok(self.all().join(id)),
            false => Err(AppError::validation(say!("No plugin can have this id"))),
        }
    }

    /// The ids there are, by their folders.
    pub fn ids(&self) -> Result<Vec<String>, AppError> {
        let entries = match std::fs::read_dir(self.all()) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            entries => entries?,
        };
        let mut ids = vec![];
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_string();
            if entry.file_type()?.is_dir() && is_id(&name) {
                ids.push(name);
            }
        }
        ids.sort();
        Ok(ids)
    }

    pub fn get(&self, id: &str) -> Result<Package, AppError> {
        let found = package::read(&self.folder(id)?).map_err(AppError::validation)?;
        if found.manifest.id != id {
            return Err(AppError::validation(say!(
                "Its id isn't the name of its folder"
            )));
        }
        Ok(found)
    }

    /// Writes the files where nothing sees them, and then puts them in place at once.
    pub fn install(&self, package: &Package) -> Result<(), AppError> {
        let _alone = alone();
        let place = self.folder(&package.manifest.id)?;
        let there = place.exists();
        if !there && self.ids()?.len() >= MOST_PLUGINS {
            let told = say!("There can be {n} plugins at most", n = MOST_PLUGINS);
            return Err(AppError::validation(told));
        }
        std::fs::create_dir_all(self.all())?;
        let work = tempfile::Builder::new()
            .prefix(".")
            .tempdir_in(self.all())?;
        let new = work.path().join("new");
        for (path, bytes) in &package.files {
            // Checked when it was read.
            let file = path.split('/').fold(new.clone(), |at, part| at.join(part));
            std::fs::create_dir_all(file.parent().unwrap_or(&new))?;
            std::io::Write::write_all(&mut std::fs::File::create_new(file)?, bytes)?;
        }
        let old = work.path().join("old");
        if there {
            std::fs::rename(&place, &old)?;
        }
        if let Err(e) = std::fs::rename(&new, &place) {
            if there {
                std::fs::rename(&old, &place)?;
            }
            return Err(e.into());
        }
        Ok(())
    }

    /// Characters keep what it has stored in them.
    pub fn remove(&self, id: &str) -> Result<(), AppError> {
        let _alone = alone();
        std::fs::remove_dir_all(self.folder(id)?)?;
        self.change(|all| all.retain(|s| s.plugin != id))
    }

    fn change(&self, change: impl FnOnce(&mut Vec<Switch>)) -> Result<(), AppError> {
        let path = self.home.join(SWITCHES);
        let mut all: Vec<Switch> = read_list(&path)?;
        change(&mut all);
        write_list(&path, &all)
    }

    fn set(&self, campaign: &str, plugin: &str, to: Option<Switch>) -> Result<(), AppError> {
        let _alone = alone();
        self.change(|all| {
            all.retain(|s| (s.campaign.as_str(), s.plugin.as_str()) != (campaign, plugin));
            all.extend(to);
        })
    }

    /// `stopped`: why it doesn't run although it was on.
    pub fn switch_on(
        &self,
        campaign: &str,
        package: &Package,
        stopped: Option<String>,
    ) -> Result<(), AppError> {
        let id = &package.manifest.id;
        let switch = Switch {
            campaign: campaign.to_string(),
            plugin: id.clone(),
            print: package.print.clone(),
            stopped,
        };
        self.set(campaign, id, Some(switch))
    }

    pub fn switch_off(&self, campaign: &str, id: &str) -> Result<(), AppError> {
        self.set(campaign, id, None)
    }

    /// Ids of those that are or were on in a campaign.
    pub fn switches(&self, campaign: &str) -> Result<Vec<String>, AppError> {
        let _alone = alone();
        let mut all: Vec<Switch> = read_list(&self.home.join(SWITCHES))?;
        all.retain(|s| s.campaign == campaign);
        Ok(all.into_iter().map(|s| s.plugin).collect())
    }

    pub fn state(&self, campaign: &str, package: &Package) -> Result<State, AppError> {
        let _alone = alone();
        let all: Vec<Switch> = read_list(&self.home.join(SWITCHES))?;
        let id = &package.manifest.id;
        let mut mine = all.into_iter();
        Ok(
            match mine.find(|s| s.campaign == campaign && s.plugin == *id) {
                None => State::Off,
                Some(s) if s.print != package.print => State::Changed,
                Some(Switch {
                    stopped: Some(why), ..
                }) => State::Stopped(Said::untranslated(why)),
                Some(_) => State::On,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::package::tests::{PLAIN, folder};

    fn package(sheet: &[u8]) -> Package {
        let files = [("plugin.json", PLAIN.as_bytes()), ("sheets/a.sheet", sheet)];
        package::read(folder(&files).path()).unwrap()
    }

    #[test]
    fn a_plugin_is_put_in_place_and_replaced_as_a_whole() {
        let home = tempfile::tempdir().unwrap();
        let plugins = Plugins::at(home.path().join("new"));
        assert!(plugins.ids().unwrap().is_empty());
        let one = package(b"name: A\n\nA\n");
        plugins.install(&one).unwrap();
        assert_eq!(plugins.get("my-plugin").unwrap().print, one.print);
        let bare = folder(&[("plugin.json", PLAIN.as_bytes())]);
        let two = package::read(bare.path()).unwrap();
        plugins.install(&two).unwrap();
        let there = plugins.get("my-plugin").unwrap();
        assert_eq!((there.files.len(), &there.print), (1, &two.print));
        // Nothing is left of the work.
        assert_eq!(std::fs::read_dir(plugins.all()).unwrap().count(), 1);
        plugins.remove("my-plugin").unwrap();
        assert!(plugins.ids().unwrap().is_empty());
        assert!(plugins.remove("my-plugin").is_err());
        for odd in ["..", "../new", "", "/"] {
            assert!(plugins.remove(odd).is_err() && plugins.get(odd).is_err());
        }
        assert!(plugins.all().exists());
    }

    #[test]
    fn a_switch_is_for_one_campaign_and_these_files() {
        let home = tempfile::tempdir().unwrap();
        let plugins = Plugins::at(home.path().to_path_buf());
        let (one, two) = (package(b"name: A\n\nA\n"), package(b"name: A\n\nB\n"));
        assert_eq!(plugins.state("c1", &one).unwrap(), State::Off);
        plugins.switch_on("c1", &one, None).unwrap();
        assert_eq!(plugins.state("c1", &one).unwrap(), State::On);
        assert_eq!(plugins.state("c2", &one).unwrap(), State::Off);
        assert_eq!(plugins.state("c1", &two).unwrap(), State::Changed);
        let why = "it takes too long".to_string();
        plugins.switch_on("c1", &one, Some(why.clone())).unwrap();
        assert_eq!(
            plugins.state("c1", &one).unwrap(),
            State::Stopped(Said::untranslated(why))
        );
        plugins.switch_on("c1", &two, None).unwrap();
        assert_eq!(plugins.state("c1", &two).unwrap(), State::On);
        plugins.switch_off("c1", "my-plugin").unwrap();
        assert_eq!(plugins.state("c1", &two).unwrap(), State::Off);
    }
}
