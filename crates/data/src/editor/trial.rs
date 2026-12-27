//! What would happen if a character had an entry: the events for it, which nobody writes down.

use personafix_core::engine::bonus_guide::average;
use personafix_core::engine::bonus_guide::needs::checked;
use personafix_core::engine::requirements::{self, Facts};
use personafix_core::ledger::events::LedgerEvent;
use personafix_core::model::said::{Arg, IntoArg, Said, k, name, word};
use personafix_core::model::{
    character::{CharacterBase, CharacterDraft},
    edition::Edition,
    items::OwnedItem,
    magic::{AdeptPower, MagicTradition, Spell},
    qualities::Quality,
};
use personafix_core::say;
use serde::Serialize;
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult,
    catalog::{CatalogItem, everything},
    choices::Pick,
    critters::{self, CritterOrder},
    grants,
    homes::{self, Chosen},
    shop,
    shop::Order,
    sr6, sr6_magic,
};

const QUALITY: &str = "qualities/qualities";
const POWER: &str = "powers/powers";
const SPELL: &str = "spells/spells";
const HOME_QUALITY: &str = "lifestyles/qualities";

/// Things that go in others: what holds them.
const IN: [(&str, &str); 5] = [
    ("armor/mods", "armor/armors"),
    ("weapons/accessories", "weapons/weapons"),
    ("weapons/mods", "weapons/weapons"),
    ("vehicles/mods", "vehicles/vehicles"),
    ("vehicles/weaponmounts", "vehicles/vehicles"),
];
/// Things that characters have by themselves.
const ALONE: [&str; 19] = [
    QUALITY,
    POWER,
    SPELL,
    "lifestyles/lifestyles",
    HOME_QUALITY,
    "weapons/weapons",
    "armor/armors",
    "gear/gears",
    "cyberware/cyberwares",
    "bioware/biowares",
    "drugs/drugs",
    "vehicles/vehicles",
    "metamagic/metamagics",
    "echoes/echoes",
    "mentors/mentors",
    "paragons/mentors",
    "martialarts/martialarts",
    "martialarts/techniques",
    "martialarts/maneuvers",
];
/// How many of the game data are tried to hold something.
const HOLDERS: usize = 60;

/// Whether the sheet can say what an entry of this kind does.
pub fn possible(edition: Edition, kind: &str) -> bool {
    // SR6's echoes aren't in the shop.
    if edition == Edition::SR6 && kind == "echoes/echoes" {
        return false;
    }
    is_living(kind) || ALONE.contains(&kind) || IN.iter().any(|(k, _)| *k == kind)
}

/// Whether an entry of this kind isn't for a character, but is one.
pub fn is_living(kind: &str) -> bool {
    kind == critters::KIND
}

/// The critter or spirit as a character, and what couldn't be given to it.
pub async fn living(
    pool: &SqlitePool,
    edition: Edition,
    item: &CatalogItem,
) -> DataResult<(CharacterBase, Vec<Said>)> {
    let name = || name(&item.kind, &item.name);
    let all = critters::list(pool, edition).await?;
    let Some(critter) = all.into_iter().find(|c| c.id == item.id) else {
        return Err(say!("{name} can't be made a character", name = name()).into());
    };
    let order = CritterOrder {
        id: critter.id,
        force: critter.most.min(3),
        ..Default::default()
    };
    let (draft, notes) = critters::build(pool, edition, &order).await?;
    let mut base = draft.as_base();
    base.name = item.name.clone();
    Ok((base, notes))
}

/// Somebody to try things of this kind on.
pub fn ordinary(edition: Edition, kind: &str) -> CharacterBase {
    let mut person = average(edition);
    let file = kind.split('/').next().unwrap_or_default();
    if ["powers", "metamagic", "mentors"].contains(&file) {
        person.name = k("An ordinary adept").to_string();
        person.attributes.magic = Some(3);
        person.magic_tradition = Some(MagicTradition::Adept);
    } else if file == "spells" {
        person.name = k("An ordinary magician").to_string();
        person.attributes.magic = Some(3);
        person.magic_tradition = Some(MagicTradition::Magician);
    } else if ["echoes", "paragons"].contains(&file) {
        person.name = k("An ordinary technomancer").to_string();
        person.attributes.resonance = Some(3);
        person.magic_tradition = Some(MagicTradition::Technomancer);
    }
    person
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Trial {
    /// What is there before and after, such as a weapon to put it on.
    #[serde(skip)]
    pub first: Vec<LedgerEvent>,
    #[serde(skip)]
    pub then: Vec<LedgerEvent>,
    /// How the character gets it.
    pub how: Said,
    /// What was picked for it, and what could be.
    pub choice: String,
    pub pick: Option<Pick>,
    pub notes: Vec<Said>,
}

/// Somebody ordinary has a name of ours, a character that of its player.
fn called(has: &CharacterBase) -> Arg {
    match has.id.is_empty() {
        true => word(&has.name),
        false => (&has.name).into_arg(),
    }
}

/// The events for the entry `item`, which is in `pool` like that. `old`: as it was before, if it
/// isn't a new one; whoever has that gets the change.
pub async fn events(
    pool: &SqlitePool,
    has: &CharacterBase,
    item: &CatalogItem,
    old: Option<&CatalogItem>,
    choice: &str,
    new_id: &mut (dyn FnMut() -> String + Send),
) -> DataResult<Trial> {
    if let Some(old) = old {
        let then = swapped(has, old, item);
        if !then.is_empty() {
            return Ok(Trial {
                then,
                how: has_it(has),
                ..Default::default()
            });
        }
    }
    let draft = has.as_draft();
    let mut trial = match item.kind.as_str() {
        QUALITY => quality(pool, &draft, item, choice, new_id).await?,
        POWER => power(pool, has.edition, item, choice, new_id).await?,
        SPELL => spell(pool, has.edition, item, choice, new_id).await?,
        HOME_QUALITY => home(pool, &draft, item, choice, new_id).await?,
        kind if !is_living(kind) && possible(has.edition, kind) => {
            thing(pool, &draft, item, choice, new_id).await?
        }
        _ => {
            return Err(say!("The sheet doesn't show what things of this kind do").into());
        }
    };
    // The shop checks what the others need.
    let owned_as = match item.kind.as_str() {
        QUALITY => "quality",
        "martialarts/martialarts" => "martialart",
        _ => "",
    };
    if checked(&item.kind, has.edition) && !owned_as.is_empty() {
        let mut facts = Facts::from_draft(&draft, draft.essence().essence.as_f64());
        facts.career = true;
        let blocked = requirements::check(&item.data, owned_as, &facts).blocked;
        let told = blocked
            .iter()
            .map(|b| say!("{name} can't have it: {why}", name = called(has), why = b));
        trial.notes.extend(told);
    }
    Ok(trial)
}

/// An owned thing's data with what is different in the game data now. The rest of it, such as the
/// months a lifestyle is paid for, stays.
fn patched(own: &Value, old: &Value, new: &Value) -> Value {
    let (Value::Object(own), Value::Object(old), Value::Object(new)) = (own, old, new) else {
        return new.clone();
    };
    let mut out = own.clone();
    for (field, value) in new {
        if old.get(field) != Some(value) {
            out.insert(field.clone(), value.clone());
        }
    }
    for field in old.keys().filter(|f| !new.contains_key(*f)) {
        out.remove(field);
    }
    Value::Object(out)
}

fn swap_items(items: &mut [OwnedItem], old: &CatalogItem, new: &CatalogItem) -> bool {
    let mut any = false;
    for own in items {
        let same = match own.catalog_id.is_empty() {
            true => own.name == old.name,
            false => own.catalog_id == old.id,
        };
        if own.kind == old.kind && same {
            own.data = patched(&own.data, &old.data, &new.data);
            own.name = new.name.clone();
            any = true;
        }
        any |= swap_items(&mut own.children, old, new);
    }
    any
}

fn swapped(has: &CharacterBase, old: &CatalogItem, new: &CatalogItem) -> Vec<LedgerEvent> {
    let mut out = vec![];
    for item in &has.items {
        let mut one = [item.clone()];
        if swap_items(&mut one, old, new) {
            let [item] = one;
            out.push(acquired(item, None));
        }
    }
    let own = |data: &Option<Value>, name: &str| match data.as_ref().map(|d| &d["id"]) {
        Some(Value::String(id)) => id.eq_ignore_ascii_case(&old.id),
        _ => name == old.name,
    };
    if old.kind == QUALITY {
        for q in has.qualities.iter().filter(|q| own(&q.data, &q.name)) {
            let mut now = q.clone();
            now.data = Some(patched(
                q.data.as_ref().unwrap_or(&old.data),
                &old.data,
                &new.data,
            ));
            now.name = new.name.clone();
            out.push(LedgerEvent::QualityRemoved {
                quality_id: q.id.clone(),
                quality_name: q.name.clone(),
                karma_cost: 0,
            });
            out.push(gained(now));
        }
    }
    if old.kind == POWER {
        for p in has.adept_powers.iter().filter(|p| own(&p.data, &p.name)) {
            let mut now = p.clone();
            let data = p.data.as_ref().unwrap_or(&old.data);
            now.data = Some(patched(data, &old.data, &new.data));
            now.name = new.name.clone();
            let power = Box::new(now);
            out.push(LedgerEvent::PowerChanged { power });
        }
    }
    out
}

/// The spells that are an old entry, in what a character started with and has learned, as they are
/// with the new one. Whether there were any.
pub fn learned_anew(
    base: &mut CharacterBase,
    events: &mut [LedgerEvent],
    old: &CatalogItem,
    new: &CatalogItem,
) -> DataResult<bool> {
    if old.kind != SPELL {
        return Ok(false);
    }
    let later = events.iter_mut().filter_map(|e| match e {
        LedgerEvent::SpellLearned { spell, .. } => Some(&mut **spell),
        _ => None,
    });
    let mut any = false;
    for own in base.spells.iter_mut().chain(later) {
        let same = match own.data.as_ref().map(|d| &d["id"]) {
            Some(Value::String(id)) => id.eq_ignore_ascii_case(&old.id),
            _ => own.name == old.name,
        };
        if !same {
            continue;
        }
        let data = patched(own.data.as_ref().unwrap_or(&old.data), &old.data, &new.data);
        let now = match base.edition {
            Edition::SR6 => sr6_magic::made(own.id.clone(), data),
            Edition::SR4 | Edition::SR5 => Spell::new(own.id.clone(), data),
        };
        *own = Spell {
            limited: own.limited,
            extended: own.extended,
            alchemical: own.alchemical,
            barehanded: own.barehanded,
            free: own.free,
            choice: own.choice.clone(),
            ..now.map_err(DataError::Invalid)?
        };
        any = true;
    }
    Ok(any)
}

/// Said of whoever has an entry that changes.
pub fn has_it(has: &CharacterBase) -> Said {
    say!("{name} has it already", name = called(has))
}

fn acquired(item: OwnedItem, parent_id: Option<String>) -> LedgerEvent {
    LedgerEvent::ItemAcquired {
        item: Box::new(item),
        parent_id,
        nuyen: 0,
        karma: 0,
    }
}

fn gained(quality: Quality) -> LedgerEvent {
    LedgerEvent::QualityAdded {
        quality_id: quality.id.clone(),
        quality_name: quality.name.clone(),
        karma_cost: 0,
        quality: Some(Box::new(quality)),
    }
}

/// What the player picked, or else the first that there is.
fn picked(pick: &Option<Pick>, choice: &str) -> String {
    match pick {
        None => String::new(),
        Some(_) if !choice.is_empty() => choice.to_string(),
        Some(p) if !p.parts.is_empty() => {
            let first = p.parts.iter().filter_map(|part| part.first().cloned());
            first.collect::<Vec<_>>().join(", ")
        }
        Some(p) => p.options.first().map_or("Something", |o| o).to_string(),
    }
}

async fn quality(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    item: &CatalogItem,
    choice: &str,
    new_id: &mut (dyn FnMut() -> String + Send),
) -> DataResult<Trial> {
    let how = say!("Gets this quality");
    if draft.edition == Edition::SR6 {
        let list = sr6::qualities(pool).await?;
        let mut offers = list.offers.into_iter();
        let Some(offer) = offers.find(|o| o.quality.id == item.id) else {
            let why = list.unavailable.iter().find(|u| u.name == item.name);
            let why = why.map_or_else(|| say!("the app doesn't offer it"), |u| u.reason.clone());
            let name = name(QUALITY, &item.name);
            return Err(say!("{name} can't be taken: {why}", name, why).into());
        };
        let pick = offer.ask.map(|ask| Pick {
            open: ask.options.is_empty(),
            options: ask.options,
            ..Default::default()
        });
        let price = offer.prices.into_iter().next().unwrap_or_default();
        let choice = picked(&pick, choice);
        return Ok(Trial {
            then: vec![gained(Quality {
                cost: price.karma,
                level: price.level,
                option: match price.level {
                    0 => price.label,
                    _ => String::new(),
                },
                choice: choice.clone(),
                ..offer.quality
            })],
            how,
            choice,
            pick,
            ..Default::default()
        });
    }
    let found = shop::describe_from(pool, draft.edition, QUALITY, &item.name, &item.source).await?;
    let choice = picked(&found.pick, choice);
    let mut quality = grants::quality(draft.edition, found.data, choice.clone())?;
    quality.id = new_id();
    Ok(Trial {
        then: vec![gained(quality)],
        how,
        choice,
        pick: found.pick,
        ..Default::default()
    })
}

async fn power(
    pool: &SqlitePool,
    edition: Edition,
    item: &CatalogItem,
    choice: &str,
    new_id: &mut (dyn FnMut() -> String + Send),
) -> DataResult<Trial> {
    let (mut power, pick) = match edition {
        Edition::SR6 => sr6_magic::power(pool, &item.name, new_id()).await?,
        Edition::SR4 | Edition::SR5 => {
            let found = shop::describe_from(pool, edition, POWER, &item.name, &item.source).await?;
            let power = AdeptPower::new(new_id(), found.data).map_err(DataError::Invalid)?;
            (power, found.pick)
        }
    };
    power.choice = picked(&pick, choice);
    power.rating = 1;
    Ok(Trial {
        choice: power.choice.clone(),
        then: vec![LedgerEvent::PowerChanged {
            power: Box::new(power),
        }],
        how: say!("Gets this power"),
        pick,
        ..Default::default()
    })
}

async fn spell(
    pool: &SqlitePool,
    edition: Edition,
    item: &CatalogItem,
    choice: &str,
    new_id: &mut (dyn FnMut() -> String + Send),
) -> DataResult<Trial> {
    let (mut spell, pick) = match edition {
        Edition::SR6 => (sr6_magic::spell(pool, &item.name, new_id()).await?, None),
        Edition::SR4 | Edition::SR5 => {
            let found = shop::describe_from(pool, edition, SPELL, &item.name, &item.source).await?;
            let spell = Spell::new(new_id(), found.data).map_err(DataError::Invalid)?;
            (spell, found.pick)
        }
    };
    spell.choice = picked(&pick, choice);
    Ok(Trial {
        choice: spell.choice.clone(),
        then: vec![LedgerEvent::SpellLearned {
            spell: Box::new(spell),
            karma_cost: 0,
        }],
        how: say!("Learns this spell"),
        pick,
        ..Default::default()
    })
}

/// A quality of a lifestyle, in the first that takes it.
async fn home(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    item: &CatalogItem,
    choice: &str,
    new_id: &mut (dyn FnMut() -> String + Send),
) -> DataResult<Trial> {
    let quality = Chosen {
        id: item.id.clone(),
        choice: choice.to_string(),
        ..Default::default()
    };
    let (before, after) = homes::with_quality(pool, draft, quality, new_id()).await?;
    Ok(Trial {
        how: say!(
            "Gets it in {name}",
            name = name("lifestyles/lifestyles", &after.item.name)
        ),
        first: vec![acquired(before.item, None)],
        then: vec![acquired(after.item, None)],
        choice: choice.to_string(),
        notes: after.problems,
        ..Default::default()
    })
}

fn order(item: &CatalogItem) -> Order {
    Order {
        id: item.id.clone(),
        grade: item.kind.contains("ware/").then(|| "Standard".to_string()),
        career: true,
        ..Order::of(&item.kind, &item.name)
    }
}

/// Anything that the shop has.
async fn thing(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    item: &CatalogItem,
    choice: &str,
    new_id: &mut (dyn FnMut() -> String + Send),
) -> DataResult<Trial> {
    let mut order = order(item);
    let mut trial = Trial::default();
    let holders = IN.iter().find(|(kind, _)| *kind == item.kind);
    let holders = holders.map_or("", |(_, holders)| holders);
    let mut holder = None;
    let mut draft = draft.clone();
    if holders.is_empty() {
        trial.how = say!("Gets it");
    } else {
        let Some(found) = held(pool, &draft, &order, holders, new_id).await? else {
            return Err(say!(
                "Nothing was found that {name} fits in",
                name = name(&item.kind, &item.name)
            )
            .into());
        };
        trial.how = say!("Gets it in {name}", name = name(&found.kind, &found.name));
        if !draft.items.iter().any(|i| i.id == found.id) {
            trial.first.push(acquired(found.clone(), None));
            draft.items.push(found.clone());
        }
        holder = Some(found.id);
    }
    let holder_id = holder.as_deref();
    let mut offer = shop::offer(pool, &draft, &order, holder_id, new_id).await?;
    if offer.pick.is_some() || !offer.mounts.is_empty() {
        order.choice = picked(&offer.pick, choice);
        order.mount = offer.mounts.first().cloned().unwrap_or_default();
        offer = shop::offer(pool, &draft, &order, holder_id, new_id).await?;
    }
    trial.choice = order.choice;
    trial.pick = offer.pick;
    trial.notes = offer.notes;
    let mut own = offer.item;
    // With everything that it can do switched on.
    own.wireless = true;
    own.bonded = true;
    own.active = own.active
        || item.kind == "drugs/drugs"
        || item.data.to_string().contains(r#""when":"active""#);
    trial.then.push(acquired(own, holder));
    let also = offer.also.into_iter();
    trial.then.extend(also.map(|item| acquired(item, None)));
    Ok(trial)
}

/// Something that takes it: of the character's own, or else of the game data. Without remarks if
/// there is one.
async fn held(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    order: &Order,
    kind: &str,
    new_id: &mut (dyn FnMut() -> String + Send),
) -> DataResult<Option<OwnedItem>> {
    let mut with = draft.clone();
    let mut all = with.items.clone();
    all.retain(|i| i.kind == kind);
    for one in everything(pool, draft.edition, kind)
        .await?
        .iter()
        .take(HOLDERS)
    {
        match shop::offer(pool, draft, &self::order(one), None, new_id).await {
            Ok(offer) => all.push(offer.item),
            Err(e) if e.is_problem() => {}
            Err(e) => return Err(e),
        }
    }
    let mut second = None;
    for holder in all {
        with.items = vec![holder.clone()];
        match shop::offer(pool, &with, order, Some(&holder.id), new_id).await {
            Ok(offer) if offer.notes.is_empty() => return Ok(Some(holder)),
            Ok(_) => second = second.or(Some(holder)),
            Err(e) if e.is_problem() => {}
            Err(e) => return Err(e),
        }
    }
    Ok(second)
}
