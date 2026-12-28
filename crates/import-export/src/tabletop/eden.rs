//! An SR6 character for FoundryVTT's system `shadowrun6-eden`, as an actor of its type "Player".
//!
//! That system works out nearly everything itself, from attributes, skills and things. So the file
//! has the character's own numbers, and what is left between its result and ours goes into the
//! modifiers that it has for each. Nothing here switches on an effect of its own.

use std::cell::Cell;

use personafix_core::engine::pools::SkillPool;
use personafix_core::engine::resonance::ECHO;
use personafix_core::engine::sr6_gear::{arms::Sr6Weapon, essence};
use personafix_core::model::{
    character::ComputedCharacter,
    details::Extras,
    items::{OwnedItem, find},
    magic::MagicTradition,
    people::Standing,
    qualities::QualityType,
    said::Said,
};
use personafix_core::rules::martial_arts::{ART, TECHNIQUE};
use personafix_core::say;
use serde_json::{Map, Value, json};

use super::genesis::{ARMOR, HOME, METAMAGIC, Sheet, WEAPON, first, inside, named, page, parts};
use super::{Made, disarm, title_case};
use crate::own_notes;

/// The system's skills, their attributes, and whether they can be tried without training.
const SKILLS: [(&str, &str, bool); 19] = [
    ("Astral", "INT", false),
    ("Athletics", "AGI", true),
    ("Biotech", "LOG", false),
    ("Close Combat", "AGI", true),
    ("Con", "CHA", true),
    ("Conjuring", "MAG", false),
    ("Cracking", "LOG", false),
    ("Electronics", "LOG", true),
    ("Enchanting", "MAG", false),
    ("Engineering", "LOG", true),
    (EXOTIC, "AGI", false),
    ("Firearms", "AGI", true),
    ("Influence", "CHA", true),
    ("Outdoors", "INT", true),
    ("Perception", "INT", true),
    ("Piloting", "REA", true),
    ("Sorcery", "MAG", false),
    ("Stealth", "AGI", true),
    ("Tasking", "RES", false),
];
const EXOTIC: &str = "Exotic Weapons";
/// Stands for an art, so that techniques without one are shown.
const NO_ART: &str = "none";
/// It adds no more than that to an attribute or a skill.
const MOST: i32 = 4;

/// Our categories of things, and its types and subtypes. Its sheet shows no others.
const THINGS: [(&str, &str, &str); 27] = [
    ("Commlinks", "ELECTRONICS", "COMMLINK"),
    ("Cyberdecks", "ELECTRONICS", "CYBERDECK"),
    ("Rigger Command Consoles", "ELECTRONICS", "RIGGER_CONSOLE"),
    ("Tactical Networks", "ELECTRONICS", "TAC_NET"),
    (
        "Electronics Accessories",
        "ELECTRONICS",
        "ELECTRONIC_ACCESSORIES",
    ),
    ("RFID Tags", "ELECTRONICS", "RFID"),
    (
        "Communications and Countermeasures",
        "ELECTRONICS",
        "COMMUNICATION",
    ),
    ("ID and Credit", "ELECTRONICS", "ID_CREDIT"),
    ("Optical and Imaging Devices", "ELECTRONICS", "OPTICAL"),
    ("Visual Enhancements", "ELECTRONICS", "OPTICAL"),
    ("Auditory Devices", "ELECTRONICS", "AUDIO"),
    ("Audio Enhancements", "ELECTRONICS", "AUDIO"),
    ("Sensors", "ELECTRONICS", "SENSOR_HOUSING"),
    ("Security Devices", "ELECTRONICS", "SECURITY"),
    ("Breaking and Entering Gear", "ELECTRONICS", "BREAKING"),
    ("Tactical Network Apps", "SOFTWARE", "TAC_NET"),
    ("Software", "SOFTWARE", "OTHER_PROGRAMS"),
    ("Autosoft", "SOFTWARE", "AUTOSOFT"),
    ("Basic", "SOFTWARE", "BASIC_PROGRAM"),
    ("Hacking", "SOFTWARE", "HACKING_PROGRAM"),
    ("Industrial Chemicals", "CHEMICALS", "INDUSTRIAL_CHEMICALS"),
    ("Drugs", "CHEMICALS", "DRUGS"),
    ("Toxins", "CHEMICALS", "TOXINS"),
    ("Biotech", "BIOLOGY", "BIOTECH"),
    ("Survival Gear", "SURVIVAL", "SURVIVAL_GEAR"),
    ("Grapple Gun", "SURVIVAL", "GRAPPLE_GUN"),
    ("Explosives", "AMMUNITION", "EXPLOSIVES"),
];

pub(super) fn file(c: &ComputedCharacter, extras: &Extras) -> Result<Made, Said> {
    let eden = Eden {
        sheet: Sheet::new(c, extras, false)?,
        used: Cell::new(0),
    };
    let actor = eden.actor();
    Ok(Made {
        text: format!("{actor:#}"),
        notes: eden.notes(),
    })
}

struct Eden<'a> {
    sheet: Sheet<'a>,
    used: Cell<u32>,
}

/// Fields of an item that are shown as pages.
const PAGES: [&str; 2] = ["description", "explain"];

/// Disarms an item once nothing is added to it any more. Its pages were made with `html`.
fn finish(item: &mut Value) {
    let pages = PAGES.map(|field| item["system"].get_mut(field).map(Value::take));
    disarm(item);
    for (field, page) in PAGES.into_iter().zip(pages) {
        if let Some(page) = page {
            item["system"][field] = page;
        }
    }
}

/// Its sheet shows descriptions and notes as HTML.
fn html(text: &str) -> String {
    let safe = text.replace('&', "&amp;");
    let safe = safe.replace('<', "&lt;").replace('>', "&gt;");
    let lines = safe.lines().filter(|l| !l.trim().is_empty());
    lines.map(|l| format!("<p>{l}</p>")).collect()
}

fn number(text: &str) -> i64 {
    let digits = text.trim().replace(',', "");
    let end = digits.find(|c: char| !c.is_ascii_digit());
    digits[..end.unwrap_or(digits.len())].parse().unwrap_or(0)
}

/// What an attribute has by itself, and what the system may add to it. More than it adds counts as
/// the attribute's own.
fn split(own: i32, now: i32) -> (i32, i32) {
    let own = own.max(1);
    let more = (now - own).min(MOST);
    (now - more, more)
}

/// Its key for a specialization, or our own words if it has none.
fn special(skill: &str, name: &str) -> String {
    // Ours is the weapon itself, and there it is a group of them.
    if skill == EXOTIC {
        let name = name.to_lowercase();
        let groups = [
            ("chainsaw", "chainsaws"),
            ("whip", "whips"),
            ("laser", "laser"),
            ("launcher", "launchers"),
        ];
        let group = groups.iter().find(|g| name.contains(g.0));
        return group.map_or("other", |g| g.1).to_string();
    }
    match name {
        "Heavy Pistols" => "pistols_heavy".into(),
        "Light Pistols" => "pistols_light".into(),
        "Hold-Outs" => "holdouts".into(),
        "Unarmed Combat" => "unarmed".into(),
        "Emotional States" => "emotional_stress".into(),
        _ => name.to_lowercase().replace([' ', '-'], "_"),
    }
}

fn key(skill: &str) -> String {
    skill.to_lowercase().replace(' ', "_")
}

impl Eden<'_> {
    fn c(&self) -> &ComputedCharacter {
        self.sheet.c
    }

    /// Foundry wants exactly 16 letters and digits.
    fn id(&self) -> String {
        self.used.set(self.used.get() + 1);
        format!("personafix{:06}", self.used.get())
    }

    fn item(&self, kind: &str, name: &str, mut system: Value) -> Value {
        // Nothing without a name is let in.
        let name = if name.trim().is_empty() { "-" } else { name };
        for field in PAGES {
            if let Some(text) = system.get_mut(field) {
                *text = json!(html(text.as_str().unwrap_or_default()));
            }
        }
        json!({"_id": self.id(), "name": name, "type": kind, "system": system, "effects": []})
    }

    fn actor(&self) -> Value {
        let (c, sheet) = (self.c(), &self.sheet);
        let base = &c.base;
        let details = &sheet.extras.details;
        let items = self.items();
        let mut out = json!({
            "name": base.name, "type": "Player", "system": self.system(&items),
            "effects": [], "prototypeToken": {"name": base.name, "actorLink": true},
        });
        disarm(&mut out);
        out["system"]["description"] = json!(html(&details.description));
        out["system"]["notes"] = json!(self.own_words());
        out["items"] = items.into();
        out
    }

    /// Has Magic without being awakened, as the Infected do.
    fn only_magic(&self) -> bool {
        self.c().base.magic_tradition.is_none() && self.at("MAG") > 0
    }

    /// The notes, after what has no field of its own there.
    fn own_words(&self) -> String {
        let sheet = &self.sheet;
        let title = |kind: &str| sheet.of_kind(kind).next().map(|i| i.title());
        let mentor = sheet.sr6.magic.as_ref().and_then(|m| m.mentor.as_ref());
        let mentor = mentor.map(|_| title("mentors/mentors").unwrap_or_default());
        let named = [
            ("Street name", Some(sheet.extras.details.alias.clone())),
            ("Stream", title("streams/streams")),
            ("Mentor spirit", mentor),
        ];
        let named = named
            .into_iter()
            .filter_map(|(what, name)| Some((what, name?)));
        let named = named.filter(|(_, name)| !name.is_empty());
        let mut lines: Vec<_> = named
            .map(|(what, name)| format!("{what}: {name}"))
            .collect();
        lines.push(own_notes(&self.c().base.notes));
        html(&lines.join("\n"))
    }

    /// What the system takes for Attack, Sleaze, Data Processing and Firewall: a technomancer's
    /// attributes, or the devices in use. It works them out anew after the import.
    fn persona(&self, items: &[Value]) -> [i32; 4] {
        if self.talent() == "technomancer" {
            return ["CHA", "INT", "LOG", "WIL"].map(|code| self.at(code));
        }
        let mut found = [0; 4];
        let used = items.iter().map(|i| &i["system"]);
        for device in used.filter(|s| s["usedForPool"] == true) {
            let value = |field: &str| device[field].as_i64().unwrap_or(0) as i32;
            match device["subtype"].as_str() {
                Some("CYBERDECK") => (found[0], found[1]) = (value("a"), value("s")),
                Some("COMMLINK" | "CYBERJACK" | "RIGGER_CONSOLE") => {
                    (found[2], found[3]) = (value("d"), value("f"));
                }
                _ => {}
            }
        }
        found
    }

    fn talent(&self) -> &'static str {
        match self.c().base.magic_tradition {
            // Else it would show no Magic at all.
            None if self.only_magic() => "adept",
            None => "mundane",
            Some(MagicTradition::Magician) => "magician",
            Some(MagicTradition::Adept) => "adept",
            Some(MagicTradition::MysticAdept | MagicTradition::AlternateMystic) => "mysticadept",
            Some(MagicTradition::Technomancer) => "technomancer",
            Some(
                MagicTradition::AspectedSorcery
                | MagicTradition::AspectedConjuring
                | MagicTradition::AspectedEnchanting
                // SR5 only.
                | MagicTradition::Apprentice
                | MagicTradition::Enchanter
                | MagicTradition::Explorer
                | MagicTradition::Aware,
            ) => "aspectedmagician",
        }
    }

    fn at(&self, code: &str) -> i32 {
        self.sheet.shown(code)
    }

    /// Dice of one of our tests beyond the two attributes that the system rolls for it.
    fn more(&self, test: &str, first: &str, second: &str) -> i32 {
        let ours = self.c().pools.tests.iter().find(|t| t.name == test);
        ours.map_or(0, |t| t.value - self.at(first) - self.at(second))
    }

    fn attributes(&self) -> Value {
        let own = &self.c().base.attributes;
        let mut out = Map::new();
        for (field, code, own) in [
            ("bod", "BOD", own.body),
            ("agi", "AGI", own.agility),
            ("rea", "REA", own.reaction),
            ("str", "STR", own.strength),
            ("wil", "WIL", own.willpower),
            ("log", "LOG", own.logic),
            ("int", "INT", own.intuition),
            ("cha", "CHA", own.charisma),
        ] {
            let now = self.at(code);
            let (base, more) = split(i32::from(own), now);
            out.insert(
                field.into(),
                json!({"base": base, "mod": more, "pool": now}),
            );
        }
        let grades = [
            (
                "mag",
                "MAG",
                own.magic,
                "initiation",
                self.c().initiation_grade,
            ),
            (
                "res",
                "RES",
                own.resonance,
                "submersion",
                self.c().submersion_grade,
            ),
        ];
        for (field, code, own, grade, reached) in grades {
            let now = self.at(code);
            let (base, more) = match own {
                Some(own) => split(i32::from(own), now),
                None => (0, 0),
            };
            let one = json!({"base": base, "mod": more, "pool": now, grade: reached});
            out.insert(field.into(), one);
        }
        out.into()
    }

    /// Its skill points and modifier for one of ours.
    fn skill(&self, name: &str) -> (i32, i32) {
        let known = SKILLS.iter().find(|s| s.0 == name);
        let ours = self
            .c()
            .pools
            .skills
            .iter()
            .find(|p| p.name == name && !p.knowledge);
        let (Some((_, attribute, untrained)), Some(ours)) = (known, ours) else {
            return (0, 0);
        };
        let Some(dice) = ours.pool else {
            return (0, 0);
        };
        if ours.rating > 0 {
            let all = dice - self.at(attribute);
            // Without a point it would count as untrained.
            let points = ours.rating.max(all - MOST).max(1);
            return (points, all - points);
        }
        let without = if *untrained {
            self.at(attribute) - 1
        } else {
            0
        };
        (0, dice - without)
    }

    fn skills(&self) -> Value {
        let mut out = Map::new();
        for (name, ..) in SKILLS {
            let (points, modifier) = self.skill(name);
            let ours = self
                .c()
                .pools
                .skills
                .iter()
                .find(|p| p.name == name && !p.knowledge);
            let known: Vec<_> = ours.map_or(vec![], |p| p.specializations.iter().collect());
            let expert = known.iter().find(|s| s.bonus > 2);
            let mut others = known.iter().filter(|s| s.bonus <= 2);
            let key_of = |n: &str| special(name, n);
            let special = others.next().map_or(String::new(), |s| key_of(&s.name));
            let more: Vec<_> = others.map(|s| key_of(&s.name)).collect();
            out.insert(
                key(name),
                json!({
                    "points": points, "modifier": modifier, "specialization": special,
                    "expertise": expert.map_or(String::new(), |s| key_of(&s.name)),
                    "expandedSpecializations": more,
                }),
            );
        }
        out.into()
    }

    fn system(&self, items: &[Value]) -> Value {
        let (c, sheet) = (self.c(), &self.sheet);
        let (base, sr6) = (&c.base, sheet.sr6);
        let details = &sheet.extras.details;
        let half_up = |n: i32| (n + 1) / 2;
        let taken: f64 = items
            .iter()
            .filter_map(|i| i["system"]["essence"].as_f64())
            .sum();
        let essence = f64::from(c.computed_attributes.essence) / 100.0 + taken;
        let worn = items
            .iter()
            .filter(|i| i["system"]["type"] == "ARMOR" && i["system"]["usedForPool"] == true);
        let worn: i64 = worn.filter_map(|i| i["system"]["defense"].as_i64()).sum();
        let physical = i32::from(c.physical_condition_monitor) - 8 - half_up(self.at("BOD"));
        let stun = i32::from(c.stun_condition_monitor) - 8 - half_up(self.at("WIL"));
        let persona = sr6.matrix.persona.as_ref();
        let there = self.persona(items);
        // It adds nothing to a device's 0, so that stays, and the ratings make up for it.
        let more: Vec<_> = there
            .iter()
            .enumerate()
            .map(|(n, there)| {
                let ours = persona.and_then(|p| p.attributes.get(n));
                match ours {
                    Some(ours) if *there != 0 => ours.value - there,
                    _ => 0,
                }
            })
            .collect();
        let value = |n: usize| there[n] + more[n];
        let mods = json!({"a": more[0], "s": more[1], "d": more[2], "f": more[3]});
        let living = self.talent() == "technomancer";
        let tradition = sheet.of_kind("traditions/traditions").next();
        let rolls = tradition.and_then(|t| t.data["traditionAttribute"].as_str());
        let magic = sr6.magic.as_ref();
        let resonance = sr6.matrix.resonance.as_ref();
        let conjures = rolls.unwrap_or("LOG");
        let drain = magic.and_then(|m| m.drain);
        let drain = drain.map_or(0, |d| d - self.at("WIL") - self.at(conjures));
        let fading = resonance.map_or(0, |r| r.form_fading - self.at("WIL") - self.at("LOG"));
        let monitor = |more: i32, dmg: u32| json!({"mod": more, "dmg": dmg});
        let astral = magic.and_then(|m| m.astral.as_ref());
        let astral_rating = astral.map_or(0, |a| a.defense_rating - self.at("INT"));
        let attack = magic.and_then(|m| m.attack_rating);
        let attack = attack.map_or(0, |r| r - self.at("MAG") - self.at(conjures));
        let social = sr6.social_rating.map_or(0, |r| r - self.at("CHA"));
        let mut attributes = self.attributes();
        attributes["essence"] = json!({"base": 6, "mod": 0, "pool": essence});
        attributes["edg"] = json!({"max": self.at_edge(), "current": self.at_edge()});
        json!({
            "metatype": base.metatype.name().to_lowercase(), "mortype": self.talent(),
            "gender": details.sex, "nuyen": c.nuyen,
            "karma": c.total_karma_earned - c.total_karma_spent,
            "karma_total": c.total_karma_earned,
            "heat": sheet.total(Standing::Heat),
            "reputation": sheet.total(Standing::Reputation),
            "attributes": attributes,
            "edge": {"max": self.at_edge(), "value": self.edge_left()},
            "skills": self.skills(),
            "physical": monitor(physical, c.condition.physical),
            "stun": monitor(stun, c.condition.stun),
            "initiative": {
                "physical": {
                    "mod": c.initiative - self.at("REA") - self.at("INT"),
                    "dice": 1, "diceMod": i32::from(c.initiative_dice) - 1,
                },
            },
            "defenserating": {
                "physical": {"mod": i64::from(sr6.defense_rating - self.at("BOD")) - worn},
                "astral": {"mod": astral_rating}, "social": {"mod": social},
                "matrix": {"mod": persona.map_or(0, |p| p.defense_rating - value(2) - value(3))},
            },
            "attackrating": {
                "physical": {
                    "mod": sr6.unarmed_attack_rating - self.at("REA") - self.at("STR"),
                },
                "astral": {"mod": attack}, "social": {"mod": social},
                "matrix": {"mod": persona.map_or(0, |p| p.attack_rating - value(0) - value(1))},
            },
            "defensepool": {
                "physical": {"mod": self.more("Defense", "REA", "INT")},
                "damage_physical": {"mod": self.resist()},
                "toxin": {"mod": self.more("Toxin resistance", "BOD", "WIL")},
                "drain": {"mod": drain}, "fading": {"mod": fading},
            },
            "derived": {
                "composure": {"mod": self.more("Composure", "WIL", "CHA")},
                "judge_intentions": {"mod": self.more("Judge intentions", "WIL", "INT")},
                "memory": {"mod": self.more("Memory", "LOG", "INT")},
                "lift_carry": {"mod": self.more("Lift and carry", "BOD", "WIL")},
            },
            "tradition": {
                "genesisID": "", "name": tradition.map_or(String::new(), |t| t.title()),
                "attribute": conjures.to_lowercase(),
            },
            "persona": {
                "used": {"a": value(0), "s": value(1), "d": value(2), "f": value(3)},
                (if living { "living" } else { "device" }): {"mod": mods},
            },
        })
    }

    fn resist(&self) -> i32 {
        let ours = self
            .c()
            .pools
            .tests
            .iter()
            .find(|t| t.name == "Resist damage");
        ours.map_or(0, |t| t.value - self.at("BOD"))
    }

    fn at_edge(&self) -> i32 {
        i32::from(self.c().computed_attributes.edge)
    }

    fn edge_left(&self) -> i64 {
        let state = &self.c().condition;
        let left = i64::from(self.at_edge()) - i64::from(state.edge_spent);
        (left + i64::from(state.edge_gained)).clamp(0, 7)
    }

    fn items(&self) -> Vec<Value> {
        let mut all = vec![];
        for found in [
            self.weapons(),
            self.armor(),
            self.augmentations(),
            self.vehicles(),
            self.things(),
            self.identities(),
            self.people(),
            self.magic(),
            self.arts(),
            self.words(),
        ] {
            all.extend(found);
        }
        all.iter_mut().for_each(finish);
        all
    }

    /// What the system rolls for a weapon before its modifier.
    fn dice(&self, skill: &str, kind: &str) -> i32 {
        let Some((_, attribute, untrained)) = SKILLS.iter().find(|s| s.0 == skill) else {
            return 0;
        };
        let (points, modifier) = self.skill(skill);
        let mut value = points + modifier + self.at(attribute);
        if points == 0 {
            if !untrained {
                return 0;
            }
            value -= 1;
        }
        let ours = self.c().pools.skills.iter().find(|p| p.name == skill);
        let known = ours.into_iter().flat_map(|p| &p.specializations);
        let mut known = known.filter(|s| !kind.is_empty() && special(skill, &s.name) == kind);
        if skill == EXOTIC {
            return if known.next().is_some() { value } else { 0 };
        }
        // Only the first one counts there, besides the expertise.
        let first = ours.and_then(|p| p.specializations.iter().find(|s| s.bonus <= 2));
        let bonus = known.map(|s| match (s.bonus > 2, first == Some(s)) {
            (true, _) => 3,
            (false, true) => 2,
            _ => 0,
        });
        value + bonus.max().unwrap_or(0)
    }

    fn weapon(&self, w: &Sr6Weapon) -> Value {
        let item = find(&self.c().base.items, &w.id);
        let melee = w.way == "Melee";
        let mut kind = special(&w.skill, &w.specialization);
        // A shield is a specialization of its own here, and none there.
        if w.skill == "Close Combat" && !["blades", "clubs", "unarmed"].contains(&kind.as_str()) {
            kind.clear();
        }
        let kind_of = match (melee, w.way.as_str(), w.skill.as_str()) {
            (true, ..) => "WEAPON_CLOSE_COMBAT",
            (_, "Bow" | "Thrown", _) => "WEAPON_RANGED",
            (_, _, "Firearms") => "WEAPON_FIREARMS",
            _ => "WEAPON_SPECIAL",
        };
        // It adds Strength to the rating at close range, and Reaction to that of bare hands.
        let adds = match (w.skill.as_str(), kind.as_str()) {
            (_, "whips") => self.at("REA"),
            ("Close Combat", _) | (_, "brawling") => self.at("STR"),
            _ => 0,
        };
        let mut ratings = w.attack_ratings.map(|r| r.unwrap_or(0));
        let hands = w.id.is_empty() && ratings[0] == self.at("STR") + self.at("REA");
        ratings[0] = if hands { 0 } else { ratings[0] - adds };
        let modes = item.and_then(|i| i.data["firingModes"].as_array());
        let has = |mode: &str| modes.is_some_and(|m| m.iter().any(|m| m == mode));
        let after = w.damage.trim_start_matches(|c: char| c.is_ascii_digit());
        let mut more = w.parts.join(", ");
        if !w.holder.is_empty() {
            more = format!("[{}] {more}", w.holder);
        }
        self.item(
            "gear",
            &w.name,
            json!({
                "type": kind_of, "subtype": "", "skill": key(&w.skill), "skillSpec": kind,
                "dmg": number(&w.damage), "stun": after.starts_with('S'), "dmgDef": w.damage,
                "attackRating": ratings, "wild": w.wild,
                "modifier": w.pool.unwrap_or(0) - self.dice(&w.skill, &kind),
                "modes": {"SS": has("SS"), "SA": has("SA"), "BF": has("BF"), "FA": has("FA")},
                "ammocap": w.magazine, "ammocount": w.rounds, "ammoLoaded": "regular",
                "count": w.thrown.unwrap_or(1), "countable": w.thrown.is_some(),
                "accessories": more.trim(), "notes": w.loaded, "customName": w.name,
                "description": page(item.map(|i| &i.data)),
            }),
        )
    }

    fn weapons(&self) -> Vec<Value> {
        self.sheet
            .sr6
            .weapons
            .iter()
            .map(|w| self.weapon(w))
            .collect()
    }

    fn armor(&self) -> Vec<Value> {
        let shown = self.sheet.armors();
        let all = self.sheet.of_kind(ARMOR).zip(shown);
        all.map(|(i, shown)| {
            let subtype = match i.field("category") {
                "Helmets and Shields" if i.name.contains("Shield") => "ARMOR_SHIELD",
                "Helmets and Shields" => "ARMOR_HELMET",
                "Clothes" => "ARMOR_CLOTHES",
                _ => "ARMOR_BODY",
            };
            let mut gear = self.gear(i, "ARMOR", subtype);
            gear["system"]["defense"] = shown["rating"].clone();
            gear["system"]["social"] = shown["socialrating"].clone();
            gear["system"]["usedForPool"] = json!(shown["isIgnored"] == false);
            gear
        })
        .collect()
    }

    /// A thing of which only its name, rating and contents matter.
    fn gear(&self, i: &OwnedItem, kind: &str, subtype: &str) -> Value {
        let inner = inside(String::new(), parts(i));
        let inner = inner.trim().trim_start_matches('[').trim_end_matches(']');
        let count = i.quantity.max(1.0) as i64;
        let mut one = self.item(
            "gear",
            &named(&i.title(), &i.choice),
            json!({
                "type": kind, "subtype": subtype, "rating": i.rating,
                "needsRating": i.rating > 0, "count": count, "countable": count > 1,
                "accessories": inner, "description": page(Some(&i.data)),
            }),
        );
        let device = self.sheet.sr6.matrix.devices.iter().find(|d| d.id == i.id);
        if let Some(d) = device {
            let value = |at: usize| d.attributes.get(at).copied().unwrap_or(0);
            let programs: Vec<_> = d.programs.iter().map(|p| p.name.as_str()).collect();
            let system = &mut one["system"];
            for (field, value) in [
                ("a", value(0)),
                ("s", value(1)),
                ("d", value(2)),
                ("f", value(3)),
            ] {
                system[field] = json!(value);
            }
            system["progSlots"] = json!(d.slots.unwrap_or(0));
            system["usedForPool"] = json!(d.used);
            system["matrix"] = json!({"deviceRating": d.device_rating, "wirelessActive": d.used});
            if inner.is_empty() {
                system["accessories"] = json!(programs.join(", "));
            }
        }
        one
    }

    fn augmentations(&self) -> Vec<Value> {
        let all = self.c().base.items.iter().filter(|i| i.is_ware());
        all.map(|i| {
            let (kind, subtype) = match (i.file(), i.field("category")) {
                ("bioware", "Cultured") => ("BIOWARE", "BIOWARE_CULTURED"),
                ("bioware", _) => ("BIOWARE", "BIOWARE_STANDARD"),
                (_, "Commlinks") => ("CYBERWARE", "COMMLINK"),
                (_, "Cyberdecks") => ("CYBERWARE", "CYBERDECK"),
                _ if i.name == "Cyberjack" => ("CYBERWARE", "CYBERJACK"),
                (_, "Headware") => ("CYBERWARE", "CYBER_HEADWARE"),
                (_, "Eyeware") => ("CYBERWARE", "CYBER_EYEWARE"),
                (_, "Earware") => ("CYBERWARE", "CYBER_EARWARE"),
                (_, "Cyber Implant Weapons") => ("CYBERWARE", "CYBER_IMPLANT_WEAPON"),
                (_, "Cyberlimbs" | "Cyberlimb Accessories") => ("CYBERWARE", "CYBER_LIMBS"),
                _ => ("CYBERWARE", "CYBER_BODYWARE"),
            };
            let mut one = self.gear(i, kind, subtype);
            let essence = f64::from(essence::cost(i).unwrap_or(0)) / 100.0;
            one["system"]["essence"] = json!(essence);
            if let Some(grade) = &i.grade {
                let name = one["name"].as_str().unwrap_or_default();
                one["name"] = json!(format!("{name} [{}]", grade.name));
            }
            one
        })
        .collect()
    }

    fn vehicles(&self) -> Vec<Value> {
        let all = self.sheet.sr6.vehicles.iter();
        all.map(|v| {
            let item = find(&self.c().base.items, &v.id);
            let drone = item.is_some_and(|i| i.data["isDrone"] == true);
            let stat = |name: &str| {
                let found = v.stats.iter().find(|s| s.name == name);
                found.map_or("0", |s| s.value.as_str())
            };
            // On the road, and off it.
            let pair = |name: &str| {
                let road = stat(name).split(' ').next().unwrap_or_default();
                let off = road.split('/').next_back().unwrap_or_default();
                (number(first(road)), number(off))
            };
            let subtype = match v.category.as_str() {
                "Large Drones" => "LARGE_DRONES",
                "Medium Drones" => "MEDIUM_DRONES",
                "Small Drones" => "SMALL_DRONES",
                "Minidrones" => "MINIDRONES",
                "Microdrones" => "MICRODRONES",
                "Bikes" => "BIKES",
                "Boats" => "BOATS",
                "Cars" => "CARS",
                "Fixed-Wing Aircraft" => "FIXED_WING",
                "Rotorcraft" => "ROTORCRAFT",
                "Submarines" => "SUBMARINES",
                "Trucks and Vans" => "TRUCKS",
                "VTOL/VSTOL" => "VTOL",
                _ => "SPECIAL_VEHICLES",
            };
            let travels = item.and_then(|i| i.data["rules"]["specialization"].as_str());
            let vtype = match travels {
                Some("Aircraft") => "AIR",
                Some("Watercraft") => "WATER",
                _ => "GROUND",
            };
            let handling = pair("Handling");
            let speed = pair("Acceleration");
            let interval = pair("Speed interval");
            let mut more = v.parts.clone();
            more.extend(v.weapons.iter().map(|w| w.name.clone()));
            self.item(
                "gear",
                &v.name,
                json!({
                    "type": if drone { "DRONES" } else { "VEHICLES" }, "subtype": subtype,
                    "vtype": vtype, "skill": "piloting", "count": 1,
                    "handlOn": handling.0, "handlOff": handling.1,
                    "accOn": speed.0, "accOff": speed.1,
                    "spdiOn": interval.0, "spdiOff": interval.1,
                    "tspd": number(first(stat("Top speed"))), "bod": number(stat("Body")),
                    "arm": number(stat("Armor")), "pil": number(stat("Pilot")),
                    "sen": number(stat("Sensor")), "sea": number(first(stat("Seats"))),
                    "vehicle": {"opMode": "manual"}, "accessories": more.join(", "),
                    "description": page(item.map(|i| &i.data)),
                }),
            )
        })
        .collect()
    }

    /// All that is owned and in no list of its own.
    fn things(&self) -> Vec<Value> {
        let mut out = vec![];
        for i in self.sheet.loose(true) {
            let category = i.field("category");
            if category == "Foci" {
                let system = json!({"rating": i.rating, "description": page(Some(&i.data))});
                out.push(self.item("focus", &named(&i.title(), &i.choice), system));
                continue;
            }
            let known = THINGS.iter().find(|t| t.0 == category);
            let (kind, subtype) = match i.kind.as_str() {
                HOME => continue,
                "weapons/ammunition" => ("AMMUNITION", "AMMUNITION"),
                WEAPON => ("TOOLS", "TOOLS"),
                "weapons/accessories" | "weapons/mods" | "armor/mods" | "vehicles/mods" => {
                    ("ACCESSORY", "ACCESSORY")
                }
                "drugs/drugs" => known.map_or(("CHEMICALS", "DRUGS"), |t| (t.1, t.2)),
                _ if category.starts_with("Magical") => ("MAGICAL", "MAGIC_SUPPLIES"),
                _ => known.map_or(("TOOLS", "TOOLS"), |t| (t.1, t.2)),
            };
            let mut one = self.gear(i, kind, subtype);
            if kind == "AMMUNITION" {
                one["system"]["countable"] = json!(true);
            }
            out.push(one);
        }
        out
    }

    fn identities(&self) -> Vec<Value> {
        let sheet = &self.sheet;
        let sins = sheet.identities().into_iter().map(|(name, i)| {
            let quality = match i.rating {
                1 => "ANYONE",
                2 => "ROUGH_MATCH",
                3 => "GOOD_MATCH",
                4 => "SUPERFICIALLY_PLAUSIBLE",
                5 => "HIGHLY_PLAUSIBLE",
                _ => "SECOND_LIFE",
            };
            let licenses: Vec<_> = i.children.iter().map(OwnedItem::label).collect();
            let system = json!({"quality": quality, "description": licenses.join(", ")});
            self.item("sin", &name, system)
        });
        let homes = sheet.of_kind(HOME).map(|h| {
            let kind = h.name.split(' ').next().unwrap_or_default().to_lowercase();
            let known = ["street", "squatter", "low", "middle", "high", "luxury"];
            let kind = known.iter().find(|k| **k == kind).unwrap_or(&"low");
            let cost = h.data["cost"].as_str().map_or(0, number);
            self.item(
                "lifestyle",
                &h.title(),
                json!({"type": kind, "paid": h.quantity.max(1.0) as i64, "cost": cost,
                    "description": inside(String::new(), parts(h)).trim()}),
            )
        });
        sins.chain(homes).collect()
    }

    fn people(&self) -> Vec<Value> {
        let all = self.c().base.contacts.iter();
        all.map(|p| {
            let system = json!({
                "rating": p.connection, "loyalty": p.loyalty, "favors": p.favors,
                "type": p.archetype, "description": p.notes,
            });
            self.item("contact", &p.name, system)
        })
        .collect()
    }

    fn magic(&self) -> Vec<Value> {
        let base = &self.c().base;
        let from = |source: &str, page: &str| format!("{source} {page}").trim().to_string();
        let spell_page = |id: &str| {
            let known = base.spells.iter().find(|k| k.id == id);
            known.map_or(String::new(), |k| from(&k.source, &k.page))
        };
        let duration = |code: &str| match code {
            "S" => "sustained",
            "P" => "permanent",
            "L" => "limited",
            _ => "instantaneous",
        };
        let mut out = vec![];
        let magic = self.sheet.sr6.magic.as_ref();
        for s in magic.into_iter().flat_map(|m| &m.spells) {
            let area = s.range.contains("(A)");
            let range = match s.range.split(' ').next().unwrap_or_default() {
                "Touch" => "touch",
                "Self" if area => "self_area",
                "Self" => "self",
                _ if area => "line_of_sight_area",
                _ => "line_of_sight",
            };
            let stun = s.damage.trim_start_matches(|c: char| c.is_ascii_digit());
            let indirect = s.keywords.contains("Indirect");
            out.push(self.item(
                "spell",
                &s.name,
                json!({
                    "category": s.category.to_lowercase(), "duration": duration(&s.duration),
                    "drain": s.drain, "type": if s.mana { "mana" } else { "physical" },
                    "range": range, "multiSense": s.keywords.contains("Multi"),
                    "damage": if stun.starts_with('S') { "stun" } else { "physical" },
                    "combatSpellType": if indirect { "spells_indirect" } else { "spells_direct" },
                    "description": spell_page(&s.id),
                }),
            ));
        }
        for r in magic.into_iter().flat_map(|m| &m.rituals) {
            let has = |word: &str| r.keywords.contains(word);
            out.push(self.item(
                "ritual",
                &r.name,
                json!({
                    "threshold": r.threshold, "description": spell_page(&r.id),
                    "features": {
                        "anchored": has("Anchored"), "material_link": has("Material Link"),
                        "minion": has("Minion"), "spell": has("Spell"), "spotter": has("Spotter"),
                    },
                }),
            ));
        }
        for p in magic.into_iter().flat_map(|m| &m.powers) {
            let known = base.adept_powers.iter().find(|k| k.id == p.id);
            let choice = known.map_or("", |k| k.choice.as_str());
            let activation = match p.activation.as_str() {
                "Major Action" => "major_action",
                "Minor Action" => "minor_action",
                _ => "passive",
            };
            out.push(self.item(
                "adeptpower",
                &named(&p.name, choice),
                json!({
                    "hasLevel": p.levels, "level": p.level, "choice": choice,
                    "cost": f64::from(p.cost) / 100.0, "activation": activation,
                    "description": known.map_or(String::new(), |k| from(&k.source, &k.page)),
                }),
            ));
        }
        for i in self.sheet.of_kind(METAMAGIC) {
            let system = json!({
                "hasLevel": i.rating > 0, "level": i.rating.max(1), "adepts": true, "mages": true,
                "description": page(Some(&i.data)),
            });
            out.push(self.item("metamagic", &i.label(), system));
        }
        for i in self.sheet.of_kind(ECHO) {
            let system = json!({"description": page(Some(&i.data))});
            out.push(self.item("echo", &i.label(), system));
        }
        let resonance = self.sheet.sr6.matrix.resonance.as_ref();
        for f in resonance.into_iter().flat_map(|r| &r.forms) {
            let system = json!({
                "duration": duration(&f.duration), "fading": f.fade.unwrap_or(0),
                "skill": if f.pool.is_some() { "electronics" } else { "" },
                "skillSpec": "", "threshold": f.threshold.unwrap_or(0),
                "description": f.page.trim(),
            });
            out.push(self.item("complexform", &f.name, system));
        }
        out
    }

    /// A technique is shown under the art whose `genesisID` it names, and nowhere without one.
    fn arts(&self) -> Vec<Value> {
        let kinds = |i: &OwnedItem| -> Vec<String> {
            let all = i.data["art"]["categories"].as_array();
            let words = all.into_iter().flatten().filter_map(Value::as_str);
            words.map(str::to_lowercase).collect()
        };
        let known: Vec<_> = self.sheet.of_kind(ART).collect();
        let mut out = vec![];
        for a in &known {
            let has: Map<_, _> = ["grappling", "mobility", "ranged", "striking", "weapon"]
                .iter()
                .map(|k| (k.to_string(), json!(kinds(a).iter().any(|own| own == k))))
                .collect();
            let system = json!({
                "genesisID": key(&a.name), "description": page(Some(&a.data)), "category": has,
            });
            out.push(self.item("martialartstyle", &a.title(), system));
        }
        let mut alone = false;
        for t in self.sheet.of_kind(TECHNIQUE) {
            let own = kinds(t);
            let teaches = |a: &&&OwnedItem| kinds(a).iter().any(|k| own.contains(k));
            let art = known.iter().find(teaches).or(known.first());
            alone |= art.is_none();
            let system = json!({
                "style": art.map_or(NO_ART.to_string(), |a| key(&a.name)), "choice": t.choice,
                "description": page(Some(&t.data)),
            });
            out.push(self.item("martialarttech", &t.title(), system));
        }
        if alone {
            out.push(self.item("martialartstyle", "-", json!({"genesisID": NO_ART})));
        }
        out
    }

    /// Qualities, and what the character knows and speaks.
    fn words(&self) -> Vec<Value> {
        let base = &self.c().base;
        let qualities = base.qualities.iter().map(|q| {
            let good = q.quality_type == QualityType::Positive;
            self.item(
                "quality",
                &named(&q.name, &q.option),
                json!({
                    "category": if good { "ADVANTAGE" } else { "DISADVANTAGE" },
                    "level": q.level, "value": q.level, "explain": q.choice,
                    "description": format!("{} {}", q.source, q.page).trim(),
                }),
            )
        });
        let known = base.knowledge_skills.iter().map(|k| {
            let language = k.category == "Language";
            let points = if k.native { 4 } else { k.rating.max(1) };
            let system = json!({
                "genesisID": if language { "language" } else { "knowledge" }, "points": points,
            });
            self.item("skill", &title_case(&k.name), system)
        });
        qualities.chain(known).collect()
    }

    /// What doesn't arrive, and what has to be done there.
    fn notes(&self) -> Vec<Said> {
        let mut out = vec![say!(
            "Make an actor of the type Player in FoundryVTT, and choose \"Import Data\" in its menu"
        )];
        out.extend(self.sheet.unwritten());
        let mut lost = |there: bool, what: Said| {
            if there {
                out.push(what);
            }
        };
        let magic = self.sheet.sr6.magic.as_ref();
        let named = !self.sheet.extras.details.alias.is_empty()
            || self.sheet.of_kind("streams/streams").next().is_some()
            || magic.is_some_and(|m| m.mentor.is_some());
        lost(
            named,
            say!("The street name, the stream and the mentor spirit stand in the notes there"),
        );
        let skills = &self.c().pools.skills;
        let several = |p: &SkillPool| {
            let plain = p.specializations.iter().filter(|s| s.bonus <= 2);
            p.name != EXOTIC && plain.count() > 1
        };
        lost(
            skills.iter().any(several),
            say!("The sheet takes only one specialization of each skill"),
        );
        lost(
            self.only_magic(),
            say!("The character is entered as an adept, as the system shows no Magic otherwise"),
        );
        lost(
            self.sheet.sr6.weapons.iter().any(|w| !w.loaded.is_empty()),
            say!(
                "Weapons have the damage and Attack Rating of the ammunition in them: leave the kind of ammunition there on regular"
            ),
        );
        lost(
            !self.sheet.sr6.vehicles.is_empty(),
            say!(
                "Vehicles are things of the character: to put one on the map, make an actor for it there"
            ),
        );
        out.push(say!(
            "Bonuses for certain situations only aren't in the file. Compare the dice pools once."
        ));
        out
    }
}
