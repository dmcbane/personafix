//! What a table's rules change about buying things.

use personafix_core::engine::{ai, availability, expr::Legality};
use personafix_core::model::{
    character::CharacterDraft,
    edition::Edition,
    items::{OwnedItem, find},
    rule_table::Rule,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult, magic,
    shop::{Order, catalogue, entry, text},
    vehicles::holder_of,
};

/// What only some characters or tables have.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Special {
    /// Percent of its Essence that it doesn't cost.
    pub less_essence: u8,
    /// It is transgenic, whatever it is otherwise.
    pub transgenic: bool,
    /// SR4: the program is part of the A.I. that gets it.
    pub inherent: bool,
}

impl Special {
    pub(crate) fn apply(
        &self,
        draft: &CharacterDraft,
        kind: &str,
        data: &mut Value,
    ) -> DataResult<()> {
        let rules = draft.rules();
        let refuse = |what: &str| {
            Err(DataError::Invalid(format!(
                "the rules of the table don't allow {what}"
            )))
        };
        if self.less_essence > 0 {
            let ware = ["cyberware/cyberwares", "bioware/biowares"].contains(&kind);
            if !rules.on(Rule::EssenceDiscount) || !ware {
                return refuse("less Essence for this");
            }
            data["essdiscount"] = json!(self.less_essence.min(100).to_string());
        }
        if self.transgenic {
            if !rules.on(Rule::CustomTransgenics) || kind != "bioware/biowares" {
                return refuse("this as transgenics");
            }
            data["category"] = json!("Genetech: Transgenics");
        }
        if self.inherent && !(ai::is_one(&draft.as_base()) && is_program(draft, data)) {
            return Err(DataError::Invalid(
                "only a program can be part of a character, and only of an A.I.".to_string(),
            ));
        }
        Ok(())
    }
}

/// SR4: what comes with parts of its own.
fn is_program(draft: &CharacterDraft, data: &Value) -> bool {
    let category = text(data, "category");
    draft.edition == Edition::SR4
        && (["Matrix Programs", "Skillsofts"].contains(&category)
            || category.starts_with("Autosofts"))
}

fn uses_book(draft: &CharacterDraft, code: &str) -> bool {
    let house = draft.build.as_ref().map(|b| &b.house);
    house.is_none_or(|h| h.uses_book(code))
}

/// SR5: whether the grids that a lifestyle gives come with it.
pub(crate) fn has_grids(draft: &CharacterDraft) -> bool {
    uses_book(draft, "HT") || draft.rules().on(Rule::FreeGrids)
}

/// SR4: copy protection and registration, which programs from the shop have, or what an A.I. makes
/// of its own.
pub(crate) async fn program_parts(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    data: &Value,
    order: &Order,
    rating: u8,
    new_id: &mut (dyn FnMut() -> String + Send),
) -> DataResult<Vec<OwnedItem>> {
    let suite = text(data, "name").starts_with("Suite:");
    if !is_program(draft, data) || !uses_book(draft, "UN") || suite {
        return Ok(vec![]);
    }
    let gear = catalogue(pool, draft.edition, "gear/gears").await?;
    let mut out = vec![];
    let on = |rule| !order.special.inherent && draft.rules().on(rule);
    let inherent = order.special.inherent;
    for (on, name, rating) in [
        (on(Rule::CopyProtection), "Copy Protection", rating.max(1)),
        (on(Rule::Registration), "Registration", 0),
        (inherent, "Ergonomic", 0),
        (inherent, "Optimization", rating.max(1)),
    ] {
        if !on {
            continue;
        }
        // There is other gear by these names.
        let option = |data: &Value| text(data, "category") == "Program Options";
        let mut found = gear.iter().filter(|(l, d)| l.name == name && option(d));
        let (listing, data) = found
            .next()
            .ok_or_else(|| DataError::Invalid(format!("the game data has no {name}")))?;
        let (catalog_id, mut data) = (listing.id.clone(), data.clone());
        for (field, value) in [("cost", "0"), ("avail", "0"), ("capacity", "[0]")] {
            data[field] = json!(value);
        }
        out.push(OwnedItem {
            id: new_id(),
            kind: "gear/gears".to_string(),
            catalog_id,
            name: name.to_string(),
            rating: rating.into(),
            data,
            ..Default::default()
        });
    }
    Ok(out)
}

/// What a licence can be for. None: it isn't one.
pub(crate) async fn licences(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    data: &Value,
) -> DataResult<Option<Vec<String>>> {
    if data.pointer("/bonus/selectrestricted").is_none() {
        return Ok(None);
    }
    if !draft.rules().on(Rule::LicenseForThings) {
        let all = magic::names(pool, draft.edition, "licenses/licenses").await?;
        return Ok(Some(all));
    }
    fn restricted(
        items: &[OwnedItem],
        holder: Option<&OwnedItem>,
        vehicle: Option<&OwnedItem>,
        edition: Edition,
        out: &mut Vec<String>,
    ) {
        for item in items {
            let found = availability::total(item, holder, vehicle, edition);
            // Its price and availability say already what is wrong with an item.
            if found.is_ok_and(|a| a.legality == Legality::Restricted) {
                out.push(item.name.clone());
            }
            let vehicle = match item.kind == "vehicles/vehicles" {
                true => Some(item),
                false => vehicle,
            };
            restricted(&item.children, Some(item), vehicle, edition, out);
        }
    }
    let mut out = vec![];
    restricted(&draft.items, None, None, draft.edition, &mut out);
    out.sort();
    out.dedup();
    Ok(Some(out))
}

/// SR4: what stands for the work on an old vehicle, and the price of the vehicle, of which that
/// costs a share. None: this item doesn't say that a vehicle is old, or it can't be helped.
pub(crate) async fn modernized(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    id: &str,
) -> DataResult<Option<(OwnedItem, f64)>> {
    let (Some(item), Some(vehicle)) = (find(&draft.items, id), holder_of(&draft.items, id)) else {
        return Ok(None);
    };
    let helps = match item.name.as_str() {
        "Obsolete" => true,
        "Obsolescent" => draft.rules().on(Rule::Modernize),
        _ => false,
    };
    if draft.edition != Edition::SR4 || item.kind != "vehicles/mods" || !helps {
        return Ok(None);
    }
    let price = vehicle
        .cost()
        .parse()
        .map_err(|_| DataError::Invalid(format!("no price for {}", vehicle.name)))?;
    let (catalog_id, data) = entry(pool, draft.edition, "vehicles/mods", "Retrofit").await?;
    let work = OwnedItem {
        id: item.id.clone(),
        kind: item.kind.clone(),
        catalog_id,
        name: "Retrofit".to_string(),
        data,
        ..Default::default()
    };
    Ok(Some((work, price)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alter::alter;
    use crate::shop::tests::{add, ask, game, human, order};
    use personafix_core::model::{attributes::Metatype, build::BuildSettings};
    use personafix_core::rules::{sr4::SR4Rules, traits::CharacterRules};

    fn with(edition: Edition, rules: &[(Rule, i32)]) -> CharacterDraft {
        let mut draft = human(edition);
        let mut build = BuildSettings::standard(edition);
        build.house.rules = rules.iter().copied().collect();
        draft.build = Some(build);
        draft
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn augmentations_can_cost_less_essence_or_be_transgenic() {
        let pool = game().await;
        let mut wanted = order("bioware/biowares", "Muscle Toner", 2);
        wanted.grade = Some("Standard".to_string());
        let plain = with(Edition::SR4, &[]);
        let usual = ask(&pool, &plain, &wanted, None).await.unwrap();
        wanted.special.less_essence = 25;
        assert!(ask(&pool, &plain, &wanted, None).await.is_err());
        let table = [(Rule::EssenceDiscount, 1), (Rule::CustomTransgenics, 1)];
        let house = with(Edition::SR4, &table);
        let less = ask(&pool, &house, &wanted, None).await.unwrap();
        assert_eq!(less.essence * 4, usual.essence * 3);
        assert_eq!(less.cost, usual.cost);
        wanted.special = Special {
            transgenic: true,
            ..Default::default()
        };
        assert!(ask(&pool, &plain, &wanted, None).await.is_err());
        let made = ask(&pool, &house, &wanted, None).await.unwrap();
        assert_eq!(made.item.field("category"), "Genetech: Transgenics");
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn programs_come_with_their_protection() {
        let pool = game().await;
        let wanted = order("gear/gears", "Armor", 4);
        let of = |draft: CharacterDraft| {
            let (pool, wanted) = (pool.clone(), wanted.clone());
            async move { ask(&pool, &draft, &wanted, None).await.unwrap() }
        };
        let names = |item: &OwnedItem| -> Vec<(String, i32)> {
            let parts = item.children.iter();
            parts.map(|c| (c.name.clone(), c.rating)).collect()
        };
        let both = of(with(Edition::SR4, &[])).await;
        let expected = [
            ("Copy Protection".to_string(), 4),
            ("Registration".to_string(), 0),
        ];
        assert_eq!(names(&both.item), expected);
        let one = of(with(Edition::SR4, &[(Rule::CopyProtection, 0)])).await;
        assert_eq!(names(&one.item), expected[1..]);
        assert_eq!(one.cost, both.cost);
        let mut wanted = wanted.clone();
        wanted.special.inherent = true;
        let mut mind = with(Edition::SR4, &[]);
        assert!(ask(&pool, &mind, &wanted, None).await.is_err());
        mind.metatype = serde_json::from_value(json!("Metasapient A.I.")).unwrap();
        mind.racial_limits = SR4Rules.racial_limits(&Metatype::Human);
        let own = ask(&pool, &mind, &wanted, None).await.unwrap();
        let expected = [
            ("Ergonomic".to_string(), 0),
            ("Optimization".to_string(), 4),
        ];
        assert_eq!(names(&own.item), expected);
        assert_eq!(own.cost, both.cost);
        let mut core = with(Edition::SR4, &[]);
        core.build.as_mut().unwrap().house.books = Some(vec!["SR4".to_string()]);
        assert_eq!(names(&of(core).await.item), []);
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn licences_are_for_kinds_of_things_or_for_one() {
        let pool = game().await;
        let licence = order("gear/gears", "Fake License", 2);
        for (house, gun, kind) in [
            (vec![], false, true),
            (vec![(Rule::LicenseForThings, 1)], true, false),
        ] {
            let mut draft = with(Edition::SR5, &house);
            add(
                &pool,
                &mut draft,
                &order("weapons/weapons", "Ares Predator V", 0),
                None,
            )
            .await;
            add(
                &pool,
                &mut draft,
                &order("weapons/weapons", "Knife", 0),
                None,
            )
            .await;
            let pick = ask(&pool, &draft, &licence, None)
                .await
                .unwrap()
                .pick
                .unwrap();
            let has = |name: &str| pick.options.iter().any(|o| o == name);
            assert_eq!((has("Ares Predator V"), has("Adept License")), (gun, kind));
            assert!(pick.open && !has("Knife"));
        }
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn grids_need_their_book_or_a_rule() {
        let pool = game().await;
        let wanted = order("lifestyles/lifestyles", "High", 0);
        for (book, rule, grids) in [("HT", 0, true), ("SR5", 0, false), ("SR5", 1, true)] {
            let mut draft = with(Edition::SR5, &[(Rule::FreeGrids, rule)]);
            draft.build.as_mut().unwrap().house.books = Some(vec![book.to_string()]);
            let home = ask(&pool, &draft, &wanted, None).await.unwrap().item;
            assert_eq!(!home.children.is_empty(), grids);
        }
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn old_vehicles_can_be_modernized() {
        let pool = game().await;
        for (name, house, can) in [
            ("Obsolete", vec![], true),
            ("Obsolescent", vec![], false),
            ("Obsolescent", vec![(Rule::Modernize, 1)], true),
        ] {
            let mut draft = with(Edition::SR4, &house);
            let car = order(
                "vehicles/vehicles",
                "Ares Citymaster (Riot Control Vehicle)",
                0,
            );
            let car = add(&pool, &mut draft, &car, None).await;
            let age = order("vehicles/mods", name, 0);
            let age = add(&pool, &mut draft, &age, Some(&car)).await;
            let now = alter(&pool, &draft, &age, None, None, true).await.unwrap();
            let price: f64 = draft.items[0].field("cost").parse().unwrap();
            let found = now
                .modernized
                .map(|(work, price)| (work.id, work.name, price));
            assert_eq!(found, can.then(|| (age, "Retrofit".to_string(), price)));
        }
    }
}
