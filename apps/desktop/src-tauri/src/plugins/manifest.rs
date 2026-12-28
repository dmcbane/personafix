//! What a plugin says of itself, in `plugin.json`.

use std::collections::BTreeSet;

use personafix_core::model::edition::Edition;
use personafix_core::model::said::Said;
use personafix_core::say;
use serde::{Deserialize, Serialize};

use super::{INTERFACE, is_line, odd};

/// What a module may do beside showing its panel. The player is told, and nothing else happens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Want {
    ReadCharacter,
    ProposeChanges,
    KeepData,
    /// It also runs while a character is being made. Others only know those in play.
    DuringCreation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub interface: u32,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    /// Those it is for. Empty: all.
    #[serde(default)]
    pub editions: Vec<Edition>,
    #[serde(default)]
    pub wants: BTreeSet<Want>,
}

/// The id is the name of the plugin's folder too, on every kind of computer.
pub fn is_id(id: &str) -> bool {
    let fine = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    (3..=60).contains(&id.len())
        && id.chars().all(fine)
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && !id.ends_with('-')
        && !super::package::is_reserved(id)
}

impl Manifest {
    pub fn read(bytes: &[u8]) -> Result<Manifest, Said> {
        #[derive(Deserialize)]
        struct Version {
            interface: u32,
        }
        let wrong = |e: serde_json::Error| {
            say!(
                "{file} can't be read: {why}",
                file = "plugin.json",
                why = e.to_string()
            )
        };
        // A later version may have other fields.
        let Version { interface } = serde_json::from_slice(bytes).map_err(wrong)?;
        if interface != INTERFACE {
            return Err(say!(
                "It is made for version {interface} of the app's plugins; this app has {ours}",
                interface,
                ours = INTERFACE
            ));
        }
        let read: Manifest = serde_json::from_slice(bytes).map_err(wrong)?;
        if !is_id(&read.id) {
            return Err(say!(
                "Its id has to be 3 to 60 small letters, digits and hyphens, and begin with a \
                 letter"
            ));
        }
        if read.name.trim().is_empty() {
            return Err(say!("It has no name"));
        }
        for (text, wrong) in [
            (
                &read.name,
                say!("Its name is too long, or has characters that can't be shown"),
            ),
            (
                &read.version,
                say!("Its version is too long, or has characters that can't be shown"),
            ),
            (
                &read.author,
                say!("Its author is too long, or has characters that can't be shown"),
            ),
        ] {
            if !is_line(text, 60) {
                return Err(wrong);
            }
        }
        if odd(&read.description) || read.description.chars().count() > 2000 {
            return Err(say!(
                "Its description is too long, or has characters that can't be shown"
            ));
        }
        Ok(read)
    }

    pub fn is_for(&self, edition: Edition) -> bool {
        self.editions.is_empty() || self.editions.contains(&edition)
    }

    pub fn wants(&self, want: Want) -> bool {
        self.wants.contains(&want)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn read(change: Value) -> Result<Manifest, Said> {
        let mut all = json!({"interface": 1, "id": "my-plugin", "name": "Mine"});
        let fields = change.as_object().unwrap().clone();
        all.as_object_mut().unwrap().extend(fields);
        Manifest::read(all.to_string().as_bytes())
    }

    #[test]
    fn a_manifest_says_what_the_plugin_wants() {
        let all = json!({"wants": ["read_character", "keep_data"], "editions": ["SR5"]});
        let read = read(all).unwrap();
        assert!(read.wants(Want::KeepData) && !read.wants(Want::ProposeChanges));
        assert!(read.is_for(Edition::SR5) && !read.is_for(Edition::SR4));
    }

    #[test]
    fn odd_manifests_are_refused() {
        for (change, why) in [
            (json!({"interface": 2, "new": 1}), "version 2"),
            (json!({"new": 1}), "unknown field"),
            (json!({"wants": ["files"]}), "unknown variant"),
            (json!({"name": " "}), "no name"),
            (json!({"name": "a\u{202E}b"}), "can't be shown"),
            (json!({"name": "a\nb"}), "can't be shown"),
            (json!({"author": "x".repeat(61)}), "too long"),
            (json!({"description": "x".repeat(2001)}), "too long"),
        ] {
            let error = read(change).unwrap_err();
            assert!(error.contains(why), "{error}");
        }
        for id in [
            "", "ab", "..", "../x", "a/b", "a\\b", "Abc", "abc.", "abc-", "-abc", "1abc", "con",
            "com1", "a b c", "äbc", "abc\0",
        ] {
            assert!(read(json!({"id": id})).unwrap_err().contains("id"), "{id}");
        }
        assert!(read(json!({"id": "x".repeat(61)})).is_err());
        assert!(Manifest::read(b"[]").is_err());
        assert!(Manifest::read(&b"[".repeat(100_000)).is_err());
    }
}
