//! Suites: a set of implants bought together, for less nuyen and Essence.

use personafix_core::engine::{availability, fit};
use personafix_core::model::{
    character::CharacterDraft,
    items::{OwnedItem, find_mut},
    rule_table::Rule,
    said::name,
};
use personafix_core::say;
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult,
    shop::{self, Offer, Order, text},
};

pub const SUITE: &str = "cyberware/suites";
/// Only from the player's own data, and where the table has them.
pub const BIO_SUITE: &str = "bioware/suites";
const WARES: [(&str, &str); 2] = [
    ("cyberware/cyberwares", "/cyberwares/cyberware"),
    ("bioware/biowares", "/biowares/bioware"),
];

/// Parts listed in an element, with the ones that go in them behind them: who holds each by place.
fn listed(data: &Value, holder: Option<usize>, out: &mut Vec<(Option<usize>, Order)>) {
    let wares = WARES.into_iter().flat_map(|(kind, place)| {
        let all = match data.pointer(place) {
            Some(Value::Array(all)) => all.iter().collect(),
            one => one.into_iter().collect::<Vec<_>>(),
        };
        all.into_iter().map(move |ware| (kind, ware))
    });
    for (kind, ware) in wares {
        let name = match &ware["name"] {
            sided @ Value::Object(_) => text(sided, "$text"),
            _ => text(ware, "name"),
        };
        let mut order = Order::of(kind, name);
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
    if order.kind == BIO_SUITE && !draft.rules().on(Rule::BiowareSuites) {
        return Err(say!("the rules of the table don't allow suites of bioware").into());
    }
    let (_, data) = shop::entry(pool, edition, &order.kind, &order.name).await?;
    let grade = text(&data, "grade");
    let mut parts = vec![];
    listed(&data, None, &mut parts);
    let mut after = draft.clone();
    let mut ids: Vec<String> = vec![];
    let mut notes = vec![];
    let mut blocked = vec![];
    for (holder, mut part) in parts {
        part.grade = Some(grade.to_string());
        part.career = order.career;
        let holder = holder.map(|at| ids[at].clone());
        let offer = shop::offer(pool, &after, &part, holder.as_deref(), new_id).await?;
        if offer.pick.is_some() && part.choice.is_empty() {
            notes.push(say!(
                "{name} still needs a choice.",
                name = name(&part.kind, &part.name)
            ));
        }
        blocked.extend(offer.blocked.iter().map(|why| {
            say!(
                "{name} can't be taken: {why}",
                name = name(&part.kind, &part.name),
                why = why
            )
        }));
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
    let full = fit::problems(&after.items, after.rules());
    notes.extend(full);
    if !order.career {
        notes.extend(availability::problems(&after));
    }
    let mut known = fit::problems(&draft.items, draft.rules());
    known.extend(availability::problems(draft));
    notes.retain(|n| !known.contains(n));
    let essence = draft.essence().essence.0 - after.essence().essence.0;
    let mut items = after.items.split_off(draft.items.len()).into_iter();
    let item = (items.next()).ok_or_else(|| {
        DataError::from(say!(
            "{name} has nothing in it",
            name = name(&order.kind, &order.name)
        ))
    })?;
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
        blocked,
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

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn suites_of_bioware_come_from_the_player() {
        use crate::{custom, layer::Layer};
        use personafix_core::model::build::BuildSettings;
        let game = game().await;
        let dir = tempfile::tempdir().unwrap();
        let text = "<chummer><suites><suite><id>s</id><name>Dancer</name><grade>Standard</grade>\
            <biowares><bioware><name>Muscle Toner</name><rating>2</rating></bioware>\
            <bioware><name>Synaptic Booster</name><rating>1</rating></bioware></biowares>\
            </suite></suites></chummer>";
        std::fs::write(dir.path().join("custom_bioware.xml"), text).unwrap();
        let folder = [custom::read(dir.path()).unwrap()];
        for edition in [Edition::SR4, Edition::SR5] {
            let mut draft = human(edition);
            draft.build = Some(BuildSettings::standard(edition));
            let (changes, _) = custom::changes(&game, edition, &folder).await.unwrap();
            let all = Default::default();
            let layer = Layer::new(&game, edition, &changes, &all).await.unwrap();
            let pool = layer.pool;
            let mut n = 0;
            let mut id = || {
                n += 1;
                n.to_string()
            };
            let mut order = Order::of(BIO_SUITE, "Dancer");
            order.career = true;
            assert!(offer(&pool, &draft, &order, &mut id).await.is_err());
            let house = &mut draft.build.as_mut().unwrap().house;
            house.rules = [(Rule::BiowareSuites, 1)].into();
            let suite = offer(&pool, &draft, &order, &mut id).await.unwrap();
            assert_eq!((suite.item.rating, suite.also.len()), (2, 1));
            let mut apart = 0.0;
            for name in ["Muscle Toner", "Synaptic Booster"] {
                let mut one = Order::of("bioware/biowares", name);
                (one.rating, one.grade) = (suite.item.rating as u8, Some("Standard".to_string()));
                if name != suite.item.name {
                    one.rating = 1;
                }
                apart += shop::offer(&pool, &draft, &one, None, &mut id)
                    .await
                    .unwrap()
                    .cost;
            }
            assert_eq!(suite.cost, apart * 0.9);
        }
    }
}
