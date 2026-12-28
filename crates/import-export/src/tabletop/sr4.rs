//! An SR4 character as Chummer prints it to XML, as far as FoundryVTT's module
//! `sr4-chummer-import` reads that for the system `shadowrun4e`.

use base64::{Engine, engine::general_purpose::STANDARD};
use personafix_core::engine::{
    armor,
    arms::WeaponStats,
    magic::{self, MENTOR, SPIRIT},
    pools::SkillPool,
    resonance::{PARAGON, SPRITE, STREAM},
    sheet,
};
use personafix_core::model::{
    character::ComputedCharacter,
    details::Extras,
    items::{self, OwnedItem},
    magic::MagicTradition,
    people::Standing,
    said::{Joint, Said, list, name, names, skill_name},
};
use personafix_core::rules::martial_arts::ART;
use personafix_core::say;
use serde_json::Value;

use super::sr5::{Sheet, plain};
use super::{Entry, Made, disarm};
use crate::export::magic::element;
use crate::export::people::uuid_of;
use crate::own_notes;

pub(super) fn file(
    c: &ComputedCharacter,
    unloaded: &[WeaponStats],
    extras: &Extras,
) -> Result<Made, Said> {
    let sheet = Sr4 {
        sheet: Sheet::new(c, unloaded, extras)?,
    };
    let mut character = sheet.character();
    disarm(&mut character);
    let character = element("character", &character);
    let character =
        character.map_err(|e| say!("The file can't be written: {e}", e = e.to_string()))?;
    Ok(Made {
        text: format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n{character}\n"),
        notes: sheet.notes(),
    })
}

/// What is in a thing, and in that, in the order in which it is shown.
fn everything_in(item: &OwnedItem) -> Vec<&OwnedItem> {
    let inside = item.children.iter();
    let inside = inside.flat_map(|part| std::iter::once(part).chain(everything_in(part)));
    inside.collect()
}

struct Sr4<'a> {
    sheet: Sheet<'a>,
}

/// What the system needs to know of each attribute. Essence and Initiative are worked out there.
const ATTRIBUTES: [&str; 11] = [
    "BOD", "AGI", "REA", "STR", "CHA", "INT", "LOG", "WIL", "EDG", "MAG", "RES",
];

/// The active skills it has, in small letters without spaces. It drops any other without a word.
const SKILLS: &str = "aeronauticsmechanic arcana archery armorer artisan assensing astralcombat automatics automotivemechanic banishing binding blades chemistry climbing clubs compiling computer con counterspelling cybercombat cybertechnology datasearch decompiling demolitions disguise diving dodge electronicwarfare enchanting escapeartist etiquette exoticmeleeweapon exoticrangedweapon firstaid forgery gunnery gymnastics hacking hardware heavyweapons industrialmechanic infiltration instruction intimidation leadership locksmith longarms medicine nauticalmechanic navigation negotiation palming parachuting perception pilotaerospace pilotaircraft pilotanthroform pilotexoticvehicle pilotgroundcraft pilotwatercraft pistols registering ritualspellcasting running shadowing software spellcasting summoning survival swimming throwingweapons tracking unarmedcombat";

fn has_skill(name: &str) -> bool {
    let letters = name.chars().filter(char::is_ascii_alphabetic);
    let name = letters.collect::<String>().to_lowercase();
    SKILLS.split_whitespace().any(|known| known == name)
}

/// By the kind of a weapon the system finds the skill, and others have none. The first of each
/// skill stands for all that it would get wrong, such as grenades and spurs.
const WEAPONS: [(&str, &[&str]); 10] = [
    ("Throwing Weapons", &["Throwing Weapons"]),
    ("Unarmed Combat", &["Unarmed"]),
    ("Blades", &["Blades"]),
    ("Clubs", &["Clubs"]),
    ("Exotic Melee Weapon", &["Exotic Melee Weapons"]),
    ("Exotic Ranged Weapon", &["Exotic Ranged Weapons"]),
    ("Archery", &["Bows", "Crossbows"]),
    (
        "Pistols",
        &["Light Pistols", "Heavy Pistols", "Holdouts", "Tasers"],
    ),
    (
        "Automatics",
        &["Assault Rifles", "Submachine Guns", "Machine Pistols"],
    ),
    (
        "Longarms",
        &[
            "Sports Rifles",
            "Battle Rifles",
            "Sniper Rifles",
            "Shotguns",
        ],
    ),
];

/// Everything else that it knows takes Heavy Weapons.
const HEAVY: [&str; 9] = [
    "Grenade Launchers",
    "Missile Launchers",
    "Mortar Launchers",
    "Light Machine Guns",
    "Medium Machine Guns",
    "Heavy Machine Guns",
    "Assault Cannons",
    "Flamethrowers",
    "Laser Weapons",
];

fn weapon_kind(w: &WeaponStats) -> &str {
    let own = w.category.trim_start_matches("Cyberware ");
    let skill = without_what(&w.skill);
    let known = WEAPONS.iter().find(|(name, _)| *name == skill);
    let known = known.map(|(_, kinds)| *kinds);
    let known = known.or_else(|| (skill == "Heavy Weapons").then_some(&HEAVY[..]));
    match known {
        Some(kinds) if !kinds.contains(&own) => kinds[0],
        _ => own,
    }
}

/// "Exotic Melee Weapon" of "Exotic Melee Weapon (Whip)".
fn without_what(name: &str) -> &str {
    name.split_once(" (").map_or(name, |(name, _)| name)
}

/// "3 instead of 5" for a number that the system works out.
struct Shown {
    there: i32,
    ours: i32,
}

impl Sr4<'_> {
    fn c(&self) -> &ComputedCharacter {
        self.sheet.c
    }

    fn at(&self, code: &str) -> i32 {
        let a = &self.c().computed_attributes;
        match code {
            "MAG" => a.magic.map_or(0, i32::from),
            "RES" => a.resonance.map_or(0, i32::from),
            _ => self.sheet.attribute(code),
        }
    }

    /// What heavy armor takes from Agility and Reaction here, as a number below 0.
    fn slowed(&self) -> i32 {
        let c = self.c();
        let (body, strength) = (self.at("BOD"), self.at("STR"));
        armor::worn_by(&c.base, body, strength, &c.effects).penalty
    }

    fn character(&self) -> Value {
        let c = self.c();
        let (base, extras) = (&c.base, self.sheet.extras);
        let details = &extras.details;
        let mut out = Entry::default();
        out.set("name", &base.name).set("alias", &details.alias);
        let limits = base.racial_limits.as_ref();
        let variant = limits.and_then(|l| l.metavariant.as_deref());
        out.both("metatype", base.metatype.name())
            .both("metavariant", variant.unwrap_or_default());
        for (field, text) in [
            ("sex", &details.sex),
            ("age", &details.age),
            ("height", &details.height),
            ("weight", &details.weight),
            ("eyes", &details.eyes),
            ("hair", &details.hair),
            ("skin", &details.skin),
            ("background", &details.background),
        ] {
            out.set(field, text);
        }
        if details.background.is_empty() {
            out.set("background", &details.description);
        }
        out.set("gamenotes", self.own_words());
        let mut pictures = extras.portraits.iter();
        let picture = pictures.find(|p| p.contact_id.is_empty());
        let picture = picture.map(|p| STANDARD.encode(&p.data));
        out.set("mugshotbase64", picture.unwrap_or_default());
        self.numbers(&mut out);
        self.talents(&mut out);
        out.list("attributes", "attribute", self.attributes());
        out.list("skills", "skill", self.skills());
        self.things(&mut out);
        out.done()
    }

    /// The notes, after what the system has no field for or doesn't know.
    fn own_words(&self) -> String {
        let c = self.c();
        let stream = self.sheet.of_kind(STREAM).next().map(OwnedItem::title);
        let grade = |n: u8| (n > 0).then(|| n.to_string());
        let mut lines = vec![];
        for (what, words) in [
            ("Tradition", c.base.tradition_name.clone()),
            ("Stream", stream),
            ("Initiate grade", grade(c.initiation_grade)),
            ("Submersion grade", grade(c.submersion_grade)),
        ] {
            let words = words.filter(|w| !w.is_empty());
            lines.extend(words.map(|w| format!("{what}: {w}")));
        }
        lines.push(own_notes(&c.base.notes));
        lines.push(self.sheet.extras.details.game_notes.clone());
        lines.retain(|l| !l.trim().is_empty());
        lines.join("\n")
    }

    fn numbers(&self, out: &mut Entry) {
        let c = self.c();
        let total = |what: Standing| {
            let mut scores = c.people.scores.iter();
            let all = scores.find(|s| s.what == what && s.faction.is_empty());
            all.map_or(0, |s| s.total.max(0))
        };
        out.text("nuyen", c.nuyen)
            .text("karma", c.total_karma_earned - c.total_karma_spent)
            .text("totalkarma", c.total_karma_earned)
            .text("totalstreetcred", total(Standing::StreetCred))
            .text("totalnotoriety", total(Standing::Notoriety))
            .text("totalpublicawareness", total(Standing::PublicAwareness))
            .text("physicalcmfilled", c.condition.physical)
            .text("stuncmfilled", c.condition.stun);
    }

    fn talents(&self, out: &mut Entry) {
        use MagicTradition as T;
        let c = self.c();
        let talent = c.base.magic_tradition;
        let adept = matches!(talent, Some(T::Adept | T::MysticAdept | T::AlternateMystic));
        let technomancer = talent == Some(T::Technomancer);
        let magician = talent.is_some() && !technomancer && talent != Some(T::Adept);
        out.flag("adept", adept)
            .flag("magician", magician)
            .flag("technomancer", technomancer);
        out.both(
            "tradition",
            c.base.tradition_name.as_deref().unwrap_or_default(),
        );
        out.text("drain", c.magic.drain_attributes.join(" + "));
        out.text("powerpoints", if adept { self.power_points() } else { 0 });
    }

    /// Magic that is there for powers. All of it for an adept.
    fn power_points(&self) -> i32 {
        magic::adept_share(self.c())
    }

    /// Implants and powers bring no bonuses there. So an attribute's own value is the one that
    /// counts now, and its highest is no lower, or the system would cut it off.
    fn attributes(&self) -> Vec<Entry> {
        let limits = self.c().base.racial_limits.as_ref();
        let (agility, reaction) = sheet::without_encumbrance(self.c());
        let all = ATTRIBUTES.iter().filter_map(|code| {
            // The system takes off itself what heavy armor costs.
            let now = match *code {
                "AGI" => agility,
                "REA" => reaction,
                code => self.at(code),
            };
            if now == 0 && matches!(*code, "MAG" | "RES") {
                return None;
            }
            let (least, most) = limits.map_or((1, 6), |l| match *code {
                "BOD" => l.body,
                "AGI" => l.agility,
                "REA" => l.reaction,
                "STR" => l.strength,
                "CHA" => l.charisma,
                "INT" => l.intuition,
                "LOG" => l.logic,
                "WIL" => l.willpower,
                "EDG" => l.edge,
                _ => (1, 6),
            });
            let (least, most) = (i32::from(least), i32::from(most));
            let special = matches!(*code, "EDG" | "MAG" | "RES");
            let highest = if special { most } else { most * 3 / 2 };
            let mut one = Entry::default();
            one.text("name", code)
                .text("base", now)
                .text("total", now)
                .text("min", least.min(now))
                .text("max", most.max(now))
                .text("aug", highest.max(now));
            Some(one)
        });
        all.collect()
    }

    /// Dice the system rolls for a skill without anything special. None: it doesn't have the skill.
    fn dice(&self, p: &SkillPool) -> Option<i32> {
        if p.rating == 0 && self.known_as(p).is_none() {
            return None;
        }
        let attribute = match p.attribute.as_str() {
            "MAG" => self.magic_for_spells(),
            code => self.at(code),
        };
        Some((attribute + if p.rating > 0 { p.rating } else { -1 }).max(1))
    }

    /// Magic without what is there for powers.
    fn magic_for_spells(&self) -> i32 {
        use MagicTradition::{Adept, AlternateMystic, MysticAdept, Technomancer};
        match self.c().base.magic_tradition {
            None | Some(Adept | Technomancer) => 0,
            Some(MysticAdept | AlternateMystic) => (self.at("MAG") - self.power_points()).max(0),
            Some(_) => self.at("MAG"),
        }
    }

    /// Its name among the system's own, which has one exotic skill of each kind: the best.
    fn known_as<'b>(&self, p: &'b SkillPool) -> Option<&'b str> {
        let name = without_what(&p.name);
        if p.knowledge || !has_skill(name) {
            return None;
        }
        let all = self.c().pools.skills.iter();
        let same = all.filter(|o| !o.knowledge && without_what(&o.name) == name);
        let best = same.reduce(|best, o| if o.rating > best.rating { o } else { best });
        best.is_some_and(|best| best.name == p.name).then_some(name)
    }

    /// Those that can only arrive among the knowledge skills, where any name will do.
    fn strangers(&self) -> impl Iterator<Item = &SkillPool> {
        let all = self.c().pools.skills.iter();
        all.filter(|p| !p.knowledge && p.rating > 0 && self.known_as(p).is_none())
    }

    fn skills(&self) -> Vec<Entry> {
        let c = self.c();
        let mut all = vec![];
        for p in &c.pools.skills {
            if !p.knowledge && p.rating == 0 && p.specializations.is_empty() {
                continue;
            }
            let own = c.base.knowledge_skills.iter().find(|k| k.name == p.name);
            let own = own.filter(|_| p.knowledge);
            let mut one = Entry::default();
            one.text("guid", uuid_of(&format!("{}:{}", p.knowledge, p.name)));
            // It reads the rating as a number, and a native language has none.
            let native = own.is_some_and(|k| k.native);
            let known = self.known_as(p);
            let name = match known {
                _ if native => format!("{} (N)", p.name),
                known => known.unwrap_or(&p.name).to_string(),
            };
            one.text("name", name);
            one.flag("knowledge", known.is_none());
            let mut spec: Vec<_> = p.specializations.iter().map(|s| s.name.as_str()).collect();
            // What an exotic skill is for, which its name there leaves out.
            let what = p.name.split_once(" (").filter(|_| known.is_some());
            spec.extend(what.map(|(_, what)| what.trim_end_matches(')')));
            one.text("rating", p.rating).text("spec", spec.join(", "));
            one.both("skillcategory", own.map_or("", |k| k.category.as_str()));
            one.text("attribute", &p.attribute);
            all.push(one);
        }
        all
    }

    fn things(&self, out: &mut Entry) {
        let (c, sheet) = (self.c(), &self.sheet);
        out.list("qualities", "quality", sheet.qualities());
        let mut spells = sheet.spells();
        for (one, s) in spells.iter_mut().zip(&c.base.spells) {
            one.text("descriptor", &s.descriptors);
            // The system knows them by this word in the name.
            let mut name = s.name.clone();
            if !s.choice.is_empty() {
                name.push_str(&format!(" ({})", s.choice));
            }
            if s.limited {
                name.push_str(" (Limited)");
            }
            one.text("name", name);
        }
        out.list("spells", "spell", spells);
        let mut powers = sheet.powers();
        for (one, p) in powers.iter_mut().zip(&c.base.adept_powers) {
            if !p.choice.is_empty() {
                one.text("name", format!("{} ({})", p.name, p.choice));
            }
            // Some levels cost more than others, and it multiplies one price by the levels.
            let known = c.magic.powers.iter().find(|k| k.id == p.id);
            if let Some(known) = known.filter(|k| k.free == 0 && k.level > 0) {
                let each = f64::from(known.cost) / f64::from(known.level) / 100.0;
                one.text("pointsperlevel", format!("{each:.4}"));
            }
            let levels = p.data.as_ref().map(|d| &d["levels"]);
            if levels.is_some_and(|l| l == "no") {
                one.text("rating", 0);
            }
        }
        out.list("powers", "power", powers);
        let mentors = [MENTOR, PARAGON]
            .iter()
            .flat_map(|kind| sheet.of_kind(kind));
        let mentors = mentors.map(|m| {
            let mut one = Entry::default();
            one.text("name", &m.name)
                .text("category", m.field("category"))
                .set("source", m.field("source"))
                .set("page", m.field("page"));
            one
        });
        out.list("mentorspirits", "mentorspirit", mentors.collect());
        out.list("contacts", "contact", self.contacts());
        out.list("weapons", "weapon", self.weapons());
        out.list("armors", "armor", self.armors());
        let ware = c.base.items.iter().filter(|i| i.is_ware());
        out.list(
            "cyberwares",
            "cyberware",
            ware.map(|i| self.ware(i)).collect(),
        );
        out.list("gears", "gear", self.gears());
        out.list("techprograms", "program", self.forms());
        out.list("spirits", "spirit", self.spirits());
        out.list("vehicles", "vehicle", self.vehicles());
    }

    /// The name with what was chosen, as the importer takes nothing else of it.
    fn titled(&self, item: &OwnedItem) -> String {
        let mut name = item.called().to_string();
        if !item.choice.is_empty() {
            name.push_str(&format!(" ({})", item.choice));
        }
        name
    }

    fn contacts(&self) -> Vec<Entry> {
        let all = self.c().base.contacts.iter();
        all.map(|p| {
            let mut one = Entry::default();
            // It cuts off the last brackets for what the contact does.
            one.text("name", format!("{} ({})", p.name, p.archetype));
            let group = i32::from(p.group_rating).max(p.reach.total().into());
            let connection = match group {
                0 => p.connection.to_string(),
                group => format!("{} ({group})", p.connection),
            };
            one.text("connection", connection)
                .text("loyalty", p.loyalty);
            one.text("type", if p.enemy { "Enemy" } else { "Contact" });
            one
        })
        .collect()
    }

    /// With everything fitted to it, and without ammunition, which the system adds itself.
    fn weapons(&self) -> Vec<Entry> {
        let c = self.c();
        let all = c.arms.weapons.iter().map(|w| {
            let empty = self
                .sheet
                .unloaded
                .iter()
                .find(|u| u.id == w.id)
                .unwrap_or(w);
            let item = items::find(&c.base.items, &w.id);
            let mut one = Entry::default();
            one.text("guid", uuid_of(&w.id)).text("name", &w.name);
            one.both("category", weapon_kind(w));
            let ranged = w.reach.is_none();
            one.text("type", if ranged { "Ranged" } else { "Melee" });
            let ap = empty.ap.trim();
            one.text("damage", &empty.damage)
                .text("ap", if ap.is_empty() { "0" } else { ap })
                .text("reach", w.reach.unwrap_or(0))
                .text("mode", &empty.modes)
                .text("rc", w.recoil.as_ref().map_or(0, |r| r.normal))
                .text("ammo", &w.ammo);
            if let Some(item) = item {
                one.set("source", item.field("source"))
                    .set("page", item.field("page"));
                let parts = item.children.iter();
                let parts = parts.filter(|p| p.kind.starts_with("weapons/"));
                // Their numbers are in the weapon's already.
                let parts = parts.map(|p| {
                    let mut part = Entry::default();
                    part.text("guid", uuid_of(&p.id))
                        .text("name", self.titled(p));
                    part.text("rating", p.rating).text("rc", 0).text("slots", 0);
                    part.text("mount", p.field("mount"));
                    self.commerce(&mut part, p);
                    part
                });
                one.list("accessories", "accessory", parts.collect());
            }
            one
        });
        all.collect()
    }

    fn commerce(&self, out: &mut Entry, item: &OwnedItem) {
        // It adds the price of what is fitted to a thing.
        let inside: f64 = item.children.iter().map(|p| self.sheet.price(p)).sum();
        let price = (self.sheet.price(item) / item.quantity.max(1.0) - inside).max(0.0);
        out.text("cost", price.round());
        let avail = self.sheet.availability(item);
        out.text("avail", avail);
        out.set("source", item.field("source"))
            .set("page", item.field("page"));
    }

    fn armors(&self) -> Vec<Entry> {
        let all = self.sheet.of_kind("armor/armors").map(|item| {
            let mut one = Entry::default();
            one.text("guid", uuid_of(&item.id))
                .text("name", self.titled(item));
            one.both("category", item.field("category"));
            // "+2" is worn with others.
            let signed = |field: &str, value: i32| {
                let sign = if item.field(field).starts_with('+') {
                    "+"
                } else {
                    ""
                };
                format!("{sign}{value}")
            };
            let (ballistic, impact) = armor::with_parts(item);
            one.text("b", signed("b", ballistic))
                .text("i", signed("i", impact));
            one.text("armorcapacity", item.field("armorcapacity"));
            one.flag("equipped", item.equipped);
            self.commerce(&mut one, item);
            // What they add is in the numbers of the armor already.
            let mods = item.children.iter().filter(|m| m.kind == "armor/mods");
            let mods = mods.map(|m| {
                let mut part = Entry::default();
                part.text("guid", uuid_of(&m.id))
                    .text("name", self.titled(m));
                part.text("rating", m.rating).text("b", 0).text("i", 0);
                part.flag("equipped", m.equipped).text("armorcapacity", 0);
                self.commerce(&mut part, m);
                part
            });
            one.list("armormods", "armormod", mods.collect());
            one
        });
        all.collect()
    }

    /// Ballistic, impact and what it costs, as the system adds up the armor that is worn here:
    /// the best piece, form-fitting ones and those that are worn with others.
    fn armor_there(&self) -> (i32, i32, i32) {
        let worn = self.sheet.of_kind("armor/armors").filter(|i| i.in_use());
        let (mut best, mut more, mut load) = ((0, 0), (0, 0), (0, 0));
        for item in worn {
            let (b, i) = armor::with_parts(item);
            let fitting = item.name.to_lowercase().contains("form-fitting");
            let added = ["b", "i"].iter().any(|f| item.field(f).starts_with('+'))
                || item.field("category") == "Helmets and Shields";
            if fitting || added {
                more = (more.0 + b, more.1 + i);
            } else {
                best = (best.0.max(b), best.1.max(i));
            }
            let weighs = if fitting { 2 } else { 1 };
            load = (load.0 + b / weighs, load.1 + i / weighs);
        }
        let over = load.0.max(load.1) - self.at("BOD") * 2;
        (best.0 + more.0, best.1 + more.1, (over.max(0) + 1) / 2)
    }

    fn ware(&self, item: &OwnedItem) -> Entry {
        let mut one = self.sheet.ware(item);
        one.text("name", self.titled(item));
        self.commerce(&mut one, item);
        one.0.remove("gears");
        one
    }

    /// All that is owned and in no other list. The importer opens what is in a thing itself.
    fn gears(&self) -> Vec<Entry> {
        let c = self.c();
        let shown: Vec<_> = c.arms.weapons.iter().map(|w| w.id.as_str()).collect();
        let elsewhere = [
            "armor/armors",
            "vehicles/vehicles",
            MENTOR,
            PARAGON,
            SPIRIT,
            SPRITE,
            STREAM,
            ART,
        ];
        let mut all = vec![];
        for item in &c.base.items {
            let listed = shown.contains(&item.id.as_str())
                || item.is_ware()
                || elsewhere.contains(&item.kind.as_str());
            if !listed {
                all.push(self.gear(item));
            }
            // What is in things of the other lists would be lost.
            if listed {
                let inside = item.children.iter().filter(|p| p.kind == "gear/gears");
                all.extend(inside.map(|p| self.gear(p)));
            }
        }
        all
    }

    fn gear(&self, item: &OwnedItem) -> Entry {
        let mut one = self.sheet.gear(item);
        one.text("name", self.titled(item));
        self.commerce(&mut one, item);
        // Written flat it would add damage that takes the place of the weapon's.
        let bonus = item.data.get("weaponbonus").and_then(Value::as_object);
        if let Some(bonus) = bonus {
            one.0.retain(|field, _| !field.starts_with("weaponbonus"));
            let mut inside = Entry::default();
            for (field, value) in bonus {
                inside.text(field, value.as_str().unwrap_or_default());
            }
            one.0.insert("weaponbonus".into(), inside.done());
        }
        let device = self
            .c()
            .matrix
            .devices
            .iter()
            .find(|d| d.item_id == item.id);
        one.flag("iscommlink", device.is_some());
        one.flag("isprogram", item.kind.starts_with("programs/"));
        for a in device.map_or(&[][..], |d| &d.attributes) {
            one.text(&a.name.to_lowercase(), a.value);
        }
        let inside = item.children.iter().map(|p| self.gear(p));
        one.list("children", "gear", inside.collect());
        one
    }

    /// 6 without what implants took, in hundredths, and never rounded up. Of cyberware and bioware,
    /// the lower sum counts half.
    fn essence_there(&self) -> i32 {
        let ware = self.c().base.items.iter().filter(|i| i.is_ware());
        let (bio, cyber): (Vec<_>, Vec<_>) = ware.partition(|i| i.kind == "bioware/biowares");
        let sum = |all: Vec<&OwnedItem>| -> i32 {
            all.into_iter().map(|i| self.sheet.essence_of(i)).sum()
        };
        let (bio, cyber) = (sum(bio), sum(cyber));
        600 - bio.max(cyber) - (bio.min(cyber) + 1) / 2
    }

    fn forms(&self) -> Vec<Entry> {
        let all = self.c().base.complex_forms.iter();
        all.map(|f| {
            let mut one = Entry::default();
            let mut name = f.name.clone();
            if !f.choice.is_empty() {
                name.push_str(&format!(" ({})", f.choice));
            }
            one.text("guid", uuid_of(&f.id)).text("name", name);
            one.text("rating", f.rating).text("category", &f.category);
            one.text("complexform", "Yes");
            one.set("source", &f.source).set("page", &f.page);
            one
        })
        .collect()
    }

    fn spirits(&self) -> Vec<Entry> {
        let mut all = vec![];
        for (kind, name) in [(SPIRIT, "Spirit"), (SPRITE, "Sprite")] {
            for item in self.sheet.of_kind(kind) {
                let mut one = Entry::default();
                one.text("guid", uuid_of(&item.id)).text("name", &item.name);
                one.set("crittername", &item.by_hand.name);
                one.text("force", item.rating)
                    .text("services", item.quantity.max(0.0));
                one.flag("bound", item.bonded).text("type", name);
                all.push(one);
            }
        }
        all
    }

    fn vehicles(&self) -> Vec<Entry> {
        let c = self.c();
        let all = c.vehicles.iter().map(|v| {
            let mut one = Entry::default();
            one.text("guid", uuid_of(&v.item_id)).text("name", &v.name);
            one.text("category", &v.category);
            let s = &v.stats;
            for (field, value) in [
                ("handling", s.handling),
                ("accel", s.accel),
                ("speed", s.speed),
                ("body", s.body),
                ("armor", s.armor),
                ("pilot", s.pilot),
                ("sensor", s.sensor),
            ] {
                one.text(field, value);
            }
            let response = v.matrix.as_ref().map_or(0, |m| m.response);
            one.text("response", response);
            if let Some(item) = items::find(&c.base.items, &v.item_id) {
                self.commerce(&mut one, item);
                let parts = everything_in(item).into_iter().map(|p| {
                    let mut part = Entry::default();
                    let gun = v.weapons.iter().find(|w| w.item_id == p.id);
                    let gun = gun.map(|w| &w.numbers);
                    // It has only the name for a weapon, so what counts stands there.
                    let name = match gun {
                        Some(w) => {
                            format!("{} ({}, {}, {})", self.titled(p), w.damage, w.ap, w.modes)
                        }
                        None => self.titled(p),
                    };
                    part.text("guid", uuid_of(&p.id)).text("name", name);
                    part.text("rating", p.rating).text("slots", 0);
                    self.commerce(&mut part, p);
                    part
                });
                one.list("mods", "mod", parts.collect());
            }
            one
        });
        all.collect()
    }

    /// Dice that a weapon has beside those of its skill, a smartlink and a specialization, which
    /// the system knows.
    fn dice_of_weapons(&self) -> Vec<Said> {
        let mut all = vec![];
        for w in self.sheet.unloaded {
            let skill = without_what(&w.skill);
            let mut skills = self.c().pools.skills.iter();
            let skill = skills.find(|p| self.known_as(p) == Some(skill));
            let Some((ours, skill)) = w.pool.zip(skill.and_then(|p| p.pool)) else {
                continue;
            };
            let item = items::find(&self.c().base.items, &w.id);
            let parts = item.map_or(&[][..], |i| &i.children);
            let mut parts = parts.iter().filter(|p| p.kind.starts_with("weapons/"));
            let smart =
                w.reach.is_none() && parts.any(|p| self.titled(p).to_lowercase().contains("smart"));
            let known = [smart, !w.specialization.is_empty()];
            let known = known.into_iter().filter(|there| *there).count() as i32 * 2;
            let more = ours.max(1) - skill.max(1) - known;
            if more != 0 {
                let more = format!("{more:+}");
                let weapon = name("weapons/weapons", &w.name);
                all.push(say!("{skill} {more}", skill = weapon, more));
            }
        }
        all
    }

    /// What doesn't arrive, and what the system works out in another way.
    fn notes(&self) -> Vec<Said> {
        let c = self.c();
        let mut out = vec![
            say!(
                "Saved. In FoundryVTT, the module \"sr4-chummer-import\" for the system \"shadowrun4e\" imports the file"
            ),
            say!(
                "Attributes have what implants and powers add to them already: don't enter effects for that there"
            ),
        ];
        let more: Vec<_> = c
            .pools
            .skills
            .iter()
            .filter_map(|p| {
                let there = self.dice(p)?;
                // It never rolls less than one die.
                let more = p.pool?.max(1) - there;
                let more = (more != 0).then(|| format!("{more:+}"))?;
                Some(say!("{skill} {more}", skill = skill_name(&p.name), more))
            })
            .collect();
        if !more.is_empty() {
            out.push(say!(
                "Enter these dice there, which the file can't hold: {names}",
                names = list(more, Joint::Comma)
            ));
        }
        // A quality or a metamagic can give some beside Magic.
        let points = c.magic.power_points.map_or(0, |p| p.available);
        let there = self.power_points();
        if points != there * 100 {
            out.push(say!(
                "{what}: the sheet will show {there} instead of {ours}",
                what = say!("Power points"),
                there,
                ours = plain(f64::from(points) / 100.0)
            ));
        }
        let weapons = self.dice_of_weapons();
        if !weapons.is_empty() {
            out.push(say!(
                "Single weapons have other dice here than there, as for a focus or a smartlink that isn't used: {names}",
                names = list(weapons, Joint::Comma)
            ));
        }
        let dice = |i: &&OwnedItem| i.data["weaponbonus"]["pool"].as_str().is_some();
        let ammunition: Vec<_> = c.base.items.iter().filter(dice).map(|i| i.said()).collect();
        if !ammunition.is_empty() {
            out.push(say!(
                "Dice of ammunition aren't in the file: {names}",
                names = list(ammunition, Joint::Comma)
            ));
        }
        if self.strangers().next().is_some() {
            out.push(say!(
                "The system has no place for these active skills, so they stand among the knowledge skills: {names}",
                names = names("skills/skills", self.strangers().map(|p| p.name.as_str()))
            ));
        }
        for (what, shown) in [
            (
                say!("Initiative"),
                Shown {
                    there: self.at("REA") + self.at("INT"),
                    ours: c.initiative,
                },
            ),
            (
                say!("Physical monitor"),
                Shown {
                    there: 8 + (self.at("BOD") + 1) / 2,
                    ours: c.physical_condition_monitor.into(),
                },
            ),
            (
                say!("Stun monitor"),
                Shown {
                    there: 8 + (self.at("WIL") + 1) / 2,
                    ours: c.stun_condition_monitor.into(),
                },
            ),
        ] {
            if shown.there != shown.ours {
                out.push(say!(
                    "{what}: the sheet will show {there} instead of {ours}",
                    what,
                    there = shown.there,
                    ours = shown.ours
                ));
            }
        }
        if self.sheet.of_kind("armor/armors").any(|i| i.in_use()) {
            out.push(say!(
                "Armor arrives taken off: put it on there. What it costs in Agility and Reaction is worked out there"
            ));
        }
        let (ballistic, impact, costs) = self.armor_there();
        let there = format!("{ballistic}/{impact}");
        let ours = format!("{}/{}", c.effective_armor, c.impact_armor.unwrap_or(0));
        if there != ours {
            out.push(say!(
                "{what}: the sheet will show {there} instead of {ours}",
                what = say!("Armor"),
                there,
                ours
            ));
        }
        if costs != -self.slowed() {
            out.push(say!(
                "Heavy armor will take {there} from Agility and Reaction there instead of {ours}",
                there = costs,
                ours = -self.slowed()
            ));
        }
        let mut lost = |there: bool, what: Said| {
            if there {
                out.push(what);
            }
        };
        lost(
            c.condition.edge_spent > 0,
            say!("Edge that is spent has to be entered there"),
        );
        lost(
            c.initiative_dice > 1,
            say!("Extra Initiative passes have to be entered there"),
        );
        lost(
            self.sheet.of_kind(ART).next().is_some(),
            say!("The importer leaves out martial arts"),
        );
        lost(
            c.vehicles.iter().any(|v| !v.weapons.is_empty()),
            say!("Weapons of vehicles arrive as a line with their numbers, among the parts"),
        );
        let left = plain(f64::from(c.computed_attributes.essence) / 100.0);
        let there = plain(f64::from(self.essence_there()) / 100.0);
        lost(
            left != there,
            say!(
                "Essence: the sheet will show {shown} instead of {essence}",
                shown = there,
                essence = left
            ),
        );
        let any = |kind: &str| self.sheet.of_kind(kind).next().is_some();
        lost(
            any(SPIRIT) || any(SPRITE),
            say!("Spirits and sprites arrive with their Force or rating as every attribute"),
        );
        lost(
            !c.critter.powers.is_empty(),
            say!("Critter powers aren't in the file: enter them there"),
        );
        let mut notes = self.sheet.extras.details.thing_notes.values();
        let mut people = c.base.contacts.iter();
        lost(
            notes.any(|n| !n.is_empty()) || people.any(|p| !p.notes.is_empty()),
            say!("Notes on single things and contacts aren't in the file"),
        );
        out.push(say!(
            "Bonuses for certain situations only aren't in the file. Compare the dice pools once."
        ));
        out
    }
}
