//! Kits: things bought together at creation, and in SR4 also attributes, skills, spells and the
//! like. Those of the game data name what they have; the player's own keep the items themselves.

use std::collections::HashMap;

use personafix_core::engine::{availability, books, fit, magic::SPIRIT, vehicles::VEHICLE};
use personafix_core::model::said::{
    Arg, IntoArg, Joint, Said, list as joined, name, skill_name, word,
};
use personafix_core::model::{
    attributes::RacialLimits,
    build::BuildMethod,
    character::CharacterDraft,
    edition::Edition,
    items::{OwnedItem, find_mut},
    magic::{AdeptPower, ComplexForm, MagicTradition, Spell},
    skills::{Skill, SkillGroup, Specialization},
};
use personafix_core::rules::{
    martial_arts::ART, sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules,
};
use personafix_core::say;
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult, catalog, grants, martial_arts,
    shop::{self, Order, text},
    skills,
};

const PACK: &str = "packs/packs";
const QUALITY: &str = "qualities/qualities";
const SPELL: &str = "spells/spells";
const ADEPT: &str = "powers/powers";
/// Kits are lists of a few things. This is for data that isn't.
const MOST: usize = 500;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Pack {
    pub id: String,
    pub name: String,
    pub category: String,
}

/// The kits of the game data.
pub async fn list(pool: &SqlitePool, edition: Edition) -> DataResult<Vec<Pack>> {
    let all = catalog::listed(pool, edition, PACK).await?.into_iter();
    Ok(all
        .map(|p| Pack {
            id: p.id,
            name: p.name,
            category: p.category,
        })
        .collect())
}

/// A character with a kit.
#[derive(Debug, Clone, Serialize)]
pub struct PackOffer {
    pub draft: CharacterDraft,
    /// What is in it, in words.
    pub contents: Vec<Said>,
    /// Nuyen for all of it.
    pub cost: f64,
    /// In hundredths.
    pub essence: i32,
    /// Nuyen for each new item, by its id.
    pub costs: HashMap<String, f64>,
    /// Martial arts to choose one from.
    pub arts: Vec<String>,
    pub notes: Vec<Said>,
    /// Why it can't be had.
    pub refused: Vec<Said>,
}

/// One entry, a list of them, or none.
fn many<'a>(data: &'a Value, path: &str) -> Vec<&'a Value> {
    match data.pointer(path) {
        Some(Value::Array(all)) => all.iter().collect(),
        Some(Value::String(s)) if s.is_empty() => vec![],
        one => one.into_iter().collect(),
    }
}

/// Its name, and what is picked for it.
fn named(node: &Value) -> (String, String) {
    let name = node.get("name").unwrap_or(node);
    match name {
        Value::String(name) => (name.clone(), String::new()),
        _ => (
            text(name, "$text").to_string(),
            text(name, "@select").to_string(),
        ),
    }
}

fn number(node: &Value, field: &str) -> Option<u8> {
    text(node, field).parse().ok()
}

fn shown(item: &OwnedItem) -> Said {
    let count = (item.quantity != 1.0).then(|| say!("{n} ×", n = item.quantity).into_arg());
    let rating = (item.rating != 0).then(|| item.rating.into_arg());
    let choice = (!item.choice.is_empty()).then(|| picked(&item.choice));
    let name = Some(name(&item.kind, &item.name));
    in_a_row([count, name, rating, choice])
}

fn picked(choice: &str) -> Arg {
    say!("({choice})", choice = name("", choice)).into_arg()
}

/// Such as a name and a rating.
fn in_a_row<const N: usize>(parts: [Option<Arg>; N]) -> Said {
    say!(
        "{name}",
        name = joined(parts.into_iter().flatten(), Joint::Space)
    )
}

fn rated(kind: &str, called: &str, rating: impl IntoArg) -> Said {
    in_a_row([Some(name(kind, called)), Some(rating.into_arg())])
}

/// What is listed where, and its kind.
const THINGS: [(&str, &str); 9] = [
    // Before weapons, as some are mounts for them.
    ("/mods/mod", ""),
    ("/armors/armor", "armor/armors"),
    ("/weapons/weapon", "weapons/weapons"),
    ("/cyberwares/cyberware", "cyberware/cyberwares"),
    ("/biowares/bioware", "bioware/biowares"),
    ("/gears/gear", "gear/gears"),
    ("/vehicles/vehicle", "vehicles/vehicles"),
    ("/accessories/accessory", "weapons/accessories"),
    ("/lifestyles/lifestyle", "lifestyles/lifestyles"),
];

struct Filling<'a> {
    pool: &'a SqlitePool,
    draft: CharacterDraft,
    new_id: &'a mut (dyn FnMut() -> String + Send),
    contents: Vec<Said>,
    notes: Vec<Said>,
    arts: Vec<String>,
    /// What the book asks for all of it.
    printed: Option<f64>,
    /// In play, where there is no limit on availability.
    career: bool,
}

/// A throwback has no wireless, and neither has anything in it (SR6 p. 247).
fn unplug(item: &mut OwnedItem) {
    item.wireless = false;
    item.children.iter_mut().for_each(unplug);
}

impl Filling<'_> {
    /// Notes what isn't in the game data; other errors go on.
    fn found<T>(
        &mut self,
        kind: &str,
        called: &str,
        result: DataResult<T>,
    ) -> DataResult<Option<T>> {
        match result {
            Ok(found) => Ok(Some(found)),
            Err(e) => {
                self.notes.push(say!(
                    "It comes without {name}: {why}.",
                    name = name(kind, called),
                    why = e.problem()?
                ));
                Ok(None)
            }
        }
    }

    async fn fill(&mut self, data: &Value, art: &str) -> DataResult<()> {
        self.qualities(data).await?;
        self.attributes(data);
        self.skills(data).await?;
        self.magic(data).await?;
        self.items(data).await?;
        self.things(data).await?;
        if data.get("selectmartialart").is_some() {
            self.martial_art(art).await?;
        }
        Ok(())
    }

    /// Items with the parts in them, the holder before its parts.
    async fn items(&mut self, data: &Value) -> DataResult<()> {
        let mut waiting: Vec<(Option<String>, &'static str, &Value)> = vec![];
        for (path, kind) in THINGS {
            waiting.extend(many(data, path).into_iter().map(|node| (None, kind, node)));
        }
        let mut at = 0;
        while at < waiting.len() {
            if at > MOST {
                return Err(DataError::Invalid("a kit with too many things".to_string()));
            }
            let (mut holder, kind, node) = waiting[at].clone();
            at += 1;
            let (mut name, choice) = named(node);
            if name.is_empty() {
                name = text(node, "baselifestyle").to_string();
            }
            if kind == "weapons/weapons" {
                holder = holder.map(|id| self.mount(id, &name));
            }
            for field in ["rating", "qty", "months"] {
                let written = text(node, field);
                if !written.is_empty() && written.parse::<f64>().is_err() {
                    let note = say!(
                        "{name}: {written} isn't a number, so it is 1.",
                        name = self::name(kind, &name),
                        written
                    );
                    self.notes.push(note);
                }
            }
            let order = Order {
                id: self.id_in(kind, &name, text(node, "category")).await?,
                rating: number(node, "rating").unwrap_or(1),
                grade: Some(text(node, "grade").to_string()).filter(|g| !g.is_empty()),
                mount: text(node, "mount").to_string(),
                quantity: ["qty", "months"]
                    .iter()
                    .find_map(|f| text(node, f).parse().ok())
                    .unwrap_or(1.0),
                choice,
                ..Order::of(kind, &name)
            };
            let Some(id) = self
                .item(order, holder.as_deref(), text(node, "bonded"))
                .await?
            else {
                continue;
            };
            for (path, inner) in THINGS {
                let kind = match (inner, kind) {
                    ("", "armor/armors") => "armor/mods",
                    ("", "vehicles/vehicles") => "vehicles/mods",
                    ("", _) => "weapons/mods",
                    (inner, _) => inner,
                };
                let parts = many(node, path).into_iter();
                waiting.extend(parts.map(|part| (Some(id.clone()), kind, part)));
            }
        }
        Ok(())
    }

    /// Items by their ids, each with its `parts`. One that is `there` came with its holder.
    async fn things(&mut self, data: &Value) -> DataResult<()> {
        self.printed = data.get("nuyen").and_then(Value::as_f64);
        for lacking in many(data, "/lacks") {
            self.lacks(name("", lacking.as_str().unwrap_or_default()));
        }
        let remarks = many(data, "/remarks").into_iter();
        self.notes.extend(
            remarks
                .filter_map(|r| r.as_str())
                .map(|r| say!("{note}", note = r)),
        );
        let mut waiting: Vec<(Option<String>, &Value)> = vec![];
        waiting.extend(many(data, "/things").into_iter().map(|node| (None, node)));
        let mut filled: Vec<String> = vec![];
        let mut throwbacks: Vec<String> = vec![];
        let mut at = 0;
        while at < waiting.len() {
            if at > MOST {
                return Err(DataError::Invalid("a kit with too many things".to_string()));
            }
            let (holder, node) = waiting[at].clone();
            at += 1;
            let wanted = text(node, "id");
            let found: Option<(String, String)> =
                sqlx::query_as("SELECT kind, name FROM catalog WHERE edition = ? AND id = ?")
                    .bind(self.draft.edition.to_string())
                    .bind(wanted)
                    .fetch_optional(self.pool)
                    .await?;
            let Some((kind, called)) = found else {
                self.lacks(name("", wanted));
                continue;
            };
            let id = if node["there"] == true {
                let holder = holder.and_then(|id| find_mut(&mut self.draft.items, &id));
                let Some(holder) = holder else { continue };
                let mut parts = holder.children.iter();
                let free = parts.find(|c| c.catalog_id == wanted && !filled.contains(&c.id));
                let Some(free) = free.map(|c| c.id.clone()) else {
                    let note = say!(
                        "{holder} has no free {part}.",
                        holder = name(&holder.kind, &holder.name),
                        part = name(&kind, &called)
                    );
                    self.notes.push(note);
                    continue;
                };
                filled.push(free.clone());
                free
            } else {
                let whole = |field: &str| node.get(field).and_then(Value::as_f64);
                let order = Order {
                    id: wanted.to_string(),
                    rating: whole("rating").unwrap_or(1.0) as u8,
                    grade: Some(text(node, "grade").to_string()).filter(|g| !g.is_empty()),
                    mount: text(node, "mount").to_string(),
                    quantity: whole("quantity").unwrap_or(1.0),
                    choice: text(node, "choice").to_string(),
                    ..Order::of(&kind, &called)
                };
                let mount = order.mount.clone();
                let Some(id) = self.item(order, holder.as_deref(), "").await? else {
                    continue;
                };
                self.differs(&id, whole("rating"), whole("quantity"), &mount);
                id
            };
            if node["throwback"] == true {
                throwbacks.push(id.clone());
            }
            if node["wireless"] == false
                && let Some(item) = find_mut(&mut self.draft.items, &id)
            {
                item.wireless = false;
            }
            let parts = many(node, "/parts").into_iter();
            waiting.extend(parts.map(|part| (Some(id.clone()), part)));
        }
        for id in throwbacks {
            if let Some(item) = find_mut(&mut self.draft.items, &id) {
                unplug(item);
            }
        }
        Ok(())
    }

    /// Says what the rules made of an item that the kit wants otherwise.
    fn differs(&mut self, id: &str, rating: Option<f64>, quantity: Option<f64>, mount: &str) {
        let Some(item) = find_mut(&mut self.draft.items, id) else {
            return;
        };
        let called = || name(&item.kind, &item.name);
        if let Some(wanted) = rating.filter(|r| *r != f64::from(item.rating)) {
            self.notes.push(say!(
                "{name} has rating {rating} here, not {wanted}.",
                name = called(),
                rating = item.rating,
                wanted
            ));
        }
        if let Some(wanted) = quantity.filter(|q| *q != item.quantity) {
            self.notes.push(say!(
                "{name}: {quantity} of them, not {wanted}.",
                name = called(),
                quantity = item.quantity,
                wanted
            ));
        }
        if !mount.is_empty() && item.data["mount"] != mount {
            self.notes.push(say!(
                "{name} doesn't go where the kit has it ({mount}).",
                name = called(),
                mount = word(mount)
            ));
        }
    }

    fn lacks(&mut self, called: Arg) {
        self.notes.push(say!(
            "It comes without {name}: {why}.",
            name = called,
            why = say!("the game data doesn't have it")
        ));
    }

    /// Where a vehicle takes a weapon.
    fn mount(&mut self, id: String, weapon: &str) -> String {
        let vehicle = self.draft.items.iter().find(|i| i.id == id);
        let Some(vehicle) = vehicle.filter(|i| i.kind == VEHICLE) else {
            return id;
        };
        let armed = |m: &&OwnedItem| m.children.iter().any(|c| c.kind == "weapons/weapons");
        let mounts = vehicle.children.iter();
        let mount = mounts
            .filter(|m| fit::vehicles::takes(m).is_some())
            .min_by_key(armed);
        match mount {
            Some(mount) => mount.id.clone(),
            None => {
                let note = say!(
                    "{vehicle} has no mount for {weapon}.",
                    vehicle = name(VEHICLE, &vehicle.name),
                    weapon = name("weapons/weapons", weapon)
                );
                self.notes.push(note);
                id
            }
        }
    }

    /// Of the entries with this name, the one in the category. "": none there, so any will do.
    async fn id_in(&mut self, kind: &str, name: &str, category: &str) -> DataResult<String> {
        let id: Option<String> = sqlx::query_scalar(
            "SELECT id FROM catalog WHERE edition = ? AND kind = ? AND name = ? AND category = ? \
             ORDER BY json_extract(data_json, ?) IS NOT NULL, rowid",
        )
        .bind(self.draft.edition.to_string())
        .bind(kind)
        .bind(name)
        .bind(category)
        .bind(format!("$.\"{}\"", catalog::UNSELECTED))
        .fetch_optional(self.pool)
        .await?;
        Ok(id.unwrap_or_default())
    }

    /// Buys one and gives its id.
    async fn item(
        &mut self,
        mut order: Order,
        holder: Option<&str>,
        bonded: &str,
    ) -> DataResult<Option<String>> {
        // Some name a mount the weapon doesn't have; it goes wherever there is room then.
        let mut offer = shop::offer(self.pool, &self.draft, &order, holder, self.new_id).await;
        if !order.mount.is_empty() && offer.as_ref().is_err_and(DataError::is_problem) {
            order.mount.clear();
            offer = shop::offer(self.pool, &self.draft, &order, holder, self.new_id).await;
        }
        let Some(offer) = self.found(&order.kind, &order.name, offer)? else {
            return Ok(None);
        };
        if offer.pick.as_ref().is_some_and(|p| !p.optional) && order.choice.is_empty() {
            self.notes.push(say!(
                "{name} still needs a choice.",
                name = name(&order.kind, &order.name)
            ));
        }
        self.notes.extend(offer.blocked.iter().map(|why| {
            say!(
                "{name} can't be taken: {why}",
                name = name(&order.kind, &order.name),
                why = why
            )
        }));
        let mut item = offer.item;
        item.bonded = bonded.eq_ignore_ascii_case("true");
        let id = item.id.clone();
        if holder.is_none() {
            self.contents.push(shown(&item));
        }
        let list = match holder.and_then(|id| find_mut(&mut self.draft.items, id)) {
            Some(holder) => &mut holder.children,
            None => &mut self.draft.items,
        };
        list.push(item);
        list.extend(offer.also);
        Ok(Some(id))
    }

    /// One of the player's choice.
    async fn martial_art(&mut self, name: &str) -> DataResult<()> {
        let known = |item: &OwnedItem| {
            let mut mine = self.draft.items.iter();
            mine.any(|i| i.kind == ART && i.name == item.name)
        };
        let all = martial_arts::list(self.pool, self.draft.edition).await?;
        let all = all.arts.into_iter().map(|a| a.item);
        let all: Vec<_> = all.filter(|a| !known(a)).collect();
        self.arts = all.iter().map(|a| a.name.clone()).collect();
        if let Some(mut art) = all.into_iter().find(|a| a.name == name) {
            art.id = (self.new_id)();
            self.contents
                .push(say!("{name}", name = self::name(ART, &art.name)));
            self.draft.items.push(art);
        }
        Ok(())
    }

    async fn qualities(&mut self, data: &Value) -> DataResult<()> {
        let mut all = many(data, "/qualities/positive/quality");
        all.extend(many(data, "/qualities/negative/quality"));
        for node in all {
            let (name, choice) = named(node);
            if self
                .draft
                .qualities
                .iter()
                .any(|q| q.name == name && q.choice == choice)
            {
                continue;
            }
            let found = shop::describe(self.pool, self.draft.edition, QUALITY, &name);
            let found = found.await;
            let Some(found) = self.found(QUALITY, &name, found)? else {
                continue;
            };
            if found.pick.is_some() && choice.is_empty() {
                self.notes.push(say!(
                    "{name} still needs a choice.",
                    name = self::name(QUALITY, &name)
                ));
            }
            let outside_limit = matches!(text(&found.data, "contributetolimit"), "False" | "no");
            let mut quality = grants::quality(self.draft.edition, found.data, choice)?;
            quality.id = (self.new_id)();
            quality.free = false;
            quality.outside_limit = outside_limit;
            let aspect = quality.choice.clone();
            let choice = (!quality.choice.is_empty()).then(|| picked(&quality.choice));
            let called = Some(self::name(QUALITY, &quality.name));
            self.contents.push(in_a_row([called, choice]));
            self.draft.qualities.push(quality);
            self.awaken(&name, &aspect);
        }
        Ok(())
    }

    /// As when the quality is chosen by hand.
    fn awaken(&mut self, quality: &str, choice: &str) {
        let tradition = match quality {
            "Magician" => MagicTradition::Magician,
            "Adept" => MagicTradition::Adept,
            "Mystic Adept" => MagicTradition::MysticAdept,
            "Technomancer" => MagicTradition::Technomancer,
            "Aspected Magician" => match MagicTradition::aspected(choice) {
                Some(aspected) => aspected,
                None => return,
            },
            other => match MagicTradition::of_quality(other) {
                Some(lesser) => lesser,
                None => return,
            },
        };
        let method = self.draft.build.as_ref().map(|b| b.method);
        if self.draft.edition != Edition::SR4
            && !matches!(method, Some(BuildMethod::Karma | BuildMethod::LifeModules))
        {
            return;
        }
        let emerged = tradition == MagicTradition::Technomancer;
        self.draft.attributes.magic = (!emerged).then_some(1);
        self.draft.attributes.resonance = emerged.then_some(1);
        self.draft.magic_tradition = Some(tradition);
    }

    /// Written for a human; other metatypes get as far below their maximum.
    fn attributes(&mut self, data: &Value) {
        let Some(Value::Object(wanted)) = data.get("attributes") else {
            return;
        };
        let limits = self.draft.racial_limits.clone();
        let metatype = &self.draft.metatype;
        let limits = limits.or_else(|| match self.draft.edition {
            Edition::SR4 => SR4Rules.racial_limits(metatype),
            _ => SR5Rules.racial_limits(metatype),
        });
        let Some(limits) = limits else {
            self.notes
                .push(say!("Attributes: the limits of this metatype aren't known"));
            return;
        };
        let RacialLimits {
            body,
            agility,
            reaction,
            strength,
            charisma,
            intuition,
            logic,
            willpower,
            edge,
            ..
        } = limits;
        let a = &mut self.draft.attributes;
        let mut said = vec![];
        for (code, value, (min, max)) in [
            ("BOD", &mut a.body, body),
            ("AGI", &mut a.agility, agility),
            ("REA", &mut a.reaction, reaction),
            ("STR", &mut a.strength, strength),
            ("CHA", &mut a.charisma, charisma),
            ("INT", &mut a.intuition, intuition),
            ("LOG", &mut a.logic, logic),
            ("WIL", &mut a.willpower, willpower),
            ("EDG", &mut a.edge, edge),
        ] {
            let Some(rating) = wanted.get(&code.to_lowercase()).and_then(Value::as_str) else {
                continue;
            };
            let rating: i32 = rating.parse().unwrap_or(1);
            let rating = rating.saturating_add(i32::from(max) - 6);
            *value = rating.clamp(min.into(), max.max(min).into()) as u8;
            said.push(in_a_row([Some(word(code)), Some(value.into_arg())]));
        }
        for (code, value) in [("MAG", &mut a.magic), ("RES", &mut a.resonance)] {
            let Some(rating) = wanted.get(&code.to_lowercase()).and_then(Value::as_str) else {
                continue;
            };
            let rating = rating.parse::<u8>().unwrap_or(1).clamp(1, 6);
            match value {
                Some(value) => {
                    *value = rating;
                    said.push(in_a_row([Some(word(code)), Some(rating.into_arg())]));
                }
                None => self.notes.push(say!(
                    "Its {attribute} {rating} is for someone with the talent for it.",
                    attribute = word(if code == "MAG" { "Magic" } else { "Resonance" }),
                    rating
                )),
            }
        }
        self.contents
            .push(say!("{name}", name = joined(said, Joint::Comma)));
    }

    fn lowered(&mut self, called: Arg, had: Option<u8>, now: u8) {
        if let Some(had) = had.filter(|had| *had > now) {
            let note = say!(
                "{name} goes down from {had} to {now}.",
                name = called,
                had,
                now
            );
            self.notes.push(note);
        }
    }

    async fn skills(&mut self, data: &Value) -> DataResult<()> {
        let (single, groups) = (
            many(data, "/skills/skill"),
            many(data, "/skills/skillgroup"),
        );
        if single.is_empty() && groups.is_empty() {
            return Ok(());
        }
        let facts = skills::facts(self.pool, self.draft.edition).await?;
        for node in groups {
            let (name, _) = named(node);
            let of = facts.iter().filter(|f| !f.knowledge && f.group == name);
            let (mut members, mut categories) = (vec![], vec![]);
            for fact in of {
                members.push(fact.name.clone());
                if !categories.contains(&fact.category) {
                    categories.push(fact.category.clone());
                }
            }
            if members.is_empty() {
                self.notes
                    .push(say!("{name}: there is no such skill group", name));
                continue;
            }
            let rating = number(node, "rating").unwrap_or(1).min(6);
            // The group covers its skills, so they aren't also bought one by one.
            self.draft.skills.retain(|s| !members.contains(&s.name));
            let had = self.draft.skill_groups.iter().find(|g| g.name == name);
            self.lowered(self::name("", &name), had.map(|g| g.rating), rating);
            self.draft.skill_groups.retain(|g| g.name != name);
            self.contents.push(say!(
                "{name} group {rating}",
                name = self::name("", &name),
                rating
            ));
            self.draft.skill_groups.push(SkillGroup {
                name,
                skills: members,
                rating,
                karma: 0,
                free: 0,
                categories,
            });
        }
        for node in single {
            let (name, _) = named(node);
            let Some(fact) = facts.iter().find(|f| !f.knowledge && f.name == name) else {
                self.notes
                    .push(say!("{name}: there is no such skill", name));
                continue;
            };
            let covered = |g: &&SkillGroup| g.skills.contains(&name);
            if let Some(group) = self.draft.skill_groups.iter().find(covered) {
                self.notes.push(say!(
                    "{name} is in the group {group} already.",
                    name = skill_name(&name),
                    group = self::name("", &group.name)
                ));
                continue;
            }
            let rating = number(node, "rating").unwrap_or(1).min(6);
            let spec = text(node, "spec");
            if !fact.exotic {
                let had = self.draft.skills.iter().find(|s| s.name == name);
                self.lowered(skill_name(&name), had.map(|s| s.rating), rating);
                self.draft.skills.retain(|s| s.name != name);
            }
            let special = (!spec.is_empty()).then(|| picked(spec));
            let shown = [Some(skill_name(&name)), special, Some(rating.into_arg())];
            self.contents.push(in_a_row(shown));
            let specializations = (!spec.is_empty()).then(|| Specialization {
                name: spec.to_string(),
                bonus: 2,
                karma: false,
                free: false,
            });
            self.draft.skills.push(Skill {
                id: (self.new_id)(),
                linked_attribute: fact.attribute.clone(),
                group: Some(fact.group.clone()).filter(|g| !g.is_empty()),
                category: fact.category.clone(),
                exotic: fact.exotic,
                rating,
                specializations: specializations.into_iter().collect(),
                name,
                karma: 0,
                free: 0,
                free_karma: 0,
            });
        }
        Ok(())
    }

    async fn magic(&mut self, data: &Value) -> DataResult<()> {
        let edition = self.draft.edition;
        for node in many(data, "/spells/spell") {
            let (name, choice) = named(node);
            if self
                .draft
                .spells
                .iter()
                .any(|s| s.name == name && s.choice == choice)
            {
                continue;
            }
            let found = shop::describe(self.pool, edition, SPELL, &name).await;
            let Some(found) = self.found(SPELL, &name, found)? else {
                continue;
            };
            let spell = Spell::new((self.new_id)(), found.data).map_err(DataError::Invalid)?;
            self.contents
                .push(say!("{name}", name = self::name(SPELL, &name)));
            self.draft.spells.push(Spell { choice, ..spell });
        }
        for node in many(data, "/powers/power") {
            let (name, choice) = named(node);
            let found = shop::describe(self.pool, edition, ADEPT, &name).await;
            let Some(found) = self.found(ADEPT, &name, found)? else {
                continue;
            };
            let power = AdeptPower::new((self.new_id)(), found.data).map_err(DataError::Invalid)?;
            let rating = match power.levels {
                true => number(node, "rating").unwrap_or(1).max(1),
                false => power.rating,
            };
            let power = AdeptPower {
                choice,
                rating,
                ..power
            };
            let same = |p: &AdeptPower| p.name == power.name && p.choice == power.choice;
            let had = self.draft.adept_powers.iter().find(|p| same(p));
            self.lowered(self::name(ADEPT, &name), had.map(|p| p.rating), rating);
            self.draft.adept_powers.retain(|p| !same(p));
            let levels = power.levels.then(|| rating.into_arg());
            let called = Some(self::name(ADEPT, &name));
            self.contents.push(in_a_row([called, levels]));
            self.draft.adept_powers.push(power);
        }
        for node in many(data, "/programs/program") {
            let (name, choice) = named(node);
            let kind = match edition {
                Edition::SR4 => "programs/programs",
                _ => "complexforms/complexforms",
            };
            let found = shop::describe(self.pool, edition, kind, &name).await;
            let Some(found) = self.found(kind, &name, found)? else {
                continue;
            };
            let form = ComplexForm::new((self.new_id)(), found.data).map_err(DataError::Invalid)?;
            let rating = match form.rating {
                0 => 0,
                least => number(node, "rating").unwrap_or(least).min(6),
            };
            let mut had = self.draft.complex_forms.iter();
            let had = had.find(|f| f.name == name && f.choice == choice);
            self.lowered(self::name(kind, &name), had.map(|f| f.rating), rating);
            self.draft
                .complex_forms
                .retain(|f| f.name != name || f.choice != choice);
            self.contents.push(rated(kind, &name, rating));
            self.draft.complex_forms.push(ComplexForm {
                choice,
                rating,
                ..form
            });
        }
        for node in many(data, "/spirits/spirit") {
            let (name, _) = named(node);
            // Only SR4 has kits with spirits. They write "Air Spirit", traditions "Spirit of Air".
            let name = match name.strip_suffix(" Spirit") {
                Some(of) => format!("Spirit of {of}"),
                None => name,
            };
            let force = number(node, "force").unwrap_or(1);
            let services = number(node, "services").unwrap_or(1);
            self.contents.push(say!(
                "{name} {force}, services: {services}",
                name = self::name("", &name),
                force,
                services
            ));
            self.draft.items.push(OwnedItem {
                id: (self.new_id)(),
                kind: SPIRIT.to_string(),
                name,
                rating: force.into(),
                quantity: services.into(),
                bonded: true,
                data: json!({}),
                ..Default::default()
            });
        }
        Ok(())
    }

    /// What it comes to, compared with the character without it.
    fn finish(mut self, before: &CharacterDraft) -> PackOffer {
        let after = &self.draft;
        let problems = |d: &CharacterDraft| {
            let mut out = fit::problems(&d.items, d.rules());
            if !self.career {
                out.extend(availability::problems(d));
            }
            out
        };
        let known = problems(before);
        let now = problems(after).into_iter();
        self.notes.extend(now.filter(|n| !known.contains(n)));
        let known = books::others(&before.as_base());
        let others = books::others(&after.as_base()).into_iter();
        let others = others.filter(|o| !known.contains(o));
        let others = others.map(|o| {
            say!(
                "{name} is from {book}, which isn't in use.",
                name = name("", o.name),
                book = o.source
            )
        });
        let mut refused: Vec<Said> = others.collect();
        if self.contents.is_empty() {
            refused.push(say!("There is nothing in it."));
        }
        let art = |i: &&OwnedItem| i.kind == ART && self.contents.iter().any(|c| *c == i.name);
        if !self.arts.is_empty() && !after.items.iter().any(|i| art(&i)) {
            refused.push(say!("Choose its martial art."));
        }
        let mut costs = after.item_costs();
        costs.retain(|id, _| !before.items.iter().any(|i| i.id == *id));
        let essence = before.essence().essence.0 - after.essence().essence.0;
        let cost = after.items_price().0 - before.items_price().0;
        if let Some(printed) = self.printed.filter(|p| (p - cost).abs() >= 1.0) {
            self.notes.push(say!(
                "The book says {printed}¥, but its parts cost {cost}¥.",
                printed,
                cost = cost.round()
            ));
        }
        PackOffer {
            cost,
            essence,
            contents: self.contents,
            costs,
            arts: self.arts,
            notes: self.notes,
            refused,
            draft: self.draft,
        }
    }
}

fn filling<'a>(
    pool: &'a SqlitePool,
    draft: &CharacterDraft,
    new_id: &'a mut (dyn FnMut() -> String + Send),
) -> Filling<'a> {
    Filling {
        pool,
        draft: draft.clone(),
        new_id,
        contents: vec![],
        notes: vec![],
        arts: vec![],
        printed: None,
        career: false,
    }
}

/// The character with one of the game data's kits. `art`: the martial art chosen for it, if it asks.
pub async fn offer(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    id: &str,
    art: &str,
    new_id: &mut (dyn FnMut() -> String + Send),
) -> DataResult<PackOffer> {
    let all = catalog::listed(pool, draft.edition, PACK).await?;
    let pack = all.into_iter().find(|p| p.id == id);
    let pack = pack.ok_or_else(|| DataError::Invalid(format!("there is no kit {id}")))?;
    let data = &pack.data;
    let mut kit = filling(pool, draft, new_id);
    kit.fill(data, art).await?;
    // As many points as the gear costs, unless the player set a number.
    if let (Some(points), Ok(more)) = (
        kit.draft.purchases.nuyen_points,
        text(data, "nuyenbp").parse::<i32>(),
    ) {
        let karma = kit
            .draft
            .build
            .as_ref()
            .is_some_and(|b| b.method == BuildMethod::Karma);
        let times = if draft.edition == Edition::SR4 && karma {
            2
        } else {
            1
        };
        kit.draft.purchases.nuyen_points = Some(points.saturating_add(more.saturating_mul(times)));
    }
    Ok(kit.finish(draft))
}

/// Files of what can be kept as a kit: things, but not spirits or lessons.
const BELONGINGS: [&str; 8] = [
    "armor",
    "weapons",
    "cyberware",
    "bioware",
    "gear",
    "vehicles",
    "lifestyles",
    "drugs",
];

/// Those of the character's belongings that can be kept as a kit.
pub fn belongings(items: &[OwnedItem]) -> Vec<OwnedItem> {
    let own = |i: &&OwnedItem| {
        BELONGINGS.contains(&i.file())
            && !i.id.starts_with(personafix_core::model::qualities::GRANTED)
    };
    items.iter().filter(own).cloned().collect()
}

/// The character with copies of these items: a kit of the player's own.
pub fn offer_items(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    items: &[OwnedItem],
    career: bool,
    new_id: &mut (dyn FnMut() -> String + Send),
) -> PackOffer {
    fn renew(
        item: &mut OwnedItem,
        new_id: &mut (dyn FnMut() -> String + Send),
        ids: &mut HashMap<String, String>,
    ) {
        let id = new_id();
        ids.insert(std::mem::replace(&mut item.id, id.clone()), id);
        item.children.iter_mut().for_each(|c| renew(c, new_id, ids));
    }
    /// What is loaded is the copy too.
    fn reload(item: &mut OwnedItem, ids: &HashMap<String, String>) {
        item.loaded = ids.get(&item.loaded).cloned().unwrap_or_default();
        item.children.iter_mut().for_each(|c| reload(c, ids));
    }
    let mut items = belongings(items);
    let mut kit = filling(pool, draft, new_id);
    kit.career = career;
    let mut ids = HashMap::new();
    items
        .iter_mut()
        .for_each(|i| renew(i, kit.new_id, &mut ids));
    items.iter_mut().for_each(|i| reload(i, &ids));
    kit.contents = items.iter().map(shown).collect();
    kit.draft.items.extend(items);
    kit.finish(draft)
}

pub mod recurring;

#[cfg(test)]
mod tests;
