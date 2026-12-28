//! Commlinks, cyberdecks and consoles with everything in them, and what the character rolls and
//! acts at in the Matrix with the one in use or a living persona.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    consoles::{self, Console, NoiseReduction},
    effects::{Effect, EffectKind, total},
    expr, habits, pools, programs as pirated,
};
use crate::model::said::{Said, k, name};
use crate::model::{
    character::ComputedCharacter,
    edition::Edition,
    items::OwnedItem,
    rule_table::{Rule, Rules},
};
use crate::say;

/// What the game data says about using the Matrix.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    /// SR4: the skill each program is used with.
    pub program_skills: HashMap<String, String>,
    /// SR4: names of hacking programs, which age faster than others.
    pub hacking: HashSet<String>,
    /// SR5: what can be done.
    pub actions: Vec<Action>,
}

#[derive(Debug, Clone, Default)]
pub struct Action {
    pub name: String,
    /// "{LOG} + {Hacking} v. {Action: INT Firewall Defense}"
    pub dice: String,
    /// "{Icon: Sleaze}"
    pub limit: String,
    /// Rolled against what others do.
    pub defense: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Matrix {
    pub devices: Vec<Device>,
    /// With the device in use. Empty without one.
    pub initiative: Vec<MatrixInitiative>,
    pub pools: Vec<MatrixPool>,
    pub problems: Vec<Said>,
    /// What doesn't follow the rules, or doesn't count in full.
    #[serde(default)]
    pub notes: Vec<Said>,
    /// SR5 only, as what follows.
    #[serde(default)]
    pub noise_reduction: Vec<NoiseReduction>,
    #[serde(default)]
    pub consoles: Vec<Console>,
}

/// Something to use the Matrix with.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Device {
    pub item_id: String,
    pub name: String,
    pub active: bool,
    /// SR4: Response, Signal, Firewall and System. SR5: Attack, Sleaze, Data Processing and
    /// Firewall.
    pub attributes: Vec<MatrixAttribute>,
    /// 0 in SR4.
    pub device_rating: i32,
    /// Everything that can run on it.
    pub programs: Vec<Program>,
    /// Names of the programs that are running.
    pub running: Vec<String>,
    /// SR5: how many can. SR4: how many before Response drops.
    pub program_limit: i32,
    /// Boxes of Matrix damage it takes.
    pub boxes: i32,
    /// SR5: its attributes can be put in another order.
    pub can_swap: bool,
    /// The attribute an Overclocker raised; None if that isn't possible.
    pub overclocked: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, rename = "MatrixProgram")]
pub struct Program {
    pub item_id: String,
    pub name: String,
    pub running: bool,
    #[serde(default)]
    pub rating: i32,
    /// SR4: a copy that gets worse unless it is patched.
    #[serde(default)]
    pub pirated: bool,
    /// How much of its rating is lost by now.
    #[serde(default)]
    pub lost: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MatrixAttribute {
    pub name: String,
    pub value: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MatrixInitiative {
    /// "Cold sim"
    pub mode: String,
    pub score: i32,
    /// SR5: dice. SR4: passes.
    pub dice: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MatrixPool {
    pub name: String,
    pub dice: i32,
    /// SR5: "Sleaze", and its value. Empty if there is none.
    pub limit_name: String,
    pub limit: i32,
    /// SR5: noise takes no dice from it, and Full Matrix Defense adds some.
    #[serde(default)]
    pub defense: bool,
}

const ATTACK: usize = 0;
const DATA_PROCESSING: usize = 2;
const SR5: [(&str, &str); 4] = [
    ("Attack", "attack"),
    ("Sleaze", "sleaze"),
    ("Data Processing", "dataprocessing"),
    ("Firewall", "firewall"),
];

pub fn applies(tag: &str, edition: Edition) -> Option<EffectKind> {
    // The rest of these are read with what else changes a living persona.
    match (tag, edition) {
        ("matrixinitiative", Edition::SR4) => Some(EffectKind::MatrixInitiative),
        ("overclocker", Edition::SR5 | Edition::SR6) => Some(EffectKind::Overclocker),
        _ => None,
    }
}

/// Programs that need room on a device to run.
pub fn is_program(item: &OwnedItem, edition: Edition) -> bool {
    let category = item.field("category");
    if item.kind != "gear/gears" {
        return false;
    }
    match edition {
        Edition::SR4 => {
            category.starts_with("Autosofts")
                || [
                    "ARE Programs",
                    "Data Software",
                    "Malware",
                    "Matrix Programs",
                    "Sensor Software",
                    "Tactical AR Software",
                    "Telematics Infrastructure Software",
                ]
                .contains(&category)
        }
        _ => {
            category.ends_with("Programs")
                || category.ends_with("Apps")
                || ["Autosofts", "Software", "Skillsofts"]
                    .iter()
                    .any(|start| category.starts_with(start))
        }
    }
}

fn is_device(item: &OwnedItem, edition: Edition) -> bool {
    if item.kind != "gear/gears" {
        return false;
    }
    let category = item.field("category");
    match edition {
        Edition::SR4 => {
            matches!(category, "Commlink" | "Cyberdecks") && !item.field("response").is_empty()
        }
        _ => {
            let made_for_it = [
                "Commlinks",
                "Cyberdecks",
                "Cyberterminals",
                "Rigger Command Consoles",
            ];
            made_for_it.contains(&category) || item.field("canformpersona").contains("Self")
        }
    }
}

fn devices_in<'a>(items: &'a [OwnedItem], edition: Edition, out: &mut Vec<&'a OwnedItem>) {
    for item in items {
        // What is in a vehicle works for the vehicle. A living persona has a place of its own.
        if !item.in_use() || item.file() == "vehicles" || item.name == "Living Persona" {
            continue;
        }
        if is_device(item, edition) {
            out.push(item);
        }
        devices_in(&item.children, edition, out);
    }
}

/// A number of an item; None if it has none.
fn number(item: &OwnedItem, text: &str, problems: &mut Vec<Said>) -> Option<i32> {
    if text.trim().is_empty() {
        return None;
    }
    let vars = [("Rating", f64::from(item.rating))];
    match expr::evaluate(text, &vars) {
        Ok(value) => Some(value as i32),
        Err(problem) => {
            let name = name(&item.kind, &item.name);
            problems.push(say!("{name}: {problem}", name, problem));
            None
        }
    }
}

/// The value an array gives an attribute, in the order the player put it.
fn from_array(item: &OwnedItem, field: &str, index: usize) -> Option<String> {
    let array: Vec<&str> = item.field(field).split(',').map(str::trim).collect();
    if array.len() != SR5.len() {
        return None;
    }
    let from = match item.array.len() {
        4 => item.array[index],
        _ => index,
    };
    array.get(from).map(|v| v.to_string())
}

/// The most that an upgrade adds to what a device had (SR4A p. 222).
const MOST_UPGRADE: i32 = 2;

fn sr4_device(
    item: &OwnedItem,
    rules: Rules,
    problems: &mut Vec<Said>,
    notes: &mut Vec<Said>,
) -> Device {
    /// The best of what is in it, counting upgrades within an operating system.
    fn best(item: &OwnedItem, field: &str, only: &[&str], problems: &mut Vec<Said>) -> i32 {
        let mut highest = 0;
        for part in item.children.iter().filter(|c| c.equipped) {
            if only.contains(&part.field("category")) {
                let own = number(part, part.field(field), problems).unwrap_or(0);
                highest = highest.max(own).max(best(part, field, only, problems));
            }
        }
        highest
    }
    let hardware = ["Commlink Upgrade"];
    let software = [
        "Commlink Operating System",
        "Commlink Operating System Upgrade",
    ];
    let mut own = |field: &str, only: &[&str], problems: &mut Vec<Said>| {
        let own = number(item, item.field(field), problems).unwrap_or(0);
        let systems = item.children.iter();
        let systems = systems.filter(|c| c.equipped && c.field("category") == software[0]);
        let bought = match only == software {
            true => systems.filter_map(|c| c.field(field).parse().ok()).max(),
            false => None,
        };
        let original = own.max(bought.unwrap_or(0));
        let found = own.max(best(item, field, only, problems));
        let most = original + MOST_UPGRADE;
        if original == 0 || found <= most {
            return found;
        }
        notes.push(say!(
            "{name}: an upgrade to {found} counts only as {most}",
            name = name(&item.kind, &item.name),
            found = found,
            most = most
        ));
        most
    };
    let mut response = own("response", &hardware, problems);
    let signal = own("signal", &hardware, problems);
    let firewall = own("firewall", &software, problems);
    // More than the hardware can carry is lost (SR4A p. 222), before programs slow it down.
    let mut system = own("system", &software, problems);
    if response > 0 {
        system = system.min(response);
    }
    let running = running(item, Edition::SR4);
    let ergonomic = rules.on(Rule::ErgonomicPrograms);
    let light = |p: &OwnedItem| ergonomic && p.children.iter().any(|c| c.name == "Ergonomic");
    let heavy = running.iter().filter(|p| !light(p)).count() as i32;
    if system > 0 && rules.on(Rule::CrowdedCommlink) {
        response = (response - heavy / system).max(0);
    }
    let attribute = |name: &str, value| MatrixAttribute {
        name: name.to_string(),
        value,
    };
    Device {
        attributes: vec![
            attribute("Response", response),
            attribute("Signal", signal),
            attribute("Firewall", firewall),
            attribute("System", system),
        ],
        running: running.into_iter().map(OwnedItem::label).collect(),
        program_limit: (system - 1).max(0),
        boxes: 8 + (system + 1) / 2,
        ..Default::default()
    }
}

fn sr5_device(item: &OwnedItem, overclocker: bool, problems: &mut Vec<Said>) -> Device {
    let category = item.field("category");
    let commlink = category == "Commlinks";
    let rating = number(item, item.field("devicerating"), problems);
    let rating = rating.unwrap_or(if commlink { 2 } else { 0 });
    let parts: Vec<&OwnedItem> = item.children.iter().filter(|c| c.equipped).collect();
    let may_overclock = overclocker && category == "Cyberdecks";
    let mut attributes = vec![];
    for (i, (name, field)) in SR5.into_iter().enumerate() {
        let text = from_array(item, "attributearray", i);
        let own = text.unwrap_or_else(|| item.field(field).to_string());
        let own = number(item, &own, problems);
        // Only those meant for hacking can attack or hide.
        let mut value = own.unwrap_or(if i >= DATA_PROCESSING { rating } else { 0 });
        for part in &parts {
            let text = from_array(part, "modattributearray", i);
            let text = text.unwrap_or_else(|| part.field(&format!("mod{field}")).to_string());
            value += number(part, &text, problems).unwrap_or(0);
        }
        if may_overclock && item.overclocked == name {
            value += 1;
        }
        attributes.push(MatrixAttribute {
            name: name.to_string(),
            value: value.max(0),
        });
    }
    let limit = number(item, item.field("programs"), problems);
    let mut limit = limit.unwrap_or(if commlink { rating } else { 0 });
    let mut boxes = 8 + (rating + 1) / 2;
    for part in &parts {
        limit += number(part, part.field("programs"), problems).unwrap_or(0);
        boxes += number(part, part.field("matrixcmbonus"), problems).unwrap_or(0);
    }
    Device {
        attributes,
        device_rating: rating,
        running: (running(item, Edition::SR5).into_iter())
            .map(OwnedItem::label)
            .collect(),
        program_limit: limit,
        boxes: boxes.max(1),
        can_swap: from_array(item, "attributearray", ATTACK).is_some(),
        overclocked: may_overclock.then(|| item.overclocked.clone()),
        ..Default::default()
    }
}

fn running(item: &OwnedItem, edition: Edition) -> Vec<&OwnedItem> {
    let parts = item.children.iter().filter(|c| c.equipped);
    parts.filter(|c| is_program(c, edition)).collect()
}

/// What a program has lost by now; 0 as long as nobody can say.
fn lost(c: &ComputedCharacter, program: &OwnedItem, facts: &Facts) -> Option<i32> {
    let fast = program.field("category") == "Malware" || facts.hacking.contains(&program.name);
    pirated::lost(c, program, fast)
}

fn programs(c: &ComputedCharacter, item: &OwnedItem, facts: &Facts) -> Vec<Program> {
    let edition = c.base.edition;
    let all = item.children.iter().filter(|p| is_program(p, edition));
    all.map(|p| Program {
        item_id: p.id.clone(),
        name: p.label(),
        running: p.equipped,
        rating: p.rating,
        pirated: pirated::is_pirated(p),
        lost: lost(c, p, facts).unwrap_or(0),
    })
    .collect()
}

fn attribute(device: &Device, name: &str) -> i32 {
    let found = device.attributes.iter().find(|a| a.name == name);
    found.map_or(0, |a| a.value)
}

fn initiative(c: &ComputedCharacter, device: &Device) -> Vec<MatrixInitiative> {
    let edition = c.base.edition;
    let bonus = |kind| total(&c.effects, kind, edition) as i32;
    let intuition = pools::attribute(c, "INT") + bonus(EffectKind::MatrixInitiative);
    let (dice, extra) = (
        bonus(EffectKind::MatrixInitiativeDice),
        bonus(EffectKind::MatrixInitiativeDiceExtra),
    );
    let line = |mode: &str, score, dice| MatrixInitiative {
        mode: mode.to_string(),
        score,
        dice,
    };
    if edition == Edition::SR4 {
        let score = intuition + attribute(device, "Response");
        return vec![line(k("VR"), score, 1 + dice + extra)];
    }
    let score = intuition + attribute(device, "Data Processing");
    vec![
        line(k("AR"), c.initiative, c.initiative_dice.into()),
        line(k("Cold sim"), score, c.base.rules().cold_sim(dice + extra)),
        line(k("Hot sim"), score, c.base.rules().hot_sim(dice + extra)),
    ]
}

/// A skill without its attribute. None: it can't be tried.
fn skill(c: &ComputedCharacter, name: &str) -> Option<i32> {
    let found = c.pools.skills.iter().find(|s| s.name == name)?;
    found.alone(c)
}

fn sr4_pools(
    c: &ComputedCharacter,
    device: &Device,
    item: &OwnedItem,
    facts: &Facts,
) -> Vec<MatrixPool> {
    let system = attribute(device, "System");
    let pool = |program: &&OwnedItem| {
        let used_with = facts.program_skills.get(&program.name)?;
        let skill = c.pools.skills.iter().find(|s| s.name == *used_with)?;
        // Untrained characters use Logic and lose a die instead.
        (skill.rating > 0).then(|| MatrixPool {
            name: format!("{} + {}", skill.name, program.name),
            // Programs run no better than the system they're on.
            dice: skill.rating
                + skill.bonus
                + (program.rating - lost(c, program, facts).unwrap_or(0)).min(system),
            ..Default::default()
        })
    };
    running(item, Edition::SR4)
        .iter()
        .filter_map(pool)
        .collect()
}

/// The actions of SR5, for the list of texts: the game data has no names for them in other
/// languages.
#[allow(dead_code)]
const ACTIONS: [&str; 59] = [
    k("Break Target Lock @matrix"),
    k("Brute Force (1 Mark) @matrix"),
    k("Brute Force (2 Marks) @matrix"),
    k("Brute Force (3 Marks) @matrix"),
    k("Calibration @matrix"),
    k("Check Overwatch Score @matrix"),
    k("Confuse Pilot @matrix"),
    k("Crack File @matrix"),
    k("Crash Program @matrix"),
    k("Data Spike @matrix"),
    k("Denial of Service @matrix"),
    k("Detect Target Lock @matrix"),
    k("Disarm Data Bomb @matrix"),
    k("Edit File @matrix"),
    k("Erase Mark (1 Mark) @matrix"),
    k("Erase Mark (2 Marks) @matrix"),
    k("Erase Mark (3 Marks) @matrix"),
    k("Erase Matrix Signature @matrix"),
    k("Format Device @matrix"),
    k("Garbage In/Garbage Out @matrix"),
    k("Hack on the Fly (1 Mark) @matrix"),
    k("Hack on the Fly (2 Marks) @matrix"),
    k("Hack on the Fly (3 Mark) @matrix"),
    k("Haywire @matrix"),
    k("Hide @matrix"),
    k("I Am the Firewall (Complex) @matrix"),
    k("I Am the Firewall (Interrupt) @matrix"),
    k("INT Data Processing Defense @matrix"),
    k("INT Firewall Defense @matrix"),
    k("Intervene @matrix"),
    k("Jack Out @matrix"),
    k("Jam Signals @matrix"),
    k("Jump into Rigged Device @matrix"),
    k("LOG Attack Defense @matrix"),
    k("LOG Data Processing Defense @matrix"),
    k("LOG Firewall Defense @matrix"),
    k("LOG Sleaze Defense @matrix"),
    k("Masquerade @matrix"),
    k("Matrix Perception @matrix"),
    k("Matrix Search @matrix"),
    k("Popup @matrix"),
    k("Reboot Device @matrix"),
    k("Set Data Bomb @matrix"),
    k("Snoop @matrix"),
    k("Spoof Command @matrix"),
    k("Squelch @matrix"),
    k("Subvert Infrastructure @matrix"),
    k("Suppress Noise @matrix"),
    k("Tag @matrix"),
    k("Target Device @matrix"),
    k("Terminate Data Transfer @matrix"),
    k("Trace Icon @matrix"),
    k("Trackback @matrix"),
    k("Transfer Data @matrix"),
    k("WIL Attack Defense @matrix"),
    k("WIL Data Processing Defense @matrix"),
    k("WIL Firewall Defense @matrix"),
    k("WIL Sleaze Defense @matrix"),
    k("Watchdog @matrix"),
];

/// `attributes` are those of the device in use, or of a living persona.
fn sr5_pools(
    c: &ComputedCharacter,
    attributes: &[(String, i32)],
    facts: &Facts,
) -> Vec<MatrixPool> {
    let icon = |name: &str| {
        let own = attributes.iter().find(|(own, _)| own == name);
        own.map(|(_, value)| *value)
    };
    let named = |name: &str| -> Option<i32> {
        if let Some(own) = name.strip_prefix("Icon: ") {
            return icon(own);
        }
        // Resonance actions are for technomancers.
        match name {
            "BOD" | "AGI" | "REA" | "STR" | "CHA" | "INT" | "LOG" | "WIL" => {
                Some(pools::attribute(c, name))
            }
            _ => skill(c, name),
        }
    };
    let pool = |action: &Action| {
        let own = action.dice.split(" v. ").next().unwrap_or_default();
        let mut vars: Vec<(&str, f64)> = vec![];
        for part in own.split('{').skip(1) {
            let name = part.split('}').next().unwrap_or_default();
            vars.push((name, named(name)?.into()));
        }
        let codes: Vec<&str> = vars.iter().map(|(name, _)| *name).collect();
        let taken = f64::from(habits::penalty(&c.base, &codes));
        // "Varies" and "None" are no roll of the character's.
        let dice = expr::evaluate(own, vars.as_slice()).ok()?;
        let limit = action.limit.trim_matches(['{', '}']);
        let limit_name = limit.strip_prefix("Icon: ").unwrap_or(limit);
        let own_limit = || {
            let mut all = c.pools.limits.iter();
            all.find(|l| l.name == limit_name).map(|l| l.value)
        };
        let limit = icon(limit_name).or_else(own_limit);
        Some(MatrixPool {
            name: action.name.clone(),
            dice: (dice - taken).max(0.0) as i32,
            limit_name: limit.map_or(String::new(), |_| limit_name.to_string()),
            limit: limit.unwrap_or(0),
            defense: action.defense,
        })
    };
    facts.actions.iter().filter_map(pool).collect()
}

/// `c` needs its pools, and its living persona if it has one.
pub fn of(c: &ComputedCharacter, facts: &Facts) -> Matrix {
    let edition = c.base.edition;
    if !matches!(edition, Edition::SR4 | Edition::SR5) {
        return Matrix::default();
    }
    let mut out = Matrix::default();
    let overclocker = c.effects.iter().any(|e| e.kind == EffectKind::Overclocker);
    let mut items = vec![];
    devices_in(&c.base.items, edition, &mut items);
    let technomancer = c.base.attributes.resonance.is_some();
    // Unless the player says which, the first is used; a technomancer needs none.
    let active = items.iter().position(|i| i.active);
    let active = active.or((!technomancer && !items.is_empty()).then_some(0));
    for (i, item) in items.iter().enumerate() {
        let own = item.children.iter().filter(|p| is_program(p, edition));
        for program in own.filter(|p| lost(c, p, facts).is_none()) {
            out.notes.push(say!(
                "{name}: write a week in the calendar and patch it, so that its age is known",
                name = name(&program.kind, &program.name)
            ));
        }
        let device = match edition {
            Edition::SR4 => sr4_device(item, c.base.rules(), &mut out.problems, &mut out.notes),
            _ => sr5_device(item, overclocker, &mut out.problems),
        };
        out.devices.push(Device {
            item_id: item.id.clone(),
            name: item.label(),
            active: active == Some(i),
            programs: programs(c, item, facts),
            ..device
        });
    }
    if let Some(i) = active {
        let device = &out.devices[i];
        out.initiative = initiative(c, device);
        out.pools = match edition {
            Edition::SR4 => sr4_pools(c, device, items[i], facts),
            _ => {
                let values = device.attributes.iter();
                let values: Vec<_> = values.map(|a| (a.name.clone(), a.value)).collect();
                sr5_pools(c, &values, facts)
            }
        };
    } else if edition == Edition::SR5
        && let Some(persona) = &c.resonance.persona
    {
        let values = persona.attributes.iter();
        let values: Vec<_> = values.map(|a| (a.name.clone(), a.value)).collect();
        out.pools = sr5_pools(c, &values, facts);
    }
    if edition == Edition::SR5 {
        let device = active.map(|i| items[i]);
        out.noise_reduction = consoles::noise_reduction(c, device);
        out.consoles = consoles::of(c, &mut out.notes);
    }
    out
}

/// An attribute of the device in use, or of the living persona without one.
pub fn icon(c: &ComputedCharacter, name: &str) -> Option<i32> {
    if let Some(device) = c.matrix.devices.iter().find(|d| d.active) {
        return device
            .attributes
            .iter()
            .find(|a| a.name == name)
            .map(|a| a.value);
    }
    let all = &c.resonance.persona.as_ref()?.attributes;
    all.iter().find(|a| a.name == name).map(|a| a.value)
}

/// The effect of a tag about using the Matrix.
pub fn effect(tag: &str, edition: Edition, number: f64) -> Option<Effect> {
    applies(tag, edition).map(|kind| Effect::new(kind, "", number))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::model::{qualities::Quality, skills::Skill};
    use crate::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};
    use serde_json::{Value, json};

    fn gear(
        name: &str,
        category: &str,
        rating: i32,
        more: Value,
        children: Vec<OwnedItem>,
    ) -> OwnedItem {
        let mut data = json!({"category": category});
        for (key, value) in more.as_object().unwrap() {
            data[key] = value.clone();
        }
        OwnedItem {
            id: name.to_string(),
            kind: "gear/gears".to_string(),
            name: name.to_string(),
            rating,
            data,
            children,
            ..Default::default()
        }
    }

    fn values(device: &Device) -> Vec<i32> {
        device.attributes.iter().map(|a| a.value).collect()
    }

    fn matrix(edition: Edition, items: Vec<OwnedItem>, bonus: Value, facts: &Facts) -> Matrix {
        of(&hacker(edition, items, bonus), facts)
    }

    fn hacker(edition: Edition, items: Vec<OwnedItem>, bonus: Value) -> ComputedCharacter {
        let mut base = base(edition);
        base.items = items;
        base.qualities = vec![Quality {
            data: Some(json!({ "bonus": bonus })),
            ..Default::default()
        }];
        base.skills = vec![Skill {
            id: "Hacking".to_string(),
            name: "Hacking".to_string(),
            linked_attribute: "LOG".to_string(),
            rating: 4,
            ..Default::default()
        }];
        let mut computed = match edition {
            Edition::SR4 => SR4Rules.apply_improvements(&base, &[]),
            _ => SR5Rules.apply_improvements(&base, &[]),
        };
        let hacking = pools::SkillFacts {
            name: "Hacking".to_string(),
            attribute: "LOG".to_string(),
            ..Default::default()
        };
        computed.pools = pools::of(&computed, &[hacking]);
        computed
    }

    #[test]
    fn sr4_commlinks_use_the_best_part_and_slow_down() {
        let os = gear(
            "OS",
            "Commlink Operating System",
            0,
            json!({"firewall": "2", "system": "3"}),
            vec![gear(
                "Firewall 5",
                "Commlink Operating System Upgrade",
                0,
                json!({"firewall": "5", "system": "0"}),
                vec![],
            )],
        );
        let program = |name: &str, light| {
            gear(
                name,
                "Matrix Programs",
                5,
                json!({}),
                match light {
                    true => vec![gear("Ergonomic", "Program Options", 0, json!({}), vec![])],
                    false => vec![],
                },
            )
        };
        let mut parts = vec![
            os,
            gear(
                "Response 4",
                "Commlink Upgrade",
                0,
                json!({"response": "4", "signal": "0"}),
                vec![],
            ),
            program("Exploit", false),
            program("Stealth", false),
            program("Browse", true),
        ];
        let link = |parts: &[OwnedItem]| {
            gear(
                "Link",
                "Commlink",
                0,
                json!({"response": "2", "signal": "3"}),
                parts.to_vec(),
            )
        };
        let facts = Facts {
            program_skills: HashMap::from([("Exploit".to_string(), "Hacking".to_string())]),
            hacking: HashSet::from(["Exploit".to_string()]),
            ..Default::default()
        };
        let hot = || json!({"matrixinitiative": "1", "matrixinitiativepass": "2", "matrixinitiativepassadd": "1"});
        let run = |parts: &[OwnedItem]| matrix(Edition::SR4, vec![link(parts)], hot(), &facts);
        let m = run(&parts);
        assert_eq!(values(&m.devices[0]), [4, 3, 4, 3]); // two of three programs count
        assert_eq!((m.devices[0].boxes, m.devices[0].running.len()), (10, 3));
        // INT 3 + Response 4 + 1; passes 1 + 2 + 1
        assert_eq!((m.initiative[0].score, m.initiative[0].dice), (8, 4));
        // Hacking 4 + Exploit 5, held back by System 3
        assert_eq!((m.pools.len(), m.pools[0].dice), (1, 7));
        parts.push(program("Spoof", false));
        assert_eq!(values(&run(&parts).devices[0])[0], 3);
        parts[2].equipped = false; // stopped
        assert_eq!(values(&run(&parts).devices[0])[0], 4);

        // Unwired p. 109: a pirated copy without patches for three months.
        parts[2].equipped = true;
        parts[2].data["patched"] = json!((2085 * 52 + 1).to_string());
        let mut c = hacker(Edition::SR4, vec![link(&parts)], hot());
        c.people.calendar = vec![crate::model::people::Week {
            year: 2085,
            week: 14,
            notes: String::new(),
        }];
        let m = of(&c, &facts);
        let old = &m.devices[0].programs[0];
        assert_eq!((old.rating, old.pirated, old.lost), (5, true, 3));
        assert_eq!(m.pools[0].dice, 4 + 2);
        c.people.calendar.clear();
        let m = of(&c, &facts);
        assert_eq!((m.pools[0].dice, m.notes.len()), (7, 2)); // and the firewall
    }

    #[test]
    fn sr4a_p222_a_system_is_no_better_than_the_hardware() {
        let link = |response: &str| {
            let numbers =
                json!({"response": response, "signal": "3", "firewall": "2", "system": "5"});
            gear("Link", "Commlink", 0, numbers, vec![])
        };
        let run = |response| {
            let found = matrix(
                Edition::SR4,
                vec![link(response)],
                json!({}),
                &Facts::default(),
            );
            (values(&found.devices[0])[3], found.devices[0].boxes)
        };
        assert_eq!(run("3"), (3, 10));
        assert_eq!(run("6"), (5, 11));
    }

    #[test]
    fn sr4a_p222_upgrades_add_no_more_than_two() {
        let part = |response: &str| {
            let numbers = json!({"response": response, "signal": "0"});
            gear("Chip", "Commlink Upgrade", 0, numbers, vec![])
        };
        let run = |response| {
            let numbers = json!({"response": "2", "signal": "3"});
            let link = gear("Link", "Commlink", 0, numbers, vec![part(response)]);
            let found = matrix(Edition::SR4, vec![link], json!({}), &Facts::default());
            (values(&found.devices[0])[0], found.notes.len())
        };
        assert_eq!(run("4"), (4, 0));
        assert_eq!(run("6"), (4, 1));
    }

    #[test]
    fn a_living_persona_acts_with_its_own_attributes() {
        let mut base = base(Edition::SR5);
        base.attributes.resonance = Some(4);
        let mut c = SR5Rules.apply_improvements(&base, &[]);
        c.pools = pools::of(&c, &[]);
        c.resonance = crate::engine::resonance::of(&c);
        let action = |name: &str, defense| Action {
            name: name.to_string(),
            dice: "{WIL} + {Icon: Firewall}".to_string(),
            limit: "{Icon: Attack}".to_string(),
            defense,
        };
        let facts = Facts {
            actions: vec![action("Hit", false), action("Defense", true)],
            ..Default::default()
        };
        let found = of(&c, &facts);
        let (will, charisma) = (pools::attribute(&c, "WIL"), pools::attribute(&c, "CHA"));
        let pools: Vec<_> = found
            .pools
            .iter()
            .map(|p| (p.dice, p.limit, p.defense))
            .collect();
        assert_eq!(
            pools,
            [(2 * will, charisma, false), (2 * will, charisma, true)]
        );
    }

    #[test]
    fn sr5_decks_can_be_rearranged() {
        let mut deck = gear(
            "Deck",
            "Cyberdecks",
            0,
            json!({"attributearray": "5,4,3,2", "devicerating": "3", "programs": "3"}),
            vec![
                gear(
                    "Encryption",
                    "Common Programs",
                    0,
                    json!({"modfirewall": "1"}),
                    vec![],
                ),
                gear(
                    "Module",
                    "Cyberdeck Modules",
                    0,
                    json!({"modattributearray": "1,-1,0,0", "matrixcmbonus": "2", "programs": "1"}),
                    vec![],
                ),
            ],
        );
        let facts = Facts {
            actions: vec![
                Action {
                    name: "Hack on the Fly".to_string(),
                    dice: "{LOG} + {Hacking} - 4 v. {Action: INT Firewall Defense}".to_string(),
                    limit: "{Icon: Sleaze}".to_string(),
                    defense: false,
                },
                Action {
                    name: "Defense".to_string(),
                    dice: "{INT} + {Icon: Firewall}".to_string(),
                    limit: String::new(),
                    defense: false,
                },
                Action {
                    name: "Compile".to_string(),
                    dice: "{RES} + {Hacking}".to_string(),
                    limit: String::new(),
                    defense: false,
                },
                Action {
                    name: "Jump".to_string(),
                    dice: "Varies".to_string(),
                    limit: String::new(),
                    defense: false,
                },
            ],
            ..Default::default()
        };
        let run = |deck: &OwnedItem| {
            matrix(
                Edition::SR5,
                vec![deck.clone()],
                json!({"overclocker": ""}),
                &facts,
            )
        };
        let m = run(&deck);
        assert_eq!(values(&m.devices[0]), [6, 3, 3, 3]);
        let device = &m.devices[0];
        assert_eq!((device.boxes, device.program_limit), (8 + 2 + 2, 4));
        assert_eq!(device.running, ["Encryption"]);
        let pools: Vec<_> = m
            .pools
            .iter()
            .map(|p| (p.name.as_str(), p.dice, p.limit))
            .collect();
        assert_eq!(pools, [("Hack on the Fly", 3, 3), ("Defense", 6, 0)]);
        let initiative: Vec<_> = m.initiative.iter().map(|i| (i.score, i.dice)).collect();
        assert_eq!(initiative, [(6, 1), (6, 3), (6, 4)]);

        deck.array = vec![3, 2, 0, 1];
        deck.overclocked = "Data Processing".to_string();
        assert_eq!(values(&run(&deck).devices[0]), [3, 2, 6, 5]);
    }

    #[test]
    fn sr5_commlinks_have_what_is_not_said() {
        let link = |name: &str, more| gear(name, "Commlinks", 0, more, vec![]);
        let mut items = vec![
            link("Old", json!({})),
            link("New", json!({"devicerating": "4", "dataprocessing": "5"})),
        ];
        let none = Facts::default();
        let m = matrix(Edition::SR5, items.clone(), json!({}), &none);
        assert_eq!(values(&m.devices[0]), [0, 0, 2, 2]);
        assert_eq!(values(&m.devices[1]), [0, 0, 5, 4]);
        assert_eq!((m.devices[1].program_limit, m.devices[1].boxes), (4, 10));
        assert!(m.devices[0].active && !m.devices[1].active);
        items[1].active = true;
        let m = matrix(Edition::SR5, items.clone(), json!({}), &none);
        assert!(!m.devices[0].active && m.devices[1].active);
        assert_eq!(m.initiative[1].score, 8);
        items[1].stored = "At home".to_string();
        assert_eq!(
            matrix(Edition::SR5, items, json!({}), &none).devices.len(),
            1
        );
    }

    #[test]
    fn a_living_persona_is_no_device_and_overclocking_counts_in_vr() {
        let persona = gear("Living Persona", "Commlinks", 0, json!({}), vec![]);
        let link = gear("Link", "Commlinks", 0, json!({"devicerating": "3"}), vec![]);
        let bonus = json!({"matrixinitiativediceadd": "1"});
        let m = matrix(Edition::SR5, vec![persona, link], bonus, &Facts::default());
        assert_eq!(m.devices.len(), 1);
        let dice: Vec<i32> = m.initiative.iter().map(|i| i.dice).collect();
        assert_eq!(dice, [1, 4, 5]);
    }
}
