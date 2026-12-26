//! SR5: the weight of what is carried, and what too much of it costs.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    effects::{Effect, EffectKind},
    expr,
    movement::WAYS,
};
use crate::model::said::{Said, name};
use crate::model::{
    character::CharacterBase, edition::Edition, items::OwnedItem, rule_table::Rule,
};
use crate::say;

/// All in kilograms.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Load {
    pub carried: f64,
    /// What can be carried without a test, and what can be lifted.
    pub carry: f64,
    pub lift: f64,
    /// Dice lost from every test, where the table has it so.
    pub dice: i32,
}

/// What an item weighs with all that is in it. Few things in the game data have a weight.
fn weight(item: &OwnedItem) -> Result<f64, Said> {
    if !item.in_use() || item.is_ware() || item.file() == "vehicles" {
        return Ok(0.0);
    }
    let own = match item.field("weight") {
        formula if !item.included && !formula.is_empty() => {
            let rating = [("Rating", f64::from(item.rating))];
            expr::evaluate(formula, &rating).map_err(|problem| {
                let name = name(&item.kind, &item.name);
                say!("weight of {name}: {problem}", name, problem)
            })?
        }
        _ => 0.0,
    };
    let within: Result<Vec<f64>, Said> = item.children.iter().map(weight).collect();
    Ok((own + within?.iter().sum::<f64>()) * item.quantity.max(0.0))
}

pub fn problems(base: &CharacterBase) -> Vec<Said> {
    let all = base.items.iter().filter(|_| base.edition == Edition::SR5);
    all.filter_map(|i| weight(i).err()).collect()
}

/// The load, and how many steps it is beyond what can be carried. None: nothing has a weight.
fn beyond(base: &CharacterBase, strength: i32) -> Option<(Load, i32)> {
    if base.edition != Edition::SR5 {
        return None;
    }
    // `problems` names what can't be weighed.
    let carried: f64 = base.items.iter().filter_map(|i| weight(i).ok()).sum();
    let rules = base.rules();
    let of = |rule| f64::from(strength) * f64::from(rules.get(rule));
    let load = Load {
        carried: (carried * 100.0).round() / 100.0,
        carry: of(Rule::CarryPerStrength),
        lift: of(Rule::LiftPerStrength),
        dice: 0,
    };
    let steps = ((load.carried - load.carry) / f64::from(rules.get(Rule::LoadStep))).ceil();
    (carried > 0.0).then_some((load, steps.max(0.0) as i32))
}

pub fn of(base: &CharacterBase, strength: i32) -> Option<Load> {
    let (load, steps) = beyond(base, strength)?;
    let dice = steps.saturating_mul(base.rules().get(Rule::LoadDice));
    Some(Load { dice, ..load })
}

/// What it does to limits, attributes and speed.
pub fn effects(base: &CharacterBase, strength: i32) -> Vec<Effect> {
    let Some((_, steps)) = beyond(base, strength) else {
        return vec![];
    };
    let less = |rule| -f64::from(steps) * f64::from(base.rules().get(rule));
    let mut out = vec![
        Effect::new(EffectKind::PhysicalLimit, "", less(Rule::LoadLimit)),
        Effect::new(EffectKind::Attribute, "AGI", less(Rule::LoadAgility)),
        Effect::new(EffectKind::Attribute, "REA", less(Rule::LoadReaction)),
    ];
    let speeds = ["walk", "run", "sprint"];
    for (way, speed) in WAYS.iter().flat_map(|w| speeds.map(|s| (*w, s))) {
        let mut slower = Effect::new(EffectKind::Movement, way, 0.0);
        slower.detail = speed.to_string();
        slower.aug = less(Rule::LoadSpeed).max(-100.0);
        out.push(slower);
    }
    out.retain(|e| e.value != 0.0 || e.aug != 0.0);
    for effect in &mut out {
        effect.source = "Load".to_string();
    }
    out
}
