//! What is different for a character that is a program: A.I.s, and SR4's technocritters and
//! protosapients. Where it lives, its home node, gives it much of what others have a body for.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    effects::{EffectKind, total},
    matrix::{MatrixAttribute, MatrixInitiative},
    pools::attribute,
};
use crate::model::{
    attributes::{Attributes, RacialLimits},
    character::{CharacterBase, CharacterDraft, ComputedCharacter},
    edition::Edition,
    items::OwnedItem,
    qualities::GRANTED,
    rule_table::{Rule, Rules},
};

/// SR5: programs an A.I. knows. Those on a device are bought as gear.
pub const PROGRAM: &str = "programs/programs";
pub const ADVANCED: &str = "Advanced Programs";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Ai {
    /// Devices and vehicles it can live in.
    pub homes: Vec<Home>,
    /// SR4: Rating, Firewall and System, and Response and Signal of the home node.
    pub attributes: Vec<MatrixAttribute>,
    /// SR5: what it knows itself.
    pub programs: Vec<KnownProgram>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Home {
    pub item_id: String,
    pub name: String,
    pub chosen: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct KnownProgram {
    /// Empty if a quality gave it.
    pub item_id: String,
    pub name: String,
    pub advanced: bool,
}

pub fn is_one(base: &CharacterBase) -> bool {
    let Some(limits) = &base.racial_limits else {
        return false;
    };
    match base.edition {
        Edition::SR4 => {
            let kinds = ["Technocritters", "Protosapients"];
            base.metatype.name().ends_with("A.I.") || kinds.contains(&limits.category.as_str())
        }
        Edition::SR5 => bodiless(limits),
        Edition::SR6 => false,
    }
}

fn bodiless(limits: &RacialLimits) -> bool {
    limits.depth.is_some() && limits.body.1 == 0
}

/// SR4: how strong it is.
fn rating(a: &Attributes) -> i32 {
    let mental = [a.charisma, a.intuition, a.logic, a.willpower].map(i32::from);
    half_up(half_up(mental.iter().sum()))
}

fn half_up(n: i32) -> i32 {
    n.max(0).unsigned_abs().div_ceil(2) as i32
}

/// The most Edge it can have. None: as its metatype says.
pub fn most_edge(base: &CharacterBase) -> Option<u8> {
    let a = &base.attributes;
    match base.edition {
        _ if !is_one(base) => None,
        Edition::SR4 => Some(rating(a) as u8),
        _ => a.depth,
    }
}

/// What a program costs to learn.
pub fn karma(category: &str, rules: Rules) -> i32 {
    rules.get(match category {
        ADVANCED => Rule::AdvancedProgramKarma,
        _ => Rule::ProgramKarma,
    })
}

fn learned(base: &CharacterBase) -> impl Iterator<Item = &OwnedItem> {
    let sr5 = base.edition == Edition::SR5;
    let all = base.items.iter();
    all.filter(move |i| sr5 && i.kind == PROGRAM)
}

/// Karma for the programs that didn't come with something.
pub fn karma_spent(base: &CharacterBase) -> i32 {
    let bought = learned(base).filter(|i| !i.id.starts_with(GRANTED));
    let price = |i: &OwnedItem| karma(i.field("category"), base.rules());
    bought.fold(0, |sum, i| sum.saturating_add(price(i)))
}

/// Names of the programs it knows, those of its qualities too.
pub fn known(draft: &CharacterDraft) -> Vec<String> {
    let learned = draft.items.iter().filter(|i| i.kind == PROGRAM);
    let inherent = draft.qualities.iter().filter(|q| {
        let bonus = q.data.as_ref().and_then(|d| d.get("bonus"));
        bonus.is_some_and(|b| b.get("selectinherentaiprogram").is_some())
    });
    let inherent = inherent.map(|q| q.choice.clone());
    learned.map(|i| i.name.clone()).chain(inherent).collect()
}

fn is_home(item: &OwnedItem) -> bool {
    item.field("homenode") == "True"
}

fn home_ids(items: &[OwnedItem], out: &mut Vec<String>) {
    for item in items {
        if is_home(item) {
            out.push(item.id.clone());
        }
        home_ids(&item.children, out);
    }
}

/// Fills in `c.ai`, and changes what a program has instead of a body. The Matrix, the vehicles
/// and the limits must be there already.
pub fn settle(c: &mut ComputedCharacter) {
    if !is_one(&c.base) {
        return;
    }
    let edition = c.base.edition;
    let mut chosen = vec![];
    home_ids(&c.base.items, &mut chosen);
    // Only one can be, whatever a file says.
    chosen.truncate(1);
    let devices = c.matrix.devices.iter().map(|d| (&d.item_id, &d.name));
    let vehicles = c.vehicles.iter().map(|v| (&v.item_id, &v.name));
    let homes: Vec<Home> = devices
        .chain(vehicles)
        .map(|(id, name)| Home {
            item_id: id.clone(),
            name: name.clone(),
            chosen: chosen.contains(id),
        })
        .collect();
    let device = c
        .matrix
        .devices
        .iter()
        .find(|d| chosen.contains(&d.item_id));
    let device = device.cloned();
    let vehicle = c.vehicles.iter().find(|v| chosen.contains(&v.item_id));
    let vehicle = vehicle.cloned();
    let bonus = |kind| total(&c.effects, kind, edition) as i32;
    let of_device = |name: &str| {
        let all = device.iter().flat_map(|d| &d.attributes);
        all.filter(|a| a.name == name).map(|a| a.value).sum::<i32>()
    };
    let a = |code| attribute(c, code);
    let core = 8 + bonus(EffectKind::PhysicalMonitor);
    let faster =
        bonus(EffectKind::MatrixInitiativeDice) + bonus(EffectKind::MatrixInitiativeDiceExtra);
    let mut ai = Ai {
        homes,
        ..Default::default()
    };
    let mut limits = c.pools.limits.clone();
    let (score, dice, body, stun);
    if edition == Edition::SR4 {
        let system = half_up(a("INT") + a("LOG"));
        let matrix = vehicle.as_ref().and_then(|v| v.matrix.as_ref());
        let response = of_device("Response") + matrix.map_or(0, |m| m.response);
        let signal = of_device("Signal") + matrix.map_or(0, |m| m.signal);
        ai.attributes = [
            ("Rating", rating(&c.computed_attributes)),
            ("Firewall", half_up(a("CHA") + a("WIL"))),
            ("System", system),
            ("Response", response),
            ("Signal", signal),
        ]
        .map(|(name, value)| MatrixAttribute {
            name: name.to_string(),
            value,
        })
        .into();
        score = a("INT") + response + bonus(EffectKind::MatrixInitiative);
        dice = 3 + faster;
        body = core + half_up(a("BOD")) + half_up(system);
        stun = 0;
    } else {
        ai.programs = learned(&c.base)
            .map(|i| KnownProgram {
                item_id: i.id.clone(),
                name: i.name.clone(),
                advanced: i.field("category") == ADVANCED,
            })
            .collect();
        let given = c.effects.iter().filter(|e| e.kind == EffectKind::AiProgram);
        ai.programs.extend(given.map(|e| KnownProgram {
            name: e.name.clone(),
            ..Default::default()
        }));
        // A vehicle's Pilot is its Data Processing.
        let pilot = vehicle.as_ref().map_or(0, |v| v.stats.pilot);
        let processing = of_device("Data Processing").max(pilot);
        score = a("INT") + processing + bonus(EffectKind::MatrixInitiative);
        dice = (4 + faster).min(5);
        body = match &vehicle {
            Some(v) => v.condition_monitor,
            None => core + half_up(a("DEP")),
        };
        stun = match (&device, &vehicle) {
            (Some(d), _) => d.boxes,
            (_, Some(v)) => v.matrix_monitor.unwrap_or(0),
            _ => 0,
        };
        let essence = c.computed_attributes.essence.max(0).unsigned_abs();
        let essence = essence.div_ceil(100) as i32;
        let sensor = vehicle.as_ref().map_or(0, |v| v.stats.sensor);
        let handling = vehicle.as_ref().map_or(0, |v| v.stats.handling);
        let charm = match ai.homes.iter().any(|h| h.chosen) {
            true => a("CHA") + processing,
            false => 2 * a("CHA"),
        };
        let third = |sum: i32| sum.max(0).unsigned_abs().div_ceil(3) as i32;
        let mental = third(2 * a("LOG") + a("INT") + a("WIL"));
        for limit in &mut limits {
            let base = match limit.name.as_str() {
                "Physical" => handling,
                "Mental" => mental.max(sensor).max(processing),
                "Social" => third(charm + a("WIL") + essence),
                _ => continue,
            };
            limit.value = (base + limit.bonus).max(0);
        }
    }
    c.pools.limits = limits;
    c.physical_condition_monitor = body.clamp(0, 255) as u8;
    c.stun_condition_monitor = stun.clamp(0, 255) as u8;
    c.initiative = score;
    c.initiative_dice = dice.clamp(1, 5) as u8;
    c.matrix.initiative = vec![MatrixInitiative {
        mode: "Matrix".to_string(),
        score,
        dice: c.initiative_dice.into(),
    }];
    c.ai = Some(ai);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{
        matrix::Device, pools, sheet::tests::base, vehicles::Stats, vehicles::VehicleSheet,
    };
    use crate::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};
    use serde_json::json;

    fn digital(edition: Edition) -> CharacterBase {
        let mut c = base(edition);
        let rules: &dyn CharacterRules = match edition {
            Edition::SR4 => &SR4Rules,
            _ => &SR5Rules,
        };
        let mut limits = rules.racial_limits(&"Human".into()).unwrap();
        for range in [
            &mut limits.body,
            &mut limits.agility,
            &mut limits.reaction,
            &mut limits.strength,
        ] {
            *range = (0, 0);
        }
        let a = &mut c.attributes;
        (a.body, a.agility, a.reaction, a.strength) = (0, 0, 0, 0);
        (a.willpower, a.logic, a.intuition, a.charisma) = (3, 5, 4, 4);
        match edition {
            Edition::SR4 => limits.category = "Protosapients".to_string(),
            _ => {
                limits.depth = Some((1, 6));
                c.attributes.depth = Some(5);
            }
        }
        c.racial_limits = Some(limits);
        c
    }

    fn thing(id: &str, home: bool) -> OwnedItem {
        let home = if home { "True" } else { "False" };
        OwnedItem {
            id: id.to_string(),
            data: json!({"homenode": home}),
            ..Default::default()
        }
    }

    fn device(id: &str, attributes: &[(&str, i32)]) -> Device {
        let attributes = attributes.iter().map(|(name, value)| MatrixAttribute {
            name: name.to_string(),
            value: *value,
        });
        Device {
            item_id: id.to_string(),
            attributes: attributes.collect(),
            boxes: 10,
            ..Default::default()
        }
    }

    fn settled(base: CharacterBase, devices: Vec<Device>) -> ComputedCharacter {
        let mut c = match base.edition {
            Edition::SR4 => SR4Rules.apply_improvements(&base, &[]),
            _ => SR5Rules.apply_improvements(&base, &[]),
        };
        c.pools = pools::of(&c, &[]);
        c.matrix.devices = devices;
        settle(&mut c);
        c
    }

    fn limits(c: &ComputedCharacter) -> Vec<i32> {
        c.pools.limits.iter().map(|l| l.value).collect()
    }

    #[test]
    fn an_sr5_ai_has_a_core_and_borrows_the_rest() {
        let c = settled(digital(Edition::SR5), vec![]);
        // 8 + half of Depth 5, rounded up; no Matrix monitor without a home.
        assert_eq!(
            (c.physical_condition_monitor, c.stun_condition_monitor),
            (11, 0)
        );
        assert_eq!((c.initiative, c.initiative_dice), (4, 4));
        // (2 LOG + INT + WIL) / 3 and (2 CHA + WIL + Essence) / 3
        assert_eq!(limits(&c), [0, 6, 6]);

        let mut at_home = digital(Edition::SR5);
        at_home.items = vec![thing("deck", true), thing("other", false)];
        let decks = ["deck", "other"].map(|id| device(id, &[("Data Processing", 8)]));
        let c = settled(at_home, decks.into());
        assert_eq!(
            (c.physical_condition_monitor, c.stun_condition_monitor),
            (11, 10)
        );
        assert_eq!(c.initiative, 12);
        // Data Processing instead of Logic, and of one Charisma: (4 + 8 + 3 + 6) / 3
        assert_eq!(limits(&c), [0, 8, 7]);
        let homes = c.ai.unwrap().homes;
        assert_eq!(
            homes.iter().map(|h| h.chosen).collect::<Vec<_>>(),
            [true, false]
        );
    }

    #[test]
    fn an_sr5_ai_in_a_drone_uses_its_body() {
        let mut base = digital(Edition::SR5);
        base.items = vec![thing("drone", true)];
        let mut c = SR5Rules.apply_improvements(&base, &[]);
        c.pools = pools::of(&c, &[]);
        c.vehicles = vec![VehicleSheet {
            item_id: "drone".to_string(),
            stats: Stats {
                pilot: 3,
                sensor: 7,
                handling: 5,
                ..Default::default()
            },
            condition_monitor: 9,
            matrix_monitor: Some(10),
            ..Default::default()
        }];
        settle(&mut c);
        assert_eq!(
            (c.physical_condition_monitor, c.stun_condition_monitor),
            (9, 10)
        );
        assert_eq!(c.initiative, 7);
        assert_eq!(limits(&c), [5, 7, 6]); // Social: (4 + 3 + 3 + 6) / 3
    }

    #[test]
    fn an_sr4_ai_is_as_good_as_its_mind() {
        let mut base = digital(Edition::SR4);
        base.items = vec![thing("link", true)];
        let link = device("link", &[("Response", 4), ("Signal", 5), ("System", 1)]);
        assert_eq!(most_edge(&base), Some(4));
        let c = settled(base, vec![link]);
        let ai = c.ai.as_ref().unwrap();
        let values: Vec<i32> = ai.attributes.iter().map(|a| a.value).collect();
        // Rating 16/4, Firewall 7/2, System 9/2, then the home node's.
        assert_eq!(values, [4, 4, 5, 4, 5]);
        // 8 + half of System 5
        assert_eq!(
            (c.physical_condition_monitor, c.stun_condition_monitor),
            (11, 0)
        );
        assert_eq!((c.initiative, c.initiative_dice), (8, 3));
    }

    #[test]
    fn programs_are_learned_with_karma() {
        let mut c = digital(Edition::SR5);
        for (id, category) in [("a", "Common Programs"), ("b", ADVANCED)] {
            let data = json!({"category": category});
            c.items.push(OwnedItem {
                id: id.to_string(),
                kind: PROGRAM.to_string(),
                data,
                ..Default::default()
            });
        }
        assert_eq!(karma_spent(&c), 13);
        let mut gift = c.items[1].clone();
        gift.id = format!("{GRANTED}x");
        c.items.push(gift);
        assert_eq!(karma_spent(&c), 13);
        c.edition = Edition::SR4;
        assert_eq!(karma_spent(&c), 0);
    }

    #[test]
    fn it_knows_the_programs_of_its_qualities() {
        let quality = json!({
            "id": "q", "name": "Gifted", "quality_type": "Positive", "cost": 7, "source": "",
            "page": "", "improvements": [], "incompatible_with": [], "choice": "Edit",
            "data": {"bonus": {"selectinherentaiprogram": ""}},
        });
        let mut c = digital(Edition::SR5);
        c.qualities = vec![serde_json::from_value(quality).unwrap()];
        c.items = vec![OwnedItem {
            kind: PROGRAM.to_string(),
            name: "Browse".to_string(),
            ..Default::default()
        }];
        assert_eq!(known(&c.as_draft()), ["Browse", "Edit"]);
        let programs = settled(c, vec![]).ai.unwrap().programs;
        assert_eq!(
            programs.iter().map(|p| &p.name).collect::<Vec<_>>(),
            ["Browse", "Edit"]
        );
    }

    #[test]
    fn others_stay_as_they_are() {
        let c = settled(base(Edition::SR5), vec![]);
        assert!(c.ai.is_none());
        assert_eq!(c.initiative_dice, 1);
    }
}
