//! SR4 cyberware suites: a set of implants bought together, for less nuyen and Essence.

use personafix_core::engine::{availability, fit};
use personafix_core::model::{
    character::CharacterDraft,
    items::{OwnedItem, find_mut},
};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult,
    shop::{self, Offer, Order, text},
};

pub const SUITE: &str = "cyberware/suites";
const WARE: &str = "cyberware/cyberwares";

/// Parts listed in an element, with the ones that go in them behind them: who holds each by place.
fn listed(data: &Value, holder: Option<usize>, out: &mut Vec<(Option<usize>, Order)>) {
    let wares = match data.pointer("/cyberwares/cyberware") {
        Some(Value::Array(all)) => all.iter().collect(),
        one => one.into_iter().collect::<Vec<_>>(),
    };
    for ware in wares {
        let name = match &ware["name"] {
            sided @ Value::Object(_) => text(sided, "$text"),
            _ => text(ware, "name"),
        };
        let mut order = Order::of(WARE, name);
        order.choice = text(&ware["name"], "@select").to_string();
        order.rating = text(ware, "rating").parse().unwrap_or(1);
        out.push((holder, order));
        listed(ware, Some(out.len() - 1), out);
    }
}

fn mark(item: &mut OwnedItem) {
    item.data["suite"] = Value::from("True");
    item.children.iter_mut().for_each(mark);
}

/// All of the suite, as one offer.
pub async fn offer(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    order: &Order,
    new_id: &mut (dyn FnMut() -> String + Send),
) -> DataResult<Offer> {
    let edition = draft.edition;
    let (_, data) = shop::entry(pool, edition, SUITE, &order.name).await?;
    let grade = text(&data, "grade");
    let mut parts = vec![];
    listed(&data, None, &mut parts);
    let mut after = draft.clone();
    let mut ids: Vec<String> = vec![];
    let mut notes = vec![];
    for (holder, mut part) in parts {
        part.grade = Some(grade.to_string());
        part.career = order.career;
        let holder = holder.map(|at| ids[at].clone());
        let offer = shop::offer(pool, &after, &part, holder.as_deref(), new_id).await?;
        if offer.pick.is_some() && part.choice.is_empty() {
            notes.push(format!("{} still needs a choice.", part.name));
        }
        let mut item = offer.item;
        mark(&mut item);
        ids.push(item.id.clone());
        match holder.and_then(|id| find_mut(&mut after.items, &id)) {
            Some(holder) => holder.children.push(item),
            None => after.items.push(item),
        }
    }
    let (before, _) = draft.items_price();
    let (cost, _) = after.items_price();
    notes.extend(fit::problems(&after.items, after.rules()));
    if !order.career {
        notes.extend(availability::problems(&after));
    }
    let mut known = fit::problems(&draft.items, draft.rules());
    known.extend(availability::problems(draft));
    notes.retain(|n| !known.contains(n));
    let essence = draft.essence().essence.0 - after.essence().essence.0;
    let mut items = after.items.split_off(draft.items.len()).into_iter();
    let item = (items.next())
        .ok_or_else(|| DataError::Invalid(format!("{} has nothing in it", order.name)))?;
    Ok(Offer {
        item,
        also: items.collect(),
        cost: cost - before,
        price_range: None,
        essence,
        rating_range: None,
        grades: vec![],
        pick: None,
        mounts: vec![],
        availability: String::new(),
        dealers: vec![],
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shop::tests::{game, human};
    use personafix_core::model::edition::Edition;

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn every_suite_can_be_bought_for_less() {
        let (pool, draft) = (game().await, human(Edition::SR4));
        let all = shop::list(&pool, Edition::SR4, SUITE).await.unwrap();
        assert_eq!(all.len(), 44);
        for suite in all {
            let mut n = 0;
            let mut id = || {
                n += 1;
                n.to_string()
            };
            let mut order = Order::of(SUITE, &suite.name);
            order.career = true;
            let offer = offer(&pool, &draft, &order, &mut id).await.unwrap();
            let mut plain = draft.clone();
            plain.items = [vec![offer.item], offer.also].concat();
            fn unmark(item: &mut OwnedItem) {
                item.data["suite"] = Value::Null;
                item.children.iter_mut().for_each(unmark);
            }
            plain.items.iter_mut().for_each(unmark);
            let (cost, problems) = plain.items_price();
            assert_eq!(problems, Vec::<String>::new(), "{}", suite.name);
            assert!(
                offer.cost < cost && offer.cost > cost * 0.89,
                "{}",
                suite.name
            );
            assert!(offer.essence > 0, "{}", suite.name);
        }
    }
}
