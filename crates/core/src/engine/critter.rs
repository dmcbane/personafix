//! Powers of critters that characters have: the Infected, shapeshifters, sapient critters, drakes,
//! free spirits, and those who take certain drugs.

use crate::model::said::{Said, name};
use crate::say;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{
    drugs::DRUG,
    effects::{Effect, EffectKind, total},
    expr,
    feeding::{self, Feeding},
    sheet,
};
use crate::ledger::events::LedgerEvent;
use crate::model::{
    attributes::Attributes,
    character::{CharacterBase, CharacterDraft, ComputedCharacter},
    edition::Edition,
    items::OwnedItem,
    qualities::GRANTED,
    rule_table::Rule,
};

/// Catalogue kind.
pub const POWER: &str = "critterpowers/powers";
const FREE_SPIRIT: &str = "Free Spirit";
/// Category of a sprite that went free.
pub const FREE_SPRITE: &str = "Free Sprite";

/// A power as it is now.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CritterPower {
    /// The item's id. Empty: it comes from a drug.
    pub item_id: String,
    pub name: String,
    /// What it is for, such as what the character is allergic to.
    pub choice: String,
    /// 0: it has none.
    pub rating: i32,
    pub category: String,
    /// "Mana, complex action, line of sight, sustained"
    pub details: String,
    pub source: String,
    pub page: String,
    /// It goes only with what brought it.
    pub granted: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CritterPowers {
    pub powers: Vec<CritterPower>,
    /// The character can take more.
    pub open: bool,
    /// Only of these categories. Empty: of any.
    pub categories: Vec<String>,
    /// Power points used and in all. SR5's optional powers are a point each.
    pub points: Option<(f64, i32)>,
    /// SR5: for those who live on Essence.
    pub feeding: Option<Feeding>,
}

pub fn of(c: &ComputedCharacter) -> CritterPowers {
    let base = &c.base;
    let sheet = sheet::compute(base, base.racial_limits.as_ref());
    let raised = raised(base);
    let a = &c.computed_attributes;
    let vars = sheet::natural(a).map(|(code, v)| (code, f64::from(v)));
    let describe = |data: &Value, name: &str, rating: i32, choice: &str| {
        let field = |key: &str| data[key].as_str().unwrap_or_default().to_string();
        let more = raised.get(name).copied().unwrap_or(0);
        CritterPower {
            name: name.to_string(),
            choice: worked_out(choice, base.edition, &vars),
            rating: rating.saturating_add(more),
            category: field("category"),
            details: details(data),
            source: field("source"),
            page: field("page"),
            granted: true,
            ..Default::default()
        }
    };
    let own = owned(base).map(|i| CritterPower {
        item_id: i.id.clone(),
        granted: i.id.starts_with(GRANTED),
        ..describe(&i.data, &i.name, i.rating, &i.choice)
    });
    let taken = base.items.iter().filter(|i| i.kind == DRUG && i.active);
    let lent = taken.flat_map(given_by).map(|(data, rating, choice)| {
        let name = data["name"].as_str().unwrap_or_default();
        describe(data, name, rating, choice)
    });
    CritterPowers {
        powers: own.chain(lent).collect(),
        open: is_open(&sheet.effects),
        categories: categories(&sheet.effects),
        points: points(base, &sheet.effects, a),
        feeding: feeding::of(c),
    }
}

pub fn is_open(effects: &[Effect]) -> bool {
    let tab = |e: &Effect| e.kind == EffectKind::EnableFeature && e.name == "critter";
    effects.iter().any(tab)
}

/// The only categories that can be taken from. Empty: all.
pub fn categories(effects: &[Effect]) -> Vec<String> {
    let only = effects.iter();
    let only = only.filter(|e| e.kind == EffectKind::CritterPowerCategory);
    let mut only: Vec<String> = only.map(|e| e.name.clone()).collect();
    only.dedup();
    only
}

fn owned(base: &CharacterBase) -> impl Iterator<Item = &OwnedItem> {
    base.items.iter().filter(|i| i.kind == POWER)
}

/// Powers a drug gives while it lasts: the entry, its rating, and what it is for.
pub(super) fn given_by(drug: &OwnedItem) -> impl Iterator<Item = (&Value, i32, &str)> {
    let all = drug.data["powers"].as_array().into_iter().flatten();
    all.map(|p| {
        let rating = p["rating"].as_i64().unwrap_or(0) as i32;
        (&p["power"], rating, p["choice"].as_str().unwrap_or(""))
    })
}

/// Levels that some powers add to others, by name.
pub(super) fn raised(base: &CharacterBase) -> BTreeMap<String, i32> {
    let mut out = BTreeMap::new();
    match base.edition {
        Edition::SR5 => {}
        Edition::SR4 | Edition::SR6 => return out,
    }
    for item in owned(base) {
        let node = item.data.pointer("/bonus/critterpowerlevels/power");
        let all = match node {
            None => vec![],
            Some(Value::Array(all)) => all.iter().collect(),
            Some(one) => vec![one],
        };
        for power in all {
            let levels = power["val"].as_str().and_then(|v| v.parse::<i32>().ok());
            if let (Some(name), Some(levels)) = (power["name"].as_str(), levels) {
                let raised: &mut i32 = out.entry(name.to_string()).or_default();
                *raised = raised.saturating_add(levels);
            }
        }
    }
    out
}

/// The parts of a description that the data shortens.
fn details(data: &Value) -> String {
    let field = |key: &str| data[key].as_str().unwrap_or_default().trim();
    let kind = match field("type") {
        "P" => "Physical",
        "M" => "Mana",
        other => other,
    };
    let action = match field("action") {
        "" | "None" => String::new(),
        action @ ("Auto" | "Special") => action.to_string(),
        action => format!("{action} action"),
    };
    let range = field("range").replace("LOS", "Line of sight");
    let parts = [kind, &action, &range, field("duration")];
    let parts: Vec<&str> = parts.into_iter().filter(|p| !p.is_empty()).collect();
    parts.join(", ")
}

/// "Bite: DV ({STR} + 1)P, AP -2" with the damage as a number.
fn worked_out(choice: &str, edition: Edition, vars: &[(&str, f64)]) -> String {
    let try_it = || {
        let (before, rest) = choice.split_once("DV ")?;
        let (formula, after) = rest.split_once(',').unwrap_or((rest, ""));
        let kind = formula.chars().last().filter(|c| matches!(c, 'P' | 'S'));
        let formula = formula.trim_end_matches(['P', 'S']);
        let damage = expr::evaluate(formula, vars).ok()?;
        let damage = match edition {
            Edition::SR4 => damage.ceil(),
            Edition::SR5 | Edition::SR6 => damage.floor(),
        };
        let kind = kind.map(String::from).unwrap_or_default();
        let comma = if after.is_empty() { "" } else { "," };
        Some(format!("{before}DV {damage}{kind}{comma}{after}"))
    };
    try_it().unwrap_or_else(|| choice.to_string())
}

/// Power points used, and in all. None: it has none.
fn points(base: &CharacterBase, effects: &[Effect], a: &Attributes) -> Option<(f64, i32)> {
    let used = owned(base).map(cost_in_points).sum();
    Some((used, all_points(base, effects, a)?))
}

/// SR4: free spirits, and spirits for their optional powers. SR5: optional powers count as a
/// point each. Both: free sprites.
fn all_points(base: &CharacterBase, effects: &[Effect], a: &Attributes) -> Option<i32> {
    let sr4 = match base.edition {
        Edition::SR4 => true,
        Edition::SR5 => false,
        Edition::SR6 => return None,
    };
    let limits = base.racial_limits.as_ref();
    let critter = limits.and_then(|l| l.critter.as_ref());
    let category = limits.map_or("", |l| l.category.as_str());
    let magic = i32::from(a.magic.unwrap_or(0));
    let name = base.metatype.name();
    if (sr4 && name == FREE_SPIRIT) || (critter.is_some() && category == FREE_SPRITE) {
        let more = total(effects, EffectKind::CritterPowerPoints, base.edition) as i32;
        let by_magic = name == FREE_SPIRIT && base.rules().on(Rule::SpiritPointsByMagic);
        return Some(if by_magic { magic } else { i32::from(a.edge) } + more);
    }
    let critter = critter?;
    if !sr4 {
        let vars = sheet::natural(a).map(|(code, v)| (code, f64::from(v)));
        let count = expr::evaluate(&critter.optional_powers, vars.as_slice());
        return count.ok().map(|n| n as i32).filter(|n| *n > 0);
    }
    match name {
        "Ally Spirit" => Some(magic),
        _ if category.ends_with("Spirits") => Some(magic / 3),
        _ => None,
    }
}

/// Points still to spend. None: it has none.
pub fn points_left(draft: &CharacterDraft) -> Option<f64> {
    let base = draft.as_base();
    let sheet = sheet::compute(&base, draft.racial_limits.as_ref());
    let (used, all) = points(&base, &sheet.effects, &sheet.attributes)?;
    Some(f64::from(all) - used)
}

/// What it costs in power points. The price is put with it when it is learned.
fn cost_in_points(power: &OwnedItem) -> f64 {
    power.field("points").parse().unwrap_or(0.0)
}

/// Karma a power costs. SR4 has none.
pub fn karma(data: &Value, edition: Edition) -> i32 {
    match edition {
        Edition::SR5 => data["karma"].as_str().and_then(|k| k.trim().parse().ok()),
        Edition::SR4 | Edition::SR6 => None,
    }
    .unwrap_or(0)
}

/// Karma for the powers that didn't come with something.
pub fn karma_spent(base: &CharacterBase) -> i32 {
    let bought = owned(base).filter(|i| !i.id.starts_with(GRANTED));
    let prices = bought.map(|i| karma(&i.data, base.edition));
    prices.fold(0, i32::saturating_add)
}

/// What is wrong with the powers of a character being made.
pub fn creation_problems(draft: &CharacterDraft) -> Vec<Said> {
    let base = draft.as_base();
    let effects = sheet::compute(&base, draft.racial_limits.as_ref()).effects;
    match points(&base, &effects, &draft.attributes) {
        Some((used, all)) if used > f64::from(all) => vec![say!(
            "The powers take {used} power points, and there are {all}",
            used,
            all
        )],
        _ => vec![],
    }
}

/// The price of a power taken in play. None: the event is about something else.
pub(super) fn check(c: &ComputedCharacter, event: &LedgerEvent) -> Result<Option<i32>, Said> {
    let LedgerEvent::ItemAcquired {
        item, karma: paid, ..
    } = event
    else {
        return Ok(None);
    };
    if item.kind != POWER {
        return Ok(None);
    }
    let name = name(POWER, &item.name);
    let now = of(c);
    if !now.open {
        return Err(say!("{name} is only for some kinds of characters", name));
    }
    let category = item.field("category").to_string();
    if !now.categories.is_empty() && !now.categories.contains(&category) {
        return Err(say!("{name} isn't a power this character can take", name));
    }
    if let Some((used, all)) = now.points {
        let cost = cost_in_points(item);
        if used + cost > f64::from(all) {
            return Err(say!(
                "{name} takes {cost} power points, and {left} are left",
                name,
                cost,
                left = f64::from(all) - used
            ));
        }
    }
    let price = karma(&item.data, c.base.edition);
    match *paid == price {
        true => Ok(Some(price)),
        false => Err(say!("{name} costs {karma} karma", name, karma = price)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};
    use serde_json::json;

    fn power(name: &str, rating: i32, data: Value) -> OwnedItem {
        OwnedItem {
            id: name.to_string(),
            kind: POWER.to_string(),
            name: name.to_string(),
            rating,
            data,
            ..Default::default()
        }
    }

    #[test]
    fn one_power_raises_another() {
        let mut c = base(Edition::SR5);
        let hide = json!({"bonus": {"armor": "Rating"}, "type": "P", "action": "Auto"});
        c.items = vec![power("Hardened Armor", 2, hide)];
        let armor = |c: &CharacterBase| SR5Rules.apply_improvements(c, &[]).effective_armor;
        let before = armor(&c);
        let more = json!({"karma": "6", "bonus": {"critterpowerlevels":
            {"power": {"name": "Hardened Armor", "val": "2"}}}});
        c.items.push(power("Heavy Scales", 0, more));
        assert_eq!(armor(&c), before + 2);
        let now = of(&SR5Rules.apply_improvements(&c, &[]));
        assert_eq!(now.powers[0].rating, 4);
        assert_eq!(now.powers[0].details, "Physical, Auto");
        assert_eq!(karma_spent(&c), 6);
        c.items[1].id = format!("{GRANTED}x:1");
        assert_eq!(karma_spent(&c), 0);
    }

    #[test]
    fn damage_is_worked_out() {
        let vars = [("STR", 5.0)];
        let done = |text, edition| worked_out(text, edition, &vars);
        assert_eq!(
            done("Bite: DV ({STR} + 1)P, AP -2", Edition::SR5),
            "Bite: DV 6P, AP -2"
        );
        assert_eq!(
            done("Bite: DV STR/2 + 2, AP 0", Edition::SR4),
            "Bite: DV 5, AP 0"
        );
        assert_eq!(
            done("DV (Force+2)P, AP 0", Edition::SR5),
            "DV (Force+2)P, AP 0"
        );
        assert_eq!(done("Silver, Severe", Edition::SR4), "Silver, Severe");
    }

    #[test]
    fn a_free_spirit_pays_with_power_points() {
        let mut c = base(Edition::SR4);
        c.metatype = serde_json::from_value(json!("Free Spirit")).unwrap();
        c.attributes.edge = 2;
        c.items = vec![power("Aura Masking", 0, json!({"points": "3"}))];
        assert_eq!(creation_problems(&c.as_draft()).len(), 1);
        let mut more = power("More", 0, json!({"bonus": {"freespiritpowerpoints": "1"}}));
        more.kind = "metamagic/metamagics".to_string();
        c.items.push(more);
        assert_eq!(creation_problems(&c.as_draft()), Vec::<String>::new());
        let now = of(&SR4Rules.apply_improvements(&c, &[]));
        assert_eq!(now.points, Some((3.0, 3)));
    }

    #[test]
    fn a_power_is_only_for_those_who_can_have_it_and_at_its_price() {
        let mut c = base(Edition::SR5);
        let buy = |category: &str, karma| LedgerEvent::ItemAcquired {
            item: Box::new(power("X", 0, json!({"karma": "6", "category": category}))),
            parent_id: None,
            nuyen: 0,
            karma,
        };
        let ask = |c: &CharacterBase, event| check(&SR5Rules.apply_improvements(c, &[]), &event);
        assert!(ask(&c, buy("Infected", 6)).is_err());
        c.qualities = vec![crate::model::qualities::Quality {
            data: Some(json!({"bonus": {"enabletab": {"name": "critter"},
                "limitcritterpowercategory": "Infected"}})),
            ..Default::default()
        }];
        assert_eq!(ask(&c, buy("Infected", 6)), Ok(Some(6)));
        assert!(ask(&c, buy("Infected", 0)).is_err());
        assert!(ask(&c, buy("Drake", 6)).is_err());
    }
}
