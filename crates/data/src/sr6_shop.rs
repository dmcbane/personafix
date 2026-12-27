//! Buying and changing SR6 gear. What the rules say of an item is in its data's `rules`; both the
//! catalogue's fields and those are described in `docs/parity/sr6-data.md`.

use personafix_core::engine::{
    availability as limits,
    by_hand::bonus_counts,
    sr6_gear::{
        availability,
        data::{Picked, number, rules, rules_of},
        fit,
    },
    sr6_magic::{
        mentors,
        tradition::{MENTOR, SPIRIT, is_magical},
    },
};
use personafix_core::model::said::{self, Said};
use personafix_core::model::{
    character::CharacterDraft,
    edition::Edition,
    items::{Grade, OwnedItem, find, find_mut, move_to},
    magic::power_key,
    skills::Skill,
};
use personafix_core::say;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use personafix_core::engine::sr6_matrix::rigging as autosofts;

use crate::{
    DataError, DataResult,
    alter::{Alteration, Place},
    catalog::{is_offered, unmarked},
    choices::Pick,
    shop::{self, Listing, Offer, Order, text},
    sr6::split_name,
    vehicles::holder_of,
};

const SR6: Edition = Edition::SR6;
/// The highest rating to choose when the book gives none.
const RATINGS: u8 = 12;
const AMMUNITION: &str = "weapons/ammunition";
const AUTOSOFTS: &str = "programs/autosofts";
const POWERS: &str = "powers/powers";
const STANDARD: &str = "Standard";

fn invalid(message: impl Into<String>) -> DataError {
    DataError::Invalid(message.into())
}

fn not_picked(kind: &str, name: &str, choice: &str) -> DataError {
    say!(
        "{name}: '{choice}' can't be picked",
        name = said::name(kind, name),
        choice = said::name("", choice)
    )
    .into()
}

/// Printed headings, and what only comes with something else or goes in it.
fn sold(data: &Value) -> bool {
    let price = ["cost", "costOfFocusMultiplier", "byRating"].map(|f| data.get(f));
    price.iter().any(Option::is_some) && data.get("partOf").is_none() && data["isGroup"] != true
}

/// Everything of one kind that can be bought by itself, or learned.
pub async fn list(pool: &SqlitePool, kind: &str) -> DataResult<Vec<Listing>> {
    let mut out = vec![];
    let learned = is_magical(kind) || ["spells/spells", POWERS].contains(&kind);
    for (listing, data) in shop::catalogue(pool, SR6, kind).await? {
        if learned {
            if data["notInBook"] != true {
                out.push(listing);
            }
            continue;
        }
        let only_in = !rules_of(&data, &listing.name)?.fits.is_empty();
        let ware = kind.starts_with("cyberware") || kind.starts_with("bioware");
        // Without Essence it only goes in another implant.
        if sold(&data) && !only_in && !(ware && data.get("ess").is_none()) {
            out.push(listing);
        }
    }
    Ok(out)
}

fn part(kind: &str, listing: &Listing, data: &Value) -> OwnedItem {
    OwnedItem {
        kind: kind.to_string(),
        catalog_id: listing.id.clone(),
        name: listing.name.clone(),
        data: data.clone(),
        ..Default::default()
    }
}

/// Everything of one kind that can go in this item.
pub async fn list_parts(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    kind: &str,
    holder: &str,
) -> DataResult<Vec<Listing>> {
    let holder = find(&draft.items, holder);
    let holder = holder.ok_or_else(shop::no_holder)?;
    let mut out = vec![];
    for (listing, data) in shop::catalogue(pool, SR6, kind).await? {
        let whole = sold(&data) || (data.get("cost").is_some() && data.get("partOf").is_some());
        if whole && fit::goes_in(&part(kind, &listing, &data), holder)? {
            out.push(listing);
        }
    }
    Ok(out)
}

/// Every augmentation grade, cheapest in Essence last. The table leaves out the usual one.
async fn grades(pool: &SqlitePool) -> DataResult<Vec<Grade>> {
    let mut all = vec![Grade {
        name: STANDARD.to_string(),
        cost: 1.0,
        essence: 1.0,
        avail: 0,
        ..Default::default()
    }];
    for (listing, data) in shop::catalogue(pool, SR6, "cyberware/grades").await? {
        let number = |field: &str| {
            let value = data[field].as_f64();
            value.ok_or_else(|| invalid(format!("grade {} has no {field}", listing.name)))
        };
        all.push(Grade {
            cost: number("costMultiplier")?,
            essence: number("essMultiplier")?,
            avail: number("availabilityModifier")? as i32,
            name: listing.name.clone(),
            ..Default::default()
        });
    }
    all[1..].sort_by(|a, b| b.essence.total_cmp(&a.essence));
    Ok(all)
}

/// Lowest and highest rating. None: it has none.
fn rating_range(item: &OwnedItem) -> DataResult<Option<(u8, u8)>> {
    let bound = |field| {
        let value = number(item, field)?;
        Ok::<_, DataError>(value.map(|v| v.clamp(0.0, 255.0) as u8))
    };
    let least = bound("minrating")?.unwrap_or(1).max(1);
    let most = match bound("rating")? {
        Some(most) => most,
        None if item.data["rated"] == true || item.data.get("ratingIs").is_some() => {
            let known = rules(item)?.highest_rating;
            known.unwrap_or(RATINGS)
        }
        None => return Ok(None),
    };
    Ok((most > 0).then_some((least.min(most), most)))
}

/// The same with what depends on the character's own things.
async fn picks_for(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    wanted: &Picked,
) -> DataResult<(Pick, Vec<(Listing, Value)>)> {
    let (mut pick, entries) = picks(pool, &draft.skills, wanted).await?;
    if wanted.kind == AUTOSOFTS {
        pick.options.clear();
        for (listing, data) in &entries {
            let names = autosofts::names(draft, &listing.name, data)?;
            pick.options.extend(names);
        }
    }
    Ok((pick, entries))
}

/// What the player can pick, and the data of each.
pub(crate) async fn picks(
    pool: &SqlitePool,
    known: &[Skill],
    wanted: &Picked,
) -> DataResult<(Pick, Vec<(Listing, Value)>)> {
    let mut options = wanted.options.clone();
    let mut entries = vec![];
    if !wanted.kind.is_empty() {
        entries = shop::every(pool, SR6, &wanted.kind).await?;
        entries.retain(|(l, _)| wanted.category.is_empty() || l.category == wanted.category);
        // What isn't offered can still be found, for those who have it.
        let (mut offered, other) = entries.into_iter().partition(|(_, d)| is_offered(d));
        if wanted.kind == POWERS {
            offered = Box::pin(each_power(pool, offered)).await?;
        }
        options.extend(
            offered
                .iter()
                .map(|(l, _): &(Listing, Value)| l.name.clone()),
        );
        entries = offered;
        let other: Vec<(Listing, Value)> = other;
        entries.extend(other.into_iter().map(|(l, d)| (l, unmarked(d))));
    }
    if !wanted.skills_of.is_empty() {
        let own = known.iter().map(|s| &s.name);
        let all = crate::sr6::skills(pool).await?;
        let all = all
            .iter()
            .filter(|s| wanted.skills_of.contains(&s.attribute));
        // Those the character has come first.
        let (mut known, other): (Vec<_>, Vec<_>) = all
            .map(|s| s.name.clone())
            .partition(|n| own.clone().any(|o| o == n));
        known.extend(other);
        options.extend(known);
    }
    let open = wanted.open;
    let pick = Pick {
        options,
        open,
        optional: wanted.kind == AMMUNITION,
        parts: Default::default(),
        ..Default::default()
    };
    Ok((pick, entries))
}

/// What was picked. After a colon stands what it is for, such as a weapon.
pub(crate) fn picked<'a>(
    entries: &'a [(Listing, Value)],
    choice: &str,
) -> Option<&'a (Listing, Value)> {
    let name = choice.split(':').next().unwrap_or_default().trim();
    entries
        .iter()
        .find(|(l, _)| l.name == choice || l.name == name)
}

/// Every power once for each thing that it can be for.
async fn each_power(
    pool: &SqlitePool,
    entries: Vec<(Listing, Value)>,
) -> DataResult<Vec<(Listing, Value)>> {
    let mut out = vec![];
    for (listing, data) in entries.into_iter().filter(|e| e.1["notInBook"] != true) {
        let wanted = rules_of(&data, &listing.name)?.pick;
        let Some(wanted) = wanted else {
            let given = json!({"name": listing.name, "data": data});
            out.push((listing, given));
            continue;
        };
        let name = split_name(&listing.name).0;
        for choice in picks(pool, &[], &wanted).await?.0.options {
            let one = Listing {
                name: power_key(&name, &choice),
                ..listing.clone()
            };
            out.push((one, json!({"name": name, "choice": choice, "data": data})));
        }
    }
    Ok(out)
}

/// The name of the formula that can be had for any focus. None: the data has none.
pub async fn focus_formula(pool: &SqlitePool) -> DataResult<Option<String>> {
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT name FROM catalog WHERE edition = 'SR6' AND kind = 'gear/gears'
         AND json_extract(data_json, '$.costOfFocusMultiplier') IS NOT NULL ORDER BY rowid",
    )
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|(name,)| name))
}

/// What the picked entry changes: a type of ammunition, the focus that a formula is for, or a
/// program.
fn merge(item: &mut OwnedItem, picked: &Value) -> DataResult<()> {
    let of = |data: &Value, field: &str| match &data[field] {
        Value::Number(n) => Some(n.to_string()),
        Value::String(text) => Some(text.clone()),
        _ => None,
    };
    if let Some(share) = item.data["costOfFocusMultiplier"].as_f64() {
        let cost = of(picked, "cost").ok_or_else(|| invalid("this focus has no price"))?;
        item.data["cost"] = json!(format!("({cost}) * {share}"));
        for field in ["availability", "legality", "ratingIs"] {
            item.data[field] = picked[field].clone();
        }
    }
    if let Some(times) = picked["costMultiplier"].as_f64() {
        let cost = of(&item.data, "cost").unwrap_or_default();
        item.data["cost"] = json!(format!("({cost}) * {times}"));
        for field in [
            "attackRatingModifier",
            "attackRatingModifiers",
            "availability",
            "legality",
            "damageModifier",
            "damageType",
            "damageElement",
            "effectInProse",
            "play",
            "page",
        ] {
            if let Some(value) = picked.get(field) {
                item.data[field] = value.clone();
            }
        }
    }
    if let Some(does) = picked.get("matrix") {
        item.data["matrix"] = does.clone();
        item.data["page"] = picked["page"].clone();
    }
    if let Some(does) = picked.get("autosoft") {
        item.data["autosoft"] = does.clone();
    }
    Ok(())
}

/// What an item comes with. Two deep is as far as the books go.
async fn included(
    pool: &SqlitePool,
    item: &OwnedItem,
    depth: u8,
    new_id: &mut (dyn FnMut() -> String + Send),
) -> DataResult<Vec<OwnedItem>> {
    let mut out = vec![];
    for one in rules(item)?.includes {
        let (catalog_id, data) = shop::entry(pool, SR6, &one.kind, &one.name).await?;
        let mut child = OwnedItem {
            id: new_id(),
            kind: one.kind,
            catalog_id,
            name: one.name,
            rating: one.rating,
            included: true,
            wireless: true,
            data,
            ..Default::default()
        };
        if depth < 2 {
            child.children = Box::pin(included(pool, &child, depth + 1, new_id)).await?;
        }
        out.push(child);
    }
    Ok(out)
}

/// Fills in the powers that a mentor spirit gives. What can be chosen depends on who has it.
async fn mentor(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    order: &Order,
    item: &mut OwnedItem,
) -> DataResult<Option<Pick>> {
    let rules = mentors::read(&item.data, &item.name)?;
    let mut powers = json!({});
    for (listing, data) in shop::every(pool, SR6, POWERS).await? {
        let data = unmarked(data);
        let name = split_name(&listing.name).0;
        // Those that take a choice are printed with it.
        for printed in [&listing.name, &name] {
            if rules.adept.iter().flatten().any(|g| g.name == *printed) {
                powers[printed] = data.clone();
            }
        }
    }
    item.data["powers"] = powers;
    let ways = mentors::ways(&rules, draft.magic_tradition);
    let options: Vec<String> = ways.into_iter().map(|w| w.label).collect();
    let known = options.contains(&order.choice);
    if !order.choice.is_empty() && !known {
        let (name, choice) = (&item.name, &order.choice);
        return Err(not_picked(&item.kind, name, choice));
    }
    item.choice = order.choice.clone();
    Ok((options != [""]).then(|| Pick {
        options,
        open: false,
        parts: Default::default(),
        ..Default::default()
    }))
}

/// As it would be bought. See [`shop::offer`].
pub async fn offer(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    order: &Order,
    holder_id: Option<&str>,
    new_id: &mut (dyn FnMut() -> String + Send),
) -> DataResult<Offer> {
    let name = &order.name;
    let mut after = draft.clone();
    let mut holder = match holder_id {
        None => None,
        Some(id) => Some(find_mut(&mut after.items, id).ok_or_else(|| {
            DataError::from(say!(
                "the item {name} would go in isn't there any more",
                name = said::name(&order.kind, name)
            ))
        })?),
    };
    let (catalog_id, data) = shop::ordered(pool, SR6, &order.kind, order).await?;
    let mut item = OwnedItem {
        id: new_id(),
        kind: order.kind.clone(),
        catalog_id,
        name: name.clone(),
        quantity: order.quantity,
        // Nearly everything is, until someone switches it off (p. 247).
        wireless: true,
        data,
        ..Default::default()
    };
    let rules = rules_of(&item.data, name)?;

    let mut pick = None;
    if let Some(wanted) = &rules.pick {
        let (options, entries) = picks_for(pool, draft, wanted).await?;
        let known = options.options.contains(&order.choice);
        if !order.choice.is_empty() && !known && !options.open {
            return Err(not_picked(&order.kind, name, &order.choice));
        }
        item.choice = order.choice.clone();
        if let Some((_, data)) = picked(&entries, &order.choice) {
            match wanted.kind.as_str() {
                POWERS => item.data["given"] = json!([data]),
                _ => merge(&mut item, data)?,
            }
        } else if item.data["costOfFocusMultiplier"].is_number() {
            item.data["cost"] = json!(0);
        }
        pick = Some(options);
    }

    if order.kind == MENTOR {
        pick = mentor(pool, draft, order, &mut item).await?;
    }
    if order.kind == SPIRIT {
        // Several optional powers. Whoever adds it checks them.
        item.choice = order.choice.clone();
    }

    let mut allowed = vec![];
    if item.is_ware() {
        let all = grades(pool).await?;
        match holder.as_deref() {
            // The same as what it goes in (p. 282).
            Some(holder) if holder.is_ware() => {}
            _ => {
                allowed = all.iter().map(|g| g.name.clone()).collect();
                let wanted = order.grade.as_deref().unwrap_or(STANDARD);
                let found = all.iter().find(|g| g.name == wanted);
                item.grade = found.or(all.first()).cloned();
            }
        }
    }
    let rating_range = rating_range(&item)?;
    item.rating = rating_range.map_or(0, |(min, max)| order.rating.clamp(min, max).into());

    let price_range = variable(&item)?;
    if let Some(price) = order.price {
        let (min, max) = price_range.ok_or_else(|| shop::fixed_price(&order.kind, name))?;
        item.data["cost"] = json!((price as f64).clamp(min, max));
    }
    let lot = number(&item, "costPer")?.unwrap_or(1.0);
    if lot > 1.0 && item.quantity.is_finite() {
        item.quantity = (item.quantity / lot).ceil().max(1.0) * lot;
    }
    item.children = included(pool, &item, 1, new_id).await?;

    let weapon = holder.as_deref().filter(|h| h.kind == "weapons/weapons");
    let mut mounts = match weapon {
        Some(weapon) => fit::open_mounts(weapon, &item)?,
        None => vec![],
    };
    if !order.mount.is_empty() && !mounts.contains(&order.mount) {
        let mount = &order.mount;
        return Err(shop::no_mount(&item, mount));
    }
    let mount = match order.mount.as_str() {
        "" => mounts.first().cloned().unwrap_or_default(),
        chosen => chosen.to_string(),
    };
    if !mount.is_empty() {
        item.data["mount"] = json!(mount);
    }
    if mounts.len() < 2 {
        mounts.clear();
    }

    match &mut holder {
        Some(holder) => holder.children.push(item.clone()),
        None => after.items.push(item.clone()),
    }
    let holder = holder_id.and_then(|id| find(&draft.items, id));
    let availability = availability::total(&item, holder)?;
    Ok(Offer {
        cost: match order.career {
            // A weapon that was bought whole gives nothing back for being badly made.
            true => added_cost(draft, &after)?.max(0.0),
            false => added_cost(draft, &after)?,
        },
        essence: draft.essence().essence.0 - after.essence().essence.0,
        price_range,
        rating_range,
        grades: allowed,
        pick,
        mounts,
        availability: availability::shown(availability),
        dealers: vec![],
        also: vec![],
        blocked: vec![],
        notes: notes(draft, &after, &item, order.career),
        item,
    })
}

/// Lowest and highest price, if the player chooses it.
fn variable(item: &OwnedItem) -> DataResult<Option<(f64, f64)>> {
    use personafix_core::engine::expr::{Cost, cost};
    let text = text(&item.data, "cost");
    if !text.starts_with("Variable") {
        return Ok(None);
    }
    match cost(text, &[]).map_err(|e| invalid(format!("{}: {e}", item.name)))? {
        Cost::Variable { min, max } => Ok(Some((min, max.unwrap_or(1_000_000.0)))),
        _ => Ok(None),
    }
}

fn added_cost(before: &CharacterDraft, after: &CharacterDraft) -> DataResult<f64> {
    let (old, known) = before.items_price();
    let (new, problems) = after.items_price();
    match problems.into_iter().find(|p| !known.contains(p)) {
        Some(problem) => Err(shop::no_price(&problem)),
        None => Ok(new - old),
    }
}

/// What goes wrong with a change that wasn't wrong before, and what to know of the item.
fn notes(
    before: &CharacterDraft,
    after: &CharacterDraft,
    item: &OwnedItem,
    career: bool,
) -> Vec<Said> {
    let all = |draft: &CharacterDraft| {
        let fit = fit::problems(&draft.items).into_iter();
        let mut all: Vec<Said> = fit.collect();
        if !career {
            all.extend(limits::problems(draft));
        }
        all
    };
    let known = all(before);
    let mut out = all(after);
    out.retain(|p| !known.contains(p));
    let amount = |field: &str| item.data[field].as_f64();
    if let Some(pieces) = amount("costPer") {
        out.push(say!("The price is for {pieces}.", pieces));
    }
    if let Some(metres) = amount("costPerMeters") {
        out.push(say!("The price is for {metres} metres.", metres));
    }
    if item.data.get("costPerMonth").is_some() || item.file() == "lifestyles" {
        out.push(say!(
            "The price is for a month: the quantity is the number of months."
        ));
    }
    let more = text(&item.data, "costExtra");
    if !more.is_empty() {
        out.push(say!(
            "Buy this as well: {more}.",
            more = more.to_lowercase()
        ));
    }
    out
}

/// The item with another rating or grade. See [`crate::alter::alter`].
pub async fn alter(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    id: &str,
    rating: Option<u8>,
    grade: Option<&str>,
    career: bool,
) -> DataResult<Alteration> {
    let gone = shop::gone;
    let item = find(&draft.items, id).ok_or_else(gone)?;
    let holder = holder_of(&draft.items, id);
    let rating_range = match item.included {
        true => None,
        false => rating_range(item)?,
    };
    let within = holder.is_some_and(OwnedItem::is_ware);
    let all = match item.is_ware() && !item.included && !within {
        true => grades(pool).await?,
        false => vec![],
    };

    let mut after = draft.clone();
    let changed = find_mut(&mut after.items, id).ok_or_else(gone)?;
    if let Some(rating) = rating {
        let range = rating_range;
        let range = range.ok_or_else(|| {
            DataError::from(say!(
                "{name} has no rating",
                name = said::name(&item.kind, &item.name)
            ))
        })?;
        changed.rating = rating.clamp(range.0, range.1).into();
    }
    if let Some(grade) = grade {
        let found = all.iter().find(|g| g.name == grade);
        let found = found.ok_or_else(|| shop::no_grade(item, grade))?;
        changed.grade = Some(found.clone());
    }
    let (rating, new_grade) = (changed.rating, changed.grade.clone());
    let essence = draft.essence().essence.0 - after.essence().essence.0;
    // What changed the price of its holder is how that was made.
    let own = rules(item)?;
    let made_so = own.holder_price.is_some() || own.whole_price.is_some();
    let movable = !item.included && !item.is_ware() && item.kind != "vehicles/mods" && !made_so;
    let loose = movable && item.kind != "armor/mods";
    let mut notes = notes(draft, &after, item, career);
    notes.retain(|n| !n.starts_with("The price is") && !n.starts_with("Buy this"));
    Ok(Alteration {
        rating_range,
        grades: all.into_iter().map(|g| g.name).collect(),
        pick: match rules(item)?.pick {
            // It is another thing to buy.
            Some(p) if !item.included && p.kind.is_empty() => {
                Some(picks_for(pool, draft, &p).await?.0)
            }
            _ => None,
        },
        places: match movable {
            true => places(draft, item)?,
            false => vec![],
        },
        comes_out: loose && holder.is_some(),
        can_store: loose && holder.is_none() && item.file() != "lifestyles",
        bonus_counts: bonus_counts(&draft.as_base(), id),
        rating,
        grade: new_grade,
        cost: added_cost(draft, &after)?.max(0.0),
        essence: if career { essence.max(0) } else { essence },
        notes,
        modernized: None,
    })
}

/// Other things it can go in.
fn places(draft: &CharacterDraft, item: &OwnedItem) -> DataResult<Vec<Place>> {
    fn all<'a>(items: &'a [OwnedItem], out: &mut Vec<&'a OwnedItem>) {
        for item in items {
            out.push(item);
            all(&item.children, out);
        }
    }
    let now = holder_of(&draft.items, &item.id).map(|h| h.id.as_str());
    let known = fit::problems(&draft.items);
    let mut holders = vec![];
    all(&draft.items, &mut holders);
    let mut out = vec![];
    for holder in holders {
        if Some(holder.id.as_str()) == now || !fit::goes_in(item, holder)? {
            continue;
        }
        let mut after = draft.items.clone();
        let there = move_to(&mut after, &item.id, &Some(holder.id.clone())).is_ok();
        if there && fit::problems(&after).iter().all(|p| known.contains(p)) {
            out.push(Place {
                id: holder.id.clone(),
                name: holder.label(),
            });
        }
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::shop::tests::{add, ask, human, order};
    use personafix_core::model::attributes::Metatype;

    /// A catalogue of invented things.
    pub(crate) async fn shop(entries: &[(&str, Value)]) -> SqlitePool {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        crate::MIGRATOR.run(&pool).await.unwrap();
        for (kind, data) in entries {
            let text = |field: &str| data[field].as_str().unwrap_or_default().to_string();
            sqlx::query(
                "INSERT INTO catalog (edition, kind, id, name, category, source, page, data_json) \
                 VALUES ('SR6', ?, ?, ?, ?, '', '', ?)",
            )
            .bind(kind)
            .bind(format!("{kind}-{}", text("name")))
            .bind(text("name"))
            .bind(text("category"))
            .bind(data.to_string())
            .execute(&pool)
            .await
            .unwrap();
        }
        pool
    }

    pub(crate) fn runner() -> CharacterDraft {
        human(SR6)
    }

    /// The types of ammunition are extras (SR6 p. 262). Nobody has to take one.
    #[tokio::test]
    async fn plain_rounds_need_no_choice() {
        let pool = shop(&[
            (
                "weapons/ammunition",
                json!({"name": "Sticky", "costMultiplier": 2}),
            ),
            (
                "weapons/ammunitionprices",
                json!({"name": "Peas", "cost": 10, "costPer": 10,
                    "rules": {"pick": {"kind": "weapons/ammunition"}}}),
            ),
            (
                "gear/gears",
                json!({"name": "Jar", "cost": 1, "rules": {"pick": {"options": ["Red"]}}}),
            ),
        ])
        .await;
        let mut n = 0;
        let mut id = || {
            n += 1;
            format!("new-{n}")
        };
        let peas = Order::of("weapons/ammunitionprices", "Peas");
        let peas = offer(&pool, &runner(), &peas, None, &mut id).await.unwrap();
        assert!(peas.pick.unwrap().optional);
        assert_eq!(peas.cost, 10.0);
        let jar = Order::of("gear/gears", "Jar");
        let jar = offer(&pool, &runner(), &jar, None, &mut id).await.unwrap();
        assert!(!jar.pick.unwrap().optional);
    }

    #[tokio::test]
    async fn an_offer_has_price_rating_and_legality() {
        let pool = shop(&[
            (
                "gear/gears",
                json!({"name": "Kettle", "minrating": "2", "rating": "5",
                    "cost": "Rating * 30", "availability": 3, "legality": "licence"}),
            ),
            (
                "gear/gears",
                json!({"name": "Pots", "isGroup": true, "cost": 1}),
            ),
            (
                "gear/gears",
                json!({"name": "Jar", "cost": 2, "rated": true}),
            ),
            (
                "gear/gears",
                json!({"name": "Lid", "cost": 2, "rules": {"fits": ["x-Jar"]}}),
            ),
            (
                "armor/armors",
                json!({"name": "Apron", "cost": "Variable(5-50)"}),
            ),
        ])
        .await;
        let mut kettle = order("gear/gears", "Kettle", 9);
        kettle.quantity = 2.0;
        let offer = ask(&pool, &runner(), &kettle, None).await.unwrap();
        assert_eq!(offer.rating_range, Some((2, 5)));
        assert_eq!((offer.item.rating, offer.cost), (5, 300.0));
        assert_eq!(offer.availability, "3L");
        assert!(offer.grades.is_empty() && offer.pick.is_none());
        let jar = order("gear/gears", "Jar", 1);
        let jar = ask(&pool, &runner(), &jar, None).await.unwrap();
        assert_eq!(jar.rating_range, Some((1, RATINGS)));
        let mut apron = order("armor/armors", "Apron", 0);
        apron.price = Some(500);
        let mut draft = runner();
        draft.metatype = Metatype::Dwarf;
        let offer = ask(&pool, &draft, &apron, None).await.unwrap();
        assert_eq!(offer.price_range, Some((5.0, 50.0)));
        assert!((offer.cost - 55.0).abs() < 1e-6);
        let names = list(&pool, "gear/gears").await.unwrap();
        let names: Vec<_> = names.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["Jar", "Kettle"]);
    }

    #[tokio::test]
    async fn a_price_can_depend_on_the_rating() {
        let bang = json!({"name": "Bang", "rating": "9", "minrating": "1", "byRating": [
            {"minRating": 1, "maxRating": 4, "cost": "Rating * 3", "availability": 1},
            {"minRating": 5, "maxRating": 9, "cost": "Rating * 7", "availability": 2},
        ]});
        let pool = shop(&[("gear/gears", bang)]).await;
        assert_eq!(list(&pool, "gear/gears").await.unwrap().len(), 1);
        let bang = order("gear/gears", "Bang", 6);
        let offer = ask(&pool, &runner(), &bang, None).await.unwrap();
        assert_eq!((offer.cost, offer.availability.as_str()), (42.0, "2"));
    }

    #[tokio::test]
    async fn a_program_brings_what_it_does() {
        let pool = shop(&[
            (
                "gear/gears",
                json!({"name": "Disk", "cost": 9, "page": "1",
                    "rules": {"pick": {"kind": "programs/programs"}}}),
            ),
            (
                "programs/programs",
                json!({"name": "Hum", "page": "44", "matrix": {"noise": 1}}),
            ),
        ])
        .await;
        let mut disk = order("gear/gears", "Disk", 0);
        disk.choice = "Hum".to_string();
        let item = ask(&pool, &runner(), &disk, None).await.unwrap().item;
        assert_eq!(item.data["matrix"]["noise"], 1);
        assert_eq!(item.data["page"], "44");
    }

    #[tokio::test]
    async fn an_autosoft_is_for_one_drone_or_weapon() {
        let pick = json!({"pick": {"kind": "programs/autosofts", "open": true}});
        let soft = json!({"attribute": "sensor", "test": "Shoot", "specific": "weapon"});
        let pool = shop(&[
            (
                "gear/gears",
                json!({"name": "Skill", "cost": 5, "rating": 3, "rules": pick}),
            ),
            (
                "programs/autosofts",
                json!({"name": "Aim", "autosoft": soft}),
            ),
        ])
        .await;
        let order = |choice: &str| -> Order {
            let order = json!({"kind": "gear/gears", "name": "Skill", "choice": choice});
            serde_json::from_value(order).unwrap()
        };
        let mut id = || "id".to_string();
        let one = order("Aim: Teapot");
        let bought = offer(&pool, &runner(), &one, None, &mut id).await.unwrap();
        assert_eq!(bought.item.data["autosoft"]["test"], "Shoot");
        assert_eq!(bought.item.choice, "Aim: Teapot");
        let odd = offer(&pool, &runner(), &order("Aiming"), None, &mut id).await;
        assert!(odd.unwrap().item.data.get("autosoft").is_none());
    }

    #[tokio::test]
    async fn parts_need_a_holder_that_takes_them() {
        let pool = shop(&[
            (
                "armor/armors",
                json!({"name": "Coat", "cost": 100, "capacity": "3",
                    "rules": {"holds": ["Buttons"]}}),
            ),
            (
                "gear/gears",
                json!({"name": "Horn button", "category": "Buttons", "cost": 7,
                    "capacity": "[2]"}),
            ),
            ("gear/gears", json!({"name": "Brick", "cost": 1})),
        ])
        .await;
        let mut draft = runner();
        let coat = add(&pool, &mut draft, &order("armor/armors", "Coat", 0), None).await;
        let parts = list_parts(&pool, &draft, "gear/gears", &coat)
            .await
            .unwrap();
        assert_eq!(parts.len(), 1);
        let button = order("gear/gears", "Horn button", 0);
        let first = ask(&pool, &draft, &button, Some(&coat)).await.unwrap();
        assert_eq!((first.cost, first.notes.len()), (7.0, 0));
        add(&pool, &mut draft, &button, Some(&coat)).await;
        let second = ask(&pool, &draft, &button, Some(&coat)).await.unwrap();
        assert!(second.notes[0].contains("capacity"));
        let brick = order("gear/gears", "Brick", 0);
        let brick = ask(&pool, &draft, &brick, Some(&coat)).await.unwrap();
        assert!(brick.notes[0].contains("doesn't go in"));

        // It can come out, and go back.
        let id = draft.items[0].children[0].id.clone();
        let change = alter(&pool, &draft, &id, None, None, false).await.unwrap();
        assert!(change.comes_out && !change.can_store && change.places.is_empty());
        move_to(&mut draft.items, &id, &None).unwrap();
        let change = alter(&pool, &draft, &id, None, None, false).await.unwrap();
        assert_eq!(change.places[0].id, coat);
        assert!(change.can_store && !change.comes_out);
    }

    #[tokio::test]
    async fn parts_of_an_implant_share_its_grade() {
        let ware = "cyberware/cyberwares";
        let pool = shop(&[
            (
                ware,
                json!({"name": "Tail", "cost": 1000, "ess": 1, "capacity": "4", "availability": 2,
                    "rules": {"holds": ["Tail parts"],
                        "includes": [{"kind": ware, "name": "Tip"}]}}),
            ),
            (ware, json!({"name": "Tip", "cost": 900, "ess": 1})),
            (
                ware,
                json!({"name": "Bell", "category": "Tail parts", "cost": 100, "ess": 1,
                    "capacity": "[1]"}),
            ),
            (
                "cyberware/grades",
                json!({"name": "Shiny", "essMultiplier": 0.5, "costMultiplier": 4.0,
                    "availabilityModifier": 3}),
            ),
        ])
        .await;
        let mut draft = runner();
        let mut tail = order(ware, "Tail", 0);
        tail.grade = Some("Shiny".to_string());
        let offer = ask(&pool, &draft, &tail, None).await.unwrap();
        assert_eq!(offer.grades, [STANDARD, "Shiny"]);
        assert_eq!((offer.cost, offer.essence), (4000.0, 50));
        assert_eq!(offer.availability, "5");
        assert_eq!(offer.item.children[0].name, "Tip");
        let tail = add(&pool, &mut draft, &tail, None).await;
        let bell = order(ware, "Bell", 0);
        let offer = ask(&pool, &draft, &bell, Some(&tail)).await.unwrap();
        assert_eq!((offer.cost, offer.essence), (400.0, 0));
        assert!(offer.grades.is_empty() && offer.notes.is_empty());
        add(&pool, &mut draft, &bell, Some(&tail)).await;
        let plain = alter(&pool, &draft, &tail, None, Some(STANDARD), false);
        let plain = plain.await.unwrap();
        assert_eq!((plain.essence, plain.cost), (50, 0.0));
        assert!(plain.notes.is_empty(), "{:?}", plain.notes);
        assert!(
            alter(&pool, &draft, &tail, None, Some("Rusty"), false)
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn ammunition_comes_in_lots_and_types() {
        let class = "weapons/ammunitionprices";
        let pool = shop(&[
            (
                class,
                json!({"name": "Peas", "cost": 6, "costPer": 10,
                    "rules": {"pick": {"kind": "weapons/ammunition"}}}),
            ),
            (
                "weapons/ammunition",
                json!({"name": "Dried", "costMultiplier": 1.5, "damageModifier": 2,
                    "availability": 9, "attackRatingModifiers": [-7, 0, 0, 7, 7]}),
            ),
        ])
        .await;
        let mut peas = order(class, "Peas", 0);
        peas.quantity = 21.0;
        let offer = ask(&pool, &runner(), &peas, None).await.unwrap();
        assert_eq!((offer.item.quantity, offer.cost), (30.0, 18.0));
        assert_eq!(offer.pick.unwrap().options, ["Dried"]);
        peas.choice = "Dried".to_string();
        let offer = ask(&pool, &runner(), &peas, None).await.unwrap();
        assert_eq!(
            (offer.cost, &offer.item.data["damageModifier"]),
            (27.0, &json!(2))
        );
        assert_eq!(offer.item.data["availability"], 9);
        assert_eq!(offer.item.data["attackRatingModifiers"][3], 7);
        peas.choice = "Wet".to_string();
        assert!(ask(&pool, &runner(), &peas, None).await.is_err());
    }

    #[tokio::test]
    async fn a_formula_costs_a_share_of_its_focus() {
        let pool = shop(&[
            (
                "gear/gears",
                json!({"name": "Recipe", "costOfFocusMultiplier": 0.5,
                    "rules": {"pick": {"kind": "gear/gears", "category": "Charms"}}}),
            ),
            (
                "gear/gears",
                json!({"name": "Rabbit foot", "category": "Charms", "cost": "Rating * 70",
                    "ratingIs": "force", "availability": "Rating"}),
            ),
        ])
        .await;
        let mut recipe = order("gear/gears", "Recipe", 4);
        // The list to choose from comes first.
        let open = ask(&pool, &runner(), &recipe, None).await.unwrap();
        assert_eq!((open.cost, open.pick.unwrap().options.len()), (0.0, 1));
        recipe.choice = "Rabbit foot".to_string();
        let offer = ask(&pool, &runner(), &recipe, None).await.unwrap();
        assert_eq!((offer.cost, offer.availability.as_str()), (140.0, "4"));
        assert_eq!(
            focus_formula(&pool).await.unwrap(),
            Some("Recipe".to_string())
        );
    }

    #[tokio::test]
    async fn a_lining_costs_a_share_of_the_coat_with_all_in_it() {
        let lining = json!({"name": "Lining", "cost": "0", "category": "Bits",
            "rules": {"wholePrice": 1.1, "wornOn": "head"}});
        let pool = shop(&[
            (
                "armor/armors",
                json!({"name": "Coat", "cost": 300, "rules": {"holds": ["Bits"]}}),
            ),
            ("armor/armors", lining),
            ("armor/mods", json!({"name": "Patch", "cost": 100})),
        ])
        .await;
        let mut draft = runner();
        let coat = order("armor/armors", "Coat", 0);
        let coat = add(&pool, &mut draft, &coat, None).await;
        let patch = order("armor/mods", "Patch", 0);
        add(&pool, &mut draft, &patch, Some(&coat)).await;
        let offer = |draft: CharacterDraft, name: &'static str, kind: &'static str| {
            let (pool, coat) = (pool.clone(), coat.clone());
            async move { ask(&pool, &draft, &order(kind, name, 0), Some(&coat)).await }
        };
        let cost = offer(draft.clone(), "Lining", "armor/armors").await;
        assert_eq!(cost.unwrap().cost.round(), 40.0);
        let lining = order("armor/armors", "Lining", 0);
        let lining = add(&pool, &mut draft, &lining, Some(&coat)).await;
        // What is added later costs its share too, and the lining can't be moved.
        let cost = offer(draft.clone(), "Patch", "armor/mods").await;
        assert_eq!(cost.unwrap().cost.round(), 110.0);
        let choices = alter(&pool, &draft, &lining, None, None, false).await;
        assert!(!choices.unwrap().comes_out);
    }

    #[tokio::test]
    async fn a_weapon_takes_modifications_while_it_has_slots() {
        let pool = shop(&[
            (
                "weapons/weapons",
                json!({"name": "Hose", "cost": 100, "category": "Garden", "rules": {"modSlots": 2}}),
            ),
            (
                "weapons/mods",
                json!({"name": "Nozzle", "cost": 20, "rules": {"fits": ["Garden"]}}),
            ),
            (
                "weapons/mods",
                json!({"name": "Pump", "cost": 30, "rules": {"fits": ["Garden"], "slots": 2}}),
            ),
            (
                "weapons/mods",
                json!({"name": "Bristles", "cost": 5, "rules": {"fits": ["Brooms"]}}),
            ),
        ])
        .await;
        let mut draft = runner();
        let hose = order("weapons/weapons", "Hose", 0);
        let hose = add(&pool, &mut draft, &hose, None).await;
        let names = async |draft: &CharacterDraft| {
            let parts = list_parts(&pool, draft, "weapons/mods", &hose).await;
            let parts = parts.unwrap().into_iter();
            parts.map(|p| p.name).collect::<Vec<_>>()
        };
        assert_eq!(names(&draft).await, ["Nozzle", "Pump"]);
        let nozzle = order("weapons/mods", "Nozzle", 0);
        add(&pool, &mut draft, &nozzle, Some(&hose)).await;
        // One slot is left, and the pump takes two.
        let pump = order("weapons/mods", "Pump", 0);
        let offer = ask(&pool, &draft, &pump, Some(&hose)).await.unwrap();
        assert!(offer.notes[0].contains("has room for 2 modifications, not 3"));
    }

    #[tokio::test]
    async fn a_weapon_made_cheaper_gives_no_money_back_in_play() {
        let rules = json!({"fits": ["Garden"], "slots": 0, "holderPrice": 0.5});
        let pool = shop(&[
            (
                "weapons/weapons",
                json!({"name": "Hose", "cost": 100, "category": "Garden", "rules": {}}),
            ),
            (
                "weapons/mods",
                json!({"name": "Patched", "cost": 0, "rules": rules}),
            ),
        ])
        .await;
        let mut draft = runner();
        let hose = order("weapons/weapons", "Hose", 0);
        let hose = add(&pool, &mut draft, &hose, None).await;
        let mut patched = order("weapons/mods", "Patched", 0);
        let offer = ask(&pool, &draft, &patched, Some(&hose)).await.unwrap();
        assert_eq!(offer.cost, -50.0);
        patched.career = true;
        let offer = ask(&pool, &draft, &patched, Some(&hose)).await.unwrap();
        assert_eq!(offer.cost, 0.0);
        patched.career = false;
        let id = add(&pool, &mut draft, &patched, Some(&hose)).await;
        let change = alter(&pool, &draft, &id, None, None, true).await.unwrap();
        assert!(!change.comes_out);
    }

    #[tokio::test]
    async fn an_accessory_takes_a_free_place() {
        let pool = shop(&[
            (
                "weapons/weapons",
                json!({"name": "Pipe", "cost": 5, "rules": {"mounts": ["Left", "Right"]}}),
            ),
            (
                "weapons/accessories",
                json!({"name": "Lamp", "cost": 5, "mounts": ["Left", "Right"]}),
            ),
        ])
        .await;
        let mut draft = runner();
        let pipe = add(
            &pool,
            &mut draft,
            &order("weapons/weapons", "Pipe", 0),
            None,
        )
        .await;
        let mut lamp = order("weapons/accessories", "Lamp", 0);
        let offer = ask(&pool, &draft, &lamp, Some(&pipe)).await.unwrap();
        assert_eq!(offer.mounts, ["Left", "Right"]);
        assert_eq!(offer.item.data["mount"], "Left");
        lamp.mount = "Right".to_string();
        add(&pool, &mut draft, &lamp, Some(&pipe)).await;
        draft.items[0].children[0].id = "first".to_string();
        assert!(ask(&pool, &draft, &lamp, Some(&pipe)).await.is_err());
        lamp.mount = String::new();
        add(&pool, &mut draft, &lamp, Some(&pipe)).await;
        draft.items[0].children[1].id = "second".to_string();
        let third = ask(&pool, &draft, &lamp, Some(&pipe)).await.unwrap();
        assert!(third.notes[0].contains("no place"));
    }

    #[tokio::test]
    #[ignore = "needs game_data.db and the user's own SR6 book"]
    async fn everything_in_the_shop_can_be_bought_and_changed() {
        let game = crate::shop::tests::game().await;
        let kinds = [
            "weapons/weapons",
            "weapons/ammunitionprices",
            "armor/armors",
            "gear/gears",
            "vehicles/vehicles",
            "lifestyles/lifestyles",
            "drugs/drugs",
            "cyberware/cyberwares",
            "bioware/biowares",
        ];
        let mut wrong = vec![];
        for kind in kinds {
            let all = list(&game, kind).await.unwrap();
            assert!(!all.is_empty(), "{kind}");
            for listing in all {
                let mut wanted = Order {
                    id: listing.id.clone(),
                    ..order(kind, &listing.name, 200)
                };
                let mut offer = ask(&game, &runner(), &wanted, None).await;
                if offer.is_err() {
                    // A formula has no price before its focus is chosen.
                    let (data_id, data) = shop::ordered(&game, SR6, kind, &wanted).await.unwrap();
                    let pick = rules_of(&data, &data_id).unwrap().pick;
                    if let Some(pick) = pick {
                        let (pick, _) = picks(&game, &runner().skills, &pick).await.unwrap();
                        wanted.choice = pick.options.first().cloned().unwrap_or_default();
                        offer = ask(&game, &runner(), &wanted, None).await;
                    }
                }
                let offer = match offer {
                    Ok(offer) => offer,
                    Err(e) => {
                        wrong.push(format!("{kind} {}: {e}", listing.name));
                        continue;
                    }
                };
                let mut draft = runner();
                let id = offer.item.id.clone();
                draft.items = vec![offer.item];
                for problem in fit::problems(&draft.items) {
                    wrong.push(format!("{kind} {}: {problem}", listing.name));
                }
                if let Err(e) = alter(&game, &draft, &id, None, None, false).await {
                    wrong.push(format!("{kind} {}, changing it: {e}", listing.name));
                }
            }
        }
        assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
    }
}
