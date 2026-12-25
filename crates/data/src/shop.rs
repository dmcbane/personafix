//! Buying things from the catalogue.

use personafix_core::engine::{
    effects::{Context, compile},
    expr::{self, Cost},
    fit, vehicles,
};
use personafix_core::model::{
    augmentations::AugmentationGrade,
    character::CharacterDraft,
    edition::Edition,
    items::{Grade, Grades, OwnedItem, find_mut},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult,
    choices::{Pick, options},
    vehicles as mounts,
};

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
pub(crate) async fn entry(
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
    /// Where on a weapon it goes, one of [`Offer::mounts`]. "": wherever there is room.
    #[serde(default)]
    pub mount: String,
    #[serde(default = "one")]
    pub quantity: f64,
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
    pub pick: Option<Pick>,
    /// Free places for it on the weapon, if it needs one and can go in several.
    pub mounts: Vec<String>,
    /// "12R"; empty if it isn't known. Only for vehicles and what is fitted in them.
    pub availability: String,
    /// What it comes with that has to be added by hand.
    pub notes: Vec<String>,
}

/// An item from the catalogue, ready to be owned, with the parts it comes with. `holder_id`
/// is the item it would be fitted in; `new_id` must give a new id each time.
pub async fn offer(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    order: &Order,
    holder_id: Option<&str>,
    new_id: &mut (dyn FnMut() -> String + Send),
) -> DataResult<Offer> {
    let name = &order.name;
    let kind = match order.kind.as_str() {
        UNDERBARREL => "weapons/weapons",
        kind => kind,
    };
    let edition = draft.edition;
    let mut after = draft.clone();
    let mut holder = match holder_id {
        None => None,
        Some(id) => Some(find_mut(&mut after.items, id).ok_or_else(|| {
            DataError::Invalid(format!("the item {name} would go in isn't there any more"))
        })?),
    };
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
    let rating_range = rating_range(&data, order, holder.as_deref(), draft)?;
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

    let mut choice = order.choice.clone();
    let mut children = match kind {
        vehicles::VEHICLE => mounts::included_mounts(pool, edition, &data, new_id).await?,
        vehicles::MOUNT => {
            let (chosen, options) =
                mounts::build_mount(pool, draft, name, holder_id, &choice, new_id).await?;
            choice = chosen;
            options
        }
        _ => vec![],
    };
    for part in comes_with(&data, kind) {
        let (catalog_id, mut data) = entry(pool, edition, part.kind, &part.name).await?;
        data["cost"] = Value::from("0");
        if part.kind == "weapons/accessories" {
            // Built in, unless it's said to take a mount.
            data["mount"] = Value::from(part.mount);
        }
        let mut within = vec![];
        for inner in comes_with(&data, part.kind) {
            // Only what is part of an accessory; nothing in the data goes deeper.
            if part.kind != "weapons/accessories" {
                break;
            }
            let (catalog_id, mut data) = entry(pool, edition, inner.kind, &inner.name).await?;
            data["cost"] = Value::from("0");
            within.push(OwnedItem {
                id: new_id(),
                kind: inner.kind.to_string(),
                catalog_id,
                name: inner.name,
                rating: inner.rating.unwrap_or(0),
                choice: inner.choice,
                included: true,
                wireless: starts_wireless(inner.kind, edition),
                data,
                ..Default::default()
            });
        }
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
            wireless: starts_wireless(part.kind, edition),
            data,
            children: within,
            ..Default::default()
        });
    }
    if kind == vehicles::VEHICLE {
        mounts::arm(&mut children);
    }
    let ungraded = text(&data, "forcegrade") == "None";
    let mut pick = options(pool, edition, &data).await?;
    if let Some(pick) = &mut pick {
        pick.options.extend(own_weapons(draft, &data));
    }
    let essence = essence * grade.as_ref().map_or(1.0, |g| g.essence);
    let mut item = OwnedItem {
        id: new_id(),
        kind: kind.to_string(),
        catalog_id,
        name: name.clone(),
        rating: rating.into(),
        grade,
        quantity: order.quantity,
        choice,
        wireless: starts_wireless(kind, edition),
        data,
        children,
        ..Default::default()
    };
    let gun = holder.as_deref().filter(|h| h.kind == "weapons/weapons");
    let mut mounts = gun.map_or(vec![], |gun| fit::weapons::open_mounts(gun, &item));
    if mounts.contains(&order.mount) {
        item.data["mount"] = Value::from(order.mount.clone());
    } else if !order.mount.is_empty() {
        let mount = &order.mount;
        return Err(DataError::Invalid(format!(
            "{name} can't go on the mount {mount}"
        )));
    }
    if mounts.len() < 2 {
        mounts.clear();
    }
    let unknown = gun.map_or(Default::default(), |gun| fit::weapons::suited(gun, &item).1);
    // Priced as part of the character: what it is in, and qualities, can change the price.
    let fitted = holder.is_some();
    match &mut holder {
        Some(holder) => holder.children.push(item.clone()),
        None => after.items.push(item.clone()),
    }
    let (before, known) = draft.items_price();
    let (cost, problems) = after.items_price();
    if let Some(problem) = problems.into_iter().find(|p| !known.contains(p)) {
        return Err(DataError::Invalid(format!("no price for {problem}")));
    }
    let cost = cost - before;
    let vehicle = holder_id.and_then(|id| mounts::vehicle_of(&draft.items, id));
    let availability = match item.file() {
        // As the data has it, if it can't be worked out: one entry is "24FF".
        "vehicles" => mounts::availability(&item, vehicle, edition)
            .unwrap_or_else(|_| item.field("avail").to_string()),
        _ => String::new(),
    };
    let mut notes: Vec<String> = data_of_picks(&item.data)
        .map(|category| format!("Comes with your pick of {category}: add it yourself."))
        .collect();
    if unknown.contains("specialmodificationlimit") {
        notes.push(
            "Needs a quality that allows special modifications: check that yourself.".to_string(),
        );
    }
    if item.file() == "vehicles" && !text(&item.data, "limit").is_empty() {
        notes.push(format!("For {}.", text(&item.data, "limit")));
    }
    let full = fit::problems(&draft.items, edition);
    let too_much = fit::problems(&after.items, edition).into_iter();
    notes.extend(too_much.filter(|p| !full.contains(p)));
    Ok(Offer {
        item,
        cost,
        price_range,
        // Parts fit in the Essence their holder costs.
        essence: match fitted {
            false => (essence * 100.0 + 1e-6).floor() as i32,
            true => 0,
        },
        rating_range,
        ungraded,
        pick,
        mounts,
        availability,
        notes,
    })
}

/// SR5 weapons and what is on them have their wireless on unless it's turned off.
fn starts_wireless(kind: &str, edition: Edition) -> bool {
    edition != Edition::SR4 && kind.starts_with("weapons/")
}

/// Weapons the character has, for something that asks for one of them.
fn own_weapons(draft: &CharacterDraft, data: &Value) -> Vec<String> {
    fn add(items: &[OwnedItem], melee: bool, out: &mut Vec<String>) {
        for item in items.iter().filter(|i| i.file() != "vehicles") {
            let fits = !melee || item.field("type") == "Melee";
            if item.kind == "weapons/weapons" && fits && !out.contains(&item.name) {
                out.push(item.name.clone());
            }
            add(&item.children, melee, out);
        }
    }
    let asked = ["weaponspecificdice", "selectweapon"];
    let asked = asked.iter().find_map(|tag| data["bonus"].get(tag));
    let mut out = vec![];
    if let Some(node) = asked {
        add(&draft.items, node["@type"] == "Melee", &mut out);
    }
    out
}

/// Whether its bonuses ask for something to be picked.
pub(crate) fn needs_choice(data: &Value, edition: Edition) -> bool {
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
    /// It asks for something to be picked.
    pub pick: Option<Pick>,
}

/// `kind` is "qualities/qualities" or "powers/powers".
pub async fn describe(
    pool: &SqlitePool,
    edition: Edition,
    kind: &str,
    name: &str,
) -> DataResult<Trait> {
    describe_from(pool, edition, kind, name, "").await
}

/// The same from one book, where two have one of that name.
pub async fn describe_from(
    pool: &SqlitePool,
    edition: Edition,
    kind: &str,
    name: &str,
    source: &str,
) -> DataResult<Trait> {
    let mut data = entry(pool, edition, kind, name).await?.1;
    if !source.is_empty() && text(&data, "source") != source {
        let all = catalogue(pool, edition, kind).await?.into_iter();
        let mut named = all.filter(|(l, _)| l.name == name && l.source == source);
        if let Some((_, own)) = named.next() {
            data = own;
        }
    }
    Ok(Trait {
        pick: options(pool, edition, &data).await?,
        data,
    })
}

/// Lowest and highest rating; None if the item has no rating.
fn rating_range(
    data: &Value,
    order: &Order,
    holder: Option<&OwnedItem>,
    draft: &CharacterDraft,
) -> DataResult<Option<(u8, u8)>> {
    let (agility, strength) = draft.price_modifiers().limb_max.unwrap_or((6.0, 6.0));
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
    // The first of a name counts: a vehicle's numbers with what is fitted already.
    let vehicle = holder.filter(|h| h.kind == vehicles::VEHICLE);
    let mut vars = vehicle.map_or(vec![], |v| {
        vehicles::variables(v, draft.edition, None).to_vec()
    });
    vars.extend([
        ("Parent Rating", holder.map_or(0.0, |h| h.rating.into())),
        ("AGIMinimum", limb_min("minagility")),
        ("STRMinimum", limb_min("minstrength")),
        ("AGIMaximum", agility),
        ("STRMaximum", strength),
        ("Body", stat("body")),
        ("Seats", stat("seats")),
        ("Handling", stat("handling")),
        ("Speed", stat("speed")),
        ("Acceleration", stat("accel")),
        ("Armor", stat("armor")),
        ("Sensor", stat("sensor")),
        // Wheels: how many there are isn't in the data.
        ("qty", 20.0),
    ]);
    let limit = |field: &str| match text(data, field) {
        "" => Ok(None),
        text => expr::evaluate(text, vars.as_slice())
            .map(|v| Some(v.clamp(0.0, 255.0) as u8))
            .map_err(|e| DataError::Invalid(format!("{}: {field}: {e}", order.name))),
    };
    // Armor mods call it maxrating.
    let max = limit("rating")?.or(limit("maxrating")?);
    let Some(max) = max.filter(|r| *r > 0) else {
        return Ok(None);
    };
    // Formulas can name a limit that this vehicle is above already.
    let highest = vehicle.and_then(|v| vehicles::highest_rating(v, data));
    let max = highest.map_or(max, |h| max.min(h as u8));
    let min = limit("minrating")?.unwrap_or(1).clamp(1, max);
    Ok(Some((min, max)))
}

/// Categories the player picks a part from, which comes with the item.
fn data_of_picks(data: &Value) -> impl Iterator<Item = &str> {
    let picks = data.pointer("/selectmodsfromcategory/category");
    picks.and_then(Value::as_str).into_iter()
}

struct Part {
    kind: &'static str,
    name: String,
    rating: Option<i32>,
    choice: String,
    mount: String,
}

/// The parts an item's data says it is sold with.
fn comes_with(data: &Value, kind: &str) -> Vec<Part> {
    let lists: &[(&str, &str, &'static str)] = match kind {
        "weapons/weapons" => &[
            ("accessories", "accessory", "weapons/accessories"),
            ("mods", "mod", "weapons/mods"),
            ("underbarrels", "underbarrel", "weapons/weapons"),
            ("", "addweapon", "weapons/weapons"),
        ],
        "weapons/accessories" => &[
            ("gears", "usegear", "gear/gears"),
            ("addunderbarrels", "weapon", "weapons/weapons"),
        ],
        "armor/armors" => &[
            ("mods", "name", "armor/mods"),
            ("gears", "usegear", "gear/gears"),
            ("", "addweapon", "weapons/weapons"),
        ],
        "vehicles/vehicles" => &[
            ("mods", "name", "vehicles/mods"),
            ("gears", "gear", "gear/gears"),
            ("weapons", "weapon", "weapons/weapons"),
        ],
        "gear/gears" => &[
            ("gears", "usegear", "gear/gears"),
            ("", "addweapon", "weapons/weapons"),
        ],
        "cyberware/cyberwares" | "bioware/biowares" => &[
            ("subsystems", "cyberware", "cyberware/cyberwares"),
            ("subsystems", "bioware", "bioware/biowares"),
            ("gears", "usegear", "gear/gears"),
            ("", "addweapon", "weapons/weapons"),
            ("", "addvehicle", "vehicles/vehicles"),
        ],
        _ => &[],
    };
    let mut out = vec![];
    for (list, element, kind) in lists {
        let within = if list.is_empty() {
            Some(data)
        } else {
            data.get(list)
        };
        let entries = match within.and_then(|l| l.get(element)) {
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
            if let Some(name) = own(named).filter(|n| !n.is_empty()) {
                out.push(Part {
                    kind,
                    name,
                    rating: detail("rating").and_then(|r| r.parse().ok()),
                    choice: detail("select").unwrap_or_default(),
                    mount: detail("mount").unwrap_or_default(),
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

/// Weapons to fit below another, in place of a catalogue kind.
pub const UNDERBARREL: &str = "weapons/underbarrel";

fn goes_below(data: &Value, edition: Edition) -> bool {
    // SR4 doesn't say which do.
    let elsewhere = ["Vehicle Weapons", "Gear", "Throwing Weapons"];
    match edition {
        Edition::SR4 => {
            text(data, "type") == "Ranged"
                && text(data, "useskill") != "Throwing Weapons"
                && !elsewhere.contains(&text(data, "category"))
        }
        _ => !text(data, "mount").is_empty(),
    }
}

/// Everything of one kind that can be bought.
pub async fn list(pool: &SqlitePool, edition: Edition, kind: &str) -> DataResult<Vec<Listing>> {
    let below = kind == UNDERBARREL;
    let kind = if below { "weapons/weapons" } else { kind };
    let all = catalogue(pool, edition, kind).await?.into_iter();
    let all = all.filter(|(_, data)| !below || goes_below(data, edition));
    Ok(all.map(|(listing, _)| listing).collect())
}

/// The same with the data of each.
pub(crate) async fn catalogue(
    pool: &SqlitePool,
    edition: Edition,
    kind: &str,
) -> DataResult<Vec<(Listing, Value)>> {
    let below = kind == UNDERBARREL;
    let kind = if below { "weapons/weapons" } else { kind };
    let rows: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT name, category, source, data_json FROM catalog \
         WHERE edition = ? AND kind = ? ORDER BY name, rowid",
    )
    .bind(edition.to_string())
    .bind(kind)
    .fetch_all(pool)
    .await?;
    let mut out: Vec<(Listing, Value)> = vec![];
    for (name, category, source, json) in rows {
        let data: Value =
            serde_json::from_str(&json).map_err(|e| DataError::Invalid(format!("{name}: {e}")))?;
        // Items marked hidden only come with something else. Orders go by name, so list it once.
        if data.get("hide").is_some() || out.last().is_some_and(|(l, _)| l.name == name) {
            continue;
        }
        let listing = Listing {
            name,
            category,
            source,
        };
        out.push((listing, data));
    }
    Ok(out)
}

pub(crate) fn text<'a>(data: &'a Value, field: &str) -> &'a str {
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
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    pub(crate) async fn game() -> SqlitePool {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
        SqlitePool::connect(&format!("sqlite:{path}?mode=ro"))
            .await
            .unwrap()
    }

    pub(crate) fn order(kind: &str, name: &str, rating: u8) -> Order {
        Order {
            kind: kind.to_string(),
            name: name.to_string(),
            rating,
            grade: None,
            price: None,
            choice: String::new(),
            mount: String::new(),
            quantity: 1.0,
        }
    }

    pub(crate) fn human(edition: Edition) -> CharacterDraft {
        let json = json!({
            "name": "", "edition": edition, "metatype": "Human", "racial_limits": null,
            "attributes": {
                "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 3, "logic": 3,
                "intuition": 3, "charisma": 3, "edge": 3, "essence": 600,
                "magic": null, "resonance": null,
            },
            "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
            "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
            "gear": [], "vehicles": [], "priority_selection": null,
            "creation_points_spent": 0, "nuyen_spent": 0,
        });
        serde_json::from_value(json).unwrap()
    }

    pub(crate) async fn ask(
        pool: &SqlitePool,
        draft: &CharacterDraft,
        order: &Order,
        holder: Option<&str>,
    ) -> DataResult<Offer> {
        let mut n = 0;
        let mut id = || {
            n += 1;
            format!("{}-{n}", order.name)
        };
        offer(pool, draft, order, holder, &mut id).await
    }

    /// Buys it, and gives its id.
    pub(crate) async fn add(
        pool: &SqlitePool,
        draft: &mut CharacterDraft,
        order: &Order,
        holder: Option<&str>,
    ) -> String {
        let item = ask(pool, draft, order, holder).await.unwrap().item;
        let id = item.id.clone();
        match holder {
            Some(holder) => find_mut(&mut draft.items, holder)
                .unwrap()
                .children
                .push(item),
            None => draft.items.push(item),
        }
        id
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
            let offer = ask(&pool, &human(edition), &wired, None).await.unwrap();
            assert_eq!((offer.cost, offer.essence), expected, "{edition} {grade:?}");
        }
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn parts_are_priced_by_what_they_go_in() {
        let (pool, mut draft) = (game().await, human(Edition::SR5));
        let ware = "cyberware/cyberwares";
        let mut arm = order(ware, "Obvious Full Arm", 0);
        arm.grade = Some(AugmentationGrade::Used);
        assert_eq!(ask(&pool, &draft, &arm, None).await.unwrap().cost, 11_250.0);
        let arm = add(&pool, &mut draft, &arm, None).await;
        let agility = order(ware, "Customized Agility", 6);
        let agility = ask(&pool, &draft, &agility, Some(&arm)).await.unwrap();
        // Three steps above the limb's own 3, at the arm's grade.
        assert_eq!((agility.cost, agility.essence), (11_250.0, 0));
        assert_eq!(agility.rating_range, Some((4, 6)));
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn parts_of_parts_are_priced() {
        let (pool, mut draft) = (game().await, human(Edition::SR5));
        let gun = order("weapons/weapons", "Ares Alpha", 0);
        let gun = add(&pool, &mut draft, &gun, None).await;
        let scope = order("weapons/accessories", "Imaging Scope", 0);
        let scope = add(&pool, &mut draft, &scope, Some(&gun)).await;
        let vision = order("gear/gears", "Low Light", 0);
        let offer = ask(&pool, &draft, &vision, Some(&scope)).await.unwrap();
        assert!(offer.cost > 0.0);
        let gone = ask(&pool, &draft, &vision, Some("nothing")).await;
        assert!(gone.is_err());
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn accessories_go_on_a_free_mount() {
        let (pool, mut draft) = (game().await, human(Edition::SR5));
        let gun = order("weapons/weapons", "Ares Alpha", 0);
        let gun = add(&pool, &mut draft, &gun, None).await;
        // Its own launcher and smartgun system are built in.
        assert!(fit::problems(&draft.items, Edition::SR5).is_empty());
        let kind = "weapons/accessories";
        let mut laser = order(kind, "Laser Sight", 0);
        let offer = ask(&pool, &draft, &laser, Some(&gun)).await.unwrap();
        assert_eq!(offer.mounts, ["Top", "Under"]);
        assert!(offer.item.wireless);
        laser.mount = "Top".to_string();
        let offer = ask(&pool, &draft, &laser, Some(&gun)).await.unwrap();
        assert_eq!(offer.item.data["mount"], "Top");
        add(&pool, &mut draft, &laser, Some(&gun)).await;
        let scope = order(kind, "Imaging Scope", 0);
        let offer = ask(&pool, &draft, &scope, Some(&gun)).await.unwrap();
        assert!(
            offer.notes[0].contains("no free mount"),
            "{:?}",
            offer.notes
        );
        assert_eq!(offer.item.children.len(), 2);
        assert!(ask(&pool, &draft, &laser, Some(&gun)).await.is_err());

        let below = list(&pool, Edition::SR5, UNDERBARREL).await.unwrap();
        assert!(below.iter().any(|l| l.name == "Underbarrel Shotgun"));
        assert!(below.len() < 20);
        let shotgun = order(UNDERBARREL, "Underbarrel Shotgun", 0);
        let offer = ask(&pool, &draft, &shotgun, Some(&gun)).await.unwrap();
        assert_eq!(offer.item.kind, "weapons/weapons");
        assert!(offer.notes.is_empty(), "{:?}", offer.notes);
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn weapon_choices_are_offered() {
        let (pool, mut draft) = (game().await, human(Edition::SR5));
        add(
            &pool,
            &mut draft,
            &order("weapons/weapons", "Katana", 0),
            None,
        )
        .await;
        add(
            &pool,
            &mut draft,
            &order("weapons/weapons", "Ares Alpha", 0),
            None,
        )
        .await;
        let pick = async |edition, kind: &str, name: &str| {
            let draft = match edition {
                Edition::SR5 => draft.clone(),
                _ => human(edition),
            };
            let offer = ask(&pool, &draft, &order(kind, name, 1), None).await;
            offer.unwrap().pick.unwrap()
        };
        let focus = pick(Edition::SR5, "gear/gears", "Weapon Focus").await;
        assert_eq!(focus.options, ["Katana"]);
        let apds = pick(Edition::SR5, "gear/gears", "Ammo: APDS").await;
        assert!(apds.options.contains(&"Heavy Pistols".to_string()) && !apds.open);
        assert!(!apds.options.contains(&"Bows".to_string()));
        let apds = pick(Edition::SR4, "gear/gears", "Ammo: APDS").await;
        assert!(apds.options.contains(&"Assault Rifles".to_string()));
        for (kind, name, expected) in [
            ("powers/powers", "Critical Strike", "Unarmed Combat"),
            ("powers/powers", "Enhanced Accuracy (skill)", "Pistols"),
            ("cyberware/cyberwares", "Cyberlimb Optimization", "Blades"),
        ] {
            let pick = describe(&pool, Edition::SR5, kind, name)
                .await
                .unwrap()
                .pick;
            let pick = pick.unwrap();
            assert!(
                !pick.open && pick.options.contains(&expected.to_string()),
                "{name}"
            );
        }
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn a_trolls_lifestyle_costs_double() {
        let (pool, mut troll) = (game().await, human(Edition::SR5));
        let low = order("lifestyles/lifestyles", "Low", 0);
        assert_eq!(ask(&pool, &troll, &low, None).await.unwrap().cost, 2_000.0);
        let all = crate::metatypes::list(&pool, Edition::SR5).await.unwrap();
        let found = all
            .into_iter()
            .find(|o| o.limits.metatype.to_string() == "Troll");
        troll.racial_limits = found.map(|o| o.limits);
        assert_eq!(ask(&pool, &troll, &low, None).await.unwrap().cost, 4_000.0);
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn vehicles_come_with_mounts_and_weapons() {
        let (pool, draft) = (game().await, human(Edition::SR5));
        let duelist = order("vehicles/vehicles", "Ares Duelist (Medium)", 0);
        let offer = ask(&pool, &draft, &duelist, None).await.unwrap();
        let count = |kind| {
            offer
                .item
                .children
                .iter()
                .filter(|c| c.kind == kind)
                .count()
        };
        assert_eq!(count("vehicles/weaponmounts"), 2);
        assert_eq!(count("weapons/weapons"), 0, "they are in the mounts");
        let survivalist = order("armor/armors", "Ares Armored Survivalist", 0);
        let offer = ask(&pool, &draft, &survivalist, None).await.unwrap();
        assert!(offer.notes[0].contains("Custom Liners"));
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn traits_say_whether_they_need_a_choice() {
        let (pool, kind) = (game().await, "qualities/qualities");
        let picked = describe(&pool, Edition::SR5, kind, "Exceptional Attribute").await;
        assert!(picked.unwrap().pick.is_some());
        let plain = describe(&pool, Edition::SR5, kind, "Ambidextrous").await;
        assert!(!plain.unwrap().pick.is_some());
        assert!(describe(&pool, Edition::SR5, kind, "Nope").await.is_err());
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn chosen_prices_stay_in_range() {
        let pool = game().await;
        let draft = human(Edition::SR5);
        let clothes = order("armor/armors", "Clothing", 0);
        let offer = ask(&pool, &draft, &clothes, None).await.unwrap();
        let (min, max) = offer.price_range.unwrap();
        assert_eq!(offer.cost, min);
        let mut dear = clothes.clone();
        dear.price = Some(max as i64 + 1);
        let offer = ask(&pool, &draft, &dear, None).await.unwrap();
        assert_eq!(offer.cost, max);
        let mut fixed = order("weapons/weapons", "Ares Predator V", 0);
        fixed.price = Some(1);
        assert!(ask(&pool, &draft, &fixed, None).await.is_err());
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
            ("vehicles/weaponmounts", Some(("vehicles/vehicles", ""))),
        ];
        let (mut bought, mut parts, mut failed) = (0, 0, vec![]);
        for edition in [Edition::SR4, Edition::SR5] {
            for (kind, holder) in kinds {
                let mut draft = human(edition);
                let holder = match holder {
                    None => None,
                    Some((kind, name)) => {
                        // Any vehicle will do; the editions have none in common.
                        let first = list(&pool, edition, kind).await.unwrap().remove(0).name;
                        let name = if name.is_empty() { &first } else { name };
                        Some(add(&pool, &mut draft, &order(kind, name, 1), None).await)
                    }
                };
                for listing in list(&pool, edition, kind).await.unwrap() {
                    let order = order(kind, &listing.name, 1);
                    match ask(&pool, &draft, &order, holder.as_deref()).await {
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
