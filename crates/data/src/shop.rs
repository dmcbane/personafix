//! Buying things from the catalogue.

use personafix_core::engine::{
    ai, availability,
    critter::POWER,
    drugs::DRUG,
    effects::{Context, compile},
    expr::{self, Cost},
    fit,
    market::{self, Dealer},
    may_take, qualities, vehicles,
};
use personafix_core::model::said::{self, Said, word};
use personafix_core::model::{
    character::CharacterDraft,
    edition::Edition,
    items::{Grade, Grades, OwnedItem, find, find_mut},
};
use personafix_core::say;
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult, catalog,
    choices::{Pick, options},
    critter,
    drugs::{self, Recipe},
    house_shop::{self, Special},
    sr6_shop, vehicles as mounts,
};

/// An item's id and data.
pub(crate) async fn entry(
    pool: &SqlitePool,
    edition: Edition,
    kind: &str,
    name: &str,
) -> DataResult<(String, Value)> {
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT id, data_json FROM catalog WHERE edition = ? AND kind = ? AND name = ? \
         ORDER BY json_extract(data_json, ?) IS NOT NULL, rowid",
    )
    .bind(edition.to_string())
    .bind(kind)
    .bind(name)
    .bind(format!("$.\"{}\"", catalog::UNSELECTED))
    .fetch_optional(pool)
    .await?;
    let (id, json) = row.ok_or_else(|| not_there(edition, kind, name))?;
    Ok((id, catalog::unmarked(catalog::read(name, &json)?)))
}

/// The one ordered: by its id if that's given, as some share a name.
pub(crate) async fn ordered(
    pool: &SqlitePool,
    edition: Edition,
    kind: &str,
    order: &Order,
) -> DataResult<(String, Value)> {
    if let Some(recipe) = &order.recipe {
        let data = drugs::make(pool, edition, &order.name, recipe).await?;
        return Ok((String::new(), data));
    }
    if order.id.is_empty() {
        return entry(pool, edition, kind, &order.name).await;
    }
    let row: Option<(String,)> =
        sqlx::query_as("SELECT data_json FROM catalog WHERE edition = ? AND kind = ? AND id = ?")
            .bind(edition.to_string())
            .bind(kind)
            .bind(&order.id)
            .fetch_optional(pool)
            .await?;
    let name = &order.name;
    let (json,) = row.ok_or_else(|| not_there(edition, kind, name))?;
    let data = catalog::unmarked(catalog::read(name, &json)?);
    Ok((order.id.clone(), data))
}

/// What the black market calls the things in a category: "Drugs,Software".
async fn trades(
    pool: &SqlitePool,
    edition: Edition,
    kind: &str,
    category: &str,
) -> DataResult<String> {
    let file = match kind {
        // Its own list says nothing about the black market.
        DRUG => "gear",
        _ => kind.split('/').next().unwrap_or_default(),
    };
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT data_json FROM catalog WHERE edition = ? AND name = ? AND kind IN (?, ?)",
    )
    .bind(edition.to_string())
    .bind(category)
    .bind(format!("{file}/categories"))
    .bind(format!("{file}/modcategories"))
    .fetch_all(pool)
    .await?;
    for (json,) in rows {
        let data: Value = serde_json::from_str(&json)
            .map_err(|e| DataError::Invalid(format!("category {category}: {e}")))?;
        if let Some(trades) = data["@blackmarket"].as_str() {
            return Ok(trades.to_string());
        }
    }
    Ok(String::new())
}

/// What the player asks for.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    /// Catalogue kind, such as "gear/gears".
    pub kind: String,
    pub name: String,
    /// Catalogue id. "": the first of that name.
    #[serde(default)]
    pub id: String,
    /// Ignored if the item has none.
    #[serde(default)]
    pub rating: u8,
    /// Of augmentations, one of [`Offer::grades`]; another becomes the first of those.
    #[serde(default)]
    pub grade: Option<String>,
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
    /// From one of [`Offer::dealers`].
    #[serde(default)]
    pub dealer: String,
    /// For a drug made to order instead of one from the catalogue.
    #[serde(default)]
    pub recipe: Option<Recipe>,
    /// By a character in play, not a new one.
    #[serde(default)]
    pub career: bool,
    #[serde(default)]
    pub special: Special,
}

impl Order {
    /// One of the first of this name, with nothing chosen.
    pub fn of(kind: &str, name: &str) -> Order {
        Order {
            kind: kind.to_string(),
            name: name.to_string(),
            id: String::new(),
            rating: 1,
            grade: None,
            price: None,
            choice: String::new(),
            mount: String::new(),
            quantity: 1.0,
            dealer: String::new(),
            recipe: None,
            career: false,
            special: Special::default(),
        }
    }
}

fn one() -> f64 {
    1.0
}

/// An item as the player would buy it, to look at first or to add.
#[derive(Debug, Clone, Serialize)]
pub struct Offer {
    pub item: OwnedItem,
    /// What else comes with it, as items of their own.
    pub also: Vec<OwnedItem>,
    /// What it adds to the price of everything, in nuyen.
    pub cost: f64,
    /// Lowest and highest price, if the player may choose one.
    pub price_range: Option<(f64, f64)>,
    /// In hundredths, with the grade counted. 0 for ordinary gear.
    pub essence: i32,
    /// None: it has no rating.
    pub rating_range: Option<(u8, u8)>,
    /// Grades it can have. Empty for genetic work and ordinary gear.
    pub grades: Vec<String>,
    /// It asks for something to be picked, such as an attribute.
    pub pick: Option<Pick>,
    /// Free places for it on the weapon, if it needs one and can go in several.
    pub mounts: Vec<String>,
    /// "12R"; empty if it isn't known.
    pub availability: String,
    /// Those who'd take 10% off, by name.
    pub dealers: Vec<String>,
    /// Why the character can't have it. Empty: it can.
    pub blocked: Vec<Said>,
    /// What it comes with that has to be added by hand.
    pub notes: Vec<Said>,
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
    if draft.edition == Edition::SR6 {
        return sr6_shop::offer(pool, draft, order, holder_id, new_id).await;
    }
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
            DataError::from(say!(
                "the item {name} would go in isn't there any more",
                name = said::name(kind, name)
            ))
        })?),
    };
    let (catalog_id, mut data) = ordered(pool, edition, kind, order).await?;
    let judged = may_take::reasons(draft, kind, &data, holder_id, order.career);
    if kind == DRUG {
        drugs::complete(pool, edition, &mut data).await?;
    }
    if kind == POWER {
        critter::price(pool, draft, &mut data).await?;
    }
    if kind == ai::PROGRAM && draft.edition == Edition::SR5 {
        data["karma"] = Value::from(ai::karma(text(&data, "category"), draft.rules()).to_string());
    }
    order.special.apply(draft, kind, &mut data)?;
    let mut allowed = vec![];
    let grade = match &order.grade {
        Some(wanted) => {
            let file = kind.split('/').next().unwrap_or_default();
            let mut found = grades(pool, edition).await?;
            let mut all: Vec<(f64, String)> = (found.iter())
                .filter(|((of, _), _)| of == file)
                .map(|((_, name), grade)| (grade.cost, name.clone()))
                .collect();
            all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let all: Vec<String> = all.into_iter().map(|(_, name)| name).collect();
            allowed = market::grades(draft, file, &data, &all);
            let plain = |name: &&String| name.starts_with("Standard");
            let first = allowed.iter().find(plain).or(allowed.first());
            match allowed.iter().find(|g| *g == wanted).or(first) {
                Some(name) => found.remove(&(file.to_string(), name.clone())),
                None if text(&data, "forcegrade") == "None" => None,
                None => {
                    return Err(say!(
                        "a quality rules out {name}: there is no grade of it left",
                        name = said::name(kind, name)
                    )
                    .into());
                }
            }
        }
        None => None,
    };
    // A drug's rating is how addictive it is.
    let rating_range = match kind {
        DRUG => None,
        _ => rating_range(&data, order, holder.as_deref(), draft, None)?,
    };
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
    if let Some(price) = order.price {
        let (min, max) = price_range.ok_or_else(|| fixed_price(kind, name))?;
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
    let mut parts = comes_with(&data, kind);
    if kind == "lifestyles/lifestyles" && !house_shop::has_grids(draft) {
        parts.clear();
    }
    for part in parts {
        let (catalog_id, mut data) = entry(pool, edition, part.kind, &part.name).await?;
        data["cost"] = Value::from("0");
        if part.kind == "lifestyles/qualities" {
            data["lifestylequalitysource"] = Value::from("BuiltIn");
        }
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
    children.extend(house_shop::program_parts(pool, draft, &data, order, rating, new_id).await?);
    let mut pick = options(pool, edition, &data).await?;
    if let Some(pick) = &mut pick {
        if let Some(licences) = house_shop::licences(pool, draft, &data).await? {
            pick.options = licences;
        }
        pick.options.extend(own_weapons(draft, &data));
    }
    // Accessories and the like are sold with what they go on.
    let category = match text(&data, "category") {
        "" => holder.as_deref().map_or("", |h| h.field("category")),
        category => category,
    }
    .to_string();
    let trades = trades(pool, edition, kind, &category).await?;
    let dealers = market::dealers(draft, kind, &category, &trades);
    let dealer = dealers.iter().find(|d| dealer_name(**d) == order.dealer);
    if dealer.is_none() && !order.dealer.is_empty() {
        return Err(say!(
            "{dealer} can't get {name} for less",
            dealer = said::name("", &order.dealer),
            name = said::name(kind, name)
        )
        .into());
    }
    if dealer == Some(&Dealer::Vehicles) {
        data["dealerconnection"] = Value::from("True");
    }
    let mut item = OwnedItem {
        id: new_id(),
        kind: kind.to_string(),
        catalog_id,
        discounted: matches!(dealer, Some(Dealer::BlackMarket | Dealer::Contact)),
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
        return Err(no_mount(&item, mount));
    }
    if mounts.len() < 2 {
        mounts.clear();
    }
    // Priced as part of the character: what it is in, and qualities, can change the price.
    let fitted = holder.is_some();
    match &mut holder {
        Some(holder) => holder.children.push(item.clone()),
        None => after.items.push(item.clone()),
    }
    let (before, known) = draft.items_price();
    let (cost, problems) = after.items_price();
    if let Some(problem) = problems.into_iter().find(|p| !known.contains(p)) {
        return Err(no_price(&problem));
    }
    let cost = cost - before;
    let vehicle = holder_id.and_then(|id| mounts::vehicle_of(&draft.items, id));
    let within = holder_id.and_then(|id| find(&draft.items, id));
    let availability = availability::total(&item, within, vehicle, edition).map(|mut a| {
        if !a.is_modifier && !item.field("avail").is_empty() {
            a.value += availability::extra(draft, order.career);
        }
        availability::shown(a)
    });
    // As the data has it, if it can't be worked out.
    let availability = availability.unwrap_or_else(|_| item.field("avail").to_string());
    let untold = judged.unknown.iter().map(|what| {
        say!(
            "Look up whether it can be had: the app can't check \"{what}\".",
            what
        )
    });
    let mut notes: Vec<Said> = data_of_picks(&item.data)
        .map(|category| {
            say!(
                "Comes with your pick of {category}: add it yourself.",
                category = said::name("vehicles/modcategories", category)
            )
        })
        .collect();
    notes.extend(untold);
    notes.extend(qualities::special_modifications(&after.as_base()));
    if item.file() == "vehicles" && !text(&item.data, "limit").is_empty() {
        notes.push(say!(
            "For {whom}.",
            whom = said::name("", text(&item.data, "limit"))
        ));
    }
    let full = fit::problems(&draft.items, draft.rules());
    let too_much = fit::problems(&after.items, after.rules()).into_iter();
    notes.extend(too_much.filter(|p| !full.contains(p)));
    if !order.career {
        let known = availability::problems(draft);
        let new = availability::problems(&after).into_iter();
        notes.extend(new.filter(|p| !known.contains(p)));
    }
    Ok(Offer {
        item,
        also: vec![],
        cost,
        price_range,
        // Parts fit in the Essence their holder costs.
        essence: match fitted {
            false => draft.essence().essence.0 - after.essence().essence.0,
            true => 0,
        },
        rating_range,
        grades: allowed,
        pick,
        mounts,
        availability,
        dealers: dealers
            .iter()
            .map(|d| dealer_name(*d).to_string())
            .collect(),
        blocked: judged.blocked,
        notes,
    })
}

fn dealer_name(dealer: Dealer) -> &'static str {
    match dealer {
        Dealer::BlackMarket => "Black market contact",
        Dealer::Contact => "Contact for these goods",
        Dealer::Vehicles => "Vehicle dealer",
    }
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
        let all = catalog::everything(pool, edition, kind).await?.into_iter();
        let mut named = all.filter(|i| i.name == name && i.source == source);
        if let Some(own) = named.next() {
            data = catalog::unmarked(own.data);
        }
    }
    Ok(Trait {
        pick: options(pool, edition, &data).await?,
        data,
    })
}

/// Lowest and highest rating; None if the item has no rating.
/// `own` is the id of the item itself, if it is there already.
pub(crate) fn rating_range(
    data: &Value,
    order: &Order,
    holder: Option<&OwnedItem>,
    draft: &CharacterDraft,
    own: Option<&str>,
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
        vehicles::variables(v, draft.rules(), own).to_vec()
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
        // Powers of critters have a rating without a limit.
        "True" | "yes" => Ok(Some(20)),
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
        "lifestyles/lifestyles" => &[("freegrids", "freegrid", "lifestyles/qualities")],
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
    pub id: String,
    pub name: String,
    /// The name, with what tells it from others of that name.
    pub label: String,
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
    if edition == Edition::SR6 {
        return sr6_shop::list(pool, kind).await;
    }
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
    let mut all = every(pool, edition, kind).await?;
    all.retain(|(_, data)| catalog::is_offered(data));
    for same in all.chunk_by_mut(|a, b| a.0.name == b.0.name) {
        tell_apart(same);
    }
    Ok(all)
}

/// The same with what is in books that aren't in use, still marked: to look up what a character
/// has.
pub(crate) async fn every(
    pool: &SqlitePool,
    edition: Edition,
    kind: &str,
) -> DataResult<Vec<(Listing, Value)>> {
    let below = kind == UNDERBARREL;
    let kind = if below { "weapons/weapons" } else { kind };
    let rows: Vec<(String, String, String, String, String)> = sqlx::query_as(
        "SELECT id, name, category, source, data_json FROM catalog \
         WHERE edition = ? AND kind = ? ORDER BY name, rowid",
    )
    .bind(edition.to_string())
    .bind(kind)
    .fetch_all(pool)
    .await?;
    let mut out: Vec<(Listing, Value)> = vec![];
    for (id, name, category, source, json) in rows {
        let data: Value =
            serde_json::from_str(&json).map_err(|e| DataError::Invalid(format!("{name}: {e}")))?;
        // Items marked hidden only come with something else.
        if data.get("hide").is_some() {
            continue;
        }
        let listing = Listing {
            id,
            label: name.clone(),
            name,
            category,
            source,
        };
        out.push((listing, data));
    }
    Ok(out)
}

fn tell_apart(same: &mut [(Listing, Value)]) {
    if same.len() < 2 {
        return;
    }
    let details = [
        |l: &Listing| l.category.clone(),
        |l: &Listing| l.source.clone(),
    ];
    let differs = |detail: &&fn(&Listing) -> String| {
        let all: BTreeSet<String> = same.iter().map(|(l, _)| detail(l)).collect();
        all.len() == same.len()
    };
    let detail = details.map(|d| d as fn(&Listing) -> String);
    let detail = detail.iter().find(differs).copied();
    for (i, (listing, _)) in same.iter_mut().enumerate() {
        let what = detail.map_or_else(|| (i + 1).to_string(), |detail| detail(listing));
        listing.label = format!("{} ({what})", listing.name);
    }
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
                avail: number("avail")? as i32,
                name: name.clone(),
                bonus: data["bonus"].clone(),
            };
            let file = kind.split('/').next().unwrap_or_default().to_string();
            Ok(((file, name), grade))
        })
        .collect()
}

// -- What the player is told, in all editions --

fn not_there(edition: Edition, kind: &str, name: &str) -> DataError {
    say!(
        "no {edition} item '{name}' in {kind}",
        edition = edition.to_string(),
        name = said::name(kind, name),
        kind
    )
    .into()
}

pub(crate) fn fixed_price(kind: &str, name: &str) -> DataError {
    say!("{name} has a fixed price", name = said::name(kind, name)).into()
}

pub(crate) fn no_mount(item: &OwnedItem, mount: &str) -> DataError {
    say!(
        "{name} can't go on the mount {mount}",
        name = said::name(&item.kind, &item.name),
        mount = word(mount)
    )
    .into()
}

pub(crate) fn no_price(problem: &str) -> DataError {
    say!("no price for {problem}", problem).into()
}

pub(crate) fn gone() -> DataError {
    say!("the item isn't there any more").into()
}

pub(crate) fn no_holder() -> DataError {
    say!("the item it would go in isn't there any more").into()
}

pub(crate) fn no_grade(item: &OwnedItem, grade: &str) -> DataError {
    say!(
        "{name} can't be of the grade {grade}",
        name = said::name(&item.kind, &item.name),
        grade = said::name("", grade)
    )
    .into()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use personafix_core::model::qualities::Quality;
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
            id: String::new(),
            rating,
            grade: None,
            price: None,
            choice: String::new(),
            mount: String::new(),
            quantity: 1.0,
            dealer: String::new(),
            recipe: None,
            career: false,
            special: Special::default(),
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
        let pool = game().await;
        for (edition, rating, grade, expected) in [
            (Edition::SR4, 2, "Standard", (32_000.0, 300)),
            (Edition::SR4, 2, "Alphaware", (64_000.0, 240)),
            (Edition::SR4, 1, "Standard (Second-Hand)", (5_500.0, 240)),
            (Edition::SR5, 1, "Alphaware", (46_800.0, 160)),
        ] {
            let mut wired = order("cyberware/cyberwares", "Wired Reflexes", rating);
            wired.grade = Some(grade.to_string());
            let offer = ask(&pool, &human(edition), &wired, None).await.unwrap();
            assert_eq!((offer.cost, offer.essence), expected, "{edition} {grade:?}");
        }
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn items_of_one_name_can_both_be_bought() {
        let (pool, mut draft) = (game().await, human(Edition::SR5));
        let van = order("vehicles/vehicles", "GMC Bulldog Step-Van (Van)", 0);
        let van = add(&pool, &mut draft, &van, None).await;
        let all = list(&pool, Edition::SR5, "vehicles/mods").await.unwrap();
        let paints = all.iter().filter(|l| l.name == "Chameleon Coating");
        let mut costs = vec![];
        let mut labels = vec![];
        for paint in paints {
            let mut order = order("vehicles/mods", &paint.name, 1);
            order.id = paint.id.clone();
            let offer = ask(&pool, &draft, &order, Some(&van)).await.unwrap();
            assert_eq!(offer.item.catalog_id, paint.id);
            costs.push(offer.cost as i64);
            labels.push(paint.label.clone());
        }
        assert_eq!(labels.len(), 2);
        assert!(costs[0] != costs[1] && labels[0] != labels[1], "{labels:?}");
        let names: BTreeSet<_> = all.iter().map(|l| &l.label).collect();
        assert_eq!(names.len(), all.len());
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn availability_limits_and_contacts_count() {
        let (pool, mut draft) = (game().await, human(Edition::SR5));
        let bonus = |name: &str, bonus: Value, choice: &str| Quality {
            name: name.to_string(),
            choice: choice.to_string(),
            data: Some(json!({ "bonus": bonus })),
            ..Default::default()
        };
        let mut wired = order("cyberware/cyberwares", "Wired Reflexes", 2);
        wired.grade = Some("Betaware".to_string());
        let offer = ask(&pool, &draft, &wired, None).await.unwrap();
        assert_eq!(offer.availability, "16R"); // 12R and 4
        assert!(offer.notes[0].contains("can't have Betaware"));
        assert!(offer.notes[1].contains("up to 12"), "{:?}", offer.notes);
        assert!(offer.grades.contains(&"Used".to_string()));
        assert!(offer.dealers.is_empty());
        draft.qualities = vec![
            bonus(
                "Black Market Pipeline",
                json!({"blackmarketdiscount": ""}),
                "Cyberware",
            ),
            bonus(
                "Bad Credit",
                json!({"availability": {"$text": "1", "@condition": "career"}}),
                "",
            ),
        ];
        wired.career = true;
        wired.dealer = "Black market contact".to_string();
        let less = ask(&pool, &draft, &wired, None).await.unwrap();
        assert_eq!((less.availability.as_str(), less.notes.len()), ("17R", 0));
        assert_eq!(less.cost, offer.cost * 0.9);
        let mut gun = order("weapons/weapons", "Ares Predator V", 0);
        gun.dealer = wired.dealer;
        assert!(ask(&pool, &draft, &gun, None).await.is_err());
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn a_contact_takes_a_tenth_off_one_kind_of_goods() {
        let (pool, mut draft) = (game().await, human(Edition::SR4));
        draft.qualities = vec![Quality {
            data: Some(json!({"bonus": {"contactdiscount": "weapons"}})),
            ..Default::default()
        }];
        for (kind, name, less) in [
            ("weapons/weapons", "Ares Predator IV", true),
            ("armor/armors", "Armor Jacket", false),
        ] {
            let mut order = order(kind, name, 0);
            let usual = ask(&pool, &draft, &order, None).await.unwrap();
            assert_eq!(usual.dealers.len(), usize::from(less), "{name}");
            order.dealer = "Contact for these goods".to_string();
            match ask(&pool, &draft, &order, None).await {
                Ok(offer) => assert!(less && offer.cost == usual.cost * 0.9, "{name}"),
                Err(_) => assert!(!less, "{name}"),
            }
        }
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn a_limb_asks_for_its_side_and_an_item_keeps_its_grade() {
        for edition in [Edition::SR4, Edition::SR5] {
            let (pool, draft) = (game().await, human(edition));
            let mut arm = order("cyberware/cyberwares", "Obvious Full Arm", 0);
            arm.grade = Some("Standard".to_string());
            let offer = ask(&pool, &draft, &arm, None).await.unwrap();
            let pick = offer.pick.unwrap();
            assert_eq!(
                (pick.options, pick.open),
                (vec!["Left".to_string(), "Right".to_string()], false)
            );
        }
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn parts_are_priced_by_what_they_go_in() {
        let (pool, mut draft) = (game().await, human(Edition::SR5));
        let ware = "cyberware/cyberwares";
        let mut arm = order(ware, "Obvious Full Arm", 0);
        arm.grade = Some("Used".to_string());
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
            ("drugs/drugs", None),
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
                    let mut order = order(kind, &listing.name, 1);
                    order.id = listing.id;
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
