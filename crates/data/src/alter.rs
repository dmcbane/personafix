//! Changing something already owned: its rating, its grade, and what it is kept in.

use personafix_core::engine::{availability, by_hand::bonus_counts, fit, market};
use personafix_core::model::{
    character::CharacterDraft,
    edition::Edition,
    items::{Grade, OwnedItem, find, find_mut, move_to},
};
use serde::Serialize;
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult,
    choices::{Pick, options},
    drugs::is_dose,
    house_shop,
    shop::{self, Order},
    sr6_shop,
    vehicles::{goes_in, holder_of, vehicle_of},
};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Place {
    pub id: String,
    pub name: String,
}

/// What can be done with an item, and what doing it takes.
#[derive(Debug, Clone, Serialize)]
pub struct Alteration {
    /// None: it has no rating to change.
    pub rating_range: Option<(u8, u8)>,
    /// Empty if it has none to change.
    pub grades: Vec<String>,
    /// What it is for can be chosen, such as the side of an arm.
    pub pick: Option<Pick>,
    /// Other things it can go in.
    pub places: Vec<Place>,
    /// It can be taken out of what it is in.
    pub comes_out: bool,
    /// It can be left somewhere.
    pub can_store: bool,
    /// A bonus written on it does something for the character.
    pub bonus_counts: bool,
    /// As it would become.
    pub rating: i32,
    pub grade: Option<Grade>,
    /// What that costs. Nothing comes back for making it worse.
    pub cost: f64,
    /// Hundredths that it takes of the character's Essence.
    pub essence: i32,
    pub notes: Vec<String>,
    /// SR4: what takes the place of a flaw of an old vehicle, and the price of the vehicle.
    pub modernized: Option<(OwnedItem, f64)>,
}

/// Kinds that can hold something of this kind.
fn holders(kind: &str) -> &'static [&'static str] {
    match kind {
        "gear/gears" => &[
            "gear/gears",
            "armor/armors",
            "cyberware/cyberwares",
            "weapons/accessories",
            "vehicles/vehicles",
        ],
        "armor/mods" => &["armor/armors"],
        "weapons/accessories" | "weapons/mods" => &["weapons/weapons"],
        "weapons/weapons" => &["vehicles/mods", "vehicles/weaponmounts"],
        "vehicles/mods" | "vehicles/weaponmounts" => &["vehicles/vehicles"],
        "cyberware/cyberwares" => &["cyberware/cyberwares"],
        _ => &[],
    }
}

fn everything<'a>(items: &'a [OwnedItem], out: &mut Vec<&'a OwnedItem>) {
    for item in items {
        out.push(item);
        everything(&item.children, out);
    }
}

/// Holds things of its own accord. Gear without these takes anything, which isn't worth listing.
fn has_room(holder: &OwnedItem) -> bool {
    holder.kind != "gear/gears"
        || !holder.data["addoncategory"].is_null()
        || !matches!(holder.field("capacity"), "" | "0")
}

fn places(draft: &CharacterDraft, item: &OwnedItem) -> Vec<Place> {
    let edition = draft.edition;
    let now = holder_of(&draft.items, &item.id).map(|h| h.id.as_str());
    let full = fit::problems(&draft.items, draft.rules());
    let mut all = vec![];
    everything(&draft.items, &mut all);
    let suits = |holder: &&&OwnedItem| {
        let vehicle = vehicle_of(&draft.items, &holder.id);
        let mut after = draft.items.clone();
        holders(&item.kind).contains(&holder.kind.as_str())
            && Some(holder.id.as_str()) != now
            && has_room(holder)
            && goes_in(&item.kind, &item.data, holder, vehicle, edition)
            && move_to(&mut after, &item.id, &Some(holder.id.clone())).is_ok()
            && fit::problems(&after, draft.rules())
                .iter()
                .all(|p| full.contains(p))
    };
    let place = |holder: &&OwnedItem| Place {
        id: holder.id.clone(),
        name: holder.label(),
    };
    all.iter().filter(suits).map(place).collect()
}

/// The item with another rating or grade; without either, only what is possible.
pub async fn alter(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    id: &str,
    rating: Option<u8>,
    grade: Option<&str>,
    career: bool,
) -> DataResult<Alteration> {
    if draft.edition == Edition::SR6 {
        return sr6_shop::alter(pool, draft, id, rating, grade, career).await;
    }
    let gone = || DataError::Invalid("the item isn't there any more".to_string());
    let edition = draft.edition;
    let item = find(&draft.items, id).ok_or_else(gone)?;
    let holder = holder_of(&draft.items, id);

    let own = u8::try_from(item.rating).unwrap_or(0);
    let order = Order::of(&item.kind, &item.name);
    let rating_range = match own > 0 && !item.included && !is_dose(item) {
        true => shop::rating_range(&item.data, &order, holder, draft, Some(id))?,
        false => None,
    };
    // In SR5 parts have the grade of what they are in.
    let graded = item.grade.is_some() && !item.included;
    let graded = graded && (holder.is_none() || edition == Edition::SR4);
    let all = match graded {
        true => shop::grades(pool, edition).await?,
        false => Default::default(),
    };
    let mut names: Vec<_> = (all.iter())
        .filter(|((file, _), _)| file == item.file())
        .collect();
    names.sort_by(|a, b| a.1.cost.total_cmp(&b.1.cost));
    let names: Vec<String> = names.into_iter().map(|((_, n), _)| n.clone()).collect();
    let grades = market::grades(draft, item.file(), &item.data, &names);

    let mut after = draft.clone();
    let changed = find_mut(&mut after.items, id).ok_or_else(gone)?;
    if let Some(rating) = rating {
        let (min, max) = rating_range
            .ok_or_else(|| DataError::Invalid(format!("{} has no rating to change", item.name)))?;
        changed.rating = rating.clamp(min, max).into();
    }
    if let Some(grade) = grade {
        if !grades.iter().any(|g| g == grade) {
            return Err(DataError::Invalid(format!(
                "{} can't be of the grade {grade}",
                item.name
            )));
        }
        let key = (item.file().to_string(), grade.to_string());
        let grade = all.get(&key).cloned();
        // What came with it is of the same make.
        for part in changed.children.iter_mut().filter(|c| c.included) {
            if part.grade.is_some() {
                part.grade = grade.clone();
            }
        }
        changed.grade = grade;
    }
    let (rating, grade) = (changed.rating, changed.grade.clone());

    let (before, known) = draft.items_price();
    let (cost, problems) = after.items_price();
    if let Some(problem) = problems.into_iter().find(|p| !known.contains(p)) {
        return Err(DataError::Invalid(format!("no price for {problem}")));
    }
    let mut notes = fit::problems(&after.items, after.rules());
    let full = fit::problems(&draft.items, draft.rules());
    notes.retain(|p| !full.contains(p));
    if !career {
        let known = availability::problems(draft);
        let new = availability::problems(&after).into_iter();
        notes.extend(new.filter(|p| !known.contains(p)));
    }
    let essence = draft.essence().essence.0 - after.essence().essence.0;
    let loose = !item.is_ware() || !item.field("mountsto").is_empty();
    let movable = loose && !item.included;
    // Some accessories have a price only as part of their weapon.
    let priced = !item.field("cost").contains("Weapon Cost");
    let own_thing = priced
        && !matches!(
            item.kind.as_str(),
            "armor/mods"
                | "weapons/mods"
                | "vehicles/mods"
                | "vehicles/weaponmounts"
                | "vehicles/weaponmountmods"
        );
    Ok(Alteration {
        rating_range,
        grades,
        pick: match item.kind.as_str() {
            // A mount's parts are chosen elsewhere.
            "vehicles/weaponmounts" => None,
            _ => {
                let mut pick = options(pool, edition, &item.data).await?;
                if let Some(pick) = &mut pick
                    && let Some(all) = house_shop::licences(pool, draft, &item.data).await?
                {
                    pick.options = all;
                }
                pick
            }
        },
        places: match movable || (item.is_ware() && holder.is_some() && !item.included) {
            true => places(draft, item),
            false => vec![],
        },
        comes_out: movable && own_thing && holder.is_some(),
        can_store: movable && own_thing && holder.is_none() && item.file() != "lifestyles",
        bonus_counts: bonus_counts(&draft.as_base(), id),
        rating,
        grade,
        cost: (cost - before).max(0.0),
        // In play, Essence that was lost doesn't come back.
        essence: if career { essence.max(0) } else { essence },
        notes: notes.into_iter().map(String::from).collect(),
        modernized: house_shop::modernized(pool, draft, id).await?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shop::tests::{add, game, human, order};

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn implants_and_mods_can_be_improved() {
        let (pool, mut draft) = (game().await, human(Edition::SR5));
        let mut wires = order("cyberware/cyberwares", "Wired Reflexes", 1);
        wires.grade = Some("Standard".to_string());
        let wires = add(&pool, &mut draft, &wires, None).await;
        let ask = |rating, grade| alter(&pool, &draft, &wires, rating, grade, true);
        let now = ask(None, None).await.unwrap();
        assert_eq!(
            (now.rating_range, now.cost, now.essence),
            (Some((1, 3)), 0.0, 0)
        );
        assert!(now.grades.contains(&"Alphaware".to_string()));
        assert!(!now.can_store && !now.comes_out);
        // Rating 1 is 39,000¥ and 2 Essence; rating 2 is 149,000¥ and 3.
        let better = ask(Some(2), None).await.unwrap();
        assert_eq!(
            (better.rating, better.cost, better.essence),
            (2, 110_000.0, 100)
        );
        // Alphaware: a fifth more to pay, a fifth less Essence.
        let alpha = ask(None, Some("Alphaware")).await.unwrap();
        assert_eq!((alpha.cost.round(), alpha.essence), (7_800.0, 0));
        let new = alter(&pool, &draft, &wires, None, Some("Alphaware"), false);
        assert_eq!(new.await.unwrap().essence, -40);
        assert!(ask(None, Some("Cardboard")).await.is_err());

        let van = order("vehicles/vehicles", "GMC Bulldog Step-Van (Van)", 0);
        let van = add(&pool, &mut draft, &van, None).await;
        let armor = order("vehicles/mods", "Armor (Standard)", 1);
        let armor = add(&pool, &mut draft, &armor, Some(&van)).await;
        let one = alter(&pool, &draft, &armor, None, None, true)
            .await
            .unwrap();
        let more = alter(&pool, &draft, &armor, Some(3), None, true)
            .await
            .unwrap();
        assert!(one.rating_range.is_some());
        assert_eq!(more.cost, 1_000.0); // 500¥ a point

        // Its own change to the drone doesn't count for what it can be.
        let drone = order("vehicles/vehicles", "MCT-Nissan Roto-drone (Medium)", 0);
        let drone = add(&pool, &mut draft, &drone, None).await;
        let handling = order("vehicles/mods", "Handling (Drone)", 5);
        let new = crate::shop::tests::ask(&pool, &draft, &handling, Some(&drone)).await;
        let range = new.unwrap().rating_range;
        let handling = add(&pool, &mut draft, &handling, Some(&drone)).await;
        let now = alter(&pool, &draft, &handling, None, None, true)
            .await
            .unwrap();
        assert_eq!(now.rating_range, range);
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn things_move_to_where_they_fit() {
        let (pool, mut draft) = (game().await, human(Edition::SR5));
        let gun = order("weapons/weapons", "Ares Predator V", 0);
        let gun = add(&pool, &mut draft, &gun, None).await;
        let other = order("weapons/weapons", "Colt America L36", 0);
        let other = add(&pool, &mut draft, &other, None).await;
        let sight = order("weapons/accessories", "Laser Sight", 0);
        let sight = add(&pool, &mut draft, &sight, Some(&gun)).await;
        let can = alter(&pool, &draft, &sight, None, None, true)
            .await
            .unwrap();
        assert!(can.comes_out);
        assert!(can.places.iter().all(|p| p.id != gun));
        let mut loose = draft.clone();
        move_to(&mut loose.items, &sight, &None).unwrap();
        assert_eq!(loose.items_price(), draft.items_price());
        let back = alter(&pool, &loose, &sight, None, None, true)
            .await
            .unwrap();
        assert!(back.places.iter().any(|p| p.id == gun));
        let can = alter(&pool, &draft, &other, None, None, true)
            .await
            .unwrap();
        assert!(can.can_store && can.places.is_empty());
    }
}
