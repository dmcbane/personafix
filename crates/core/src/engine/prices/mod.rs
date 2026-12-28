//! What an item costs, with everything in it. Rules are in `docs/parity/costs-sr4.md` and
//! `costs-sr5.md`.

mod sr4;
mod sr5;
pub mod worth;

use super::availability;
use super::effects::{Effect, EffectKind, total as total_effect};
use super::expr::{self, Cost, Legality};
use super::sr6_gear::price::{self as sr6, Buyer};
use crate::model::{edition::Edition, items::OwnedItem};

/// A percentage added to the price of lifestyles.
#[derive(Debug, Clone, Default)]
pub struct LifestyleChange {
    pub percent: f64,
    /// Standard lifestyles only.
    pub basic: bool,
    /// Only this lifestyle, such as "Low". Empty: all.
    pub only: String,
    /// Counts for the dearest of those lifestyles alone.
    pub once: bool,
    pub source: String,
}

/// What the character's qualities and the like do to prices.
#[derive(Debug, Clone, Default)]
pub struct Modifiers {
    /// Percentages of the normal price, such as 80, from each source.
    pub genetech: Vec<f64>,
    pub transgenics: Vec<f64>,
    pub lifestyles: Vec<LifestyleChange>,
    /// Nuyen to spend beyond what the build gives.
    pub extra_nuyen: f64,
    /// Nuyen that only pays for things marked as stolen.
    pub stolen_nuyen: f64,
    /// SR5: the character's highest possible Agility and Strength, for customized limbs.
    pub limb_max: Option<(f64, f64)>,
    /// What the character's qualities say about turning points or karma into nuyen.
    pub nuyen_maximum: f64,
    /// SR5: the level of trust fund, and once [`prepare`]d the lifestyle it pays for.
    pub trust_fund: Option<(i32, String)>,
    /// What restricted and forbidden items cost in percent of their price. None: no more than
    /// others.
    pub illegal: Option<(i32, i32)>,
    /// SR4: mods beyond the slots of what they are in cost twice as much.
    pub overmodified: bool,
    /// SR6: what the character pays more for.
    pub buyer: Buyer,
}

impl Modifiers {
    pub fn from_effects(effects: &[Effect], edition: Edition) -> Self {
        let of = |kind| effects.iter().filter(move |e| e.kind == kind);
        let change = |e: &Effect, basic| LifestyleChange {
            percent: e.value,
            basic,
            only: e.name.clone(),
            once: e.condition == "once",
            source: e.source.clone(),
        };
        let every = of(EffectKind::LifestyleCost).map(|e| change(e, false));
        let basic = of(EffectKind::BasicLifestyleCost).map(|e| change(e, true));
        let stolen = of(EffectKind::Nuyen).filter(|e| e.condition == "Stolen");
        Modifiers {
            genetech: of(EffectKind::GenetechCost).map(|e| e.value).collect(),
            transgenics: of(EffectKind::TransgenicsCost).map(|e| e.value).collect(),
            lifestyles: every.chain(basic).collect(),
            extra_nuyen: total_effect(effects, EffectKind::Nuyen, edition),
            stolen_nuyen: stolen.map(|e| e.value).sum(),
            limb_max: None,
            illegal: None,
            overmodified: false,
            buyer: Buyer::default(),
            nuyen_maximum: total_effect(effects, EffectKind::NuyenMaximum, edition),
            trust_fund: of(EffectKind::TrustFund)
                .next()
                .map(|e| (e.value as i32, String::new())),
        }
    }
}

type Price = Result<f64, String>;

/// The price in whole nuyen, for display; 0 if it can't be worked out, which [`total`] reports.
pub fn shown(item: &OwnedItem, edition: Edition) -> i64 {
    let price = total(item, &Modifiers::default(), edition);
    price.map_or(0, |cost| cost.round() as i64)
}

/// Decides which item gets what only counts once. Needed before [`total`]; [`all`] does it.
pub fn prepare(items: &[OwnedItem], modifiers: &Modifiers) -> Modifiers {
    sr5::share_once(items, modifiers)
}

/// The price of an item and its parts. The error says what couldn't be priced.
pub fn total(item: &OwnedItem, modifiers: &Modifiers, edition: Edition) -> Price {
    let price = match edition {
        Edition::SR4 => sr4::total(item, modifiers),
        Edition::SR6 => return sr6::total(item, modifiers.buyer).map_err(String::from),
        _ => sr5::total(item, modifiers),
    }?;
    let Some((restricted, forbidden)) = modifiers.illegal else {
        return Ok(price);
    };
    let availability = availability::total(item, None, None, edition);
    let availability = availability.map_err(|e| format!("{}: {e}", item.name))?;
    let percent = match availability.legality {
        Legality::Legal => 100,
        Legality::Restricted => restricted,
        Legality::Forbidden => forbidden,
    };
    Ok(price * f64::from(percent) / 100.0)
}

/// Everything a character owns, and what couldn't be priced.
pub fn all(items: &[OwnedItem], modifiers: &Modifiers, edition: Edition) -> (f64, Vec<String>) {
    let (mut sum, mut stolen) = (0.0, 0.0);
    let mut problems = vec![];
    let modifiers = &prepare(items, modifiers);
    for item in items {
        match total(item, modifiers, edition) {
            Ok(price) if item.field("stolen") == "True" => stolen += price,
            Ok(price) => sum += price,
            Err(problem) => problems.push(problem),
        }
    }
    (sum + (stolen - modifiers.stolen_nuyen).max(0.0), problems)
}

/// A price formula of `item`. A price the player may choose counts at its lowest.
fn formula(item: &OwnedItem, text: &str, vars: &[(&str, f64)]) -> Price {
    if text.is_empty() {
        return Ok(0.0);
    }
    match expr::cost(text, vars).map_err(|e| format!("{}: {e}", item.name))? {
        Cost::Fixed(value) => Ok(value),
        Cost::Variable { min, .. } => Ok(min),
        Cost::ParentMultiple(_) => Ok(0.0),
    }
}

/// A numeric field; `default` when it is empty.
fn number(item: &OwnedItem, field: &str, default: f64) -> Price {
    match item.field(field) {
        "" => Ok(default),
        text => text
            .parse()
            .map_err(|_| format!("{}: {field} is '{text}'", item.name)),
    }
}

fn children<'a>(item: &'a OwnedItem, kinds: &'a [&str]) -> impl Iterator<Item = &'a OwnedItem> {
    let all = item.children.iter();
    all.filter(move |c| kinds.contains(&c.kind.as_str()))
}

const WARE: [&str; 2] = ["cyberware/cyberwares", "bioware/biowares"];
const GEAR: [&str; 1] = ["gear/gears"];
const WEAPONS: [&str; 1] = ["weapons/weapons"];
