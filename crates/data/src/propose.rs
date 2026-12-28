//! Things that somebody else than the player proposes to get, such as a plugin. They only
//! name an entry of the game data: what it is, what it costs and whether it can be had is worked
//! out here, as for the player's own.

use personafix_core::engine::qualities::is_free;
use personafix_core::engine::{spell_limits, sr6_arts, sr6_magic as arcane};
use personafix_core::ledger::events::LedgerEvent;
use personafix_core::model::{
    character::{CharacterBase, CharacterDraft, ComputedCharacter},
    edition::Edition,
    items::OwnedItem,
    magic::Spell,
    qualities::{Quality, QualityType},
    said::{Joint, Said, list, name},
};
use personafix_core::say;
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult,
    choices::Pick,
    grants,
    shop::{self, Order},
    sr6, sr6_magic,
};

const QUALITY: &str = "qualities/qualities";
const SPELL: &str = "spells/spells";

/// What can be bought by itself.
pub const GOODS: [&str; 7] = [
    "weapons/weapons",
    "armor/armors",
    "gear/gears",
    "cyberware/cyberwares",
    "bioware/biowares",
    "vehicles/vehicles",
    "drugs/drugs",
];

/// Whether several are one purchase, as in the app's shop.
fn in_numbers(kind: &str, edition: Edition) -> bool {
    match edition {
        Edition::SR6 => !kind.contains("ware/") && kind != "vehicles/vehicles",
        Edition::SR4 | Edition::SR5 => ["gear/gears", "drugs/drugs"].contains(&kind),
    }
}

pub type NewId<'a> = &'a mut (dyn FnMut() -> String + Send);

/// Whether what has to be picked was picked, and nothing else.
fn answered(kind: &str, called: &str, pick: Option<&Pick>, choice: &str) -> Result<(), Said> {
    let called = name(kind, called);
    let Some(pick) = pick else {
        return match choice.is_empty() {
            true => Ok(()),
            false => Err(say!("There is nothing to choose for {name}", name = called)),
        };
    };
    if choice.is_empty() {
        return match pick.optional {
            true => Ok(()),
            false => Err(say!("{name} needs a choice", name = called)),
        };
    }
    let fits = match pick.parts.is_empty() {
        true => pick.options.iter().any(|o| o == choice),
        false => {
            let parts: Vec<&str> = choice.split(", ").collect();
            let mut both = parts.iter().zip(&pick.parts);
            parts.len() == pick.parts.len() && both.all(|(p, of)| of.iter().any(|o| o == p))
        }
    };
    match fits || pick.open {
        true => Ok(()),
        false => Err(say!(
            "{choice} can't be chosen for {name}",
            choice,
            name = called
        )),
    }
}

fn acquired(item: OwnedItem, nuyen: i64) -> LedgerEvent {
    LedgerEvent::ItemAcquired {
        item: Box::new(item),
        parent_id: None,
        nuyen,
        karma: 0,
    }
}

/// Buys something that isn't put into anything else, and what comes with it. `order` says whether
/// it is in play.
pub async fn goods(
    pool: &SqlitePool,
    c: &CharacterDraft,
    mut order: Order,
    new_id: NewId<'_>,
) -> DataResult<Vec<LedgerEvent>> {
    let called = name(&order.kind, &order.name);
    if !GOODS.contains(&order.kind.as_str()) {
        return Err(say!(
            "Things of the kind {kind} can't be proposed",
            kind = &order.kind
        )
        .into());
    }
    if !(order.quantity >= 1.0 && order.quantity <= 1000.0 && order.quantity.fract() == 0.0) {
        return Err(say!("{name}: there can be 1 to 1000 at once", name = called).into());
    }
    if order.grade.is_none() && order.kind.contains("ware/") {
        order.grade = Some("Standard".to_string());
    }
    let (rating, quantity) = (order.rating, order.quantity);
    let grade = order.grade.clone();
    let offer = shop::offer(pool, c, &order, None, new_id).await?;
    if !offer.blocked.is_empty() {
        let why = list(offer.blocked, Joint::Comma);
        return Err(say!("{name} can't be taken: {why}", name = called, why).into());
    }
    answered(&order.kind, &order.name, offer.pick.as_ref(), &order.choice)?;
    if offer.price_range.is_some() {
        return Err(say!("{name}: only you can say what it costs", name = called).into());
    }
    // The shop takes the nearest that there is, which isn't what the player would read.
    if rating > 0 && offer.item.rating != i32::from(rating) {
        return Err(say!("{name} can't have rating {rating}", name = called, rating).into());
    }
    if let Some(grade) = grade
        && !offer.grades.is_empty()
        && !offer.grades.contains(&grade)
    {
        return Err(say!("{name} can't be of the grade {grade}", name = called, grade).into());
    }
    // SR6 sells some things in lots.
    let counted = in_numbers(&order.kind, c.edition);
    if quantity > 1.0 && !counted || offer.item.quantity != quantity {
        return Err(say!("{name} is bought one at a time", name = called).into());
    }
    let mut out = vec![acquired(offer.item, offer.cost.ceil() as i64)];
    out.extend(offer.also.into_iter().map(|item| acquired(item, 0)));
    Ok(out)
}

/// A quality as it is taken when a character is made. `level`: of those that have some. 0: the
/// only or first one.
pub async fn one_quality(
    pool: &SqlitePool,
    base: &CharacterBase,
    named: &str,
    level: u8,
    choice: &str,
    new_id: NewId<'_>,
) -> DataResult<Quality> {
    let called = name(QUALITY, named);
    let no_level = || say!("{name} has no level {level}", name = called.clone(), level);
    match base.edition {
        Edition::SR6 => {
            let list = sr6::qualities(pool).await?;
            let mut offers = list.offers.into_iter();
            let Some(offer) = offers.find(|o| o.quality.name == named) else {
                let mut others = list.unavailable.into_iter();
                let why = others.find(|u| u.name == named);
                let why = why.map_or_else(|| say!("the app doesn't offer it"), |u| u.reason);
                return Err(say!("{name} can't be taken: {why}", name = called, why).into());
            };
            let pick = offer.ask.map(|ask| Pick {
                open: ask.options.is_empty(),
                options: ask.options,
                ..Default::default()
            });
            answered(QUALITY, named, pick.as_ref(), choice)?;
            let mut prices = offer.prices.into_iter();
            let price = match level {
                0 => prices.next(),
                _ => prices.find(|p| p.level == level),
            };
            let price = price.ok_or_else(no_level)?;
            Ok(Quality {
                id: new_id(),
                cost: price.karma,
                level: price.level,
                option: match price.level {
                    0 => price.label,
                    _ => String::new(),
                },
                choice: choice.to_string(),
                ..offer.quality
            })
        }
        edition => {
            if level > 0 {
                return Err(no_level().into());
            }
            let found = shop::describe(pool, edition, QUALITY, named).await?;
            answered(QUALITY, named, found.pick.as_ref(), choice)?;
            let mut quality = grants::quality(edition, found.data, choice.to_string())?;
            quality.id = new_id();
            quality.free = false;
            Ok(quality)
        }
    }
}

/// A quality, at its price in play.
pub async fn quality(
    pool: &SqlitePool,
    c: &ComputedCharacter,
    named: &str,
    level: u8,
    choice: &str,
    new_id: NewId<'_>,
) -> DataResult<LedgerEvent> {
    let quality = one_quality(pool, &c.base, named, level, choice, new_id).await?;
    let karma_cost = match c.base.edition {
        Edition::SR6 => sr6_arts::price(&c.base, &quality, false)?.unwrap_or(0),
        _ if is_free(&quality, &c.effects) => 0,
        _ if quality.quality_type == QualityType::Negative => 0,
        _ => grants::karma_in_play(&quality, c.base.rules()),
    };
    Ok(LedgerEvent::QualityAdded {
        quality_id: quality.id.clone(),
        quality_name: quality.label(),
        karma_cost,
        quality: Some(Box::new(quality)),
    })
}

/// A spell or ritual.
pub async fn one_spell(
    pool: &SqlitePool,
    edition: Edition,
    named: &str,
    choice: &str,
    new_id: NewId<'_>,
) -> DataResult<Spell> {
    let (mut spell, pick) = match edition {
        Edition::SR6 => (sr6_magic::spell(pool, named, new_id()).await?, None),
        _ => {
            let found = shop::describe(pool, edition, SPELL, named).await?;
            let spell = Spell::new(new_id(), found.data).map_err(DataError::Invalid)?;
            (spell, found.pick)
        }
    };
    answered(SPELL, named, pick.as_ref(), choice)?;
    spell.choice = choice.to_string();
    Ok(spell)
}

/// A spell or ritual, at its price now.
pub async fn spell(
    pool: &SqlitePool,
    c: &ComputedCharacter,
    named: &str,
    choice: &str,
    new_id: NewId<'_>,
) -> DataResult<LedgerEvent> {
    let spell = one_spell(pool, c.base.edition, named, choice, new_id).await?;
    let karma_cost = match c.base.edition {
        Edition::SR6 => arcane::spells::LEARN,
        Edition::SR4 | Edition::SR5 => spell_limits::price(c, &spell),
    };
    Ok(LedgerEvent::SpellLearned {
        spell: Box::new(spell),
        karma_cost,
    })
}
