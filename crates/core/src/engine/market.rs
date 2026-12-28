//! What a character's qualities and implants change about shopping: grades that can't be had, and
//! dealers who take 10% off.

use serde_json::Value;

use super::{
    effects::{Effect, EffectKind, Support},
    sheet,
};
use crate::model::{character::CharacterDraft, edition::Edition, said::k};

const ADAPSIN: &str = "adapsin";
const BURNOUT: &str = "burnoutsway";

/// Who takes 10% off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dealer {
    BlackMarket,
    /// One of the character's own, for one kind of goods.
    Contact,
    Vehicles,
}

pub fn support(tag: &str, edition: Edition) -> Option<Support> {
    effect(tag, edition, "").map(|e| match e.kind {
        EffectKind::BlackMarket | EffectKind::ContactDiscount | EffectKind::DealerConnection => {
            Support::Applied
        }
        _ => Support::Recorded,
    })
}

/// Whether the tag's name is what the player chose. Otherwise it is in the data.
pub fn asks(tag: &str, edition: Edition) -> bool {
    edition != Edition::SR4 && matches!(tag, "blackmarketdiscount" | "dealerconnection")
}

pub fn effect(tag: &str, edition: Edition, name: &str) -> Option<Effect> {
    use EffectKind::*;
    let (kind, name) = match (tag, edition) {
        ("adapsin", _) => (EnableFeature, ADAPSIN.to_string()),
        ("blackmarketdiscount", _) => (BlackMarket, name.to_string()),
        ("contactdiscount", _) => (ContactDiscount, name.to_string()),
        (_, Edition::SR4) => return None,
        ("burnoutsway", _) => (EnableFeature, BURNOUT.to_string()),
        ("dealerconnection", _) => (DealerConnection, name.to_string()),
        ("disablebioware", _) => (GradeDisabled, "bioware/".to_string()),
        ("disablebiowaregrade", _) => (GradeDisabled, format!("bioware/{name}")),
        ("disablecyberwaregrade", _) => (GradeDisabled, format!("cyberware/{name}")),
        _ => return None,
    };
    Some(Effect::new(kind, name, 0.0))
}

fn effects(draft: &CharacterDraft) -> Vec<Effect> {
    let ours = |tag: &str, _: &Value| effect(tag, draft.edition, "").is_some();
    sheet::effects_of(&draft.as_base(), &ours)
}

/// The grades this character can have something in, out of all in the game data. `file` is
/// "cyberware" or "bioware".
pub fn grades(draft: &CharacterDraft, file: &str, data: &Value, all: &[String]) -> Vec<String> {
    let effects = effects(draft);
    let feature = |name: &str| {
        let kind = EffectKind::EnableFeature;
        effects.iter().any(|e| e.kind == kind && e.name == name)
    };
    let (adapsin, burnout) = (feature(ADAPSIN), feature(BURNOUT));
    let only = data["forcegrade"].as_str().unwrap_or_default();
    let banned: Vec<&str> = match &data["bannedgrades"]["grade"] {
        Value::Array(all) => all.iter().filter_map(Value::as_str).collect(),
        one => one.as_str().into_iter().collect(),
    };
    let disabled = |name: &str| {
        let mut ours = effects
            .iter()
            .filter(|e| e.kind == EffectKind::GradeDisabled);
        ours.any(|e| e.name == format!("{file}/") || e.name == format!("{file}/{name}"))
    };
    let fits = |name: &&String| {
        let adapted = name.contains("Adapsin");
        let has_twin = || all.contains(&format!("{name} (Adapsin)"));
        !name.starts_with("None")
            && (only.is_empty() || only == name.as_str())
            && !banned.contains(&name.as_str())
            && !disabled(name)
            && (burnout || !name.contains("Burnout"))
            && match adapted {
                true => adapsin,
                false => !(adapsin && only.is_empty() && has_twin()),
            }
    };
    all.iter().filter(fits).cloned().collect()
}

/// The goods a [`EffectKind::ContactDiscount`] can be for. What weapons fire counts with them.
pub const GOODS: [&str; 3] = [k("weapons"), k("armor"), k("vehicles")];

fn goods_of<'a>(kind: &'a str, category: &str) -> &'a str {
    match (kind, category) {
        (
            "gear/gears",
            "Ammunition"
            | "Arrowheads"
            | "Explosives"
            | "Heavy Mortar Heads"
            | "Missile & Rocket Heads"
            | "Mortar Heads",
        ) => GOODS[0],
        _ => kind.split('/').next().unwrap_or_default(),
    }
}

/// Who would take 10% off. `trades` are the black market's names for what is bought.
pub fn dealers(draft: &CharacterDraft, kind: &str, category: &str, trades: &str) -> Vec<Dealer> {
    let effects = effects(draft);
    let named = |kind: EffectKind| {
        let ours = effects.iter().filter(move |e| e.kind == kind);
        ours.map(|e| e.name.as_str())
    };
    let trades: Vec<&str> = trades.split(',').map(str::trim).collect();
    let mut out = vec![];
    // In SR4 it covers everything.
    if named(EffectKind::BlackMarket).any(|n| n.is_empty() || trades.contains(&n)) {
        out.push(Dealer::BlackMarket);
    }
    if named(EffectKind::ContactDiscount).any(|goods| goods == goods_of(kind, category)) {
        out.push(Dealer::Contact);
    }
    let sort = match category {
        drone if drone.starts_with("Drones") => "Drones",
        "Fixed-Wing Aircraft" | "LTAV" | "Rotorcraft" | "VTOL/VSTOL" => "Aircraft",
        "Boats" | "Submarines" => "Watercraft",
        "Bikes" | "Cars" | "Trucks" | "Municipal/Construction" | "Corpsec/Police/Military" => {
            "Groundcraft"
        }
        _ => "",
    };
    if kind == "vehicles/vehicles"
        && named(EffectKind::DealerConnection).any(|n| !n.is_empty() && n == sort)
    {
        out.push(Dealer::Vehicles);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::model::{items::OwnedItem, qualities::Quality};
    use serde_json::json;

    fn draft(edition: Edition, bonuses: &[(Value, &str)]) -> CharacterDraft {
        let mut base = base(edition);
        base.qualities = (bonuses.iter())
            .map(|(bonus, choice)| Quality {
                data: Some(json!({ "bonus": bonus })),
                choice: choice.to_string(),
                ..Default::default()
            })
            .collect();
        base.as_draft()
    }

    #[test]
    fn qualities_and_adapsin_change_which_grades_there_are() {
        let all = [
            "None",
            "Standard",
            "Standard (Adapsin)",
            "Standard (Burnout's Way)",
            "Used",
            "Alphaware",
            "Alphaware (Adapsin)",
        ]
        .map(str::to_string);
        let plain = draft(Edition::SR5, &[]);
        let of = |draft: &CharacterDraft, file: &str, data: Value| grades(draft, file, &data, &all);
        assert_eq!(
            of(&plain, "cyberware", json!({})),
            ["Standard", "Used", "Alphaware"]
        );
        let picky = json!({"bannedgrades": {"grade": ["Used", "Alphaware"]}});
        assert_eq!(of(&plain, "cyberware", picky), ["Standard"]);
        let forced = json!({"forcegrade": "None"});
        assert!(of(&plain, "cyberware", forced).is_empty());

        let snob = json!({"disablecyberwaregrade": ["Standard", "Used"], "burnoutsway": ""});
        let mut snob = draft(Edition::SR5, &[(snob, "")]);
        assert_eq!(
            of(&snob, "cyberware", json!({})),
            ["Standard (Burnout's Way)", "Alphaware"]
        );
        snob.items.push(OwnedItem {
            kind: "bioware/biowares".to_string(),
            data: json!({"bonus": {"adapsin": ""}}),
            ..Default::default()
        });
        assert_eq!(
            of(&snob, "cyberware", json!({})),
            [
                "Standard (Adapsin)",
                "Standard (Burnout's Way)",
                "Alphaware (Adapsin)"
            ]
        );
        let sensitive = draft(Edition::SR5, &[(json!({"disablebioware": ""}), "")]);
        assert!(of(&sensitive, "bioware", json!({})).is_empty());
        assert_eq!(of(&sensitive, "cyberware", json!({})).len(), 3);
    }

    #[test]
    fn dealers_sell_their_own_goods() {
        let market = (json!({"blackmarketdiscount": ""}), "Drugs");
        let boats = (
            json!({"dealerconnection": {"category": ["Drones", "Watercraft"]}}),
            "Watercraft",
        );
        let c = draft(Edition::SR5, &[market.clone(), boats]);
        let of = |c: &CharacterDraft, kind: &str, category: &str, trades: &str| {
            dealers(c, kind, category, trades)
        };
        let car = "vehicles/vehicles";
        assert_eq!(
            of(&c, "gear/gears", "BTLs", "Drugs,Software"),
            [Dealer::BlackMarket]
        );
        assert_eq!(of(&c, "gear/gears", "Tools", "Electronics"), []);
        assert_eq!(of(&c, car, "Boats", "Vehicles"), [Dealer::Vehicles]);
        assert_eq!(of(&c, car, "Cars", "Vehicles"), []);
        let c = draft(Edition::SR4, &[(market.0, "")]);
        assert_eq!(of(&c, "gear/gears", "Tools", ""), [Dealer::BlackMarket]);
    }
}
