//! Buying things from the catalogue.

use personafix_core::engine::{
    effects::{Context, compile},
    expr::{self, Cost},
    prices::{self, Modifiers},
};
use personafix_core::model::{
    augmentations::AugmentationGrade,
    edition::Edition,
    items::{Grade, Grades, OwnedItem},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{DataError, DataResult};

fn grade_name(edition: Edition, grade: AugmentationGrade) -> &'static str {
    match (grade, edition) {
        (AugmentationGrade::Standard, _) => "Standard",
        (AugmentationGrade::Alpha, _) => "Alphaware",
        (AugmentationGrade::Beta, _) => "Betaware",
        (AugmentationGrade::Delta, _) => "Deltaware",
        (AugmentationGrade::Used, Edition::SR4) => "Standard (Second-Hand)",
        (AugmentationGrade::Used, _) => "Used",
    }
}

/// An item's id and data.
async fn entry(
    pool: &SqlitePool,
    edition: Edition,
    kind: &str,
    name: &str,
) -> DataResult<(String, Value)> {
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT id, data_json FROM catalog WHERE edition = ? AND kind = ? AND name = ? ORDER BY rowid",
    )
    .bind(edition.to_string())
    .bind(kind)
    .bind(name)
    .fetch_optional(pool)
    .await?;
    let (id, json) =
        row.ok_or_else(|| DataError::Invalid(format!("no {edition} item '{name}' in {kind}")))?;
    let data =
        serde_json::from_str(&json).map_err(|e| DataError::Invalid(format!("{name}: {e}")))?;
    Ok((id, data))
}

/// What the player asks for.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    /// Catalogue kind, such as "gear/gears".
    pub kind: String,
    pub name: String,
    /// Ignored if the item has none.
    #[serde(default)]
    pub rating: u8,
    #[serde(default)]
    pub grade: Option<AugmentationGrade>,
    /// For items whose price the player chooses.
    #[serde(default)]
    pub price: Option<i64>,
    #[serde(default)]
    pub choice: String,
    #[serde(default = "one")]
    pub quantity: f64,
    /// The character's highest natural Agility and Strength, for customized limbs.
    #[serde(default)]
    pub limb_max: Option<(u8, u8)>,
}

fn one() -> f64 {
    1.0
}

/// An item as the player would buy it, to look at first or to add.
#[derive(Debug, Clone, Serialize)]
pub struct Offer {
    pub item: OwnedItem,
    /// What it adds to the price of everything, in nuyen.
    pub cost: f64,
    /// Lowest and highest price, if the player may choose one.
    pub price_range: Option<(f64, f64)>,
    /// In hundredths, with the grade counted. 0 for ordinary gear.
    pub essence: i32,
    /// None: it has no rating.
    pub rating_range: Option<(u8, u8)>,
    /// Genetic work, which has no grade.
    pub ungraded: bool,
    /// It asks for something to be picked, such as an attribute.
    pub needs_choice: bool,
}

/// An item from the catalogue, ready to be owned, with the parts it comes with. `holder` is what it
/// would be fitted in; `new_id` must give a new id each time.
pub async fn offer(
    pool: &SqlitePool,
    edition: Edition,
    order: &Order,
    holder: Option<&OwnedItem>,
    new_id: &mut (dyn FnMut() -> String + Send),
) -> DataResult<Offer> {
    let Order { kind, name, .. } = order;
    let (catalog_id, mut data) = entry(pool, edition, kind, name).await?;
    let grade = match order.grade {
        Some(grade) if text(&data, "forcegrade") != "None" => {
            let file = kind.split('/').next().unwrap_or_default().to_string();
            let wanted = grade_name(edition, grade).to_string();
            let found = grades(pool, edition).await?.remove(&(file, wanted));
            Some(
                found
                    .ok_or_else(|| DataError::Invalid(format!("no {grade:?} grade for {name}")))?,
            )
        }
        _ => None,
    };
    let rating_range = rating_range(&data, order, holder)?;
    let rating = rating_range.map_or(0, |(min, max)| order.rating.clamp(min, max));
    let vars = [("Rating", f64::from(rating))];
    let invalid = |e: expr::ExprError| DataError::Invalid(format!("{name}: {e}"));
    let price_range = match text(&data, "cost") {
        cost if cost.starts_with("Variable") => match expr::cost(cost, &vars).map_err(invalid)? {
            Cost::Variable { min, max } => Some((min, max.unwrap_or(1_000_000.0))),
            _ => None,
        },
        _ => None,
    };
    let essence = match text(&data, "ess") {
        "" => 0.0,
        ess => expr::evaluate(ess, &vars).map_err(invalid)?,
    };
    if let Some(price) = order.price {
        let (min, max) =
            price_range.ok_or_else(|| DataError::Invalid(format!("{name} has a fixed price")))?;
        let price = (price as f64).clamp(min, max);
        data["cost"] = Value::from(price.to_string());
    }

    let mut children = vec![];
    for part in comes_with(&data, kind) {
        let (catalog_id, mut data) = entry(pool, edition, part.kind, &part.name).await?;
        data["cost"] = Value::from("0");
        children.push(OwnedItem {
            id: new_id(),
            kind: part.kind.to_string(),
            catalog_id,
            rating: part.rating.unwrap_or(0),
            name: part.name,
            choice: part.choice,
            // Parts of an augmentation share its grade.
            grade: grade.clone().filter(|_| {
                part.kind.ends_with("ware/cyberwares") || part.kind.starts_with("bioware")
            }),
            included: true,
            data,
            ..Default::default()
        });
    }
    let ungraded = text(&data, "forcegrade") == "None";
    let needs_choice = needs_choice(&data, edition);
    let essence = essence * grade.as_ref().map_or(1.0, |g| g.essence);
    let item = OwnedItem {
        id: new_id(),
        kind: kind.clone(),
        catalog_id,
        name: name.clone(),
        rating: rating.into(),
        grade,
        quantity: order.quantity,
        choice: order.choice.clone(),
        data,
        children,
        ..Default::default()
    };
    let price = |item: &OwnedItem| {
        let modifiers = Modifiers {
            limb_max: order.limb_max.map(|(a, s)| (a.into(), s.into())),
            ..Default::default()
        };
        prices::total(item, &modifiers, edition).map_err(DataError::Invalid)
    };
    let cost = match holder {
        None => price(&item)?,
        Some(holder) => {
            let mut fitted = holder.clone();
            fitted.children.push(item.clone());
            price(&fitted)? - price(holder)?
        }
    };
    Ok(Offer {
        item,
        cost,
        price_range,
        // Parts fit in the Essence their holder costs.
        essence: match holder {
            None => (essence * 100.0 + 1e-6).floor() as i32,
            Some(_) => 0,
        },
        rating_range,
        ungraded,
        needs_choice,
    })
}

/// Whether its bonuses ask for something to be picked.
fn needs_choice(data: &Value, edition: Edition) -> bool {
    let bonuses = ["bonus", "wirelessbonus"].map(|b| data.get(b).filter(|b| b.is_object()));
    bonuses.into_iter().flatten().any(|bonus| {
        let context = Context {
            edition,
            vars: &[("Rating", 1.0)],
            choice: None,
        };
        !compile(bonus, &context).choices_needed.is_empty()
    })
}

/// A quality or power as the game data has it.
#[derive(Debug, Clone, Serialize)]
pub struct Trait {
    pub data: Value,
    pub needs_choice: bool,
}

/// `kind` is "qualities/qualities" or "powers/powers".
pub async fn describe(
    pool: &SqlitePool,
    edition: Edition,
    kind: &str,
    name: &str,
) -> DataResult<Trait> {
    let (_, data) = entry(pool, edition, kind, name).await?;
    Ok(Trait {
        needs_choice: needs_choice(&data, edition),
        data,
    })
}

/// Lowest and highest rating; None if the item has no rating.
fn rating_range(
    data: &Value,
    order: &Order,
    holder: Option<&OwnedItem>,
) -> DataResult<Option<(u8, u8)>> {
    let (agility, strength) = order.limb_max.unwrap_or((6, 6));
    let limb_min = |field: &str| {
        let own = holder.and_then(|h| h.field(field).parse().ok());
        own.unwrap_or(3.0)
    };
    // Vehicles list some values for roads and for rough ground.
    let stat = |field: &str| {
        let text = holder.map_or("", |h| h.field(field));
        let first = text.split('/').next().unwrap_or_default().trim();
        first.parse::<f64>().unwrap_or(0.0)
    };
    let vars = [
        ("Parent Rating", holder.map_or(0.0, |h| h.rating.into())),
        ("AGIMinimum", limb_min("minagility")),
        ("STRMinimum", limb_min("minstrength")),
        ("AGIMaximum", agility.into()),
        ("STRMaximum", strength.into()),
        ("Body", stat("body")),
        ("Seats", stat("seats")),
        ("Handling", stat("handling")),
        ("Speed", stat("speed")),
        ("Acceleration", stat("accel")),
        ("Armor", stat("armor")),
        ("Sensor", stat("sensor")),
        // Wheels: how many there are isn't in the data.
        ("qty", 20.0),
    ];
    let limit = |field: &str| match text(data, field) {
        "" => Ok(None),
        text => expr::evaluate(text, &vars)
            .map(|v| Some(v.clamp(0.0, 255.0) as u8))
            .map_err(|e| DataError::Invalid(format!("{}: {field}: {e}", order.name))),
    };
    // Armor mods call it maxrating.
    let max = limit("rating")?.or(limit("maxrating")?);
    let Some(max) = max.filter(|r| *r > 0) else {
        return Ok(None);
    };
    let min = limit("minrating")?.unwrap_or(1).clamp(1, max);
    Ok(Some((min, max)))
}

struct Part {
    kind: &'static str,
    name: String,
    rating: Option<i32>,
    choice: String,
}

/// The parts an item's data says it is sold with.
fn comes_with(data: &Value, kind: &str) -> Vec<Part> {
    let lists: &[(&str, &str, &'static str)] = match kind {
        "weapons/weapons" => &[
            ("accessories", "accessory", "weapons/accessories"),
            ("mods", "mod", "weapons/mods"),
            ("underbarrels", "underbarrel", "weapons/weapons"),
        ],
        "armor/armors" => &[
            ("mods", "name", "armor/mods"),
            ("gears", "usegear", "gear/gears"),
        ],
        "vehicles/vehicles" => &[
            ("mods", "name", "vehicles/mods"),
            ("gears", "gear", "gear/gears"),
        ],
        "gear/gears" => &[("gears", "usegear", "gear/gears")],
        "cyberware/cyberwares" | "bioware/biowares" => &[
            ("subsystems", "cyberware", "cyberware/cyberwares"),
            ("subsystems", "bioware", "bioware/biowares"),
            ("gears", "usegear", "gear/gears"),
        ],
        _ => &[],
    };
    let mut out = vec![];
    for (list, element, kind) in lists {
        let entries = match data.get(list).and_then(|l| l.get(element)) {
            Some(Value::Array(all)) => all.iter().collect(),
            Some(one) => vec![one],
            None => vec![],
        };
        for e in entries {
            // Either a name, a name with attributes, or an element for each detail.
            let named = e.get("name").unwrap_or(e);
            let own = |v: &Value| {
                v.as_str()
                    .or_else(|| v.get("$text")?.as_str())
                    .map(str::to_string)
            };
            let detail = |field: &str| {
                let attribute = named.get(format!("@{field}")).or_else(|| e.get(field));
                attribute.and_then(own)
            };
            if let Some(name) = own(named) {
                out.push(Part {
                    kind,
                    name,
                    rating: detail("rating").and_then(|r| r.parse().ok()),
                    choice: detail("select").unwrap_or_default(),
                });
            }
        }
    }
    out
}

/// One line of a shop's list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Listing {
    pub name: String,
    pub category: String,
    pub source: String,
}

/// Everything of one kind that can be bought.
pub async fn list(pool: &SqlitePool, edition: Edition, kind: &str) -> DataResult<Vec<Listing>> {
    let rows: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT name, category, source, data_json FROM catalog \
         WHERE edition = ? AND kind = ? ORDER BY name, rowid",
    )
    .bind(edition.to_string())
    .bind(kind)
    .fetch_all(pool)
    .await?;
    let mut out: Vec<Listing> = vec![];
    for (name, category, source, json) in rows {
        let data: Value =
            serde_json::from_str(&json).map_err(|e| DataError::Invalid(format!("{name}: {e}")))?;
        // Items marked hidden only come with something else. Orders go by name, so list it once.
        if data.get("hide").is_some() || out.last().is_some_and(|l| l.name == name) {
            continue;
        }
        out.push(Listing {
            name,
            category,
            source,
        });
    }
    Ok(out)
}

fn text<'a>(data: &'a Value, field: &str) -> &'a str {
    data.get(field).and_then(Value::as_str).unwrap_or("").trim()
}

/// Every augmentation grade in the game data.
pub async fn grades(pool: &SqlitePool, edition: Edition) -> DataResult<Grades> {
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT kind, name, data_json FROM catalog \
         WHERE edition = ? AND kind IN ('cyberware/grades', 'bioware/grades')",
    )
    .bind(edition.to_string())
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(|(kind, name, json)| {
            let data: Value = serde_json::from_str(&json)
                .map_err(|e| DataError::Invalid(format!("grade {name}: {e}")))?;
            let number = |field: &str| {
                let value = data.get(field).and_then(Value::as_str);
                value
                    .and_then(|v| v.trim().parse::<f64>().ok())
                    .ok_or_else(|| DataError::Invalid(format!("grade {name} has no {field}")))
            };
            let grade = Grade {
                cost: number("cost")?,
                essence: number("ess")?,
                name: name.clone(),
            };
            let file = kind.split('/').next().unwrap_or_default().to_string();
            Ok(((file, name), grade))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn game() -> SqlitePool {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
        SqlitePool::connect(&format!("sqlite:{path}?mode=ro"))
            .await
            .unwrap()
    }

    fn order(kind: &str, name: &str, rating: u8) -> Order {
        Order {
            kind: kind.to_string(),
            name: name.to_string(),
            rating,
            grade: None,
            price: None,
            choice: String::new(),
            quantity: 1.0,
            limb_max: None,
        }
    }

    async fn ask(
        pool: &SqlitePool,
        edition: Edition,
        order: &Order,
        holder: Option<&OwnedItem>,
    ) -> DataResult<Offer> {
        let mut n = 0;
        let mut id = || {
            n += 1;
            format!("{}-{n}", order.name)
        };
        offer(pool, edition, order, holder, &mut id).await
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn prices_follow_rating_and_grade() {
        use AugmentationGrade::{Alpha, Standard, Used};
        let pool = game().await;
        for (edition, rating, grade, expected) in [
            (Edition::SR4, 2, Standard, (32_000.0, 300)),
            (Edition::SR4, 2, Alpha, (64_000.0, 240)),
            (Edition::SR4, 1, Used, (5_500.0, 240)),
            (Edition::SR5, 1, Alpha, (46_800.0, 160)),
        ] {
            let mut wired = order("cyberware/cyberwares", "Wired Reflexes", rating);
            wired.grade = Some(grade);
            let offer = ask(&pool, edition, &wired, None).await.unwrap();
            assert_eq!((offer.cost, offer.essence), expected, "{edition} {grade:?}");
        }
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn parts_are_priced_by_what_they_go_in() {
        let (pool, sr5) = (game().await, Edition::SR5);
        let ware = "cyberware/cyberwares";
        let mut arm = order(ware, "Obvious Full Arm", 0);
        arm.grade = Some(AugmentationGrade::Used);
        let arm = ask(&pool, sr5, &arm, None).await.unwrap();
        assert_eq!(arm.cost, 11_250.0);
        let mut agility = order(ware, "Customized Agility", 6);
        agility.limb_max = Some((6, 6));
        let agility = ask(&pool, sr5, &agility, Some(&arm.item)).await.unwrap();
        // Three steps above the limb's own 3, at the arm's grade.
        assert_eq!((agility.cost, agility.essence), (11_250.0, 0));
        assert_eq!(agility.rating_range, Some((4, 6)));
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn traits_say_whether_they_need_a_choice() {
        let (pool, kind) = (game().await, "qualities/qualities");
        let picked = describe(&pool, Edition::SR5, kind, "Exceptional Attribute").await;
        assert!(picked.unwrap().needs_choice);
        let plain = describe(&pool, Edition::SR5, kind, "Ambidextrous").await;
        assert!(!plain.unwrap().needs_choice);
        assert!(describe(&pool, Edition::SR5, kind, "Nope").await.is_err());
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn chosen_prices_stay_in_range() {
        let pool = game().await;
        let clothes = order("armor/armors", "Clothing", 0);
        let offer = ask(&pool, Edition::SR5, &clothes, None).await.unwrap();
        let (min, max) = offer.price_range.unwrap();
        assert_eq!(offer.cost, min);
        let mut dear = clothes.clone();
        dear.price = Some(max as i64 + 1);
        let offer = ask(&pool, Edition::SR5, &dear, None).await.unwrap();
        assert_eq!(offer.cost, max);
        let mut fixed = order("weapons/weapons", "Ares Predator V", 0);
        fixed.price = Some(1);
        assert!(ask(&pool, Edition::SR5, &fixed, None).await.is_err());
    }

    /// Everything on the lists can be bought, with every part it comes with. Items whose price
    /// can't be worked out are errors, never 0¥.
    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn everything_listed_can_be_bought() {
        let pool = game().await;
        let kinds = [
            ("weapons/weapons", None),
            ("armor/armors", None),
            ("gear/gears", None),
            ("vehicles/vehicles", None),
            ("cyberware/cyberwares", None),
            ("bioware/biowares", None),
            ("lifestyles/lifestyles", None),
            (
                "weapons/accessories",
                Some(("weapons/weapons", "Ares Alpha")),
            ),
            ("weapons/mods", Some(("weapons/weapons", "Ares Alpha"))),
            ("armor/mods", Some(("armor/armors", "Armor Jacket"))),
            ("vehicles/mods", Some(("vehicles/vehicles", ""))),
        ];
        let (mut bought, mut parts, mut failed) = (0, 0, vec![]);
        for edition in [Edition::SR4, Edition::SR5] {
            for (kind, holder) in kinds {
                let holder = match holder {
                    None => None,
                    Some((kind, name)) => {
                        // Any vehicle will do; the editions have none in common.
                        let first = list(&pool, edition, kind).await.unwrap().remove(0).name;
                        let name = if name.is_empty() { &first } else { name };
                        let holder = ask(&pool, edition, &order(kind, name, 1), None).await;
                        Some(holder.unwrap().item)
                    }
                };
                for listing in list(&pool, edition, kind).await.unwrap() {
                    let order = order(kind, &listing.name, 1);
                    match ask(&pool, edition, &order, holder.as_ref()).await {
                        Ok(offer) => {
                            bought += 1;
                            parts += offer.item.children.len();
                        }
                        Err(e) => failed.push(format!("{edition} {kind}: {e}")),
                    }
                }
            }
        }
        println!("{bought} items with {parts} parts");
        assert!(bought > 7_000 && parts > 2_000);
        assert!(failed.is_empty(), "{}: {}", failed.len(), failed.join("\n"));
    }
}
