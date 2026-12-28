//! The character as Chummer5a exports it to JSON. FoundryVTT's system for SR5 and two of Roll20's
//! sheets read that.

use std::collections::{BTreeMap, HashMap};

use base64::{Engine, engine::general_purpose::STANDARD};
use personafix_core::engine::arms::WeaponStats;
use personafix_core::engine::availability;
use personafix_core::engine::essence;
use personafix_core::engine::expr::{self, CapacityUse};
use personafix_core::engine::prices::{self, Modifiers};
use personafix_core::engine::resonance::{ECHO, SPRITE};
use personafix_core::model::{
    attributes::Attributes,
    character::ComputedCharacter,
    details::Extras,
    edition::Edition,
    items::OwnedItem,
    magic::{MagicTradition, SpellCategory, SpellType},
    people::Standing,
    qualities::QualityType,
    said::{Joint, Said, list as list_of},
};
use personafix_core::rules::martial_arts::ART;
use personafix_core::say;
use serde_json::{Value, json};

use super::{Entry, Made, disarm, list};
use crate::export::people::uuid_of;
use crate::own_notes;

pub(super) fn file(
    c: &ComputedCharacter,
    unloaded: &[WeaponStats],
    extras: &Extras,
) -> Result<Made, Said> {
    let made = Sheet::new(c, unloaded, extras)?;
    let mut file = json!({
        "?xml": {"@version": "1.0", "@encoding": "utf-8"},
        "characters": {"character": made.character()},
    });
    disarm(&mut file);
    Ok(Made {
        text: in_order(format!("{file:#}")),
        notes: made.notes(),
    })
}

/// One sheet strings them together as they stand in the file, and the rest of it is sorted.
const BANDS: [&str; 4] = ["short", "medium", "long", "extreme"];

/// A name that is sorted by its place. The sign before it is in no text of the character.
fn in_place(n: usize, band: &str) -> String {
    format!("\u{1}{n}{band}")
}

fn in_order(mut text: String) -> String {
    for (n, band) in BANDS.iter().enumerate() {
        let sorted = Value::String(in_place(n, band)).to_string();
        text = text.replace(&format!("{sorted}:"), &format!("\"{band}\":"));
    }
    text
}

/// What each thing costs with all that is in it, and how hard it is to get, by its id. Whatever
/// couldn't be worked out isn't there.
#[derive(Default)]
struct Worths {
    prices: HashMap<String, f64>,
    availability: HashMap<String, String>,
}

impl Worths {
    fn of(c: &ComputedCharacter) -> Self {
        let edition = c.base.edition;
        let modifiers = Modifiers::from_effects(&c.effects, edition);
        let modifiers = prices::prepare(&c.base.items, &modifiers);
        let mut out = Worths::default();
        for item in &c.base.items {
            let price = |item: &OwnedItem| prices::total(item, &modifiers, edition).ok();
            if let Some(all) = price(item) {
                out.prices.insert(item.id.clone(), all);
                // Many prices of parts depend on what they are in: they are what it costs less
                // without them.
                let mut parts = vec![];
                ids(&item.children, &mut parts);
                for id in parts {
                    let mut rest = item.clone();
                    remove(&mut rest.children, &id);
                    if let Some(rest) = price(&rest) {
                        out.prices.insert(id, (all - rest) / item.quantity.max(1.0));
                    }
                }
            }
            out.availability(item, None, None, edition);
        }
        out
    }

    fn availability(
        &mut self,
        item: &OwnedItem,
        holder: Option<&OwnedItem>,
        vehicle: Option<&OwnedItem>,
        edition: Edition,
    ) {
        if let Ok(all) = availability::total(item, holder, vehicle, edition) {
            let shown = availability::shown(all);
            self.availability.insert(item.id.clone(), shown);
        }
        let vehicle = match item.kind.as_str() {
            "vehicles/vehicles" => Some(item),
            _ => vehicle,
        };
        for part in &item.children {
            self.availability(part, Some(item), vehicle, edition);
        }
    }
}

fn ids(items: &[OwnedItem], out: &mut Vec<String>) {
    for item in items {
        out.push(item.id.clone());
        ids(&item.children, out);
    }
}

fn remove(items: &mut Vec<OwnedItem>, id: &str) {
    items.retain(|i| i.id != id);
    for item in items {
        remove(&mut item.children, id);
    }
}

pub(super) struct Sheet<'a> {
    pub(super) c: &'a ComputedCharacter,
    pub(super) unloaded: &'a [WeaponStats],
    pub(super) extras: &'a Extras,
    /// What each augmentation took, in hundredths, by its id.
    essence: BTreeMap<String, i32>,
    worths: Worths,
}

type Attribute = (&'static str, fn(&Attributes) -> u8);

/// Body has to be the first and Willpower the eighth: one of the sheets counts.
const ATTRIBUTES: [Attribute; 9] = [
    ("BOD", |a| a.body),
    ("AGI", |a| a.agility),
    ("REA", |a| a.reaction),
    ("STR", |a| a.strength),
    ("CHA", |a| a.charisma),
    ("INT", |a| a.intuition),
    ("LOG", |a| a.logic),
    ("WIL", |a| a.willpower),
    ("EDG", |a| a.edge),
];

const METAMAGIC: &str = "metamagic/metamagics";
const SPIRIT: &str = "traditions/spirits";
const EXOTIC: &str = "Exotic ";
/// The entry in the books, by which FoundryVTT looks for its own. Without one it goes by the name.
fn entry_of(catalog_id: &str, data: Option<&Value>) -> String {
    let field = |name: &str| data.and_then(|d| d[name].as_str()).unwrap_or_default();
    let known = [catalog_id, field("sourceid"), field("id")];
    let known = known.into_iter().find(|id| !id.is_empty());
    known.unwrap_or_default().to_string()
}

const DEVICES: [&str; 3] = ["Commlinks", "Cyberdecks", "Rigger Command Consoles"];
const PROGRAMS: [&str; 3] = ["Common Programs", "Hacking Programs", "Software"];

fn program(item: &OwnedItem) -> bool {
    item.kind == "gear/gears" && PROGRAMS.contains(&item.field("category"))
}

/// "12" for what it has room for, "[2]" for the room it takes.
fn capacity(item: &OwnedItem) -> String {
    let rating = [("Rating", f64::from(item.rating))];
    match expr::capacity(item.field("capacity"), &rating) {
        Ok(expr::Capacity {
            uses: CapacityUse::Fixed(uses),
            ..
        }) if uses > 0.0 => format!("[{}]", plain(uses)),
        Ok(room) => plain(room.provides),
        Err(_) => "0".to_string(),
    }
}

pub(super) fn plain(number: f64) -> String {
    // The importers take three decimals for thousands.
    let number = (number * 100.0).round() / 100.0;
    number.to_string()
}

fn signed(ap: &str) -> &str {
    if ap.is_empty() || ap == "0" { "-" } else { ap }
}

/// What ammunition does to a weapon.
fn bonuses(out: &mut Entry, ammunition: &OwnedItem) {
    let bonus = &ammunition.data["weaponbonus"];
    let text = |name: &str| bonus[name].as_str().unwrap_or_default().to_string();
    let first = |instead: &str, usual: String| match text(instead) {
        instead if instead.is_empty() => usual,
        instead => instead,
    };
    let more = |name: &str| match text(name) {
        n if n.starts_with(|c: char| c.is_ascii_digit()) => format!("+{n}"),
        n => n,
    };
    let damage = format!("{}{}", more("damage"), text("damagetype"));
    let damage = first("damagereplace", damage);
    for (field, value) in [
        ("weaponbonusdamage", damage),
        ("weaponbonusap", first("apreplace", text("ap"))),
        ("weaponbonusacc", first("accuracyreplace", text("accuracy"))),
    ] {
        // The importers only look at those that are there.
        if !value.is_empty() {
            out.both(field, value);
        }
    }
}

impl<'a> Sheet<'a> {
    pub(super) fn new(
        c: &'a ComputedCharacter,
        unloaded: &'a [WeaponStats],
        extras: &'a Extras,
    ) -> Result<Self, Said> {
        if c.pools.skills.is_empty() {
            return Err(say!(
                "The game data isn't loaded, and the dice pools need it"
            ));
        }
        Ok(Self {
            c,
            extras,
            unloaded,
            worths: Worths::of(c),
            essence: essence::paid(&c.base),
        })
    }

    pub(super) fn availability(&self, item: &OwnedItem) -> &str {
        let known = self.worths.availability.get(&item.id);
        known.map_or("0", String::as_str)
    }

    /// What an augmentation took, with its parts, in hundredths.
    pub(super) fn essence_of(&self, item: &OwnedItem) -> i32 {
        self.essence.get(&item.id).copied().unwrap_or(0)
    }

    fn character(&self) -> Value {
        let base = &self.c.base;
        let details = &self.extras.details;
        let mut out = Entry::default();
        out.set("name", &base.name).set("alias", &details.alias);
        out.both("metatype", base.metatype.name());
        let limits = base.racial_limits.as_ref();
        let variant = limits.and_then(|l| l.metavariant.as_deref());
        out.both("metavariant", variant.unwrap_or_default());
        for (field, text) in [
            ("playername", &details.player),
            ("gender", &details.sex),
            ("sex", &details.sex),
            ("age", &details.age),
            ("height", &details.height),
            ("weight", &details.weight),
            ("eyes", &details.eyes),
            ("hair", &details.hair),
            ("skin", &details.skin),
            ("concept", &details.concept),
            ("description", &details.description),
            ("background", &details.background),
            ("gamenotes", &details.game_notes),
            ("groupname", &details.group_name),
            ("groupnotes", &details.group_notes),
        ] {
            out.set(field, text);
        }
        out.set("notes", own_notes(&base.notes));
        // Only the picture of the character itself.
        let mut pictures = self.extras.portraits.iter();
        let picture = pictures.find(|p| p.contact_id.is_empty());
        let picture = picture.map(|p| STANDARD.encode(&p.data));
        out.set("mainmugshotbase64", picture.unwrap_or_default());
        out.flag("hasothermugshots", false);

        self.talents(&mut out);
        self.numbers(&mut out);
        out.0.insert("attributes".into(), self.attributes());
        out.0.insert("skills".into(), self.skills());
        self.things(&mut out);
        out.done()
    }

    fn talents(&self, out: &mut Entry) {
        use MagicTradition as T;
        let (c, talent) = (self.c, self.c.base.magic_tradition);
        let adept = matches!(talent, Some(T::Adept | T::MysticAdept | T::AlternateMystic));
        let technomancer = talent == Some(T::Technomancer);
        out.flag("adept", adept);
        let magician = match talent {
            Some(T::Adept | T::Technomancer | T::Explorer | T::Aware) | None => false,
            Some(
                T::Magician
                | T::MysticAdept
                | T::AlternateMystic
                | T::AspectedSorcery
                | T::AspectedConjuring
                | T::AspectedEnchanting
                | T::Apprentice
                | T::Enchanter,
            ) => true,
        };
        out.flag("magician", magician);
        out.flag("technomancer", technomancer);
        out.flag("ai", c.ai.is_some());
        let limits = c.base.racial_limits.as_ref();
        out.flag("critter", limits.is_some_and(|l| l.critter.is_some()));
        out.flag("magenabled", c.base.attributes.magic.is_some());
        out.flag("resenabled", c.base.attributes.resonance.is_some());
        out.text("initiategrade", c.initiation_grade);
        out.text("submersiongrade", c.submersion_grade);
        let grades = |last: u8, technomancer: bool| {
            (1..=last).map(move |n| {
                let mut one = Entry::default();
                one.text("grade", n).flag("technomancer", technomancer);
                one
            })
        };
        let grades = grades(c.initiation_grade, false).chain(grades(c.submersion_grade, true));
        out.list("initiationgrade", "initiationgrade", grades.collect());

        // One of the sheets takes the second attribute of what is there, and needs both.
        if !c.magic.drain_attributes.is_empty() {
            let mut tradition = Entry::default();
            let name = c.base.tradition_name.as_deref().unwrap_or_default();
            tradition.both("name", name).both("fullname", name);
            let mut codes = c.magic.drain_attributes.clone();
            codes.sort_by_key(|code| code != "WIL");
            tradition.both("drainattributes", codes.join(" + "));
            // FoundryVTT looks for the one beside "willpower", which it only finds in this list.
            let name = |code: String| match code.as_str() {
                "WIL" => "willpower".to_string(),
                _ => code,
            };
            let names: Vec<_> = codes.into_iter().map(name).collect();
            let list = json!({"attr": names});
            tradition.0.insert("drainattribute".into(), list);
            for spirit in c.magic.spirits.iter().filter(|s| !s.category.is_empty()) {
                let field = format!("spirit{}", spirit.category.to_lowercase());
                tradition.both(&field, &spirit.name);
            }
            out.0.insert("tradition".into(), tradition.done());
        }
    }

    fn numbers(&self, out: &mut Entry) {
        let c = self.c;
        out.flag("created", true);
        out.text("karma", c.total_karma_earned - c.total_karma_spent);
        out.text("totalkarma", c.people.career_karma);
        out.text("nuyen", c.nuyen);
        let total = &c.computed_attributes;
        let essence = plain(f64::from(total.essence) / 100.0);
        out.text("totaless", essence);
        for limit in &c.pools.limits {
            let field = format!("limit{}", limit.name.to_lowercase());
            out.text(&field, limit.value);
        }
        for (field, name) in [
            ("composure", "Composure"),
            ("judgeintentions", "Judge intentions"),
            ("memory", "Memory"),
            ("liftandcarry", "Lift and carry"),
            ("indirectdefenseresist", "Defense"),
            ("dodge", "Defense"),
            ("surprise", "Surprise"),
            ("armordicephysical", "Resist damage"),
            ("armordicestun", "Resist damage"),
        ] {
            if let Some(test) = c.pools.tests.iter().find(|t| t.name == name) {
                out.text(field, test.value);
            }
        }
        out.text("armor", c.effective_armor);
        out.text("physicalcm", c.physical_condition_monitor);
        out.text("stuncm", c.stun_condition_monitor);
        out.text("physicalcmfilled", c.condition.physical);
        out.text("stuncmfilled", c.condition.stun);
        // The game gives Body in boxes, and one of the sheets takes the box that kills with them.
        out.text("cmoverflow", i32::from(total.body) + 1);
        out.text("cmthreshold", c.pools.wound_step);
        for field in [
            "cmthresholdoffset",
            "physicalcmthresholdoffset",
            "stuncmthresholdoffset",
        ] {
            out.text(field, c.pools.wound_offset);
        }
        let own = i32::from(total.reaction) + i32::from(total.intuition);
        out.text("initvalue", c.initiative);
        out.text("initdice", c.initiative_dice);
        out.text("initbonus", c.initiative - own);
        out.text(
            "init",
            format!("{} + {}d6", c.initiative, c.initiative_dice),
        );
        if let Some(astral) = &c.magic.astral {
            out.text("astralinitvalue", astral.score);
            out.text("astralinitdice", astral.dice);
        }
        for one in &c.matrix.initiative {
            let mode = match one.mode.as_str() {
                "AR" => "matrixar",
                "Cold sim" => "matrixcold",
                "Hot sim" => "matrixhot",
                _ => continue,
            };
            out.text(&format!("{mode}initvalue"), one.score);
            out.text(&format!("{mode}initdice"), one.dice);
        }
        for (what, field) in [
            (Standing::StreetCred, "streetcred"),
            (Standing::Notoriety, "notoriety"),
            (Standing::PublicAwareness, "publicawareness"),
        ] {
            let mut scores = c.people.scores.iter();
            let score = scores.find(|s| s.what == what).map_or(0, |s| s.total);
            for start in ["", "calculated", "total"] {
                out.text(&format!("{start}{field}"), score);
            }
        }
        for (field, way) in [
            ("movementwalk", "Ground"),
            ("movementswim", "Swim"),
            ("movementfly", "Fly"),
        ] {
            let mut ways = c.movement.iter();
            let found = ways.find(|m| m.way == way);
            let text = found.map_or("0".to_string(), |m| {
                let [walk, run, more] = [m.walk, m.run, m.sprint].map(plain);
                format!("{walk}/{run}, {more}m / hit")
            });
            out.text(field, text);
        }
    }

    pub(super) fn attribute(&self, code: &str) -> i32 {
        let total = &self.c.computed_attributes;
        let special = match code {
            "MAG" => total.magic,
            "RES" => total.resonance,
            _ => None,
        };
        let usual = ATTRIBUTES.iter().find(|(name, _)| *name == code);
        let usual = usual.map(|(_, of)| of(total));
        i32::from(usual.or(special).unwrap_or(0))
    }

    fn attributes(&self) -> Value {
        let (own, total) = (&self.c.base.attributes, &self.c.computed_attributes);
        let one = |code: &str, base: String, total: String| {
            let mut out = Entry::default();
            out.both("name", code)
                .text("base", base)
                .text("total", total);
            out.text("metatypecategory", "Standard");
            out.done()
        };
        let mut all: Vec<Value> = ATTRIBUTES
            .iter()
            .map(|(code, of)| one(code, of(own).to_string(), of(total).to_string()))
            .collect();
        // Whoever has a line for Resonance is taken for a technomancer.
        for (code, own, total) in [
            ("MAG", own.magic, total.magic),
            ("RES", own.resonance, total.resonance),
        ] {
            if let Some(own) = own {
                all.push(one(code, own.to_string(), total.unwrap_or(0).to_string()));
            }
        }
        let essence = plain(f64::from(total.essence) / 100.0);
        all.push(one("ESS", "6".to_string(), essence));
        json!([null, {"attributecategory_english": "Standard", "attribute": all}])
    }

    fn skills(&self) -> Value {
        let base = &self.c.base;
        let mut all = vec![];
        // One of the sheets mixes them up if they share a name, and keeps the last.
        let (known, active): (Vec<_>, Vec<_>) =
            self.c.pools.skills.iter().partition(|p| p.knowledge);
        for pool in known.into_iter().chain(active) {
            let mut out = Entry::default();
            let known = base.knowledge_skills.iter().find(|k| k.name == pool.name);
            let known = known.filter(|_| pool.knowledge);
            let trained = base
                .skills
                .iter()
                .find(|s| s.name == pool.name || (s.exotic && pool.name.starts_with(&s.name)));
            // "Exotic Melee Weapon (Whip)"
            let exotic = !pool.knowledge && pool.name.starts_with(EXOTIC);
            let (name, what) = match pool.name.split_once(" (") {
                Some((name, what)) if exotic => (name, what.trim_end_matches(')')),
                _ => (pool.name.as_str(), ""),
            };
            out.text("guid", uuid_of(&pool.name));
            out.text("name", &pool.name).text("name_english", name);
            let category = match known {
                Some(k) => k.category.as_str(),
                None => trained.map_or("", |s| s.category.as_str()),
            };
            out.both("skillcategory", category);
            let mut groups = base.skill_groups.iter();
            let group = groups.find(|g| g.skills.iter().any(|s| s == name));
            out.both("skillgroup", group.map_or("", |g| g.name.as_str()));
            out.flag("grouped", group.is_some_and(|g| g.rating > 0));
            out.flag("knowledge", pool.knowledge);
            out.flag("exotic", exotic);
            out.flag("default", pool.pool.is_some());
            let native = known.is_some_and(|k| k.native);
            out.flag("islanguage", category == "Language");
            out.flag("isnativelanguage", native);
            out.text("rating", pool.rating);
            out.text("base", pool.rating).text("karma", 0);
            out.text("ratingmod", pool.bonus).text("poolmod", 0);
            // Whoever never learned it has a die less, which isn't the attribute's.
            let own = match pool.pool {
                Some(all) if pool.rating > 0 => all - pool.rating - pool.bonus,
                _ => self.attribute(&pool.attribute),
            };
            out.text("attributemod", own);
            out.text("total", pool.pool.unwrap_or(0));
            out.text("attribute", &pool.attribute);
            out.text("displayattribute", &pool.attribute);
            let names: Vec<_> = pool
                .specializations
                .iter()
                .map(|s| s.name.as_str())
                .collect();
            let spec = if exotic {
                what.to_string()
            } else {
                names.join(", ")
            };
            out.set("spec", &spec);
            let mut specs = vec![];
            for s in pool.specializations.iter().filter(|_| !exotic) {
                let mut one = Entry::default();
                one.text("guid", uuid_of(&s.name)).text("name", &s.name);
                one.flag("free", s.free).flag("expertise", s.bonus > 2);
                one.text("specbonus", s.bonus);
                specs.push(one);
            }
            out.list("skillspecializations", "skillspecialization", specs);
            // An older name for it, with one entry, which one of the sheets still looks for.
            if !exotic && !spec.is_empty() {
                let one = json!({"skillspecialization": {"name": spec}});
                out.0.insert("skillspecialization".into(), one);
            }
            all.push(out);
        }
        let mut groups = vec![];
        for g in base.skill_groups.iter().filter(|g| g.rating > 0) {
            let mut out = Entry::default();
            out.text("guid", uuid_of(&g.name)).both("name", &g.name);
            out.text("rating", g.rating).text("base", g.rating);
            out.text("karma", 0).flag("isbroken", false);
            groups.push(out);
        }
        let mut out = list("skill", all);
        if let Value::Object(groups) = list("skillgroup", groups) {
            out.as_object_mut()
                .expect("there are skills")
                .extend(groups);
        }
        out
    }

    /// What every thing has.
    fn thing(&self, item: &OwnedItem) -> Entry {
        let mut out = Entry::default();
        out.text("guid", uuid_of(&item.id));
        out.set("sourceid", entry_of(&item.catalog_id, Some(&item.data)));
        out.both("name", &item.name);
        let mut full = item.called().to_string();
        if !item.choice.is_empty() {
            full.push_str(&format!(" ({})", item.choice));
        }
        out.both("fullname", &full).set("fullname_noqty", &full);
        out.both("category", item.field("category"));
        out.text("rating", item.rating);
        out.set("extra", &item.choice).set("location", &item.stored);
        out.set("source", item.field("source"))
            .set("page", item.field("page"));
        out.flag("equipped", item.equipped);
        out.flag("wirelesson", item.wireless);
        out.flag("included", item.included);
        // With its grade and parts: FoundryVTT takes the grade's share off again.
        out.both("avail", self.availability(item));
        let price = self.price(item);
        let inside: f64 = item.children.iter().map(|child| self.price(child)).sum();
        out.text("cost", plain(price));
        let own = (price / item.quantity.max(1.0) - inside).max(0.0);
        out.text("owncost", plain(own));
        out.set("notes", self.extras.note(&item.id, item.field("guid")));
        self.device(&mut out, item);
        out
    }

    pub(super) fn price(&self, item: &OwnedItem) -> f64 {
        self.worths.prices.get(&item.id).copied().unwrap_or(0.0)
    }

    fn device(&self, out: &mut Entry, item: &OwnedItem) {
        let device = self.c.matrix.devices.iter().find(|d| d.item_id == item.id);
        for (field, name) in [
            ("attack", "Attack"),
            ("sleaze", "Sleaze"),
            ("dataprocessing", "Data Processing"),
            ("firewall", "Firewall"),
        ] {
            let values = device.map_or(&[][..], |d| &d.attributes);
            let value = values.iter().find(|a| a.name == name);
            out.text(field, value.map_or(0, |a| a.value));
        }
        let plain = item.field("devicerating").parse().unwrap_or(0);
        out.text("devicerating", device.map_or(plain, |d| d.device_rating));
        out.text("programlimit", device.map_or(0, |d| d.program_limit));
        if let Some(device) = device {
            out.text("conditionmonitor", device.boxes);
        }
        let kind = item.field("category");
        out.flag("iscommlink", DEVICES.contains(&kind));
        out.flag("isprogram", PROGRAMS.contains(&kind));
        out.flag("isammo", kind == "Ammunition");
        out.flag("issin", item.name == "Fake SIN");
        out.flag("active", device.is_some_and(|d| d.active));
        out.flag("homenode", false);
    }

    pub(super) fn of_kind<'b>(&'b self, kind: &'b str) -> impl Iterator<Item = &'b OwnedItem> {
        self.c.base.items.iter().filter(move |i| i.kind == kind)
    }

    fn all(&self, kinds: &[&str], entry: impl Fn(&OwnedItem) -> Entry) -> Vec<Entry> {
        let items = self.c.base.items.iter();
        let items = items.filter(|i| kinds.contains(&i.kind.as_str()));
        items.map(entry).collect()
    }

    fn inside(&self, item: &OwnedItem, kind: &str) -> Vec<Entry> {
        let children = item.children.iter().filter(|c| c.kind == kind);
        children.map(|child| self.gear(child)).collect()
    }

    pub(super) fn gear(&self, item: &OwnedItem) -> Entry {
        let mut out = self.thing(item);
        // Only gear has it: FoundryVTT works out the price of what has one in another way.
        out.text("qty", plain(item.quantity));
        out.set("gearname", &item.by_hand.name);
        out.flag("bonded", item.bonded);
        if item.data.get("weaponbonus").is_some_and(Value::is_object) {
            bonuses(&mut out, item);
        }
        out.list("children", "gear", self.inside(item, "gear/gears"));
        out
    }

    pub(super) fn qualities(&self) -> Vec<Entry> {
        let mut qualities = vec![];
        for q in &self.c.base.qualities {
            let mut one = Entry::default();
            one.text("guid", uuid_of(&q.id));
            one.set("sourceid", entry_of("", q.data.as_ref()));
            one.both("name", &q.name).both("extra", &q.choice);
            let full = match q.choice.as_str() {
                "" => q.name.clone(),
                choice => format!("{} ({choice})", q.name),
            };
            one.both("fullname", full).text("bp", q.cost);
            let positive = q.quality_type == QualityType::Positive;
            let kind = if positive { "Positive" } else { "Negative" };
            one.both("qualitytype", kind);
            let from = if q.free { "Metatype" } else { "Selected" };
            one.text("qualitysource", from);
            one.flag("metagenic", q.metagenic);
            one.set("source", &q.source).set("page", &q.page);
            one.set("notes", self.extras.quality_note(q));
            qualities.push(one);
        }
        qualities
    }

    fn things(&self, out: &mut Entry) {
        let c = self.c;
        let base = &c.base;
        out.list("qualities", "quality", self.qualities());
        out.list("spells", "spell", self.spells());
        out.list("powers", "power", self.powers());

        let mut forms = vec![];
        for f in &base.complex_forms {
            let mut one = Entry::default();
            one.text("guid", uuid_of(&f.id)).both("name", &f.name);
            one.set("sourceid", entry_of("", f.data.as_ref()));
            one.both("fullname", &f.name).both("duration", &f.duration);
            one.both("fv", &f.fading).both("target", &f.target);
            one.set("source", &f.source).set("page", &f.page);
            one.set("notes", self.extras.note(&f.id, &f.id));
            forms.push(one);
        }
        out.list("complexforms", "complexform", forms);

        let mut powers = vec![];
        for p in &c.critter.powers {
            let mut one = Entry::default();
            one.text("guid", uuid_of(&p.item_id)).both("name", &p.name);
            let full = match p.choice.as_str() {
                "" => p.name.clone(),
                choice => format!("{} ({choice})", p.name),
            };
            one.both("fullname", full).both("extra", &p.choice);
            one.both("category", &p.category).text("rating", p.rating);
            let item = base.items.iter().find(|i| i.id == p.item_id);
            for field in ["type", "action", "range", "duration"] {
                one.both(field, item.map_or("", |i| i.field(field)));
            }
            one.set("source", &p.source).set("page", &p.page);
            powers.push(one);
        }
        out.list("critterpowers", "critterpower", powers);

        let mut learned = self.all(&[METAMAGIC], |i| {
            let mut one = self.thing(i);
            one.text("improvementsource", "Metamagic");
            one
        });
        learned.extend(self.all(&[ECHO], |i| {
            let mut one = self.thing(i);
            one.text("improvementsource", "Echo");
            one
        }));
        out.list("metamagics", "metamagic", learned);
        let mentors = self.all(&["mentors/mentors", "paragons/mentors"], |i| self.thing(i));
        out.list("mentorspirits", "mentorspirit", mentors);

        let arts = self.of_kind(ART).map(|art| {
            let mut one = self.thing(art);
            let techniques = art.children.iter().map(|t| self.thing(t)).collect();
            one.list("martialarttechniques", "martialarttechnique", techniques);
            one
        });
        out.list("martialarts", "martialart", arts.collect());

        out.list("contacts", "contact", self.contacts());
        out.list("lifestyles", "lifestyle", self.homes());
        out.list("armors", "armor", self.armors());
        out.list("weapons", "weapon", self.weapons());
        let ware = ["cyberware/cyberwares", "bioware/biowares"];
        out.list("cyberwares", "cyberware", self.all(&ware, |i| self.ware(i)));
        out.list("vehicles", "vehicle", self.vehicles());

        // One importer looks for programs in a device, one beside it and one in both places: they
        // are taken out of it.
        let mut gears = self.all(&["gear/gears"], |i| {
            let (programs, rest): (Vec<_>, Vec<_>) = i.children.iter().partition(|c| program(c));
            if programs.is_empty() {
                return self.gear(i);
            }
            let price: f64 = programs.iter().map(|p| self.price(p)).sum();
            let mut one = self.gear(i);
            let left = self.price(i) - price * i.quantity.max(1.0);
            one.text("cost", plain(left.max(0.0)));
            let rest = rest.into_iter().filter(|c| c.kind == "gear/gears");
            one.list("children", "gear", rest.map(|c| self.gear(c)).collect());
            one
        });
        // Nobody reads the list of drugs.
        gears.extend(self.all(&["drugs/drugs"], |i| self.gear(i)));
        for device in self.of_kind("gear/gears") {
            gears.extend(
                device
                    .children
                    .iter()
                    .filter(|p| program(p))
                    .map(|p| self.gear(p)),
            );
        }
        out.list("gears", "gear", gears);
    }

    pub(super) fn spells(&self) -> Vec<Entry> {
        let mut all = vec![];
        for (n, s) in self.c.base.spells.iter().enumerate() {
            let mut one = Entry::default();
            one.text("guid", uuid_of(&s.id)).both("name", &s.name);
            one.set("sourceid", entry_of("", s.data.as_ref()));
            let full = match s.choice.as_str() {
                "" => s.name.clone(),
                choice => format!("{} ({choice})", s.name),
            };
            one.both("fullname", full).set("extra", &s.choice);
            let category = match s.category {
                SpellCategory::Combat => "Combat",
                SpellCategory::Detection => "Detection",
                SpellCategory::Health => "Health",
                SpellCategory::Illusion => "Illusion",
                SpellCategory::Manipulation => "Manipulation",
                SpellCategory::Rituals | SpellCategory::GeomancyRitual => "Rituals",
                SpellCategory::Enchantments => "Enchantments",
            };
            one.both("category", category);
            let mana = s.spell_type == SpellType::Mana;
            one.both("type", if mana { "M" } else { "P" });
            for (field, text) in [
                ("range", &s.range),
                ("damage", &s.damage),
                ("duration", &s.duration),
                ("dv", &s.drain),
            ] {
                let text = if text.is_empty() { "None" } else { text };
                one.both(field, text);
            }
            one.both("descriptors", &s.descriptors);
            one.flag("alchemy", s.alchemical).flag("limited", s.limited);
            one.flag("barehandedadept", s.barehanded);
            let casting = self.c.magic.spells.get(n).and_then(|c| c.pool);
            one.text("dicepool", casting.unwrap_or(0));
            one.set("source", &s.source).set("page", &s.page);
            one.set("notes", self.extras.note(&s.id, &s.id));
            all.push(one);
        }
        all
    }

    pub(super) fn powers(&self) -> Vec<Entry> {
        let mut all = vec![];
        for (n, p) in self.c.base.adept_powers.iter().enumerate() {
            let known = self.c.magic.powers.get(n);
            let mut one = Entry::default();
            one.text("guid", uuid_of(&p.id)).both("name", &p.name);
            one.set("sourceid", entry_of("", p.data.as_ref()));
            let full = match p.choice.as_str() {
                "" => p.name.clone(),
                choice => format!("{} ({choice})", p.name),
            };
            one.both("fullname", full).both("extra", &p.choice);
            let points = |hundredths: i32| plain(f64::from(hundredths) / 100.0);
            one.text("pointsperlevel", points(p.cost));
            one.text("rating", known.map_or(i32::from(p.rating), |k| k.level));
            one.text("totalpoints", points(known.map_or(0, |k| k.cost)));
            one.set("source", &p.source).set("page", &p.page);
            one.set("notes", self.extras.note(&p.id, &p.id));
            all.push(one);
        }
        all
    }

    fn contacts(&self) -> Vec<Entry> {
        let mut all = vec![];
        for contact in &self.c.base.contacts {
            let mut one = Entry::default();
            one.text("guid", uuid_of(&contact.id));
            one.set("name", &contact.name)
                .set("role", &contact.archetype);
            one.text("connection", contact.connection);
            one.text("loyalty", contact.loyalty);
            for (field, text) in [
                ("location", &contact.location),
                ("metatype", &contact.metatype),
                ("gender", &contact.gender),
                ("age", &contact.age),
                ("contacttype", &contact.relation),
                ("preferredpayment", &contact.payment),
                ("hobbiesvice", &contact.hobby),
                ("personallife", &contact.personal_life),
                ("notes", &contact.notes),
            ] {
                one.set(field, text);
            }
            let kind = match (contact.enemy, contact.pet) {
                (true, _) => "Enemy",
                (_, true) => "Pet",
                _ => "Contact",
            };
            one.text("type", kind).text("forcedloyalty", 0);
            one.flag("blackmail", contact.blackmail);
            one.flag("family", contact.family);
            all.push(one);
        }
        all
    }

    fn homes(&self) -> Vec<Entry> {
        self.all(&["lifestyles/lifestyles"], |home| {
            let mut one = self.thing(home);
            let base = match home.field("baselifestyle") {
                "" => &home.name,
                base => base,
            };
            one.both("baselifestyle", base);
            let months = home.quantity.max(1.0);
            one.text("months", plain(months));
            one.text("totalmonthlycost", plain(self.price(home) / months));
            one.text("totalcost", plain(self.price(home)));
            // A hundred months pay for it once and for all.
            one.flag("purchased", months >= 100.0);
            let qualities = home.children.iter().map(|q| self.thing(q)).collect();
            one.list("qualities", "quality", qualities);
            one
        })
    }

    fn armors(&self) -> Vec<Entry> {
        let worth = |item: &OwnedItem| {
            let rating = [("Rating", f64::from(item.rating))];
            let own = item.field("armor").trim_start_matches('+');
            expr::evaluate(own, &rating).unwrap_or(0.0)
        };
        self.all(&["armor/armors"], |item| {
            let mut one = self.thing(item);
            let worked_out = self.c.belongings.armor.iter().find(|a| a.id == item.id);
            let own = worked_out.map_or(worth(item), |a| f64::from(a.armor_value));
            let mods = item.children.iter().filter(|c| c.kind == "armor/mods");
            // FoundryVTT takes what they add off again, to count it itself.
            let more: f64 = mods.clone().filter(|m| m.equipped).map(worth).sum();
            // "+2" is worn with others.
            let sign = if item.field("armor").starts_with('+') {
                "+"
            } else {
                ""
            };
            one.text("armor", format!("{sign}{}", plain(own + more)));
            one.set("armorname", &item.by_hand.name);
            let mods = mods.map(|m| {
                let mut one = self.thing(m);
                one.text("armor", plain(worth(m)));
                one
            });
            one.list("armormods", "armormod", mods.collect());
            one.list("gears", "gear", self.inside(item, "gear/gears"));
            one
        })
    }

    fn weapons(&self) -> Vec<Entry> {
        self.c.arms.weapons.iter().map(|w| self.weapon(w)).collect()
    }

    fn weapon(&self, w: &WeaponStats) -> Entry {
        let item = personafix_core::model::items::find(&self.c.base.items, &w.id);
        let mut one = item.map_or_else(Entry::default, |i| self.thing(i));
        one.text("guid", uuid_of(&w.id));
        // The other name is the entry's in the books, under which it is looked up.
        if item.is_none_or(|i| i.name.is_empty()) {
            one.both("name", &w.name).both("fullname", &w.name);
        }
        one.both("category", &w.category);
        let field = |name: &str| item.map_or("", |i| i.field(name));
        let ranged = !w.ranges.is_empty() || field("type") == "Ranged";
        one.text("type", if ranged { "Ranged" } else { "Melee" });
        let empty = self.unloaded.iter().find(|u| u.id == w.id).unwrap_or(w);
        let or = |own: &str, other: &str| {
            let own = if own.is_empty() { other } else { own };
            own.to_string()
        };
        for (name, value, empty) in [
            ("damage", or(&w.damage, "0"), or(&empty.damage, "0")),
            ("ap", signed(&w.ap).to_string(), or(&empty.ap, "0")),
            ("accuracy", or(&w.accuracy, "0"), or(&empty.accuracy, "0")),
        ] {
            one.both(name, &value);
            one.text(&format!("{name}_noammo"), &empty);
            one.text(&format!("{name}_noammo_english"), empty);
            // As it was before any part was fitted, which are listed on their own.
            one.text(&format!("raw{name}"), or(field(name), &value));
        }
        // What the character's own strength does is part of it: one of the sheets takes it off.
        let own = 1 + (self.attribute("STR") + 2) / 3;
        let recoil = w.recoil.as_ref().map_or(own, |r| r.normal);
        one.both("rc", recoil).text("rawrc", or(field("rc"), "0"));
        one.text("reach", w.reach.unwrap_or(0));
        one.text("rawreach", or(field("reach"), "0"));
        one.both("mode", &w.modes).both("ammo", or(&w.ammo, "0"));
        one.text("mode_noammo", &empty.modes)
            .text("mode_english_noammo", &empty.modes);
        one.text("conceal", w.conceal);
        one.text("rawconceal", or(field("conceal"), "0"));
        one.text("dicepool", w.pool.unwrap_or(0));
        one.set("skill", &w.skill);
        let mut ranges = Entry::default();
        let first = w.ranges.first();
        let name = first.map_or("", |r| r.name.as_str());
        ranges.text("name", name);
        for (n, band) in BANDS.iter().enumerate() {
            let meters = first.and_then(|r| r.bands.get(n));
            ranges.set(&in_place(n, band), meters.map_or("", String::as_str));
        }
        one.0.insert("ranges".into(), ranges.done());
        let children = item.map_or(&[][..], |i| &i.children);
        let parts = children.iter().filter(|c| c.kind == "weapons/accessories");
        let parts: Vec<_> = parts.map(|p| self.accessory(p)).collect();
        // One of the sheets looks into it as soon as it is there.
        if !parts.is_empty() {
            one.list("accessories", "accessory", parts);
        }
        self.ammunition(&mut one, w);
        one
    }

    fn accessory(&self, item: &OwnedItem) -> Entry {
        let mut one = self.thing(item);
        // "Top/Under": where it can go. FoundryVTT drops those without a place.
        let mount = item.field("mount").split('/').next().unwrap_or_default();
        one.text("mount", if mount.is_empty() { "None" } else { mount });
        for field in ["accuracy", "rc", "conceal"] {
            let own = item.field(field);
            one.text(field, if own.is_empty() { "0" } else { own });
        }
        one
    }

    /// What is in it, as if it had just been filled: the app doesn't count single shots.
    fn ammunition(&self, one: &mut Entry, w: &WeaponStats) {
        let loaded = personafix_core::model::items::find(&self.c.base.items, &w.loaded);
        let Some(loaded) = loaded.filter(|_| !w.loaded.is_empty()) else {
            one.0.insert("clips".into(), Value::Null);
            return;
        };
        let digits = |c: char| !c.is_ascii_digit();
        let holds = w.ammo.split(digits).find_map(|n| n.parse::<f64>().ok());
        let there = loaded.quantity.min(holds.unwrap_or(loaded.quantity));
        let mut clip = Entry::default();
        clip.text("name", &loaded.name)
            .text("english_name", &loaded.name);
        clip.text("count", plain(there)).set("location", "");
        clip.text("id", uuid_of(&loaded.id));
        let mut bonus = Entry::default();
        bonuses(&mut bonus, loaded);
        clip.0.insert("ammotype".into(), bonus.done());
        one.list("clips", "clip", vec![clip]);
        one.both("currentammo", &loaded.name);
        one.text("availableammo", plain(loaded.quantity));
    }

    pub(super) fn ware(&self, item: &OwnedItem) -> Entry {
        let mut one = self.thing(item);
        // One of the sheets takes the sum of these from 6. Parts are counted with their holder.
        let essence = self.essence_of(item);
        one.text("capacity", capacity(item));
        one.text("ess", format!("{:.2}", f64::from(essence) / 100.0));
        let grade = item.grade.as_ref().map_or("None", |g| g.name.as_str());
        one.text("grade", grade);
        let bio = item.kind == "bioware/biowares";
        one.text(
            "improvementsource",
            if bio { "Bioware" } else { "Cyberware" },
        );
        let parts = item.children.iter().filter(|c| c.is_ware());
        one.list(
            "children",
            "cyberware",
            parts.map(|p| self.ware(p)).collect(),
        );
        one.list("gears", "gear", self.inside(item, "gear/gears"));
        one
    }

    fn vehicles(&self) -> Vec<Entry> {
        let mut all = vec![];
        for v in &self.c.vehicles {
            let item = personafix_core::model::items::find(&self.c.base.items, &v.item_id);
            let mut one = item.map_or_else(Entry::default, |i| self.thing(i));
            one.text("guid", uuid_of(&v.item_id));
            one.both("category", &v.category).flag("isdrone", v.drone);
            let s = &v.stats;
            for (field, on, off) in [
                ("handling", s.handling, s.offroad_handling),
                ("speed", s.speed, s.offroad_speed),
                ("accel", s.accel, s.offroad_accel),
            ] {
                one.text(field, format!("{on}/{off}"));
            }
            for (field, value) in [
                ("body", s.body),
                ("armor", s.armor),
                ("pilot", s.pilot),
                ("sensor", s.sensor),
                ("seats", s.seats),
                ("devicerating", s.device_rating),
                // A device without a list of its own: SR5 core p. 234.
                ("attack", 0),
                ("sleaze", 0),
                ("dataprocessing", s.device_rating),
                ("firewall", s.device_rating),
                ("physicalcm", v.condition_monitor),
                ("matrixcm", v.matrix_monitor.unwrap_or(0)),
            ] {
                one.text(field, value);
            }
            let filled = self.c.condition.vehicles.get(&v.item_id).copied();
            one.text("physicalcmfilled", filled.unwrap_or(0));
            let mut mods = vec![];
            let mut placed = vec![];
            for part in item.map_or(&[][..], |i| &i.children) {
                let mount = part.kind == "vehicles/weaponmounts";
                if !mount && part.kind != "vehicles/mods" {
                    continue;
                }
                let mut one = self.thing(part);
                let mut inside = vec![];
                ids(&part.children, &mut inside);
                // One of the sheets only finds them in what they are mounted on, and one each.
                let gun = v.weapons.iter().find(|w| inside.contains(&w.item_id));
                placed.extend(gun.map(|w| &w.item_id));
                let guns = gun.iter().map(|w| self.weapon(&w.numbers)).collect();
                one.list("weapons", "weapon", guns);
                mods.push(one);
            }
            one.list("mods", "mod", mods);
            if let Some(item) = item {
                one.list("gears", "gear", self.inside(item, "gear/gears"));
            }
            let others = v.weapons.iter().filter(|w| !placed.contains(&&w.item_id));
            let others = others.map(|w| self.weapon(&w.numbers));
            one.list("weapons", "weapon", others.collect());
            all.push(one);
        }
        all
    }

    /// What the importers leave out, and how to use the file.
    fn notes(&self) -> Vec<Said> {
        let c = self.c;
        let mut notes = vec![say!(
            "Saved. FoundryVTT's system \"Shadowrun 5th Edition\" imports the file. On Roll20, paste its text into the importer of the sheet \"Shadowrun 5th Edition\" or \"Shadowrun 5th\"."
        )];
        let mut lost = |there: bool, what: Said| {
            if there {
                notes.push(what);
            }
        };
        let any = |kinds: &[&str]| kinds.iter().any(|k| self.of_kind(k).next().is_some());
        lost(
            !c.base.purchases.allies.is_empty() || any(&[SPIRIT, SPRITE]),
            say!("Spirits and sprites aren't in the file: make them there"),
        );
        lost(
            c.condition.physical + c.condition.stun > 0,
            say!("Damage has to be entered there"),
        );
        lost(
            any(&[ART]),
            say!("FoundryVTT leaves out martial arts and techniques"),
        );
        lost(
            any(&[METAMAGIC, ECHO]) || !c.critter.powers.is_empty(),
            say!(
                "Roll20's sheet \"Shadowrun 5th Edition\" leaves out metamagics, echoes and critter powers"
            ),
        );
        lost(
            c.vehicles.iter().any(|v| !v.weapons.is_empty()),
            say!("Roll20's sheet \"Shadowrun 5th Edition\" leaves out the weapons of vehicles"),
        );
        let items = c.base.items.iter();
        let unpriced = items.filter(|i| !self.worths.prices.contains_key(&i.id));
        let unpriced: Vec<_> = unpriced.map(|i| i.said()).collect();
        if !unpriced.is_empty() {
            let names = list_of(unpriced, Joint::Comma);
            notes.push(say!("No price could be worked out for {names}", names));
        }
        let left = c.computed_attributes.essence;
        let explained = 600 - self.essence.values().sum::<i32>();
        if left != explained {
            notes.push(say!(
                "Essence: FoundryVTT and Roll20's sheet \"Shadowrun 5th\" will show {shown} instead of {essence}",
                shown = plain(f64::from(explained) / 100.0),
                essence = plain(f64::from(left) / 100.0)
            ));
        }
        notes.push(say!(
            "Bonuses for certain situations only aren't in the file. Compare the dice pools once."
        ));
        notes
    }
}
