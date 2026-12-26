//! SR5 life modules from the catalogue: which there are, and what one gives once the player has
//! made its choices. `docs/parity/creation-sr5.md` section 5.

use std::collections::BTreeMap;

use personafix_core::engine::requirements::{Facts, check};
use personafix_core::model::said::{Said, name, skill_name};
use personafix_core::model::{
    edition::Edition,
    life_modules::{LifeModule, ModuleGrant},
    qualities::Quality,
};
use personafix_core::{say, say_n};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{DataError, DataResult, catalog};

const KIND: &str = "lifemodules/modules";
/// Above this it is a number of levels to spread, not a rating.
const MOST_LEVELS: i32 = 6;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stage {
    pub name: String,
    pub modules: Vec<Listing>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Listing {
    pub id: String,
    pub name: String,
    pub karma: i32,
    pub source: String,
    pub page: String,
    /// Why the character can't take it. Empty: it can.
    pub blocked: Vec<Said>,
    /// Variants, one of which has to be chosen.
    pub versions: Vec<Version>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Version {
    pub id: String,
    pub name: String,
    pub blocked: Vec<Said>,
}

/// Something a module leaves to the player.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Question {
    pub key: String,
    pub label: Said,
    /// Empty: anything can be written.
    pub options: Vec<String>,
    /// What happens without an answer. None: there has to be one.
    pub otherwise: Option<Said>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModuleOffer {
    pub module: LifeModule,
    pub questions: Vec<Question>,
    /// What the app can't do of it, as in `module`.
    pub notes: Vec<Said>,
    /// Every question that needs an answer has one.
    pub complete: bool,
}

/// One, several or none: the way the data's XML became JSON.
fn each(value: Option<&Value>) -> &[Value] {
    match value {
        Some(Value::Array(all)) => all,
        Some(Value::Null) | None => &[],
        Some(one) => std::slice::from_ref(one),
    }
}

fn text<'a>(data: &'a Value, field: &str) -> &'a str {
    data.get(field).and_then(Value::as_str).unwrap_or("").trim()
}

/// The text of a node, which has attributes or not.
fn content(node: &Value) -> &str {
    node.as_str().unwrap_or_else(|| text(node, "$text")).trim()
}

fn versions(module: &Value) -> &[Value] {
    each(module.get("versions").and_then(|v| v.get("version")))
}

/// The versions in books that are in use.
fn offered(module: &Value) -> impl Iterator<Item = &Value> {
    versions(module).iter().filter(|v| catalog::is_offered(v))
}

async fn rows(pool: &SqlitePool, kind: &str) -> DataResult<Vec<Value>> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT name, data_json FROM catalog WHERE edition = ? AND kind = ? ORDER BY rowid",
    )
    .bind(Edition::SR5.to_string())
    .bind(kind)
    .fetch_all(pool)
    .await?;
    rows.iter()
        .map(|(name, json)| {
            serde_json::from_str(json).map_err(|e| DataError::Invalid(format!("{name}: {e}")))
        })
        .collect()
}

/// Every module, by stage of life.
pub async fn list(pool: &SqlitePool, facts: &Facts) -> DataResult<Vec<Stage>> {
    let mut stages: Vec<(i32, Stage)> = vec![];
    for stage in rows(pool, "lifemodules/stages").await? {
        let name = content(&stage).to_string();
        let order = text(&stage, "@order");
        let order = order
            .parse()
            .map_err(|_| DataError::Invalid(format!("life module stage {name}: '{order}'")))?;
        let modules = vec![];
        stages.push((order, Stage { name, modules }));
    }
    stages.sort_by_key(|(order, _)| *order);
    let mut stages: Vec<Stage> = stages.into_iter().map(|(_, stage)| stage).collect();
    let blocked = |data: &Value| check(data, "lifemodule", facts).blocked;
    let modules = rows(pool, KIND).await?.into_iter();
    for module in modules.filter(catalog::is_offered) {
        let (name, stage) = (text(&module, "name"), text(&module, "stage"));
        let stage = stages
            .iter_mut()
            .find(|s| s.name == stage)
            .ok_or_else(|| DataError::Invalid(format!("{name}: no life stage '{stage}'")))?;
        let version = |v: &Value| Version {
            id: text(v, "id").to_string(),
            name: text(v, "name").to_string(),
            blocked: blocked(v),
        };
        stage.modules.push(Listing {
            id: text(&module, "id").to_string(),
            name: name.to_string(),
            karma: karma(&module)?,
            source: text(&module, "source").to_string(),
            page: text(&module, "page").to_string(),
            blocked: blocked(&module),
            versions: offered(&module).map(version).collect(),
        });
    }
    Ok(stages)
}

fn karma(module: &Value) -> DataResult<i32> {
    let karma = text(module, "karma");
    let invalid = |_| DataError::Invalid(format!("{}: karma '{karma}'", text(module, "name")));
    karma.parse().map_err(invalid)
}

/// What a module gives. Unanswered questions are listed; the module is only worth taking once it
/// is complete.
pub async fn offer(
    pool: &SqlitePool,
    module_id: &str,
    version_id: &str,
    answers: &BTreeMap<String, String>,
    instance: &str,
) -> DataResult<ModuleOffer> {
    let modules = rows(pool, KIND).await?;
    let module = modules.iter().find(|m| text(m, "id") == module_id);
    let module =
        module.ok_or_else(|| DataError::Invalid(format!("no life module with id {module_id}")))?;
    let name = text(module, "name");
    let all = versions(module);
    let version = all.iter().find(|v| text(v, "id") == version_id);
    if version.is_none() && !all.is_empty() {
        let message = format!("{name}: no version with id '{version_id}'");
        return Err(DataError::Invalid(message));
    }
    let mut reader = Reader {
        answers,
        skills: rows(pool, "skills/skills").await?,
        qualities: rows(pool, "qualities/qualities").await?,
        questions: vec![],
        grants: vec![],
        notes: vec![],
        texts: vec![],
    };
    for bonus in [Some(module), version]
        .into_iter()
        .flatten()
        .filter_map(|p| p.get("bonus"))
    {
        reader.texts = each(bonus.get("pushtext")).iter().map(content).collect();
        reader.bonus(bonus)?;
    }
    // A version's own value counts before its module's.
    let own = |field: &str| {
        let version = version.map_or("", |v| text(v, field));
        let value = if version.is_empty() {
            text(module, field)
        } else {
            version
        };
        value.to_string()
    };
    let missing = |q: &Question| q.otherwise.is_none() && answer(answers, &q.key).is_none();
    Ok(ModuleOffer {
        complete: !reader.questions.iter().any(missing),
        module: LifeModule {
            id: instance.to_string(),
            module_id: module_id.to_string(),
            name: name.to_string(),
            version: version.map_or("", |v| text(v, "name")).to_string(),
            stage: text(module, "stage").to_string(),
            karma: karma(module)?,
            source: own("source"),
            page: own("page"),
            grants: reader.grants,
            notes: reader.notes.iter().map(Said::to_string).collect(),
        },
        questions: reader.questions,
        notes: reader.notes,
    })
}

fn answer<'a>(answers: &'a BTreeMap<String, String>, key: &str) -> Option<&'a str> {
    let answer = answers.get(key).map(|a| a.trim());
    answer.filter(|a| !a.is_empty())
}

struct Reader<'a> {
    answers: &'a BTreeMap<String, String>,
    skills: Vec<Value>,
    qualities: Vec<Value>,
    questions: Vec<Question>,
    grants: Vec<ModuleGrant>,
    notes: Vec<Said>,
    /// Texts the data has ready for qualities that ask for one.
    texts: Vec<&'a str>,
}

/// The names in an `options` list. One entry in the data has a number among them.
fn options(node: &Value) -> Vec<String> {
    let list = node.get("options").or_else(|| node.get("option"));
    let Some(Value::Object(list)) = list else {
        return vec![];
    };
    let names = list.iter().filter(|(k, _)| *k != "val");
    names
        .flat_map(|(_, v)| each(Some(v)))
        .map(|v| content(v).to_string())
        .collect()
}

fn attribute(code: &str) -> Option<&'static str> {
    Some(match code {
        "BOD" => "body",
        "AGI" => "agility",
        "REA" => "reaction",
        "STR" => "strength",
        "WIL" => "willpower",
        "LOG" => "logic",
        "INT" => "intuition",
        "CHA" => "charisma",
        "EDG" => "edge",
        "MAG" => "magic",
        "RES" => "resonance",
        _ => return None,
    })
}

impl<'a> Reader<'a> {
    /// The answer to a question, which is asked again if there is none.
    fn ask(
        &mut self,
        key: Option<&str>,
        label: Said,
        options: Vec<String>,
        otherwise: Option<Said>,
    ) -> Option<&'a str> {
        // Entries with the same id in a module and its version are one choice.
        let key = match key.filter(|k| !k.is_empty()) {
            Some(key) => key.to_string(),
            // By label, as an answer can bring up another question before the later ones.
            None => {
                let same = self.questions.iter().filter(|q| q.label == label);
                format!("{label} #{}", same.count() + 1)
            }
        };
        if !self.questions.iter().any(|q| q.key == key) {
            self.questions.push(Question {
                key: key.clone(),
                label,
                options: options.clone(),
                otherwise,
            });
        }
        let given = answer(self.answers, &key);
        given.filter(|a| options.is_empty() || options.iter().any(|o| o == a))
    }

    /// A name from the data, with the player's words where it has a placeholder like "[City]".
    fn fill(&mut self, name: &str, label: &Said, otherwise: &Said) -> Option<String> {
        if !name.contains('[') {
            return Some(name.to_string());
        }
        let hint = name.replace(['[', ']'], "");
        let label = say!("{label}: {hint}", label, hint);
        let given = self.ask(None, label, vec![], Some(otherwise.clone()));
        given.map(str::to_string)
    }

    fn levels(node: &Value) -> DataResult<i32> {
        let own = text(node, "val");
        let inner = node.get("options").map_or("", |o| text(o, "val"));
        match if own.is_empty() { inner } else { own } {
            "" => Ok(1),
            value => value
                .parse()
                .map_err(|_| DataError::Invalid(format!("life module levels '{value}'"))),
        }
    }

    fn bonus(&mut self, bonus: &Value) -> DataResult<()> {
        let Value::Object(tags) = bonus else {
            return Ok(());
        };
        for (tag, nodes) in tags {
            for node in each(Some(nodes)) {
                self.tag(tag, node)?;
            }
        }
        Ok(())
    }

    fn tag(&mut self, tag: &str, node: &Value) -> DataResult<()> {
        match tag {
            "attributelevel" => {
                let codes = options(node);
                let code = match text(node, "name") {
                    "" => self.ask(None, say!("Attribute"), codes, None),
                    code => {
                        let levels = Self::levels(node)?;
                        self.attribute(code, levels);
                        None
                    }
                };
                if let Some(code) = code {
                    self.attribute(code, Self::levels(node)?);
                }
            }
            "skilllevel" => {
                let name = match text(node, "name") {
                    "" => {
                        let chosen = self.ask(None, say!("Skill"), options(node), None);
                        chosen.map(str::to_string)
                    }
                    name => Some(name.to_string()),
                };
                if let Some(name) = name {
                    let label = say!("{name} specialization", name = skill_name(&name));
                    let otherwise = say!("No specialization");
                    let spec = self.fill(text(node, "spec"), &label, &otherwise);
                    self.skill(&name, Self::levels(node)?, &spec.unwrap_or_default());
                }
            }
            // Dice for one skill in Chummer; the book gives it levels.
            "selectskill" => {
                let skills = text(node, "@limittoskill").split(',');
                let skills = skills.map(|s| s.trim().to_string()).collect();
                if let Some(name) = self.ask(None, say!("Skill"), skills, None) {
                    self.skill(name, Self::levels(node)?, "");
                }
            }
            "addskillspecialization" => {
                self.skill(text(node, "skill"), 0, text(node, "spec"));
            }
            "skillgrouplevel" => {
                let name = match text(node, "name") {
                    "" => self.ask(None, say!("Skill group"), options(node), None),
                    name => {
                        self.group(name, Self::levels(node)?);
                        None
                    }
                };
                if let Some(name) = name {
                    self.group(name, Self::levels(node)?);
                }
            }
            "knowledgeskilllevel" => self.knowledge(node)?,
            "addqualities" => {
                for (tag, nodes) in node.as_object().into_iter().flatten() {
                    for node in each(Some(nodes)) {
                        match tag.as_str() {
                            "addquality" => self.quality(node)?,
                            tag => self.tag(tag, node)?,
                        }
                    }
                }
            }
            "selectquality" => {
                let names = each(node.get("quality")).iter();
                let names = names.map(|n| content(n).to_string()).collect();
                if let Some(name) = self.ask(None, say!("Quality"), names, None) {
                    self.quality(&Value::from(name))?;
                }
            }
            "qualitylevel" => self.sinner(node)?,
            "nuyenamt" => {
                let amount = content(node);
                let amount = amount
                    .parse()
                    .map_err(|_| DataError::Invalid(format!("life module nuyen '{amount}'")))?;
                self.grants.push(ModuleGrant::Nuyen { amount });
            }
            "addcontact" => {
                let number = |field: &str| text(node, field).parse().unwrap_or(1);
                let otherwise = Some(say!("Named \"Contact\""));
                let name = self.ask(None, say!("Contact's name"), vec![], otherwise);
                self.grants.push(ModuleGrant::Contact {
                    name: name.unwrap_or("Contact").to_string(),
                    connection: number("connection"),
                    loyalty: number("loyalty"),
                });
            }
            // Only there to cancel the karma of qualities, which are free here.
            "freenegativequalities" | "freepositivequalities" | "pushtext" => {}
            other => self.notes.push(say!("'{other}' isn't applied", other)),
        }
        Ok(())
    }

    fn attribute(&mut self, code: &str, levels: i32) {
        match attribute(code) {
            Some(name) if levels > 0 => self.grants.push(ModuleGrant::Attribute {
                attribute: name.to_string(),
                levels: levels as u8,
            }),
            Some(_) => {}
            None => self
                .notes
                .push(say!("There is no attribute '{code}'", code)),
        }
    }

    fn skill(&mut self, name: &str, levels: i32, specialization: &str) {
        let Some(data) = self.skills.iter().find(|s| text(s, "name") == name) else {
            self.notes.push(say!("There is no skill '{name}'", name));
            return;
        };
        if levels > 0 || !specialization.is_empty() {
            self.grants.push(ModuleGrant::Skill {
                name: name.to_string(),
                linked_attribute: text(data, "attribute").to_string(),
                category: text(data, "category").to_string(),
                levels: levels as u8,
                specialization: specialization.to_string(),
            });
        }
    }

    fn group(&mut self, name: &str, levels: i32) {
        let members = self.skills.iter();
        let members = members.filter(|s| text(s, "skillgroup") == name);
        let skills: Vec<String> = members.map(|s| text(s, "name").to_string()).collect();
        if skills.is_empty() {
            self.notes
                .push(say!("There is no skill group '{name}'", name));
        } else if levels > 0 {
            self.grants.push(ModuleGrant::SkillGroup {
                name: name.to_string(),
                skills,
                levels: levels as u8,
            });
        }
    }

    fn knowledge(&mut self, node: &Value) -> DataResult<()> {
        let levels = Self::levels(node)?;
        let category = match text(node, "group") {
            "" | "[Any]" => "Interest",
            category => category,
        };
        let points = |reader: &mut Self| {
            if levels > 0 {
                let points = levels;
                reader.grants.push(ModuleGrant::KnowledgePoints { points });
            }
        };
        if levels > MOST_LEVELS {
            points(self);
            return Ok(());
        }
        let native = category == "Language" && levels == 0;
        let otherwise = match (native, levels) {
            (true, _) => say!("No mother tongue"),
            (false, n) => say_n!(
                n,
                "{n} more point for any knowledge skill",
                "{n} more points for any knowledge skills"
            ),
        };
        let label = match native {
            true => say!("Mother tongue"),
            false => say!(
                "{name} {rating}",
                name = name("skills/categories", category),
                rating = levels
            ),
        };
        let choices = options(node);
        let name = if choices.is_empty() {
            self.fill(text(node, "name"), &label, &otherwise)
        } else {
            let key = Some(text(node, "id"));
            let chosen = self.ask(key, label.clone(), choices, Some(otherwise.clone()));
            let chosen = chosen.map(str::to_string);
            // "[City]" can be among the options too.
            chosen.and_then(|c| self.fill(&c, &label, &otherwise))
        };
        match name.filter(|n| !n.is_empty()) {
            Some(name) if levels > 0 || native => self.grants.push(ModuleGrant::Knowledge {
                name,
                category: category.to_string(),
                levels: levels as u8,
                native,
                specialization: text(node, "spec").to_string(),
            }),
            Some(_) => {}
            None => points(self),
        }
        Ok(())
    }

    /// By name, or by id in one place of the data.
    fn find_quality(&self, name: &str) -> Option<&Value> {
        let named = |field: &str| self.qualities.iter().find(|q| text(q, field) == name);
        named("name").or_else(|| named("id"))
    }

    fn make_quality(&mut self, name: &str, choice: &str) -> DataResult<Option<Quality>> {
        let Some(data) = self.find_quality(name).cloned() else {
            self.notes.push(say!("There is no quality '{name}'", name));
            return Ok(None);
        };
        let name = text(&data, "name").to_string();
        let asks = data
            .get("bonus")
            .is_some_and(|b| b.get("selecttext").is_some());
        let choice = if !choice.is_empty() {
            choice.to_string()
        } else if !asks {
            String::new()
        } else if let Some(ready) = self.texts.pop() {
            ready.to_string()
        } else {
            let label = say!("{name}", name = self::name("qualities/qualities", &name));
            let given = self.ask(None, label, vec![], Some(say!("Left open")));
            given.unwrap_or("").to_string()
        };
        crate::grants::quality(Edition::SR5, data, choice).map(Some)
    }

    fn quality(&mut self, node: &Value) -> DataResult<()> {
        let chosen;
        let name = if let Some(list) = node.get("options") {
            let names = each(list.get("quality")).iter();
            let names = names.map(|n| content(n).to_string()).collect();
            match self.ask(None, say!("Quality"), names, None) {
                Some(name) => {
                    chosen = name;
                    chosen
                }
                None => return Ok(()),
            }
        } else {
            content(node)
        };
        let times = text(node, "@rating").parse().unwrap_or(1);
        if let Some(quality) = self.make_quality(name, text(node, "@select"))? {
            let quality = Box::new(quality);
            self.grants.push(ModuleGrant::Quality { quality, times });
        }
        Ok(())
    }

    fn sinner(&mut self, node: &Value) -> DataResult<()> {
        let level = content(node);
        let name = match (text(node, "@group"), level) {
            ("SINner", "1") => "SINner (National)",
            ("SINner", "2") => "SINner (Criminal)",
            ("SINner", "3") => "SINner (Corporate Limited)",
            ("SINner", "4") => "SINner (Corporate)",
            (group, level) => {
                self.notes
                    .push(say!("There is no {group} level {level}", group, level));
                return Ok(());
            }
        };
        if let Some(quality) = self.make_quality(name, "")? {
            self.grants.push(ModuleGrant::Sinner {
                level: level.parse().unwrap_or(1),
                quality: Box::new(quality),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Answers are found by the English question, whatever language it is shown in.
    #[test]
    fn questions_are_shown_in_every_language_and_known_by_the_english_one() {
        let answers = BTreeMap::from([("Attribute #1".to_string(), "BOD".to_string())]);
        let mut reader = Reader {
            answers: &answers,
            skills: vec![],
            qualities: vec![],
            questions: vec![],
            grants: vec![],
            notes: vec![],
            texts: vec![],
        };
        let codes = || vec!["BOD".to_string(), "AGI".to_string()];
        assert_eq!(
            reader.ask(None, say!("Attribute"), codes(), None),
            Some("BOD")
        );
        assert_eq!(reader.ask(None, say!("Attribute"), codes(), None), None);
        let keys: Vec<_> = reader.questions.iter().map(|q| q.key.as_str()).collect();
        assert_eq!(keys, ["Attribute #1", "Attribute #2"]);
        assert!(
            reader
                .questions
                .iter()
                .all(|q| q.label.template() == "Attribute")
        );
        reader.attribute("LUK", 1);
        assert_eq!(reader.notes[0].template(), "There is no attribute '{code}'");
    }
}
