//! An SR6 character as the program Genesis writes it to JSON, for two sheets of Roll20. One reads
//! the English words of that program, the other the German ones.

use std::collections::BTreeSet;

use personafix_core::engine::pools::SkillPool;
use personafix_core::engine::resonance::ECHO;
use personafix_core::engine::sr6::Sr6Sheet;
use personafix_core::engine::sr6_gear::{arms::Sr6Weapon, essence};
use personafix_core::engine::sr6_magic::spells::Sr6Spell;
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

use super::{Made, disarm, title_case};
use crate::own_notes;

pub(super) const METAMAGIC: &str = "metamagic/metamagics";
const SIN: &str = "Fake SIN";
pub(super) const WEAPON: &str = "weapons/weapons";
pub(super) const ARMOR: &str = "armor/armors";
pub(super) const HOME: &str = "lifestyles/lifestyles";

/// These have a list of their own, or are in the notes. All else is a thing in a bag.
const ELSEWHERE: [&str; 9] = [
    ARMOR,
    "vehicles/vehicles",
    METAMAGIC,
    ECHO,
    ART,
    TECHNIQUE,
    "traditions/traditions",
    "mentors/mentors",
    "streams/streams",
];

/// The German sheet gives no dice at all for these without a rating.
const ONLY_TRAINED: [&str; 7] = [
    "Astral",
    "Biotech",
    "Conjuring",
    "Exotic Weapons",
    "Sorcery",
    "Tasking",
    "Enchanting",
];

/// The devices that one of the sheets has lines for, by category, and what Genesis calls them.
const DEVICES: [(&str, &str); 4] = [
    ("Commlinks", "COMMLINK"),
    ("Cyberdecks", "CYBERDECK"),
    ("Rigger Command Consoles", "RIGGER_CONSOLE"),
    ("Tactical Networks", "TAC_NET"),
];

/// Our word, Genesis' English one and its German one.
type Words = [(&'static str, &'static str, &'static str)];

const ATTRIBUTES: &Words = &[
    ("AGI", "Agility", "Geschicklichkeit"),
    ("REA", "Reaction", "Reaktion"),
    ("WIL", "Willpower", "Willenskraft"),
    ("LOG", "Logic", "Logik"),
    ("INT", "Intuition", "Intuition"),
    ("CHA", "Charisma", "Charisma"),
    ("MAG", "Magic", "Magie"),
    // Spelled like this in the German sheet, which knows no other word for it.
    ("RES", "Resonance", "Resonanze"),
];
const CATEGORIES: &Words = &[
    ("Combat", "Combat spells", "Kampfzauber"),
    ("Detection", "Detection spells", "Wahrnehmungszauber"),
    ("Health", "Heal spells", "Heilzauber"),
    ("Illusion", "Illusion spells", "Illusionszauber"),
    ("Manipulation", "Manipulation spells", "Manipulationszauber"),
];
const DURATIONS: &Words = &[
    ("I", "Instantaneous", "Sofort"),
    ("S", "Sustained", "Aufrechterhalten"),
    ("L", "Limited", "Begrenzt"),
    ("P", "Permanent", "Permanent"),
];
/// The German sheet lets the last word it finds count.
const RANGES: &Words = &[
    ("LOS", "Line of sight", "Blickfeld"),
    ("LOS (A)", "Line of sight (Area)", "Blickfeld (Fläche)"),
    ("Touch", "Touch", "Berührung"),
];
const FORM_DURATIONS: &Words = &[
    ("I", "Immediate", "Sofort"),
    ("S", "Sustained", "Aufrechterhalten"),
    ("P", "Permanent", "Permanent"),
];
const MODES: &Words = &[
    ("SS", "SS", "EM"),
    ("SA", "SA", "HM"),
    ("BF", "BF", "SM"),
    ("FA", "FA", "AM"),
];

pub(super) fn file(c: &ComputedCharacter, extras: &Extras, german: bool) -> Result<Made, Said> {
    let sheet = Sheet::new(c, extras, german)?;
    let mut file = sheet.character();
    disarm(&mut file);
    Ok(Made {
        text: format!("{file:#}"),
        notes: sheet.notes(),
    })
}

pub(super) struct Sheet<'a> {
    pub(super) c: &'a ComputedCharacter,
    pub(super) sr6: &'a Sr6Sheet,
    pub(super) extras: &'a Extras,
    german: bool,
}

/// "SR6 123".
pub(super) fn page(data: Option<&Value>) -> String {
    let field = |name: &str| {
        let value = data.and_then(|d| d[name].as_str());
        value.unwrap_or_default().to_string()
    };
    format!("{} {}", field("source"), field("page"))
        .trim()
        .to_string()
}

fn hundredths(amount: i32) -> String {
    format!("{}.{:02}", amount / 100, amount % 100)
}

/// Its name, and what was picked for it.
pub(super) fn named(name: &str, choice: &str) -> String {
    match choice {
        "" => name.to_string(),
        choice => format!("{name} ({choice})"),
    }
}

/// Everything in it, however deep.
fn within<'a>(item: &'a OwnedItem, out: &mut Vec<&'a OwnedItem>) {
    for part in &item.children {
        out.push(part);
        within(part, out);
    }
}

pub(super) fn parts(item: &OwnedItem) -> Vec<Value> {
    let mut all = vec![];
    within(item, &mut all);
    let one = |p: &&OwnedItem| json!({"name": title_case(&p.label()), "rating": p.rating});
    all.iter().map(one).collect()
}

/// "Bag [Rope, Hook 2]".
pub(super) fn inside(text: String, parts: Vec<Value>) -> String {
    let names: Vec<_> = parts.iter().filter_map(|p| p["name"].as_str()).collect();
    match names.is_empty() {
        true => text,
        false => format!("{text} [{}]", names.join(", ")),
    }
}

/// "1/8 (2/7)": on the road, off it, and in another way.
pub(super) fn first(value: &str) -> &str {
    value.split([' ', '/', '+']).next().unwrap_or_default()
}

impl<'a> Sheet<'a> {
    pub(super) fn new(
        c: &'a ComputedCharacter,
        extras: &'a Extras,
        german: bool,
    ) -> Result<Self, Said> {
        let sr6 = c.sr6.as_ref().filter(|_| !c.pools.skills.is_empty());
        let sr6 =
            sr6.ok_or_else(|| say!("The game data isn't loaded, and the dice pools need it"))?;
        Ok(Self {
            c,
            sr6,
            extras,
            german,
        })
    }

    pub(super) fn total(&self, what: Standing) -> i32 {
        let mut scores = self.c.people.scores.iter();
        let all = scores.find(|s| s.what == what && s.faction.is_empty());
        all.map_or(0, |s| s.total)
    }

    fn word<'w>(&self, words: &'w Words, ours: &'w str) -> &'w str {
        let found = words.iter().find(|w| w.0 == ours);
        found.map_or(ours, |w| if self.german { w.2 } else { w.1 })
    }

    fn character(&self) -> Value {
        let base = &self.c.base;
        let details = &self.extras.details;
        let street = match details.alias.as_str() {
            "" => &base.name,
            alias => alias,
        };
        let magic = self.sr6.magic.as_ref();
        let resonance = self.sr6.matrix.resonance.as_ref();
        // One of the sheets writes "undefined" for an empty text.
        let mut notes = own_notes(&base.notes);
        if notes.is_empty() {
            notes.push(' ');
        }
        let mut out = json!({
            "name": base.name, "streetName": street, "metaType": base.metatype.name(),
            "age": details.age, "gender": details.sex, "size": details.height,
            "weight": details.weight, "notes": notes,
            "karma": self.c.total_karma_earned,
            "freeKarma": self.c.total_karma_earned - self.c.total_karma_spent,
            "nuyen": self.c.nuyen,
            "initiation": magic.map_or(0, |m| i32::from(m.grade)),
            "submersion": resonance.map_or(0, |r| r.grade),
            "heat": self.total(Standing::Heat), "reputation": self.total(Standing::Reputation),
            "attributes": self.attributes(), "skills": self.skills(),
            "qualities": self.qualities(), "armors": self.armors(), "items": self.things(),
            "augmentations": self.augmentations(), "contacts": self.contacts(),
            "sins": self.sins(), "licenses": self.licenses(), "lifestyles": self.homes(),
            "spells": self.spells(), "rituals": self.rituals(), "adeptPowers": self.powers(),
            "metamagic": self.learned(METAMAGIC), "echoes": self.learned(ECHO),
            "complexForms": self.forms(), "martialArts": self.arts(),
            "matrixItems": self.devices(),
        });
        let (close, long): (Vec<_>, Vec<_>) =
            self.sr6.weapons.iter().partition(|w| w.way == "Melee");
        let weapons =
            |all: Vec<&Sr6Weapon>| -> Vec<_> { all.into_iter().map(|w| self.weapon(w)).collect() };
        out["closeCombatWeapons"] = weapons(close).into();
        out["longRangeWeapons"] = weapons(long).into();
        let (drones, vehicles) = self.vehicles();
        out["vehicles"] = vehicles.into();
        out["drones"] = drones.into();
        if self.german {
            // Its own spelling, and it shows this list as the kind of magic.
            out["weigth"] = json!(details.weight);
            out["metamagic"] = json!(self.talent());
        }
        out
    }

    fn talent(&self) -> &'static str {
        match self.c.base.magic_tradition {
            None => "",
            Some(MagicTradition::Magician) => "Magier",
            Some(MagicTradition::Adept) => "Adept",
            Some(MagicTradition::MysticAdept | MagicTradition::AlternateMystic) => {
                "Mystischer Adept"
            }
            Some(MagicTradition::Technomancer) => "Technomancer",
            Some(
                MagicTradition::AspectedSorcery
                | MagicTradition::AspectedConjuring
                | MagicTradition::AspectedEnchanting
                // SR5 only.
                | MagicTradition::Apprentice
                | MagicTradition::Enchanter
                | MagicTradition::Explorer
                | MagicTradition::Aware,
            ) => "Aspektzauberer",
        }
    }

    /// The German sheet counts them, so their order matters.
    fn attributes(&self) -> Vec<Value> {
        let (own, now) = (&self.c.base.attributes, &self.c.computed_attributes);
        let magic = self.sr6.magic.as_ref();
        let resonance = self.sr6.matrix.resonance.as_ref();
        let points = magic.and_then(|m| m.power_points);
        let points = points.map_or(0, |p| p.available / 100);
        [
            ("BODY", own.body, now.body),
            ("AGILITY", own.agility, now.agility),
            ("REACTION", own.reaction, now.reaction),
            ("STRENGTH", own.strength, now.strength),
            ("WILLPOWER", own.willpower, now.willpower),
            ("LOGIC", own.logic, now.logic),
            ("INTUITION", own.intuition, now.intuition),
            ("CHARISMA", own.charisma, now.charisma),
            ("EDGE", own.edge, now.edge),
        ]
        .map(|(id, own, now)| (id, i32::from(own), i32::from(now)))
        .into_iter()
        .chain([
            (
                "MAGIC",
                i32::from(own.magic.unwrap_or(0)),
                magic.map_or(0, |m| m.magic),
            ),
            (
                "RESONANCE",
                i32::from(own.resonance.unwrap_or(0)),
                resonance.map_or(0, |r| r.resonance),
            ),
            ("POWER_POINTS", points, points),
        ])
        .map(|(id, own, now)| json!({"id": id, "points": own, "modifiedValue": now}))
        .collect()
    }

    /// An attribute as the sheets show it.
    pub(super) fn shown(&self, code: &str) -> i32 {
        let a = &self.c.computed_attributes;
        let resonance = self.sr6.matrix.resonance.as_ref();
        i32::from(match code {
            "BOD" => a.body,
            "AGI" => a.agility,
            "REA" => a.reaction,
            "STR" => a.strength,
            "WIL" => a.willpower,
            "LOG" => a.logic,
            "INT" => a.intuition,
            "CHA" => a.charisma,
            "MAG" => return self.sr6.magic.as_ref().map_or(0, |m| m.magic),
            "RES" => return resonance.map_or(0, |r| r.resonance),
            _ => 0,
        })
    }

    fn skill_id(&self, name: &str) -> String {
        match name {
            "Tasking" if self.german => "task".to_string(),
            name => name.to_lowercase().replace(' ', "_"),
        }
    }

    fn skills(&self) -> Vec<Value> {
        let pools = self.c.pools.skills.iter();
        let known = pools.filter(|p| !p.knowledge && p.rating > 0);
        let mut all: Vec<_> = known
            .map(|p| {
                let mut special: Vec<_> = p.specializations.iter().collect();
                // The German sheet takes the first only.
                special.sort_by_key(|s| std::cmp::Reverse(s.bonus));
                let special = special.iter();
                let special = special.map(|s| json!({"name": s.name, "expertise": s.bonus > 2}));
                json!({
                    "id": self.skill_id(&p.name), "name": p.name,
                    "attribute": self.word(ATTRIBUTES, &p.attribute),
                    // All that isn't the attribute, which the sheets add.
                    "rating": self.rating(p),
                    "specializations": special.collect::<Vec<_>>(),
                    "influencedBy": [], "description": "", "page": "",
                })
            })
            .collect();
        for k in &self.c.base.knowledge_skills {
            let language = k.category == "Language";
            let rank = if k.native { 4 } else { k.rating };
            let level = match (language, k.native) {
                (false, _) => String::new(),
                (true, true) => "Native".to_string(),
                (true, false) => format!("Rank {rank}"),
            };
            all.push(json!({
                "id": if language { "language" } else { "knowledge" }, "name": k.name,
                "attribute": "", "rating": rank, "specializations": [], "influencedBy": [],
                "description": level, "page": "",
            }));
        }
        all
    }

    fn qualities(&self) -> Vec<Value> {
        let all = self.c.base.qualities.iter();
        all.map(|q| {
            json!({
                "name": named(&q.name, &q.option), "choice": q.choice,
                "positive": q.quality_type == QualityType::Positive, "rating": q.level,
                "page": format!("{} {}", q.source, q.page).trim(), "description": "",
            })
        })
        .collect()
    }

    pub(super) fn of_kind<'b>(&'b self, kind: &'b str) -> impl Iterator<Item = &'b OwnedItem> {
        self.c.base.items.iter().filter(move |i| i.kind == kind)
    }

    pub(super) fn armors(&self) -> Vec<Value> {
        let rating = |i: &OwnedItem| i.data["defenseRating"].as_i64().unwrap_or(0);
        let suit = |i: &&OwnedItem| i.in_use() && i.field("category") == "Armor";
        let best = self.of_kind(ARMOR).filter(suit).max_by_key(|i| rating(i));
        let best = best.map(|i| i.id.as_str());
        let all = self.of_kind(ARMOR);
        all.map(|i| {
            let primary = best == Some(i.id.as_str());
            // Of two suits only the better one counts.
            let ignored = !primary && (!i.in_use() || i.field("category") == "Armor");
            json!({
                "name": i.title(), "rating": rating(i),
                "socialrating": i.data["socialRating"].as_i64().unwrap_or(0),
                "primary": primary, "isIgnored": ignored, "accessories": parts(i),
                "page": page(Some(&i.data)), "description": "",
            })
        })
        .collect()
    }

    fn device(&self, item: &OwnedItem) -> Option<&'static str> {
        if item.name == "Cyberjack" {
            return Some("CYBER_HEADWARE");
        }
        let kind = DEVICES.iter().find(|d| d.0 == item.field("category"));
        kind.map(|d| d.1)
    }

    /// Its name; for the German sheet, which takes no more of it, with its rating and contents.
    fn whole(&self, item: &OwnedItem) -> String {
        let mut name = item.title();
        if self.german && item.rating > 0 {
            name.push_str(&format!(" {}", item.rating));
        }
        let name = named(&name, &item.choice);
        match self.german {
            true => inside(name, parts(item)),
            false => name,
        }
    }

    /// Where the German sheet has a description, it takes the page for it.
    fn page_and(&self, item: Option<&OwnedItem>, parts: Vec<Value>) -> String {
        let page = page(item.map(|i| &i.data));
        match self.german {
            true => inside(page, parts),
            false => page,
        }
    }

    /// In no list of their own. `devices`: those for the Matrix have none either.
    pub(super) fn loose(&self, devices: bool) -> Vec<&OwnedItem> {
        let shown: BTreeSet<_> = self.sr6.weapons.iter().map(|w| w.id.as_str()).collect();
        let known: BTreeSet<_> = self.sr6.matrix.devices.iter().map(|d| &d.id).collect();
        let all = self.c.base.items.iter();
        all.filter(|i| match i.kind.as_str() {
            // Put away, or without any numbers.
            WEAPON => !shown.contains(i.id.as_str()),
            _ if i.name == SIN => false,
            // Implanted things have a list of their own.
            _ if i.is_ware() => false,
            _ if self.device(i).is_some() && known.contains(&i.id) => devices,
            kind => !ELSEWHERE.contains(&kind),
        })
        .collect()
    }

    fn things(&self) -> Vec<Value> {
        self.loose(self.german)
            .into_iter()
            .map(|i| {
                let kind = match i.kind.as_str() {
                    HOME => "Lifestyle",
                    _ => i.field("category"),
                };
                json!({
                    "name": self.whole(i), "rating": i.rating,
                    "count": i.quantity.max(1.0) as i64, "type": kind, "subType": "",
                    "accessories": parts(i), "page": page(Some(&i.data)), "description": "",
                })
            })
            .collect()
    }

    fn augmentations(&self) -> Vec<Value> {
        let all = self.c.base.items.iter().filter(|i| i.is_ware());
        all.map(|i| {
            let grade = i.grade.as_ref().map(|g| g.name.to_uppercase());
            let grade = grade.unwrap_or_else(|| "STANDARD".to_string());
            json!({
                "name": named(&i.title(), &i.choice),
                "level": if i.rating > 0 { i.rating.to_string() } else { String::new() },
                "quality": grade.trim_end_matches("WARE"),
                "essence": hundredths(essence::cost(i).unwrap_or(0)), "accessories": parts(i),
                "page": self.page_and(Some(i), parts(i)), "description": "",
            })
        })
        .collect()
    }

    fn contacts(&self) -> Vec<Value> {
        let all = self.c.base.contacts.iter();
        all.map(|p| {
            // The English sheet takes favours from there, and stops at any other "FP" in a name.
            let name = match self.german {
                true => p.name.clone(),
                false => format!("{} ({} FP)", p.name, p.favors.max(0)),
            };
            json!({
                "name": name, "type": p.archetype, "loyalty": p.loyalty,
                "influence": p.connection, "description": p.notes,
            })
        })
        .collect()
    }

    /// Each with a name of its own: licenses are found by it.
    pub(super) fn identities(&self) -> Vec<(String, &OwnedItem)> {
        let mut used = BTreeSet::new();
        let mut all = vec![];
        for item in self.of_kind("gear/gears").filter(|i| i.name == SIN) {
            let name = match item.choice.as_str() {
                "" => item.title(),
                choice => choice.to_string(),
            };
            let mut one = name.clone();
            let mut n = 1;
            while !used.insert(one.clone()) {
                n += 1;
                one = format!("{name} {n}");
            }
            all.push((one, item));
        }
        all
    }

    fn sins(&self) -> Vec<Value> {
        let all = self.identities().into_iter();
        all.map(|(name, i)| json!({"name": name, "quality": i.rating, "description": ""}))
            .collect()
    }

    fn licenses(&self) -> Vec<Value> {
        let all = self.identities().into_iter();
        all.flat_map(|(name, i)| {
            let held = i.children.iter();
            held.map(move |l| json!({"name": l.label(), "sin": name, "rating": l.rating}))
        })
        .collect()
    }

    /// Without a SIN, which the sheets want: they are among the things as well.
    fn homes(&self) -> Vec<Value> {
        let all = self.of_kind(HOME);
        all.map(|h| {
            json!({"name": h.name, "customName": h.title(), "paidMonths": h.quantity.max(1.0) as i64})
        })
        .collect()
    }

    /// The German sheet takes the first sign for the value and the last for the kind. A list has
    /// a first and a last entry as well, and room for two digits.
    fn damage(&self, damage: &str) -> Value {
        if !self.german {
            return json!(damage);
        }
        let digits = damage.find(|c: char| !c.is_ascii_digit());
        let (value, kind) = damage.split_at(digits.unwrap_or(damage.len()));
        let kind = match kind {
            k if k.contains("(e)") => ")",
            k if k.starts_with('S') => "G",
            k if k.starts_with('P') => "K",
            k => k,
        };
        json!([value, kind])
    }

    fn weapon(&self, w: &Sr6Weapon) -> Value {
        let item = find(&self.c.base.items, &w.id);
        let ratings = w.attack_ratings.map(|r| match r {
            Some(r) => r.to_string(),
            None => if self.german { "0" } else { "-" }.to_string(),
        });
        let modes = item.and_then(|i| i.data["firingModes"].as_array());
        let modes = modes.into_iter().flatten().filter_map(Value::as_str);
        let modes: Vec<_> = modes.map(|m| self.word(MODES, m)).collect();
        // The English sheet works the pool out by itself, with a die more if something among the
        // parts has "smartgun" in its name. So that depends on the pool, not on the part.
        let smart = if self.smart(w) && self.more_dice(w) == 1 {
            vec![json!({"name": "Smartgun"})]
        } else {
            vec![]
        };
        let mut more = w.parts.join(", ");
        if !w.holder.is_empty() {
            more = format!("[{}] {more}", w.holder);
        }
        json!({
            "name": w.name, "skill": self.skill_id(&w.skill), "pool": w.pool.unwrap_or(0),
            "damage": self.damage(&w.damage), "attackRating": ratings.join("/"),
            "mode": modes.join("/"), "ammunition": w.magazines.join(" "),
            "type": item.map_or("", |i| i.field("category")), "subtype": w.specialization,
            "accessories": smart, "page": page(item.map(|i| &i.data)), "description": more.trim(),
        })
    }

    /// The sheet gives a die for it, but not to a weapon for close combat.
    fn smart(&self, w: &Sr6Weapon) -> bool {
        w.way != "Melee"
            && w.parts
                .iter()
                .any(|p| p.to_lowercase().contains("smartgun"))
    }

    /// Dice of a weapon beyond its attribute and skill, without a specialization. The English sheet
    /// counts on Agility, but on Logic for Engineering, and one less without the skill.
    fn more_dice(&self, w: &Sr6Weapon) -> i32 {
        let skill = self.c.pools.skills.iter().find(|p| p.name == w.skill);
        let code = if w.skill == "Engineering" {
            "LOG"
        } else {
            "AGI"
        };
        let known = skill.filter(|p| p.rating > 0);
        let own = known
            .map(|p| self.rating(p))
            .filter(|r| *r > 0)
            .unwrap_or(-1);
        w.pool.unwrap_or(0) - own - self.shown(code)
    }

    fn rating(&self, p: &SkillPool) -> i32 {
        // An implanted limb can make it less than the rank.
        p.pool
            .map_or(p.rating + p.bonus, |all| all - self.shown(&p.attribute))
    }

    /// The dice that the German sheet shows for a skill: it knows no rating below 1.
    fn unskilled_below_one(&self, p: &SkillPool) -> i32 {
        let (rating, attribute) = (self.rating(p), self.shown(&p.attribute));
        match rating {
            1.. => rating + attribute,
            _ if ONLY_TRAINED.contains(&p.name.as_str()) => 0,
            _ => attribute - 1,
        }
    }

    /// Drones, and vehicles. The German sheet only knows drones: all are among them there.
    fn vehicles(&self) -> (Vec<Value>, Vec<Value>) {
        let (mut drones, mut vehicles) = (vec![], vec![]);
        for v in &self.sr6.vehicles {
            let item = find(&self.c.base.items, &v.id);
            let is_drone = item.is_some_and(|i| i.data["isDrone"] == true);
            let get = |name: &str| {
                let stat = v.stats.iter().find(|s| s.name == name);
                stat.map_or("0", |s| s.value.as_str())
            };
            let handling = get("Handling");
            let road = handling.split(' ').next().unwrap_or_default();
            let interval = first(get("Speed interval"));
            let top = first(get("Top speed"));
            let kind = match (is_drone, v.category.as_str()) {
                (true, "Large Drones") => "DRONE_LARGE",
                (true, "Medium Drones") => "DRONE_MEDIUM",
                (true, "Small Drones") => "DRONE_SMALL",
                (true, "Minidrones") => "DRONE_MINI",
                (true, "Microdrones") => "DRONE_MICRO",
                (true, _) => "DRONE",
                (false, _) => "VEHICLES",
            };
            let subtype = match v.category.as_str() {
                "Bikes" => "BIKES",
                "Boats" => "BOATS",
                "Cars" => "CARS",
                "Fixed-Wing Aircraft" => "FIXED_WING",
                "Rotorcraft" => "ROTORCRAFT",
                "Submarines" => "SUBMARINES",
                "Trucks and Vans" => "TRUCKS",
                "VTOL/VSTOL" => "VTOL",
                _ if is_drone => "",
                _ => "OTHER",
            };
            let speed = match self.german {
                true => format!("{top}/{interval}"),
                false => top.to_string(),
            };
            let guns: Vec<_> = v.weapons.iter().map(|w| w.name.as_str()).collect();
            let mut more: Vec<&str> = v.parts.iter().map(String::as_str).collect();
            more.extend(guns);
            let accessories: Vec<_> = more.iter().map(|n| json!({"name": n})).collect();
            let one = json!({
                "name": v.name, "type": kind, "subtype": subtype, "handling": handling,
                "handlOn": first(road), "handlOff": road.split('/').next_back(),
                "acceleration": first(get("Acceleration")), "accelOn": first(get("Acceleration")),
                "speedIntOn": interval, "speed": speed, "body": get("Body"),
                "armor": get("Armor"), "pilot": get("Pilot"), "sensor": get("Sensor"),
                "seats": first(get("Seats")), "page": self.page_and(item, accessories.clone()), "accessories": accessories,
                "description": "",
            });
            if is_drone || self.german {
                drones.push(one);
            } else {
                vehicles.push(one);
            }
        }
        if self.german {
            // It sorts the drones by name, and then reads the handling of each from the vehicle in
            // the same place. Without one it stops.
            let utf16 = |v: &Value| -> Vec<u16> {
                v["name"]
                    .as_str()
                    .unwrap_or_default()
                    .encode_utf16()
                    .collect()
            };
            drones.sort_by_key(utf16);
            vehicles.clone_from(&drones);
        }
        (drones, vehicles)
    }

    fn spells(&self) -> Vec<Value> {
        let Some(magic) = &self.sr6.magic else {
            return vec![];
        };
        let all = magic.spells.iter();
        all.map(|s| {
            let known = self.c.base.spells.iter().find(|k| k.id == s.id);
            let mut features = vec![];
            for (word, feature) in [
                ("Area", "area"),
                ("Indirect", "indirect"),
                ("Single", "sense_single"),
                ("Multi", "sense_multi"),
            ] {
                if s.keywords.contains(word) {
                    features.push(feature);
                }
            }
            if s.category == "Combat" && !features.contains(&"indirect") {
                features.push("direct");
            }
            json!({
                "name": s.name, "category": self.word(CATEGORIES, &s.category),
                "type": match (s.mana, self.german) {
                    (true, _) => "Mana",
                    (false, false) => "Physical",
                    (false, true) => "Physisch",
                },
                "duration": self.word(DURATIONS, &s.duration),
                "range": self.word(RANGES, &s.range), "drain": s.drain,
                "isAlchemistic": false, "features": features, "influencedBy": [],
                "page": known.map_or(String::new(), |k| format!("{} {}", k.source, k.page)),
                "description": s.damage,
            })
        })
        .collect()
    }

    fn rituals(&self) -> Vec<Value> {
        let all = self.sr6.magic.iter().flat_map(|m| &m.rituals);
        all.map(|r| {
            let known = self.c.base.spells.iter().find(|k| k.id == r.id);
            let words = r.keywords.split(", ").filter(|w| !w.is_empty());
            json!({
                "name": r.name, "threshold": r.threshold, "features": words.collect::<Vec<_>>(),
                "page": known.map_or(String::new(), |k| format!("{} {}", k.source, k.page)),
                "description": "",
            })
        })
        .collect()
    }

    fn powers(&self) -> Vec<Value> {
        let all = self.sr6.magic.iter().flat_map(|m| &m.powers);
        all.map(|p| {
            let known = self.c.base.adept_powers.iter().find(|k| k.id == p.id);
            let choice = known.map_or("", |k| k.choice.as_str());
            let name = named(&p.name, choice);
            let activation = match p.activation.as_str() {
                "Major Action" => "MAJOR_ACTION",
                "Minor Action" => "MINOR_ACTION",
                _ => "PASSIVE",
            };
            json!({
                // Both sheets take the level from the end of the name.
                "name": if p.levels { format!("{name} {}", p.level) } else { name },
                "level": p.level, "cost": hundredths(p.cost), "activation": activation,
                "page": known.map_or(String::new(), |k| format!("{} {}", k.source, k.page)),
                "description": "",
            })
        })
        .collect()
    }

    fn learned(&self, kind: &str) -> Vec<Value> {
        let all = self.c.base.items.iter().filter(|i| i.kind == kind);
        all.map(|i| json!({"name": i.label(), "page": page(Some(&i.data)), "description": ""}))
            .collect()
    }

    fn forms(&self) -> Vec<Value> {
        let all = self.sr6.matrix.resonance.iter().flat_map(|r| &r.forms);
        all.map(|f| {
            json!({
                "name": f.name, "duration": self.word(FORM_DURATIONS, &f.duration),
                "fading": f.fade.unwrap_or(0), "influences": [], "page": f.page,
                "description": f.summary,
            })
        })
        .collect()
    }

    /// A technique can be learned in any art that has it, and an art without one isn't read.
    fn arts(&self) -> Vec<Value> {
        let arts: Vec<_> = self.of_kind(ART).map(|a| a.title()).collect();
        let mut out: Vec<_> = self
            .of_kind(ART)
            .map(|a| json!({"name": a.title(), "techniques": ["-"], "page": page(Some(&a.data)), "description": ""}))
            .collect();
        out.extend(self.of_kind(TECHNIQUE).map(|t| {
            json!({
                "name": arts.join(", "), "techniques": [t.title()],
                "page": page(Some(&t.data)), "description": "",
            })
        }));
        out
    }

    fn devices(&self) -> Vec<Value> {
        let mut all = vec![];
        for d in &self.sr6.matrix.devices {
            let Some(item) = find(&self.c.base.items, &d.id) else {
                continue;
            };
            let Some(kind) = self.device(item) else {
                continue;
            };
            let value = |at: usize| d.attributes.get(at).copied().unwrap_or(0);
            let programs: Vec<_> = d
                .programs
                .iter()
                .map(|p| json!({"name": p.name, "page": "", "description": p.summary}))
                .collect();
            let mut one = Map::new();
            for (field, value) in [
                ("name", json!(d.name)),
                ("subType", json!(kind)),
                ("deviceRating", json!(d.device_rating)),
                ("concurrentPrograms", json!(d.slots.unwrap_or(0))),
                ("attack", json!(value(0))),
                ("sleaze", json!(value(1))),
                ("dataProcessing", json!(value(2))),
                ("firewall", json!(value(3))),
                ("programs", json!(programs)),
                ("accessories", json!([])),
                ("page", json!(page(Some(&item.data)))),
                ("description", json!("")),
            ] {
                one.insert(field.to_string(), value);
            }
            all.push(Value::Object(one));
        }
        all
    }

    /// What no file for SR6 has.
    pub(super) fn unwritten(&self) -> Vec<Said> {
        let mut out = vec![];
        let magic = self.sr6.magic.as_ref();
        let resonance = self.sr6.matrix.resonance.as_ref();
        let mut lost = |there: bool, what: Said| {
            if there {
                out.push(what);
            }
        };
        let spirits = magic.is_some_and(|m| !m.spirits.is_empty());
        let sprites = resonance.is_some_and(|r| !r.sprites.is_empty());
        lost(
            spirits || sprites,
            say!("Spirits and sprites aren't in the file: make them there"),
        );
        let scores = self.c.people.scores.iter();
        lost(
            scores
                .clone()
                .any(|s| !s.faction.is_empty() && s.total != 0),
            say!("Reputation and Heat with single factions aren't in the file"),
        );
        lost(
            self.sr6.vehicles.iter().any(|v| !v.weapons.is_empty()),
            say!("Weapons of vehicles arrive by name only"),
        );
        out
    }

    /// What doesn't arrive, and what has to be done there.
    fn notes(&self) -> Vec<Said> {
        let c = self.c;
        let magic = self.sr6.magic.as_ref();
        let resonance = self.sr6.matrix.resonance.as_ref();
        let mut out = vec![say!(
            "Copy the whole text of the file into the field for the import on the sheet"
        )];
        out.extend(self.unwritten());
        let mut lost = |there: bool, what: Said| {
            if there {
                out.push(what);
            }
        };
        lost(
            magic.is_some_and(|m| m.tradition.is_some() || m.mentor.is_some()),
            say!("The tradition and the mentor spirit aren't in the file: enter them there"),
        );
        lost(
            c.condition.physical + c.condition.stun > 0,
            say!("Damage has to be entered there"),
        );
        let ware = c.base.items.iter().filter(|i| i.is_ware());
        let taken: i32 = ware.map(|i| essence::cost(i).unwrap_or(0)).sum();
        // The German sheet has a field for it that it leaves alone.
        let shown = if self.german { 600 } else { 600 - taken };
        let left = c.computed_attributes.essence;
        lost(
            shown != left,
            say!(
                "Essence: the sheet will show {shown} instead of {essence}",
                shown = format!("{:.2}", f64::from(shown) / 100.0),
                essence = format!("{:.2}", f64::from(left) / 100.0)
            ),
        );
        let other = self.sr6.weapons.iter();
        let other = other.filter(|w| {
            let more = self.more_dice(w);
            !self.german && more != 0 && !(more == 1 && self.smart(w))
        });
        let other: BTreeSet<_> = other.map(|w| w.name.clone()).collect();
        lost(
            !other.is_empty(),
            say!(
                "The sheet works out other dice pools for these weapons, for example without a specialization: {names}",
                names = other.into_iter().collect::<Vec<_>>().join(", ")
            ),
        );
        let armor = self.armors();
        let worn = armor.iter().filter(|a| a["isIgnored"] == false);
        let worn: i64 = worn.map(|a| a["rating"].as_i64().unwrap_or(0)).sum();
        let shown = i64::from(self.shown("BOD")) + if self.german { 0 } else { worn };
        lost(
            shown != i64::from(self.sr6.defense_rating),
            say!(
                "Defense Rating: the sheet will show {shown} instead of {rating}",
                shown = shown,
                rating = self.sr6.defense_rating
            ),
        );
        if self.german {
            let charisma = |name: &str| {
                c.pools
                    .skills
                    .iter()
                    .any(|p| p.name == name && p.rating > 0)
            };
            let other = c.pools.skills.iter().filter(|p| {
                let known = !p.knowledge && p.rating > 0;
                known
                    && p.pool
                        .is_some_and(|dice| dice != self.unskilled_below_one(p))
            });
            let other: Vec<_> = other.map(|p| p.name.clone()).collect();
            lost(
                !other.is_empty(),
                say!(
                    "The sheet takes these skills for unskilled, as an implanted limb lowers them: {names}",
                    names = other.join(", ")
                ),
            );
            lost(
                charisma("Con") || charisma("Influence"),
                say!("The sheet enters Agility for Con and Influence: change it to Charisma there"),
            );
            lost(
                self.sr6
                    .vehicles
                    .iter()
                    .any(|v| find(&c.base.items, &v.id).is_none_or(|i| i.data["isDrone"] != true)),
                say!("The sheet enters every vehicle as a drone"),
            );
            lost(
                magic.is_some_and(|m| !m.rituals.is_empty())
                    || resonance.is_some_and(|r| !r.forms.is_empty())
                    || [METAMAGIC, ECHO, ART, TECHNIQUE]
                        .iter()
                        .any(|k| self.of_kind(k).next().is_some()),
                say!(
                    "The sheet leaves out rituals, complex forms, metamagics, echoes and martial arts"
                ),
            );
            lost(
                true,
                say!(
                    "The sheet doesn't take nuyen, the street name, notes, Heat, Reputation and the grade of submersion: enter them there"
                ),
            );
            lost(
                c.pools
                    .skills
                    .iter()
                    .any(|p| p.rating > 0 && p.specializations.len() > 1),
                say!("The sheet takes only one specialization of each skill"),
            );
            lost(
                self.sr6.weapons.iter().any(|w| !w.parts.is_empty()),
                say!("The sheet leaves out what is fitted to weapons"),
            );
            let indirect = |s: &Sr6Spell| s.category == "Combat" && s.keywords.contains("Indirect");
            lost(
                magic.is_some_and(|m| m.spells.iter().any(indirect)),
                say!("The sheet enters every combat spell as a direct one"),
            );
            lost(
                !self.devices().is_empty(),
                say!("The sheet takes devices for the Matrix by name only, without their values"),
            );
        }
        out.push(say!(
            "Bonuses for certain situations only aren't in the file. Compare the dice pools once."
        ));
        out
    }
}
