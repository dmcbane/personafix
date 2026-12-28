//! What a vehicle or drone comes to with its modifications, and what is rolled with it. Its mods
//! change the vehicle, not the character. Rules are under "Vehicle mod bonuses" in
//! `docs/parity/effects-sr4.md` and `effects-sr5.md`.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::arms::{self, Facts, WeaponStats};
use super::consoles;
use super::expr;
use super::fit::weapons;
use super::habits;
use super::pools::{Pools, SkillPool, attribute};
use crate::model::said::{Said, k, name, names, skill_name, word};
use crate::model::{
    character::ComputedCharacter,
    edition::Edition,
    items::OwnedItem,
    rule_table::{Rule, Rules},
};
use crate::say;

pub const VEHICLE: &str = "vehicles/vehicles";
pub const MOUNT: &str = "vehicles/weaponmounts";
const SR5_CATEGORIES: [&str; 6] = [
    k("Powertrain"),
    k("Protection"),
    k("Weapons"),
    k("Body"),
    k("Electromagnetic"),
    k("Cosmetic"),
];

/// Whether a bonus of a vehicle mod changes the vehicle.
pub fn applies(tag: &str, edition: Edition) -> bool {
    match edition {
        Edition::SR4 => matches!(
            tag,
            "handling" | "speed" | "accel" | "body" | "devicerating"
        ),
        Edition::SR5 => matches!(
            tag,
            "handling"
                | "offroadhandling"
                | "speed"
                | "offroadspeed"
                | "accel"
                | "offroadaccel"
                | "body"
                | "seats"
                | "sensor"
                | "pilot"
                | "devicerating"
        ),
        _ => false,
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct VehicleSheet {
    pub item_id: String,
    pub name: String,
    pub category: String,
    pub drone: bool,
    pub stats: Stats,
    /// SR4 only.
    pub matrix: Option<Matrix>,
    pub condition_monitor: i32,
    /// None before SR5.
    pub matrix_monitor: Option<i32>,
    /// When it acts by itself. None: it has no Pilot.
    #[serde(default)]
    pub initiative: Option<VehicleInitiative>,
    /// SR5: a drone's console, by id. Empty: none.
    #[serde(default)]
    pub console: String,
    /// SR5: what reduces noise for a drone on a console. None: that of the device in use counts.
    #[serde(default)]
    pub noise_reduction: Option<i32>,
    /// Boxes filled when it was imported.
    pub damage: i32,
    pub slots: Vec<Slots>,
    pub weapons: Vec<VehicleWeapon>,
    pub pools: Vec<VehiclePool>,
    /// What couldn't be worked out, worded for display.
    pub problems: Vec<Said>,
}

/// The `offroad` values are for rough ground in SR5. In SR4, `offroad_accel` is the running
/// acceleration, and the other two equal the normal ones.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Stats {
    pub handling: i32,
    pub offroad_handling: i32,
    pub speed: i32,
    pub offroad_speed: i32,
    pub accel: i32,
    pub offroad_accel: i32,
    pub body: i32,
    pub armor: i32,
    pub pilot: i32,
    pub sensor: i32,
    pub seats: i32,
    pub device_rating: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Matrix {
    pub response: i32,
    pub system: i32,
    pub firewall: i32,
    pub signal: i32,
}

/// Room for modifications of one kind.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Slots {
    /// Empty if all modifications share them.
    pub name: String,
    pub used: i32,
    pub total: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct VehicleWeapon {
    pub item_id: String,
    pub name: String,
    pub mount: String,
    pub damage: String,
    pub ap: String,
    pub mode: String,
    /// All its numbers. Its own pool there means nothing.
    pub numbers: WeaponStats,
    pub pools: Vec<VehiclePool>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct VehicleInitiative {
    pub score: i32,
    /// SR5: dice. SR4: passes.
    pub dice: i32,
}

/// Who makes a test, so what takes dice from it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum By {
    /// The vehicle, which has no wounds.
    #[default]
    Itself,
    /// Someone in it.
    Driver,
    /// Someone connected to it: noise counts too.
    Remote,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct VehiclePool {
    pub name: Said,
    /// None: it can't be tried; `made_of` says why.
    pub dice: Option<i32>,
    /// SR5: what limits the hits, such as "Handling 4".
    pub limit: Said,
    pub made_of: Said,
    #[serde(default)]
    pub by: By,
    /// Noise takes no dice from it.
    #[serde(default)]
    pub defense: bool,
}

// -- Numbers --

/// Vehicles keep "4/3" in the game data and two fields in saved files.
fn pair(item: &OwnedItem, field: &str, second: &str, problems: &mut Vec<Said>) -> (i32, i32) {
    let mut parts = item.field(field).split('/').map(str::trim);
    let mut read = |text: &str| {
        text.parse().unwrap_or_else(|_| {
            let name = name(&item.kind, &item.name);
            problems.push(say!("{field} of {name} is '{text}'", field, name, text));
            0
        })
    };
    let first = match parts.next() {
        None | Some("") => 0,
        Some(text) => read(text),
    };
    let other = match (parts.next(), item.field(second)) {
        (Some(text), _) => read(text),
        (None, text) if !text.is_empty() => read(text),
        _ => first,
    };
    (first, other)
}

fn whole(item: &OwnedItem, field: &str, problems: &mut Vec<Said>) -> i32 {
    pair(item, field, "", problems).0
}

pub fn is_drone(vehicle: &OwnedItem) -> bool {
    vehicle.field("category").contains("Drones")
}

fn mods(vehicle: &OwnedItem) -> impl Iterator<Item = &OwnedItem> {
    let all = vehicle.children.iter();
    all.filter(|c| {
        matches!(
            c.kind.as_str(),
            "vehicles/mods" | "vehicles/weaponmountmods"
        )
    })
}

fn text(node: &Value) -> &str {
    node.as_str()
        .or_else(|| node.get("$text")?.as_str())
        .unwrap_or("")
        .trim()
}

/// The bonuses of mods that count: fitted, and not part of the vehicle's own numbers already.
struct Bonuses<'a> {
    mods: Vec<&'a OwnedItem>,
    problems: Vec<Said>,
}

impl<'a> Bonuses<'a> {
    fn all(&self, tag: &str) -> Vec<(&'a OwnedItem, &'a str)> {
        let mut out = vec![];
        for m in &self.mods {
            for (block, on) in [("bonus", true), ("wirelessbonus", m.wireless)] {
                let found = m.data.get(block).filter(|_| on).and_then(|b| b.get(tag));
                if let Some(value) = found.map(text).filter(|t| !t.is_empty()) {
                    out.push((*m, value));
                }
            }
        }
        out
    }

    fn evaluate(&mut self, m: &OwnedItem, formula: &str, name: &str, value: i32) -> f64 {
        let vars = [("Rating", f64::from(m.rating)), (name, f64::from(value))];
        expr::evaluate(formula, &vars).unwrap_or_else(|problem| {
            let name = self::name(&m.kind, &m.name);
            self.problems.push(say!("{name}: {problem}", name, problem));
            0.0
        })
    }

    /// SR5: values without a sign replace the vehicle's if higher, then those with one are added.
    fn total(&mut self, tag: &str, name: &str, base: i32) -> i32 {
        let up = |x: f64| (x.abs() - 1e-9).ceil().max(0.0).copysign(x) as i32;
        let (added, given): (Vec<_>, Vec<_>) = self
            .all(tag)
            .into_iter()
            .partition(|(_, t)| t.starts_with(['+', '-']));
        // "Immobile": 0 is meant as it stands.
        let still = given.iter().any(|(_, t)| *t == "0");
        let mut best = if still { 0 } else { base };
        for (m, formula) in given {
            best = best.max(up(self.evaluate(m, formula, name, base)));
        }
        let mut sum = best;
        for (m, formula) in added {
            sum += up(self.evaluate(m, formula, name, best));
        }
        sum
    }

    /// SR4: a share of the vehicle's own value, or a number of its own. `at` picks from "walking/running".
    fn share(&mut self, tag: &str, base: i32, at: usize) -> f64 {
        let mut sum = 0.0;
        for (m, formula) in self.all(tag) {
            let own = formula.contains('/') || !formula.contains('.');
            let part = formula.split('/').nth(at).unwrap_or(formula);
            let value = self.evaluate(m, part, "", 0);
            sum += if own { value } else { value * f64::from(base) };
        }
        sum
    }
}

fn bonuses<'a>(vehicle: &'a OwnedItem, without: Option<&str>) -> Bonuses<'a> {
    let counts = |m: &&OwnedItem| m.equipped && !m.included && without.is_none_or(|id| id != m.id);
    Bonuses {
        mods: mods(vehicle).filter(counts).collect(),
        problems: vec![],
    }
}

/// Its numbers with everything fitted, or with all but one mod, and what couldn't be used.
fn stats<'a>(
    vehicle: &OwnedItem,
    rules: impl Into<Rules<'a>>,
    without: Option<&str>,
) -> (Stats, Vec<Said>) {
    let rules = rules.into();
    let edition = rules.edition;
    let mut problems = vec![];
    let p = &mut problems;
    let (handling, offroad_handling) = pair(vehicle, "handling", "offroadhandling", p);
    let (speed, offroad_speed) = pair(vehicle, "speed", "offroadspeed", p);
    let (accel, offroad_accel) = pair(vehicle, "accel", "offroadaccel", p);
    let base = Stats {
        handling,
        offroad_handling,
        speed,
        offroad_speed,
        accel,
        offroad_accel,
        body: whole(vehicle, "body", p),
        armor: whole(vehicle, "armor", p),
        pilot: whole(vehicle, "pilot", p),
        sensor: whole(vehicle, "sensor", p),
        seats: whole(vehicle, "seats", p),
        device_rating: whole(vehicle, "devicerating", p),
    };
    let mut b = bonuses(vehicle, without);
    let mut out = match edition {
        Edition::SR4 => sr4(vehicle, &base, &mut b, rules),
        _ => sr5(vehicle, &base, &mut b, rules),
    };
    // SR5 lists no device rating: it is the Pilot. SR4 counts mods it was sold with here.
    let rated = !vehicle.field("devicerating").is_empty();
    out.device_rating = if rated { base.device_rating } else { out.pilot };
    for m in mods(vehicle).filter(|m| m.equipped && (!m.included || edition == Edition::SR4)) {
        if let Some(value) = m.data.pointer("/bonus/devicerating") {
            out.device_rating += b.evaluate(m, text(value), "", 0) as i32;
        }
    }
    out.device_rating = out.device_rating.max(1);
    problems.extend(b.problems);
    (out, problems)
}

fn sr5(vehicle: &OwnedItem, base: &Stats, b: &mut Bonuses, rules: Rules) -> Stats {
    let mut out = Stats {
        handling: b.total("handling", "Handling", base.handling),
        offroad_handling: b.total("offroadhandling", "OffroadHandling", base.offroad_handling),
        speed: b.total("speed", "Speed", base.speed),
        offroad_speed: b.total("offroadspeed", "OffroadSpeed", base.offroad_speed),
        accel: b.total("accel", "Accel", base.accel),
        offroad_accel: b.total("offroadaccel", "OffroadAccel", base.offroad_accel),
        body: b.total("body", "Body", base.body),
        armor: b.total("armor", "Armor", base.armor),
        pilot: b.total("pilot", "Pilot", base.pilot),
        sensor: b.total("sensor", "Sensor", base.sensor),
        seats: b.total("seats", "Seats", base.seats),
        device_rating: 0,
    };
    let share = rules.get(Rule::DroneArmor);
    if is_drone(vehicle) && rules.on(Rule::DronePilot) {
        out.pilot = out.pilot.min((base.pilot * 2).max(1));
    }
    if !is_drone(vehicle) || share == 100 {
        out.armor = out.armor.min((base.body + base.armor).max(1));
    } else if share > 0 {
        let body = f64::from(base.body).max(0.5);
        let most = (body + f64::from(base.armor)) * f64::from(share) / 100.0;
        out.armor = out.armor.min((most - 1e-9).ceil().max(1.0) as i32);
    }
    if is_drone(vehicle) {
        // Armor far above its Body slows a drone. What it is sold with is in its numbers already.
        let over = |armor: i32, body: i32| (armor - body * 3).max(0);
        let (now, before) = (over(out.armor, out.body), over(base.armor, base.body));
        let step = (now / 3 - before / 3).max(0);
        out.handling -= step;
        out.offroad_handling -= step;
        out.speed -= step;
        out.offroad_speed -= step;
        let step = (now / 6 - before / 6).max(0);
        out.accel -= step;
        out.offroad_accel -= step;
    }
    out
}

fn sr4(vehicle: &OwnedItem, base: &Stats, b: &mut Bonuses, rules: Rules) -> Stats {
    let body = base.body + b.share("body", 0, 0) as i32;
    let most = body * if is_drone(vehicle) { 3 } else { 2 };
    // New armor takes the place of the old.
    let fitted = b.all("armor");
    let armor = match fitted.is_empty() {
        true => base.armor,
        false => {
            let each = |(m, formula)| (b.evaluate(m, formula, "", 0) as i32).min(most);
            fitted.into_iter().map(each).sum()
        }
    };
    let slowed = if armor > body && armor > base.armor {
        0.2
    } else {
        0.0
    };
    let mut total = |tag: &str, base: i32, at: usize| {
        let sum = f64::from(base) * (1.0 - slowed) + b.share(tag, base, at);
        (sum - 1e-9).ceil().max(0.0) as i32
    };
    let speed = total("speed", base.speed, 0);
    let (accel, offroad_accel) = (
        total("accel", base.accel, 0),
        total("accel", base.offroad_accel, 1),
    );
    let handling = base.handling + b.share("handling", 0, 0) as i32;
    Stats {
        handling,
        offroad_handling: handling,
        speed,
        offroad_speed: speed,
        accel,
        offroad_accel,
        body,
        armor,
        pilot: best(vehicle, "pilot", base.pilot, &mut b.problems),
        sensor: rules
            .on(Rule::AverageSensor)
            .then(|| sr4_sensor(vehicle))
            .flatten()
            .unwrap_or(base.sensor),
        seats: base.seats,
        device_rating: 0,
    }
}

/// The highest a fitted mod gives, if above `base`. SR4 mods have such values as fields.
fn best(vehicle: &OwnedItem, field: &str, base: i32, problems: &mut Vec<Said>) -> i32 {
    let fitted = mods(vehicle).filter(|m| m.equipped);
    let values = fitted.map(|m| whole(m, field, problems));
    values.fold(base, i32::max)
}

/// The average rating of the functions in its sensor, once any has one.
fn sr4_sensor(vehicle: &OwnedItem) -> Option<i32> {
    let sensor = |g: &&OwnedItem| g.field("category") == "Sensors" && g.equipped;
    let sensor = vehicle.children.iter().find(sensor)?;
    let rated = |f: &&OwnedItem| f.field("category") == "Sensor Functions" && f.rating > 0;
    let ratings: Vec<i32> = sensor
        .children
        .iter()
        .filter(rated)
        .map(|f| f.rating)
        .collect();
    let count = ratings.len() as i32;
    (count > 0).then(|| (ratings.iter().sum::<i32>() + count - 1) / count)
}

/// Characters imported by older versions have it with their game data.
fn own_name(vehicle: &OwnedItem) -> &str {
    match vehicle.by_hand.name.as_str() {
        "" => vehicle.field("vehiclename"),
        own => own,
    }
}

/// The names a mod's formulas use, with the vehicle's numbers as they are without that mod.
pub fn variables<'a>(
    vehicle: &OwnedItem,
    rules: impl Into<Rules<'a>>,
    without: Option<&str>,
) -> [(&'static str, f64); 9] {
    let rules = rules.into();
    let edition = rules.edition;
    let (s, _) = stats(vehicle, rules, without);
    let body = f64::from(s.body);
    [
        ("Body", if s.body == 0 { 0.5 } else { body }),
        ("Handling", s.handling.into()),
        ("Speed", s.speed.into()),
        ("Acceleration", s.accel.into()),
        ("Armor", s.armor.into()),
        ("Sensor", s.sensor.into()),
        ("Pilot", s.pilot.into()),
        ("Seats", s.seats.into()),
        // How many wheels it has isn't in the data.
        ("qty", if edition == Edition::SR4 { 20.0 } else { 50.0 }),
    ]
}

/// The highest rating a mod can have in this vehicle, whatever its own maximum.
pub fn highest_rating(vehicle: &OwnedItem, data: &Value) -> Option<f64> {
    let category = data.get("category").and_then(Value::as_str)?;
    let name = data.get("name").and_then(Value::as_str)?;
    let mut ignored = vec![]; // `VehicleSheet::problems` reports it.
    let base = f64::from(match category {
        "Handling" => whole(vehicle, "handling", &mut ignored),
        "Speed" => whole(vehicle, "speed", &mut ignored),
        "Acceleration" => whole(vehicle, "accel", &mut ignored),
        "Sensor" => whole(vehicle, "sensor", &mut ignored),
        "Protection" if name.starts_with("Armor") && !is_drone(vehicle) => {
            // Up to its Body on top of the armor it has.
            return Some(f64::from(whole(vehicle, "body", &mut ignored).max(1)));
        }
        _ => return None,
    });
    is_drone(vehicle).then_some((base * 2.0).max(1.0))
}

// -- Room --

/// Slots a mod or weapon mount takes. Negative: it makes room.
fn slots_of(vehicle: &OwnedItem, part: &OwnedItem, edition: Edition) -> Result<i32, Said> {
    let mut sum = match part.field("slots") {
        "" => 0,
        formula => {
            let mut vars = variables(vehicle, edition, Some(&part.id)).to_vec();
            vars.push(("Rating", part.rating.into()));
            let value = expr::evaluate(formula, vars.as_slice());
            let named = |problem| {
                let name = name(&part.kind, &part.name);
                say!("{name}: {problem}", name, problem)
            };
            value.map_err(named)? as i32
        }
    };
    if part.kind == MOUNT {
        // The options that make it up, and mods of the mount itself.
        for inner in part
            .children
            .iter()
            .filter(|c| c.file() == "vehicles" && !c.included)
        {
            sum += slots_of(vehicle, inner, edition)?;
        }
    }
    Ok(sum)
}

/// SR4: the mods that were put in after the slots were full, as for [`weapons::beyond`].
pub fn beyond(vehicle: &OwnedItem) -> Result<Vec<&OwnedItem>, Said> {
    let edition = Edition::SR4;
    let most: i32 = slots(vehicle, edition)?.iter().map(|s| s.total).sum();
    let own = vehicle.children.iter();
    let own = own.filter(|c| c.kind == "vehicles/mods" && c.equipped && !c.included);
    let parts: Result<Vec<_>, Said> = own
        .map(|m| Ok((m, f64::from(slots_of(vehicle, m, edition)?))))
        .collect();
    Ok(weapons::past(parts?, most.into()))
}

/// The room a vehicle has for modifications, and what is taken.
pub fn slots(vehicle: &OwnedItem, edition: Edition) -> Result<Vec<Slots>, Said> {
    let fitted = vehicle
        .children
        .iter()
        .filter(|c| c.file() == "vehicles" && c.kind != VEHICLE && c.equipped && !c.included);
    let mut parts = vec![];
    for part in fitted {
        parts.push((part, slots_of(vehicle, part, edition)?));
    }
    let mut problems = vec![];
    let body = whole(vehicle, "body", &mut problems);
    let one = |name: &str, used, total| Slots {
        name: name.to_string(),
        used,
        total,
    };
    let used: i32 = parts.iter().map(|(_, n)| (*n).max(0)).sum();
    let out = if edition == Edition::SR4 {
        // The game data has these with the mods it is sold with.
        let extra = vehicle.data.pointer("/mods/addslots").map_or("", text);
        let extra = extra
            .parse()
            .unwrap_or_else(|_| whole(vehicle, "addslots", &mut problems));
        let (total, _) = stats(vehicle, edition, None);
        vec![one("", used, total.body.max(4) + extra)]
    } else if is_drone(vehicle) {
        let own = match vehicle.field("modslots") {
            "" => body,
            _ => whole(vehicle, "modslots", &mut problems),
        };
        // Only one downgrade makes room; other trade-offs all do.
        let (down, traded): (Vec<_>, Vec<_>) = parts
            .iter()
            .filter(|(_, n)| *n < 0)
            .partition(|(m, _)| m.data.get("downgrade").is_some_and(|d| d != "False"));
        let traded: i32 = traded.iter().map(|(_, n)| -n).sum();
        let down = down.iter().map(|(_, n)| -n).max().unwrap_or(0);
        vec![one("", used, own + traded + down)]
    } else {
        let count = |name: &str| -> i32 {
            let mine = parts.iter().filter(|(part, _)| match part.kind == MOUNT {
                true => name == "Weapons",
                false => part.field("category") == name,
            });
            mine.map(|(_, n)| n).sum()
        };
        let mut all = vec![];
        for name in SR5_CATEGORIES {
            let field = match name {
                "Weapons" => "weaponmodslots".to_string(),
                _ => format!("{}modslots", name.to_lowercase()),
            };
            let extra = whole(vehicle, &field, &mut problems);
            all.push(one(name, count(name), body + extra));
        }
        all
    };
    match problems.pop() {
        Some(problem) => Err(problem),
        None => Ok(out),
    }
}

// -- The sheet --

/// Every vehicle and drone the character has. Its pools must be filled in first.
pub fn of(c: &ComputedCharacter, facts: &Facts) -> Vec<VehicleSheet> {
    if c.base.edition == Edition::SR6 {
        return vec![];
    }
    let mut out = vec![];
    collect(&c.base.items, c, facts, &mut out);
    out
}

/// Some gear and augmentations come with a vehicle.
fn collect(items: &[OwnedItem], c: &ComputedCharacter, facts: &Facts, out: &mut Vec<VehicleSheet>) {
    for item in items {
        if item.kind == VEHICLE {
            out.push(sheet(item, c, facts));
        }
        collect(&item.children, c, facts, out);
    }
}

fn sheet(vehicle: &OwnedItem, c: &ComputedCharacter, facts: &Facts) -> VehicleSheet {
    let edition = c.base.edition;
    let (stats, mut problems) = stats(vehicle, c.base.rules(), None);
    let slots = slots(vehicle, edition).unwrap_or_else(|problem| {
        problems.push(problem);
        vec![]
    });
    for m in mods(vehicle).filter(|m| !m.included) {
        let bonus = m.data.get("bonus").and_then(Value::as_object);
        let tags = bonus.into_iter().flat_map(|b| b.keys());
        for tag in tags.filter(|t| !t.starts_with(['@', '$'])) {
            match tag.as_str() {
                "armor" | "selecttext" => {}
                // Chummer swaps the sensor for a bigger one when this is added.
                "improvesensor" => problems.push(say!(
                    "{name}: fit the next bigger sensor yourself, if it isn't there yet",
                    name = name(&m.kind, &m.name)
                )),
                tag if applies(tag, edition) => {}
                _ => problems.push(say!(
                    "{name}: part of what it does isn't counted yet",
                    name = name(&m.kind, &m.name)
                )),
            }
        }
    }
    let mut ignored = vec![]; // Reported by `stats` already.
    let half_up = |n: i32| (n.max(0) + 1) / 2;
    let condition_monitor = if edition == Edition::SR4 {
        8 + half_up(whole(vehicle, "body", &mut ignored))
    } else {
        let base = match vehicle.field("category") {
            "Drones: Anthro" => 8,
            _ if is_drone(vehicle) => 6,
            _ => 12,
        };
        let limbs: i32 = mods(vehicle)
            .filter(|m| m.equipped)
            .map(|m| whole(m, "conditionmonitor", &mut problems))
            .sum();
        base + half_up(stats.body) + limbs
    };
    let matrix = (edition == Edition::SR4).then(|| {
        let base = whole(vehicle, "devicerating", &mut ignored);
        let mut best = |field| best(vehicle, field, base, &mut problems);
        Matrix {
            response: best("response"),
            system: best("system"),
            firewall: best("firewall"),
            signal: best("signal"),
        }
    });
    let mut rolls = Rolls {
        c,
        vehicle,
        stats: &stats,
        facts,
        softs: autosofts(vehicle, c),
    };
    let console = match edition == Edition::SR5 && is_drone(vehicle) {
        true => consoles::of_drone(c, &vehicle.id),
        false => None,
    };
    let initiative = (stats.pilot > 0).then(|| match &matrix {
        // SR4A p. 245.
        Some(matrix) => VehicleInitiative {
            score: stats.pilot + matrix.response,
            dice: 3,
        },
        // SR5 p. 270.
        None => VehicleInitiative {
            score: 2 * stats.pilot,
            dice: 4,
        },
    });
    let weapons = rolls.weapons();
    let pools = rolls.pools();
    problems.sort();
    problems.dedup();
    VehicleSheet {
        item_id: vehicle.id.clone(),
        name: match own_name(vehicle) {
            "" => vehicle.name.clone(),
            own => format!("{own} ({})", vehicle.name),
        },
        category: vehicle.field("category").to_string(),
        drone: is_drone(vehicle),
        matrix,
        condition_monitor,
        matrix_monitor: (edition != Edition::SR4).then(|| 8 + half_up(stats.device_rating)),
        initiative,
        noise_reduction: console.map(|i| {
            let all = consoles::noise_reduction(c, Some(i));
            all.iter().map(|n| n.value).sum()
        }),
        console: console.map(|i| i.id.clone()).unwrap_or_default(),
        damage: whole(vehicle, "physicalcmfilled", &mut ignored),
        slots,
        weapons,
        pools,
        problems,
        stats,
    }
}

// -- Dice --

/// The software a drone runs, or its console runs for it. In SR5 a drone with any of its own has
/// none from the console (core p. 267).
fn autosofts<'a>(vehicle: &'a OwnedItem, c: &'a ComputedCharacter) -> Vec<&'a OwnedItem> {
    let own = consoles::autosofts(&vehicle.children);
    if !own.is_empty() || c.base.edition != Edition::SR5 {
        return own;
    }
    let console = consoles::of_drone(c, &vehicle.id);
    console.map_or(vec![], |i| consoles::autosofts(&i.children))
}

/// The skills that could steer it. What a drone or military craft moves on isn't in the data.
fn piloting(category: &str) -> Option<&'static [&'static str]> {
    Some(match category {
        "Bikes"
        | "Cars"
        | "Trucks"
        | "Municipal/Construction"
        | "Hovercraft"
        | "Personal Mobility Vehicles" => &["Pilot Ground Craft"],
        "Boats" | "Submarines" | "Watercraft" | "Boats & Subs" => &["Pilot Watercraft"],
        "Fixed-Wing Aircraft"
        | "Rotorcraft"
        | "Rotocraft"
        | "VTOL/VSTOL"
        | "LTAV"
        | "LAVs"
        | "Winged Planes"
        | "Zeppelin"
        | "Gliders and FPMV" => &["Pilot Aircraft"],
        "Drones: Anthro" => &["Pilot Walker", "Pilot Anthroform"],
        _ => return None,
    })
}

struct Rolls<'a> {
    c: &'a ComputedCharacter,
    vehicle: &'a OwnedItem,
    stats: &'a Stats,
    facts: &'a Facts,
    softs: Vec<&'a OwnedItem>,
}

impl Rolls<'_> {
    fn sr4(&self) -> bool {
        self.c.base.edition == Edition::SR4
    }

    fn skill(&self, name: &str) -> Option<&SkillPool> {
        let Pools { skills, .. } = &self.c.pools;
        skills.iter().find(|s| s.name == name && !s.knowledge)
    }

    fn pool(&self, name: Said, dice: Option<i32>, limit: Said, made_of: Said) -> VehiclePool {
        VehiclePool {
            name,
            dice: dice.map(|d| d.max(0)),
            limit: if self.sr4() { Said::default() } else { limit },
            made_of,
            ..Default::default()
        }
    }

    /// "Handling 4/3": the second for rough ground.
    fn handling(&self, more: i32) -> Said {
        let (road, rough) = (self.stats.handling, self.stats.offroad_handling);
        match road == rough {
            true => say!("Handling {road}", road = road + more),
            false => say!(
                "Handling {road}/{rough}",
                road = road + more,
                rough = rough + more
            ),
        }
    }

    /// What a drone does by itself: `base`, usually its Pilot, and the right autosoft.
    fn alone(
        &self,
        name: Said,
        base: (&str, i32),
        soft: &str,
        fits: &dyn Fn(&str) -> bool,
        limit: Said,
    ) -> VehiclePool {
        let ours: Vec<_> = self.softs.iter().filter(|s| s.name == soft).collect();
        let right = ours.iter().filter(|s| {
            let choice = s.choice.to_lowercase();
            // Players also write "All" for what the group's drones share.
            choice == "all" || fits(&choice)
        });
        let short = match soft {
            "[Model] Evasion Autosoft" => k("Evasion"),
            "[Model] Maneuvering Autosoft" => k("Maneuvering"),
            "[Model] Stealth Autosoft" => k("Stealth"),
            "Clearsight Autosoft" | "Clearsight" => k("Clearsight"),
            "[Weapon] Melee Autosoft" => k("Melee"),
            "[Weapon] Targeting Autosoft" | "Targeting" => k("Targeting"),
            "Defense" => k("Defense"),
            "Maneuver" => k("Maneuver"),
            "Covert Ops" => k("Covert Ops"),
            other => other,
        };
        let (from, dice) = base;
        if let Some(rating) = right.map(|s| s.rating).max() {
            let made_of = say!(
                "{from} {dice} + {soft} {rating}",
                from = word(from),
                dice,
                soft = word(short),
                rating
            );
            return self.pool(name, Some(dice + rating), limit, made_of);
        }
        let mut made_of = match self.sr4() {
            true => say!("needs a {soft} autosoft", soft = word(short)),
            false => say!(
                "{from} {dice} − 1, without the right {soft} autosoft",
                from = word(from),
                dice,
                soft = word(short)
            ),
        };
        if !ours.is_empty() {
            let others = names("", ours.iter().map(|s| s.choice.as_str()));
            made_of = say!("{made_of} (it has one for {others})", made_of, others);
        }
        if self.sr4() {
            return self.pool(name, None, limit, made_of);
        }
        self.pool(name, Some(dice - 1), limit, made_of)
    }

    /// What withdrawal takes from a test with these attributes, and what the test is made of then.
    fn less(&self, codes: &[&str], made_of: Said) -> (i32, Said) {
        match habits::penalty(&self.c.base, codes) {
            0 => (0, made_of),
            taken => (
                taken,
                say!("{made_of} − withdrawal {taken}", made_of, taken),
            ),
        }
    }

    /// Dice a control rig gives while jumped in.
    fn rig(&self, skill: &SkillPool) -> i32 {
        if self.sr4() {
            let rig = |i: &OwnedItem| i.is_ware() && i.equipped && i.name.contains("Control Rig");
            return if self.c.base.items.iter().any(rig) {
                2
            } else {
                0
            };
        }
        let jumped = skill.situational.iter().filter(|s| s.when == "jumped in");
        jumped.map(|s| s.value).sum()
    }

    fn pools(&mut self) -> Vec<VehiclePool> {
        let mut out = vec![];
        let known = piloting(self.vehicle.field("category"));
        let steering = self.c.pools.skills.iter().filter(|s| match known {
            Some(names) => names.contains(&s.name.as_str()),
            None => s.name.starts_with("Pilot ") && s.rating > 0,
        });
        // SR4 handling changes the dice; SR5 handling limits the hits.
        let handling = if self.sr4() { self.stats.handling } else { 0 };
        let with = |parts: Said| match handling {
            0 => parts,
            n if n < 0 => say!("{parts} − Handling {handling}", parts, handling = n.abs()),
            handling => say!("{parts} + Handling {handling}", parts, handling),
        };
        for s in steering {
            let own = match s.rating {
                0 => say!(
                    "{attribute} untrained",
                    attribute = word(s.attribute.as_str())
                ),
                rating => say!(
                    "{rating} + {attribute}",
                    rating,
                    attribute = word(s.attribute.as_str())
                ),
            };
            let (taken, own) = self.less(&[s.attribute.as_str()], own);
            let dice = s.alone(self.c).map(|p| p + attribute(self.c, &s.attribute));
            let dice = dice.map(|p| p + handling - taken);
            let made_of = if dice.is_some() {
                with(own.clone())
            } else {
                say!("needs training")
            };
            let name = say!("{name}", name = skill_name(s.name.as_str()));
            let steered = match is_drone(self.vehicle) {
                true => By::Remote,
                false => By::Driver,
            };
            out.push(VehiclePool {
                by: steered,
                ..self.pool(name, dice, self.handling(0), made_of)
            });
            let rig = self.rig(s);
            if let (Some(dice), true) = (dice, rig > 0) {
                let made_of = with(say!("{own} + control rig {rig}", own, rig));
                let name = say!("{name}, jumped in", name = skill_name(s.name.as_str()));
                out.push(VehiclePool {
                    by: By::Remote,
                    ..self.pool(name, Some(dice + rig), self.handling(rig), made_of)
                });
            }
        }
        let a = &self.c.computed_attributes;
        let (rea, int) = (i32::from(a.reaction), i32::from(a.intuition));
        let defense = match is_drone(self.vehicle) {
            true => say!("Defense, steered"),
            false => say!("Defense, driving"),
        };
        let defense = match self.sr4() {
            true => self.pool(
                defense,
                Some(rea),
                Said::default(),
                say!("Reaction {rea}", rea),
            ),
            false => {
                let made_of = say!("Reaction {rea} + Intuition {int}", rea, int);
                let (taken, made_of) = self.less(&["REA", "INT"], made_of);
                let dice = Some(rea + int - taken);
                self.pool(defense, dice, Said::default(), made_of)
            }
        };
        out.push(VehiclePool {
            by: By::Driver,
            defense: true,
            ..defense
        });
        let (body, armor) = (self.stats.body, self.stats.armor);
        let made_of = say!("Body {body} + Armor {armor}", body, armor);
        out.push(self.pool(
            say!("Resist damage"),
            Some(body + armor),
            Said::default(),
            made_of,
        ));
        if is_drone(self.vehicle) {
            // Software for one model names it, sometimes only in part.
            let (name, own) = (
                self.vehicle.name.to_lowercase(),
                own_name(self.vehicle).to_lowercase(),
            );
            // SR4 names a kind of vehicle instead, or "Self".
            let model = |choice: &str| {
                self.sr4()
                    || choice.is_empty()
                    || name.contains(choice)
                    || (!own.is_empty() && own == choice)
            };
            let (sensor, handling) = (
                say!("Sensor {sensor}", sensor = self.stats.sensor),
                self.handling(0),
            );
            for (name, old, new) in [
                (
                    say!("Defense, by itself"),
                    "Defense",
                    "[Model] Evasion Autosoft",
                ),
                (
                    say!("Maneuver, by itself"),
                    "Maneuver",
                    "[Model] Maneuvering Autosoft",
                ),
                (
                    say!("Sneak, by itself"),
                    "Covert Ops",
                    "[Model] Stealth Autosoft",
                ),
                (
                    say!("Notice, by itself"),
                    "Clearsight",
                    "Clearsight Autosoft",
                ),
            ] {
                let soft = if self.sr4() { old } else { new };
                let pilot = (k("Pilot"), self.stats.pilot);
                let (base, limit) = match old {
                    "Clearsight" if self.sr4() => {
                        ((k("Sensor"), self.stats.sensor), Said::default())
                    }
                    "Clearsight" => (pilot, sensor.clone()),
                    _ => (pilot, handling.clone()),
                };
                let mut pool = self.alone(name, base, soft, &model, limit);
                if self.sr4() && old == "Maneuver" && pool.dice.is_some() {
                    let steer = self.stats.handling;
                    pool.dice = pool.dice.map(|d| (d + steer).max(0));
                    pool.made_of = with(pool.made_of);
                }
                out.push(pool);
            }
        }
        out
    }

    fn weapons(&mut self) -> Vec<VehicleWeapon> {
        let mut found = vec![];
        for part in self.vehicle.children.iter().filter(|p| p.equipped) {
            if part.kind == "weapons/weapons" {
                found.push((String::new(), part));
            } else if part.file() == "vehicles" {
                armed(part, &part.name, &mut found);
            }
        }
        let weapon = |(mount, w): (String, &OwnedItem)| {
            let user = arms::Mounted {
                vehicle: self.vehicle,
                body: self.stats.body,
                handling: self.stats.handling,
            };
            let numbers = arms::mounted(self.c, &user, w, self.facts);
            VehicleWeapon {
                item_id: w.id.clone(),
                name: w.label(),
                mount,
                damage: numbers.damage.clone(),
                ap: numbers.ap.clone(),
                mode: numbers.modes.clone(),
                pools: self.attack(w, &numbers.accuracy),
                numbers,
            }
        };
        found.into_iter().map(weapon).collect()
    }

    fn attack(&self, weapon: &OwnedItem, accuracy: &str) -> Vec<VehiclePool> {
        let mut out = vec![];
        let limit = say!("Accuracy {accuracy}", accuracy);
        if let Some(gunnery) = self.skill("Gunnery")
            && let Some(alone) = gunnery.alone(self.c)
        {
            let a = &self.c.computed_attributes;
            let (agility, logic) = (i32::from(a.agility), i32::from(a.logic));
            let own = match gunnery.rating {
                0 => say!("untrained"),
                rating => say!("{skill} {rating}", skill = skill_name("Gunnery"), rating),
            };
            let made_of = say!("{own} + {by}", own = own.clone(), by = word("Agility"));
            let (taken, made_of) = self.less(&["AGI"], made_of);
            let by_hand = self.pool(
                say!("{name}", name = skill_name("Gunnery")),
                Some(alone + agility - taken),
                limit.clone(),
                made_of,
            );
            out.push(VehiclePool {
                by: By::Driver,
                ..by_hand
            });
            let dice = alone + logic;
            if !self.sr4() {
                let made_of = say!("{own} + {by}", own = own.clone(), by = word("Logic"));
                let (taken, made_of) = self.less(&["LOG"], made_of);
                let dice = Some(dice - taken);
                let remote = self.pool(say!("Gunnery, remote"), dice, limit.clone(), made_of);
                out.push(VehiclePool {
                    by: By::Remote,
                    ..remote
                });
            }
            let rig = self.rig(gunnery);
            if rig > 0 {
                let (dice, by) = match self.sr4() {
                    true => (dice - logic + agility, "Agility"),
                    false => (dice, "Logic"),
                };
                let made_of = say!("{own} + {by} + control rig {rig}", own, by = word(by), rig);
                let (taken, made_of) = self.less(&["LOG"], made_of);
                let jumped = self.pool(
                    say!("Gunnery, jumped in"),
                    Some(dice + rig - taken),
                    limit.clone(),
                    made_of,
                );
                out.push(VehiclePool {
                    by: By::Remote,
                    ..jumped
                });
            }
        }
        if is_drone(self.vehicle) {
            let melee = weapon.field("type") == "Melee";
            let soft = match (self.sr4(), melee) {
                (true, _) => "Targeting",
                (false, true) => "[Weapon] Melee Autosoft",
                (false, false) => "[Weapon] Targeting Autosoft",
            };
            let name = weapon.name.to_lowercase();
            let category = weapon.field("category").to_lowercase();
            let sr4 = self.sr4();
            let fits = |choice: &str| {
                // SR4 software is for a kind of weapon, SR5 software for one model.
                choice == name || sr4 && (choice.is_empty() || category.contains(choice))
            };
            let mut alone = self.alone(
                say!("By itself"),
                (k("Pilot"), self.stats.pilot),
                soft,
                &fits,
                limit,
            );
            // Rigger 5.0 p. 127. No Essence was paid for it, so it gives one die (core p. 433).
            let smart = |p: &OwnedItem| p.equipped && p.wireless && p.name.starts_with("Smartgun");
            if let Some(dice) = alone.dice
                && !melee
                && self.softs.iter().any(|s| s.name == "Smartsoft")
                && weapon.wireless
                && weapon.children.iter().any(smart)
            {
                alone.dice = Some(dice + 1);
                alone.made_of = say!("{made_of} + Smartsoft 1", made_of = alone.made_of);
            }
            out.push(alone);
        }
        out
    }
}

fn armed<'a>(part: &'a OwnedItem, holder: &str, out: &mut Vec<(String, &'a OwnedItem)>) {
    for child in part.children.iter().filter(|c| c.equipped) {
        match child.kind.as_str() {
            "weapons/weapons" => out.push((holder.to_string(), child)),
            _ => armed(child, holder, out),
        }
    }
}

#[cfg(test)]
mod tests;
