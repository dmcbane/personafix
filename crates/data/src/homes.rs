//! Lifestyles built from their parts, paid with lifestyle points.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use personafix_core::model::said::{self, Joint, Said, k};
use personafix_core::model::{character::CharacterDraft, edition::Edition, items::OwnedItem};
use personafix_core::say;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult,
    catalog::{is_offered, unmarked},
    house_shop, layer, shop,
};

const LIFESTYLE: &str = "lifestyles/lifestyles";
const QUALITY: &str = "lifestyles/qualities";
const MOST_ROOMMATES: u32 = 10;
const MOST_PERCENT: u32 = 900;
const MOST_MONTHS: u32 = 1200;
/// Whoever pays so many months at once has bought it (SR4A p. 268, SR5 p. 370). Chummer counts so too.
const FOR_GOOD: u32 = 100;
/// SR5: what a die can add to a traveller's points.
const MOST_BONUS: u32 = 6;

/// What the player picks.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plan {
    /// Of a lifestyle the character has, if that one changes.
    pub id: String,
    pub name: String,
    /// One of [`Home::bases`].
    pub base: String,
    /// Place in [`Aspect::levels`], by the name of the aspect.
    pub levels: BTreeMap<String, usize>,
    pub qualities: Vec<Chosen>,
    pub roommates: u32,
    /// SR5: they pay their share.
    pub split: bool,
    /// How much of the rent the character pays.
    pub percentage: u32,
    /// SR5: what the die gave, where the base allows it.
    pub bonus: u32,
    pub months: u32,
    pub notes: String,
    /// SR5: where it is. Any names will do.
    pub city: String,
    pub district: String,
    pub borough: String,
    /// SR4: aspects that are bought for good, by name.
    pub bought: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chosen {
    /// Catalogue id.
    pub id: String,
    pub choice: String,
    /// Place in [`Extra::sizes`].
    pub size: usize,
    /// SR5: paid with nuyen, where points could pay for it.
    pub nuyen: bool,
    /// It costs nothing at all.
    pub free: bool,
}

/// A plan worked out, with what there is to pick.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Home {
    pub plan: Plan,
    pub bases: Vec<String>,
    pub aspects: Vec<Aspect>,
    pub extras: Vec<Extra>,
    /// Points used, and how many there are if that's limited.
    pub points: i32,
    pub most: Option<i32>,
    /// For one [`Home::per`], with everything the character's traits change.
    pub price: f64,
    pub per: String,
    /// For all months.
    pub cost: f64,
    /// Of that, what the lifestyle it replaces didn't cost already.
    pub more: f64,
    pub takes_bonus: bool,
    pub problems: Vec<Said>,
    /// What the rules ask besides, for the players to judge.
    pub notes: Vec<Said>,
    /// SR4: what the aspects bought for good cost, once.
    pub once: f64,
    pub item: OwnedItem,
    /// SR5: those the game data knows.
    pub cities: Vec<City>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct City {
    pub name: String,
    pub districts: Vec<District>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct District {
    pub name: String,
    /// Such as "AA". Empty if it isn't known, or differs from borough to borough.
    pub security: String,
    pub boroughs: Vec<Borough>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Borough {
    pub name: String,
    pub security: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Aspect {
    pub name: String,
    pub levels: Vec<Level>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Level {
    pub name: String,
    /// If the name is only a number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown: Option<Said>,
    pub points: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Extra {
    pub id: String,
    pub name: String,
    pub category: String,
    pub page: String,
    /// Several: the player picks one.
    pub sizes: Vec<Level>,
    pub cost: String,
    pub several: bool,
    /// It asks what it is for.
    pub open: bool,
    /// SR5: this base pays for it with points or with nuyen.
    pub either: bool,
}

type Entries = Vec<(String, Value)>;

/// The lifestyle part of the catalogue, by kind.
#[derive(Default)]
struct Book(HashMap<&'static str, Entries>);

impl Book {
    /// What the books in use have, and what is in this plan already. None: everything.
    async fn load(pool: &SqlitePool, edition: Edition, plan: Option<&Plan>) -> DataResult<Book> {
        let kinds: &[&'static str] = match edition {
            Edition::SR4 => &[
                LIFESTYLE,
                QUALITY,
                "lifestyles/neighborhoods",
                "lifestyles/necessities",
                "lifestyles/comforts",
                "lifestyles/securities",
                "lifestyles/entertainments",
                "lifestyles/costs",
                "lifestyles/safehousecosts",
            ],
            Edition::SR5 => &[
                LIFESTYLE,
                QUALITY,
                "lifestyles/neighborhoods",
                "lifestyles/comforts",
                "lifestyles/securities",
            ],
            Edition::SR6 => &[QUALITY, "lifestyles/components", "lifestyles/points"],
        };
        let mut book = Book::default();
        for kind in kinds {
            let mut all = shop::every(pool, edition, kind).await?;
            if all.is_empty() {
                return Err(DataError::Invalid(format!(
                    "the game data has no {kind}: run `make migrate` to read it again"
                )));
            }
            let source = match all[0].0.source.as_str() {
                "" => layer::unnamed_book(edition, kind).to_string(),
                source => source.to_string(),
            };
            if let Some(plan) = plan {
                let has = |l: &shop::Listing| {
                    let changes = !plan.id.is_empty();
                    let has = |id: &str| plan.qualities.iter().any(|q| q.id == *id);
                    changes && (l.name == plan.base || has(&l.id))
                };
                all.retain(|(l, data)| is_offered(data) || has(l));
            }
            if all.is_empty() && *kind != QUALITY {
                return Err(say!(
                    "building a lifestyle from parts needs {source}, which isn't among the selected books",
                    source
                )
                .into());
            }
            let all = all.into_iter().map(|(l, data)| (l.id, unmarked(data)));
            book.0.insert(kind, all.collect());
        }
        Ok(book)
    }

    fn all(&self, kind: &str) -> &[(String, Value)] {
        self.0.get(kind).map_or(&[], Vec::as_slice)
    }

    fn named(&self, kind: &str, name: &str) -> Option<&Value> {
        let mut all = self.all(kind).iter();
        all.find(|(_, d)| text(d, "name") == name).map(|(_, d)| d)
    }
}

/// An empty plan is one to start from.
pub async fn plan(pool: &SqlitePool, draft: &CharacterDraft, plan: Plan) -> DataResult<Home> {
    let book = Book::load(pool, draft.edition, Some(&plan)).await?;
    let old = draft.items.iter().find(|i| i.id == plan.id);
    let mut home = match draft.edition {
        Edition::SR4 => fourth(&book, plan, old)?,
        Edition::SR5 => fifth(&book, plan, draft)?,
        Edition::SR6 => sixth(&book, plan)?,
    };
    if draft.edition == Edition::SR4 {
        home.notes = without_sin(&home, draft);
    }
    // Whether a trust fund pays for it isn't part of the plan.
    if let Some(funded) = old.and_then(|i| i.data.get("trustfund")) {
        home.item.data["trustfund"] = funded.clone();
    }
    price(&mut home, draft)?;
    if draft.edition == Edition::SR5 {
        home.cities = cities(pool).await?;
    }
    Ok(home)
}

/// Data without any is no problem: the names are only suggestions.
async fn cities(pool: &SqlitePool) -> DataResult<Vec<City>> {
    let one_or_more = |data: &Value, field: &str| match &data[field] {
        Value::Null => vec![],
        Value::Array(all) => all.clone(),
        one => vec![one.clone()],
    };
    let named = |data: &Value| {
        let field = |name| text(data, name).to_string();
        (field("name"), field("secRating"))
    };
    let district = |data: &Value| {
        let (name, security) = named(data);
        let boroughs = one_or_more(data, "borough");
        let boroughs = boroughs.iter().map(named);
        District {
            name,
            security,
            boroughs: boroughs
                .map(|(name, security)| Borough { name, security })
                .collect(),
        }
    };
    let all = shop::every(pool, Edition::SR5, "lifestyles/cities").await?;
    let city = |(listing, data): (shop::Listing, Value)| City {
        name: listing.name,
        districts: one_or_more(&data, "district")
            .iter()
            .map(district)
            .collect(),
    };
    Ok(all.into_iter().map(city).collect())
}

/// A home without and with a quality: of all kinds of lifestyles the first that takes it, or else
/// the first at all, whose problems say why not. `id`: the item's.
pub async fn with_quality(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    quality: Chosen,
    id: String,
) -> DataResult<(Home, Home)> {
    let mut bases = plan(pool, draft, Plan::default()).await?.bases;
    if bases.is_empty() {
        // SR6 has only the parts.
        bases.push(String::new());
    }
    let mut first = None;
    for base in bases {
        let without = Plan {
            base,
            months: 1,
            ..Default::default()
        };
        let mut before = plan(pool, draft, without.clone()).await?;
        let with = Plan {
            qualities: vec![quality.clone()],
            ..without
        };
        let mut after = plan(pool, draft, with).await?;
        for home in [&mut before, &mut after] {
            home.item.id = id.clone();
        }
        after.problems.retain(|p| !before.problems.contains(p));
        if after.problems.is_empty() {
            return Ok((before, after));
        }
        first = first.or(Some((before, after)));
    }
    first.ok_or_else(|| DataError::Invalid("the data has no lifestyles".to_string()))
}

/// The plan of a lifestyle the character has. Fails on one that wasn't built from parts.
pub async fn plan_of(pool: &SqlitePool, edition: Edition, item: &OwnedItem) -> DataResult<Plan> {
    let book = Book::load(pool, edition, None).await?;
    read(&book, edition, item)
}

fn price(home: &mut Home, draft: &CharacterDraft) -> DataResult<()> {
    let mut without = draft.clone();
    without.items.retain(|i| i.id != home.plan.id);
    let (before, known) = without.items_price();
    let cost = |months: u32| {
        let mut after = without.clone();
        let mut item = home.item.clone();
        pay_for(&mut item, draft.edition, months);
        after.items.push(item);
        let (cost, problems) = after.items_price();
        match problems.into_iter().find(|p| !known.contains(p)) {
            Some(problem) => Err(shop::no_price(&problem)),
            None => Ok(cost - before),
        }
    };
    let months = home.plan.months;
    let (one, all) = (cost(1)?, cost(months)?);
    let instead_of = draft.items_price().0 - before;
    (home.price, home.cost, home.more) = (one - home.once, all, all - instead_of);
    pay_for(&mut home.item, draft.edition, months);
    Ok(())
}

/// A lifestyle the character has, and what keeping it costs.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Rent {
    pub id: String,
    pub name: String,
    pub months: u32,
    /// For one [`Rent::per`].
    pub price: f64,
    pub per: String,
    /// Made of parts that can be changed.
    pub planned: bool,
    /// It was bought, and no rent is due any more.
    pub for_good: bool,
    /// Nuyen for that. None: this can't be bought.
    pub buying: Option<f64>,
    /// SR5: borough, district and city.
    pub place: String,
    pub notes: String,
}

pub fn rents(draft: &CharacterDraft) -> DataResult<Vec<Rent>> {
    let mut out = vec![];
    for item in draft.items.iter().filter(|i| i.file() == "lifestyles") {
        let data = &item.data;
        let sixth = draft.edition == Edition::SR6;
        let months = match sixth {
            true => item.quantity.max(0.0) as u32,
            false if data.get("months").is_none() => 1,
            false => whole(data, "months")?.max(0) as u32,
        };
        // Months can be 0, so the price of one is worked out by itself.
        let mut one = draft.clone();
        for other in one.items.iter_mut().filter(|i| i.id == item.id) {
            pay_for(other, draft.edition, 1);
            if let Value::Object(data) = &mut other.data {
                data.remove("boughtcost");
            }
        }
        let price = one.item_costs().get(&item.id).copied();
        let price = price.ok_or_else(|| {
            DataError::from(say!(
                "no price for {problem}",
                problem = said::name("", &item.name)
            ))
        })?;
        let per = match text(data, "increment").to_lowercase().as_str() {
            "day" => "day",
            "week" => "week",
            _ if text(data, "type") == SAFEHOUSE => "week",
            _ => "month",
        };
        let can_be_bought = !sixth && per == "month";
        let all_bought = price == 0.0 && !bought(item).is_empty();
        let for_good = can_be_bought && (months >= FOR_GOOD || all_bought);
        out.push(Rent {
            id: item.id.clone(),
            name: item.name.clone(),
            months,
            price,
            for_good,
            buying: (can_be_bought && !for_good).then(|| price * f64::from(FOR_GOOD)),
            per: per.to_string(),
            planned: match draft.edition {
                Edition::SR4 => !text(data, "comforts").is_empty(),
                Edition::SR5 => true,
                Edition::SR6 => data.get("parts").is_some(),
            },
            place: ["borough", "district", "city"]
                .map(|field| text(data, field))
                .into_iter()
                .filter(|name| !name.is_empty())
                .collect::<Vec<_>>()
                .join(", "),
            notes: text(data, "notes").to_string(),
        });
    }
    Ok(out)
}

fn pay_for(item: &mut OwnedItem, edition: Edition, months: u32) {
    match edition {
        // Rent is bought by the month there.
        Edition::SR6 => item.quantity = f64::from(months),
        _ => item.data["months"] = json!(months.to_string()),
    }
}

/// Brings a plan within what can be asked for.
fn tidy(plan: &mut Plan, bases: &[String]) {
    if !bases.contains(&plan.base) {
        plan.base = bases.first().cloned().unwrap_or_default();
    }
    if plan.percentage == 0 {
        plan.percentage = 100;
    }
    plan.percentage = plan.percentage.min(MOST_PERCENT);
    plan.roommates = plan.roommates.min(MOST_ROOMMATES);
    // The rent of a place the character has can have run out.
    let least = u32::from(plan.id.is_empty());
    plan.months = plan.months.clamp(least, MOST_MONTHS);
    plan.bonus = plan.bonus.min(MOST_BONUS);
}

/// Brings the levels within the aspects; gives what they cost.
fn settle_levels(plan: &mut Plan, aspects: &[Aspect]) -> i32 {
    let mut points = 0;
    let mut levels = BTreeMap::new();
    for aspect in aspects {
        let at = plan.levels.get(&aspect.name).copied().unwrap_or(0);
        let at = at.min(aspect.levels.len().saturating_sub(1));
        points += aspect.levels.get(at).map_or(0, |l| l.points);
        levels.insert(aspect.name.clone(), at);
    }
    plan.levels = levels;
    points
}

fn level<'a>(plan: &Plan, aspects: &'a [Aspect], name: &str) -> &'a str {
    let aspect = aspects.iter().find(|a| a.name == name);
    let at = plan.levels.get(name).copied().unwrap_or(0);
    let level = aspect.and_then(|a| a.levels.get(at));
    level.map_or("", |l| &l.name)
}

/// The chosen qualities with their data. Drops what the base doesn't offer.
fn chosen<'a>(book: &'a Book, plan: &mut Plan, extras: &[Extra]) -> Vec<Picked<'a>> {
    let mut out: Vec<Picked> = vec![];
    plan.qualities.retain_mut(|c| {
        let extra = extras.iter().find(|e| e.id == c.id);
        let data = book.all(QUALITY).iter().find(|(id, _)| *id == c.id);
        let (Some(extra), Some((_, data))) = (extra, data) else {
            return false;
        };
        if !extra.several && out.iter().any(|p| p.extra.id == c.id) {
            return false;
        }
        c.size = c.size.min(extra.sizes.len().saturating_sub(1));
        c.nuyen &= extra.either;
        if extra.sizes.len() > 1 {
            c.choice.clear();
        }
        out.push(Picked {
            extra: extra.clone(),
            chosen: c.clone(),
            data,
        });
        true
    });
    out
}

struct Picked<'a> {
    extra: Extra,
    chosen: Chosen,
    data: &'a Value,
}

impl Picked<'_> {
    fn points(&self) -> i32 {
        match self.chosen.nuyen || self.chosen.free {
            true => 0,
            false => (self.extra.sizes.get(self.chosen.size)).map_or(0, |s| s.points),
        }
    }

    fn item(&self, at: usize) -> OwnedItem {
        let sizes = &self.extra.sizes;
        let (choice, rating) = match sizes.len() {
            0 | 1 => (self.chosen.choice.clone(), 0),
            _ => (
                sizes[self.chosen.size].name.clone(),
                self.chosen.size as i32 + 1,
            ),
        };
        let mut data = self.data.clone();
        // Paid for with the lifestyle.
        if data.get("cost").is_none() {
            data["cost"] = json!("0");
        }
        // Characters have it by another name than the game data.
        if let Some(percent) = data.get("multiplierbaseonly").cloned() {
            data["basemultiplier"] = percent;
        }
        data["lp"] = json!(sizes[self.chosen.size].points.to_string());
        if self.extra.either {
            data["uselpcost"] = json!(if self.chosen.nuyen { "False" } else { "True" });
        }
        if self.chosen.free {
            data["free"] = json!("True");
        }
        OwnedItem {
            id: format!("{}~{at}", self.extra.id),
            kind: QUALITY.to_string(),
            catalog_id: self.extra.id.clone(),
            name: self.extra.name.clone(),
            choice,
            rating,
            data,
            ..Default::default()
        }
    }
}

fn items(picked: &[Picked]) -> Vec<OwnedItem> {
    let all = picked.iter().enumerate();
    all.map(|(at, p)| p.item(at)).collect()
}

// -- SR4: every point has its price --

const SAFEHOUSE: &str = k("Safehouse");
const HOTEL: &str = k("Hotel");
/// As they are called here, and what characters have as their type.
const SR4_BASES: [(&str, &str); 4] = [
    (k("Advanced"), "Advanced"),
    (k("Bolt hole"), "BoltHole"),
    (SAFEHOUSE, SAFEHOUSE),
    // An advanced lifestyle that is paid by the day (Runner's Companion p. 158).
    (HOTEL, "Advanced"),
];
/// Days of a month, for a hotel.
const DAYS: f64 = 30.0;
const SR4_ASPECTS: [(&str, &str, &str); 5] = [
    (
        k("Neighborhood"),
        "lifestyles/neighborhoods",
        "neighborhood",
    ),
    (k("Necessities"), "lifestyles/necessities", "necessities"),
    (k("Comforts"), "lifestyles/comforts", "comforts"),
    (k("Security"), "lifestyles/securities", "security"),
    (
        k("Entertainment"),
        "lifestyles/entertainments",
        "entertainment",
    ),
];
/// Points the aspects need to roll starting nuyen like that lifestyle.
const SR4_LIKE: [(i32, &str); 5] = [
    (21, "Luxury"),
    (16, "High"),
    (11, "Middle"),
    (6, "Low"),
    (1, "Squatter"),
];

/// Aspects of a lifestyle that were bought for good.
fn bought(item: &OwnedItem) -> Vec<String> {
    let all = item.data["bought"].as_array().into_iter().flatten();
    all.filter_map(|name| Some(name.as_str()?.to_string()))
        .collect()
}

/// What a character without a real SIN can live like (Runner's Companion p. 160). Someone else may
/// have signed for it, so the players judge.
fn without_sin(home: &Home, draft: &CharacterDraft) -> Vec<Said> {
    fn best(items: &[OwnedItem]) -> Option<i32> {
        let all = items.iter().map(|i| {
            let own = (i.name == "Fake SIN").then_some(i.rating);
            own.max(best(&i.children))
        });
        all.max().flatten()
    }
    let mut real = draft.qualities.iter();
    if home.plan.base != "Advanced" || real.any(|q| q.name.starts_with("SINner")) {
        return vec![];
    }
    let Some(rating) = best(&draft.items) else {
        let most = 7;
        return match home.points > most {
            true => vec![say!(
                "Without a SIN it can have {most} points at most (Runner's Companion p. 160)",
                most
            )],
            false => vec![],
        };
    };
    let too_good = home.aspects.iter().filter(|a| {
        let at = home.plan.levels.get(&a.name).copied().unwrap_or(0);
        a.levels.get(at).is_some_and(|l| l.points > rating + 1)
    });
    too_good
        .map(|a| {
            say!(
                "{aspect}: a fake SIN of rating {rating} allows {most} points at most (Runner's Companion p. 160)",
                aspect = said::name("", &a.name),
                rating,
                most = rating + 1
            )
        })
        .collect()
}

/// `old`: the lifestyle that this one takes the place of.
fn fourth(book: &Book, mut plan: Plan, old: Option<&OwnedItem>) -> DataResult<Home> {
    let bases: Vec<String> = SR4_BASES.iter().map(|(n, _)| n.to_string()).collect();
    tidy(&mut plan, &bases);
    let kind = SR4_BASES.iter().find(|(name, _)| *name == plan.base);
    let kind = kind.map_or("Advanced", |(_, kind)| kind);
    let mut aspects = vec![];
    for (name, list, _) in SR4_ASPECTS {
        let mut levels = vec![];
        for (_, data) in book.all(list) {
            // Bolt holes and safehouses have prices of their own, and not every level.
            let short = Some(text(data, "slp")).filter(|t| kind != "Advanced" && !t.is_empty());
            let points = match short {
                Some("remove") => continue,
                Some(_) => whole(data, "slp")?,
                None => whole(data, "lp")?,
            };
            levels.push(Level {
                name: text(data, "name").to_string(),
                points,
                ..Default::default()
            });
        }
        levels.sort_by_key(|l| l.points);
        aspects.push(Aspect {
            name: name.to_string(),
            levels,
        });
    }
    let mut extras = vec![];
    for (id, data) in book.all(QUALITY) {
        if list(text(data, "allowed")).any(|a| a == kind) {
            extras.push(extra(id, data)?);
        }
    }
    let of_aspects = settle_levels(&mut plan, &aspects);
    let picked = chosen(book, &mut plan, &extras);
    let points = (of_aspects + picked.iter().map(Picked::points).sum::<i32>()).max(0);
    let table = match kind {
        SAFEHOUSE => "lifestyles/safehousecosts",
        _ => "lifestyles/costs",
    };
    let mut cost = sr4_cost(book, table, points)?;

    // Runner's Companion p. 159: the share that aspects have of the points, a hundred times over.
    // The rent is that of the points that are left.
    let levels = plan.levels.clone();
    let points_of = |name: &str| {
        let aspect = aspects.iter().find(|a| a.name == name)?;
        let at = levels.get(name).copied().unwrap_or(0);
        Some(aspect.levels.get(at)?.points).filter(|p| *p > 0)
    };
    let mut problems = vec![];
    let before = old.map(bought).unwrap_or_default();
    let mut paid = vec![];
    for name in &before {
        let field = SR4_ASPECTS.iter().find(|a| a.0 == name).map(|a| a.2);
        let was = old.zip(field).map(|(o, field)| text(&o.data, field));
        paid.push(name.clone());
        if was != Some(level(&plan, &aspects, name)) || !plan.bought.contains(name) {
            problems.push(say!(
                "{aspect} was bought for good: the lifestyle has to be sold to change that",
                aspect = said::name("", name)
            ));
        }
    }
    let rented = plan.base == "Advanced";
    if old.is_some_and(|o| {
        rented
            && text(&o.data, "type") == "Advanced"
            && whole(&o.data, "months").is_ok_and(|m| m >= FOR_GOOD as i32)
    }) {
        problems.push(say!(
            "This was bought for good: it has to be sold to change it"
        ));
    }
    plan.bought
        .retain(|name| rented && points_of(name).is_some());
    let mut once = match old.filter(|_| !before.is_empty()) {
        Some(old) => f64::from(whole(&old.data, "boughtcost")?),
        None => 0.0,
    };
    for name in &plan.bought {
        if let Some(own) = points_of(name).filter(|_| !paid.contains(name)) {
            let share = f64::from(own) / f64::from(points.max(1));
            once += (share.min(1.0) * cost as f64 * f64::from(FOR_GOOD)).round();
        }
    }
    let owned_points = plan.bought.iter().filter_map(|n| points_of(n));
    let left = points - owned_points.sum::<i32>();
    if !plan.bought.is_empty() {
        cost = match left > 0 {
            true => sr4_cost(book, table, left)?,
            false => 0,
        };
    }
    if plan.base == HOTEL {
        cost = (cost as f64 / DAYS).round() as i64;
    }

    // What the aspects cost in an advanced lifestyle counts here, for all kinds.
    let mut like = 0;
    for (name, list, _) in SR4_ASPECTS {
        let level = level(&plan, &aspects, name);
        like += book.named(list, level).map_or(Ok(0), |d| whole(d, "lp"))?;
    }
    let like = SR4_LIKE.iter().find(|(least, _)| like >= *least);
    let like = like.map_or("Street", |(_, name)| name);
    let like = book
        .named(LIFESTYLE, like)
        .ok_or_else(|| DataError::Invalid(format!("the game data has no lifestyle {like}")))?;

    let name = called(&plan);
    let mut data = json!({
        "name": name, "lifestylename": name, "type": kind, "cost": cost.to_string(),
        "dice": text(like, "dice"), "multiplier": text(like, "multiplier"),
        "roommates": plan.roommates.to_string(), "percentage": plan.percentage.to_string(),
        "source": "RC", "page": "154", "notes": plan.notes,
    });
    for (name, _, field) in SR4_ASPECTS {
        data[field] = json!(level(&plan, &aspects, name));
    }
    if !plan.bought.is_empty() {
        data["bought"] = json!(plan.bought);
        data["boughtcost"] = json!(once.to_string());
    }
    let per = match kind {
        SAFEHOUSE => "week",
        _ if plan.base == HOTEL => {
            data["increment"] = json!("Day");
            "day"
        }
        _ => "month",
    };
    problems.extend(unnamed(&picked));
    Ok(Home {
        item: owned(&plan, data, items(&picked)),
        problems,
        once,
        plan,
        bases,
        aspects,
        extras,
        points,
        per: per.to_string(),
        ..Default::default()
    })
}

fn sr4_cost(book: &Book, table: &str, points: i32) -> DataResult<i64> {
    let row = |lp: &str| {
        let mut rows = book.all(table).iter();
        let row = rows.find(|(_, d)| text(d, "lp") == lp);
        let row = row
            .ok_or_else(|| DataError::Invalid(format!("the game data has no price for {lp} LP")))?;
        whole(&row.1, "cost").map(i64::from)
    };
    // From 29 on Chummer counts back from 30.
    match points < 29 {
        true => row(&points.to_string()),
        false => Ok(row("30")? + i64::from(points - 30) * row("31+")?),
    }
}

// -- SR5: a lifestyle with points to spend --

const SR5_ASPECTS: [(&str, &str, &str); 3] = [
    ("Neighborhood", "lifestyles/neighborhoods", "area"),
    ("Comforts", "lifestyles/comforts", "comforts"),
    ("Security", "lifestyles/securities", "security"),
];

fn fifth(book: &Book, mut plan: Plan, draft: &CharacterDraft) -> DataResult<Home> {
    let mut bases = vec![];
    for (_, data) in book.all(LIFESTYLE) {
        let name = text(data, "name");
        // Such as a stay in a hospital, which can't be built from parts.
        let has_parts = |(_, list, _): &(&str, &str, &str)| book.named(list, name).is_some();
        if SR5_ASPECTS.iter().all(has_parts) {
            bases.push((whole(data, "cost")?, name.to_string()));
        }
    }
    bases.sort();
    let bases: Vec<String> = bases.into_iter().map(|(_, name)| name).collect();
    tidy(&mut plan, &bases);
    let base = |(_, d): &&(String, Value)| text(d, "name") == plan.base;
    let Some((base_id, base)) = book.all(LIFESTYLE).iter().find(base) else {
        return Err(DataError::Invalid("the data has no lifestyles".to_string()));
    };
    let mut extras = vec![];
    for (id, data) in book.all(QUALITY) {
        let mut extra = extra(id, data)?;
        let paid = ["Entertainment", "Contracts"];
        extra.either = paid.iter().any(|c| extra.category.starts_with(c))
            && list(text(data, "allowed")).any(|a| a == plan.base);
        extras.push(extra);
    }
    let picked = chosen(book, &mut plan, &extras);

    let mut data = base.clone();
    let mut aspects = vec![];
    for (name, list, field) in SR5_ASPECTS {
        let limits = book.named(list, &plan.base);
        let limits = limits
            .ok_or_else(|| DataError::Invalid(format!("{}: no {name} in the data", plan.base)))?;
        let (mut least, mut most) = (whole(limits, "minimum")?, whole(limits, "limit")?);
        for p in &picked {
            least += whole(p.data, field)?;
            most += whole(p.data, &format!("{field}maximum"))?;
        }
        let least = least.max(0);
        // The data's limits are single digits.
        let raises = (most - least).clamp(0, 20);
        data[format!("base{field}")] = json!(least.to_string());
        data[format!("max{field}")] = json!(most.max(least).to_string());
        let levels = (0..=raises).map(|n| Level {
            name: (least + n).to_string(),
            points: n,
            ..Default::default()
        });
        aspects.push(Aspect {
            name: name.to_string(),
            levels: levels.collect(),
        });
    }
    let raises = settle_levels(&mut plan, &aspects);
    let takes_bonus = text(base, "allowbonuslp") == "True";
    if !takes_bonus {
        plan.bonus = 0;
    }
    let own = whole(base, "lp")?;
    let extra_points: i32 = picked.iter().map(|p| (-p.points()).max(0)).sum();
    let extra_points = extra_points + (plan.roommates + plan.bonus) as i32;
    let most = own + extra_points.min(2 * own);
    let points = raises + picked.iter().map(|p| p.points().max(0)).sum::<i32>();

    let mut problems = unnamed(&picked);
    if points > most {
        problems.push(say!(
            "It has {most} points, and this takes {points}.",
            most,
            points
        ));
    }
    for p in &picked {
        problems.extend(rules(p, &plan, &picked, draft));
    }

    for (name, _, field) in SR5_ASPECTS {
        let raised = plan.levels.get(name).copied().unwrap_or(0);
        data[field] = json!(raised.to_string());
    }
    let changed = raises > 0 || !picked.is_empty();
    let increment = match text(base, "increment") {
        "day" => "Day",
        _ => "Month",
    };
    let fields = json!({
        "baselifestyle": plan.base, "type": if changed { "Advanced" } else { "Standard" },
        "roommates": plan.roommates.to_string(), "percentage": plan.percentage.to_string(),
        "splitcostwithroommates": if plan.split { "True" } else { "False" },
        "bonuslp": plan.bonus.to_string(), "increment": increment, "notes": plan.notes,
        "city": plan.city.trim(), "district": plan.district.trim(),
        "borough": plan.borough.trim(),
    });
    for (field, value) in fields.as_object().into_iter().flatten() {
        data[field.as_str()] = value.clone();
    }
    let mut children = items(&picked);
    for q in &mut children {
        let sort = q.field("category").split(" - ").next().unwrap_or_default();
        q.data["lifestylequalitytype"] = json!(sort);
        q.data["lifestylequalitysource"] = json!("Selected");
    }
    if house_shop::has_grids(draft) {
        children.extend(grids(book, base));
    }
    let mut item = owned(&plan, data, children);
    item.catalog_id = base_id.clone();
    Ok(Home {
        item,
        plan,
        bases,
        aspects,
        extras,
        points,
        most: Some(most),
        per: increment.to_lowercase(),
        takes_bonus,
        problems,
        ..Default::default()
    })
}

/// SR5: the grids that come with a lifestyle.
fn grids(book: &Book, base: &Value) -> Vec<OwnedItem> {
    let all = base.get("freegrids").and_then(|g| g.get("freegrid"));
    let all = match all {
        Some(Value::Array(all)) => all.as_slice(),
        Some(one) => std::slice::from_ref(one),
        None => &[],
    };
    let grid = |(at, grid): (usize, &Value)| {
        let name = text(grid, "$text");
        let known = book.all(QUALITY).iter();
        let known = known.into_iter().find(|(_, d)| text(d, "name") == name);
        let (id, mut data) = known.cloned().unwrap_or_default();
        if data.is_null() {
            data = json!({"category": "Entertainment - Asset", "lp": "0"});
        }
        data["cost"] = json!("0");
        data["lifestylequalitytype"] = json!("Entertainment");
        data["lifestylequalitysource"] = json!("BuiltIn");
        OwnedItem {
            id: format!("grid~{at}"),
            kind: QUALITY.to_string(),
            catalog_id: id,
            name: name.to_string(),
            choice: text(grid, "@select").to_string(),
            included: true,
            data,
            ..Default::default()
        }
    };
    all.iter().enumerate().map(grid).collect()
}

/// What a quality needs or rules out.
fn rules(p: &Picked, plan: &Plan, all: &[Picked], draft: &CharacterDraft) -> Vec<Said> {
    let has = |kind: &str, name: &str| match kind {
        "lifestyle" => plan.base == name,
        "lifestylequality" => all.iter().any(|p| p.extra.name == name),
        _ => draft.qualities.iter().any(|q| q.name == name),
    };
    let mut out = vec![];
    for (field, wanted) in [("required", true), ("forbidden", false)] {
        for (how, group) in p.data[field].as_object().into_iter().flatten() {
            let mut names = vec![];
            for (kind, listed) in group.as_object().into_iter().flatten() {
                let listed = match listed {
                    Value::Array(all) => all.as_slice(),
                    one => std::slice::from_ref(one),
                };
                let listed = listed.iter().filter_map(Value::as_str);
                names.extend(listed.map(|n| (has(kind, n), n, kind.as_str())));
            }
            let any = names.iter().any(|(has, ..)| *has);
            let met = match (wanted, how.as_str()) {
                (true, "allof") => names.iter().all(|(has, ..)| *has),
                (true, _) => any,
                (false, _) => !any,
            };
            if met {
                continue;
            }
            let called = said::name(QUALITY, &p.extra.name);
            let listed = |only: bool| {
                let names = names.iter().filter(|(has, ..)| *has || !only);
                let names = names.map(|(_, n, kind)| match *kind {
                    "lifestyle" => said::name("lifestyles/lifestyles", *n),
                    "lifestylequality" => said::name(QUALITY, *n),
                    _ => said::name("qualities/qualities", *n),
                });
                said::list(names, Joint::Or)
            };
            out.push(match wanted {
                true => say!(
                    "{name} needs {names}.",
                    name = called,
                    names = listed(false)
                ),
                false => say!(
                    "{name} doesn't go with {names}.",
                    name = called,
                    names = listed(true)
                ),
            });
        }
    }
    out
}

// -- SR6: six parts, and a table for the rent (Companion p. 178-189) --

fn sixth(book: &Book, mut plan: Plan) -> DataResult<Home> {
    tidy(&mut plan, &[]);
    // No rules for sharing there.
    (plan.roommates, plan.percentage, plan.split) = (0, 100, false);
    let mut aspects = vec![];
    let components = book.all("lifestyles/components");
    let names: BTreeSet<&str> = components
        .iter()
        .map(|(_, d)| text(d, "category"))
        .collect();
    if names.is_empty() {
        return Err(DataError::Invalid(
            "the game data has no parts of lifestyles: read the books again and run `make migrate`"
                .to_string(),
        ));
    }
    for name in names {
        let of = components
            .iter()
            .filter(|(_, d)| text(d, "category") == name);
        let mut levels = vec![];
        for (_, data) in of {
            levels.push(Level {
                name: text(data, "level").to_string(),
                points: whole(data, "lp")?,
                ..Default::default()
            });
        }
        levels.sort_by_key(|l| l.points);
        aspects.push(Aspect {
            name: name.to_string(),
            levels,
        });
    }
    let mut extras = vec![];
    for (id, data) in book.all(QUALITY) {
        extras.push(extra(id, data)?);
    }
    let of_aspects = settle_levels(&mut plan, &aspects);
    let picked = chosen(book, &mut plan, &extras);
    let points = of_aspects + picked.iter().map(Picked::points).sum::<i32>();
    let (level, cost) = sr6_cost(book, points)?;

    let mut parts = json!({});
    for a in &aspects {
        parts[&a.name] = json!(self::level(&plan, &aspects, &a.name));
    }
    let mut problems = unnamed(&picked);
    let mut children = items(&picked);
    for (_, part) in components {
        let chosen = parts[text(part, "category")] == part["level"];
        let Some(id) = part["builtIn"].as_str().filter(|_| chosen) else {
            continue;
        };
        let own = book.all(QUALITY).iter().find(|(own, _)| own == id);
        let (_, data) = own.ok_or_else(|| {
            DataError::Invalid(format!("{}: there is no {id}", text(part, "name")))
        })?;
        let name = text(data, "name");
        if picked.iter().any(|p| p.extra.id == id) {
            problems.push(say!(
                "{part} has {name} already.",
                part = said::name("", text(part, "name")),
                name = said::name(QUALITY, name)
            ));
            continue;
        }
        let mut data = data.clone();
        (data["cost"], data["lp"]) = (json!("0"), json!("0"));
        children.push(OwnedItem {
            id: format!("{id}~built-in"),
            kind: QUALITY.to_string(),
            catalog_id: id.to_string(),
            name: name.to_string(),
            included: true,
            data,
            ..Default::default()
        });
    }
    let data = json!({
        "category": "Lifestyle", "level": level, "cost": cost.to_string(), "lp": points,
        "parts": parts, "notes": plan.notes, "source": "SWC", "page": "178",
    });
    Ok(Home {
        item: owned(&plan, data, children),
        problems,
        plan,
        aspects,
        extras,
        points,
        per: "month".to_string(),
        ..Default::default()
    })
}

/// The sort of lifestyle that many points make, and its rent.
fn sr6_cost(book: &Book, points: i32) -> DataResult<(String, i64)> {
    let mut rows: Vec<(i32, &Value)> = vec![];
    let mut above = None;
    for (_, row) in book.all("lifestyles/points") {
        if row["eachPointAbove"] == true {
            above = Some(whole(row, "cost")?);
        }
        let listed = row["points"].as_array().into_iter().flatten();
        rows.extend(listed.filter_map(|p| Some((i32::try_from(p.as_i64()?).ok()?, row))));
    }
    rows.sort_by_key(|(points, _)| *points);
    let missing = || DataError::Invalid(format!("the game data has no rent for {points} LP"));
    let (Some(least), Some(most)) = (rows.first(), rows.last()) else {
        return Err(missing());
    };
    let row = rows.iter().find(|(at, _)| *at == points);
    let row = row.or((points < least.0).then_some(least));
    let (row, more) = match row {
        Some((_, row)) => (row, 0),
        None if points > most.0 => {
            let each = above.ok_or_else(missing)?;
            (&most.1, i64::from(points - most.0) * i64::from(each))
        }
        None => return Err(missing()),
    };
    let level = text(row, "level").to_string();
    Ok((level, i64::from(whole(row, "cost")?) + more))
}

// -- All editions --

fn extra(id: &str, data: &Value) -> DataResult<Extra> {
    let lp = whole(data, "lp")?;
    let sized = |name: String, points: i32| Level {
        name,
        points,
        ..Default::default()
    };
    // They have no names, only numbers.
    let numbered = |shown: Said, points: i32| Level {
        name: shown.to_string(),
        shown: Some(shown),
        points,
    };
    let mut sizes = vec![];
    if data["perLevel"] == true {
        let most = data["maxLevel"].as_u64().unwrap_or(1).clamp(1, 20) as i32;
        sizes.extend((1..=most).map(|n| numbered(say!("Level {n}", n), n * lp)));
    } else if let Some(options) = data["lpOptions"].as_array() {
        let options = options.iter().filter_map(Value::as_i64);
        sizes.extend(options.map(|n| numbered(say!("{n} LP", n), n as i32)));
    } else if let Some(options) = data["lpByOption"].as_object() {
        let points = |v: &Value| v.as_i64().unwrap_or_default() as i32;
        sizes.extend(options.iter().map(|(n, v)| sized(n.clone(), points(v))));
    }
    if sizes.is_empty() {
        sizes.push(sized(String::new(), lp));
    }
    let bonus = &data["bonus"];
    Ok(Extra {
        id: id.to_string(),
        name: text(data, "name").to_string(),
        category: text(data, "category").to_string(),
        page: format!("{} {}", text(data, "source"), text(data, "page")),
        sizes,
        cost: text(data, "cost").to_string(),
        several: data.get("allowmultiple").is_some(),
        open: bonus.get("selecttext").is_some(),
        either: false,
    })
}

fn unnamed(picked: &[Picked]) -> Vec<Said> {
    let open = |p: &&Picked| p.extra.open && p.chosen.choice.trim().is_empty();
    let all = picked.iter().filter(open);
    all.map(|p| {
        say!(
            "Say what {name} is for.",
            name = said::name(QUALITY, &p.extra.name)
        )
    })
    .collect()
}

fn called(plan: &Plan) -> String {
    match (plan.name.trim(), plan.base.as_str()) {
        ("", "") => "Lifestyle".to_string(),
        ("", base) => base.to_string(),
        (name, _) => name.to_string(),
    }
}

fn owned(plan: &Plan, data: Value, children: Vec<OwnedItem>) -> OwnedItem {
    OwnedItem {
        id: plan.id.clone(),
        kind: LIFESTYLE.to_string(),
        name: called(plan),
        quantity: 1.0,
        equipped: true,
        data,
        children,
        ..Default::default()
    }
}

/// See [`plan_of`].
fn read(book: &Book, edition: Edition, item: &OwnedItem) -> Result<Plan, DataError> {
    let data = &item.data;
    let number = |field: &str, default: i32| match data.get(field) {
        None => Ok(default),
        Some(_) => whole(data, field),
    };
    let amount = |field: &str, default: i32| number(field, default).map(|n| n.max(0) as u32);
    let mut plan = Plan {
        id: item.id.clone(),
        name: item.name.clone(),
        roommates: amount("roommates", 0)?,
        percentage: amount("percentage", 100)?,
        bonus: amount("bonuslp", 0)?,
        months: match edition {
            Edition::SR6 => item.quantity as u32,
            _ => amount("months", 1)?,
        },
        notes: text(data, "notes").to_string(),
        city: text(data, "city").to_string(),
        district: text(data, "district").to_string(),
        borough: text(data, "borough").to_string(),
        ..Default::default()
    };
    // As the price reads it.
    plan.split = match (
        text(data, "splitcostwithroommates"),
        text(data, "primarytenant"),
    ) {
        _ if edition != Edition::SR5 => false,
        ("", tenant) => tenant != "True",
        (split, _) => split == "True",
    };
    let find = |list: &str, name: &str| {
        let mut all = book.all(list).iter();
        all.position(|(_, d)| text(d, "name") == name)
    };
    match edition {
        Edition::SR4 => {
            let base = SR4_BASES.iter().find(|(_, k)| *k == text(data, "type"));
            let base = base.filter(|_| !text(data, "comforts").is_empty());
            plan.base = match text(data, "increment") {
                "Day" if base.is_some() => HOTEL.to_string(),
                _ => base.ok_or_else(|| whole_only(item))?.0.to_string(),
            };
            plan.bought = bought(item);
            let first = fourth(book, plan.clone(), None)?;
            for (name, _, field) in SR4_ASPECTS {
                let aspect = first.aspects.iter().find(|a| a.name == name);
                let levels = aspect.map_or(&[][..], |a| &a.levels);
                let at = levels.iter().position(|l| l.name == text(data, field));
                plan.levels.insert(name.to_string(), at.unwrap_or(0));
            }
        }
        Edition::SR5 => {
            plan.base = match text(data, "baselifestyle") {
                "" => item.name.clone(),
                base => base.to_string(),
            };
            find(LIFESTYLE, &plan.base).ok_or_else(|| whole_only(item))?;
            for (name, _, field) in SR5_ASPECTS {
                let raised = number(field, 0)?.max(0) as usize;
                plan.levels.insert(name.to_string(), raised);
            }
        }
        Edition::SR6 => {
            let parts = data["parts"].as_object();
            let parts = parts.ok_or_else(|| whole_only(item))?;
            let first = sixth(book, plan.clone())?;
            for aspect in &first.aspects {
                let named = parts.get(&aspect.name).and_then(Value::as_str);
                let at = aspect
                    .levels
                    .iter()
                    .position(|l| Some(l.name.as_str()) == named);
                plan.levels.insert(aspect.name.clone(), at.unwrap_or(0));
            }
        }
    }
    let ours = |q: &&OwnedItem| q.kind == QUALITY && !q.included;
    let ours = item.children.iter().filter(ours);
    for q in ours.filter(|q| q.field("lifestylequalitysource") != "BuiltIn") {
        // By its id first: names have been corrected since.
        let all = || book.all(QUALITY).iter();
        let known = |id: &str| all().find(|(own, _)| own.eq_ignore_ascii_case(id));
        let known = known(&q.catalog_id).or_else(|| known(q.field("id")));
        let known = known.or_else(|| all().find(|(_, d)| text(d, "name") == q.name));
        let (id, _) = known.ok_or_else(|| {
            DataError::from(say!(
                "the game data has no lifestyle quality {name}",
                name = said::name(QUALITY, &q.name)
            ))
        })?;
        plan.qualities.push(Chosen {
            id: id.clone(),
            choice: q.choice.clone(),
            size: (q.rating.max(1) - 1) as usize,
            nuyen: q.field("uselpcost") == "False",
            free: q.field("free") == "True",
        });
    }
    Ok(plan)
}

fn whole_only(item: &OwnedItem) -> DataError {
    say!(
        "{name} isn't made of parts",
        name = said::name("", &item.name)
    )
    .into()
}

fn text<'a>(data: &'a Value, field: &str) -> &'a str {
    data.get(field).and_then(Value::as_str).unwrap_or("").trim()
}

fn list(text: &str) -> impl Iterator<Item = &str> {
    text.split(',').map(str::trim)
}

/// A whole number, written as one or as text. 0 if it isn't there.
fn whole(data: &Value, field: &str) -> DataResult<i32> {
    let wrong = || {
        let name = text(data, "name");
        DataError::Invalid(format!("{name}: {field} isn't a number"))
    };
    match data.get(field) {
        None => Ok(0),
        Some(Value::String(s)) if s.trim().is_empty() => Ok(0),
        Some(Value::String(s)) => s.trim().parse().map_err(|_| wrong()),
        Some(v) => v
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .ok_or_else(wrong),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shop::tests::{game, human};

    fn levels(all: &[(&str, usize)]) -> BTreeMap<String, usize> {
        all.iter().map(|(n, at)| (n.to_string(), *at)).collect()
    }

    fn entries(all: Value) -> Entries {
        let all = all.as_array().unwrap().iter();
        all.map(|d| (text(d, "name").to_lowercase(), d.clone()))
            .collect()
    }

    /// Invented, with the shape of the book's.
    fn sixth_book() -> Book {
        let mut parts = vec![];
        for category in ["Attic", "Cellar"] {
            for (level, lp) in [("Plain", 0), ("Grand", 5)] {
                parts.push(json!({"category": category, "level": level, "lp": lp}));
            }
        }
        Book(HashMap::from([
            ("lifestyles/components", entries(json!(parts))),
            (
                "lifestyles/points",
                entries(json!([
                    {"points": [0, 1], "cost": "10", "level": "Bare"},
                    {"points": [2, 3, 4, 5], "cost": "70", "level": "Fine"},
                    {"cost": "9", "level": "Fine", "eachPointAbove": true},
                ])),
            ),
            (
                QUALITY,
                entries(json!([
                    {"name": "Moat", "lp": 1, "perLevel": true, "maxLevel": 3},
                    {"name": "Draught", "lp": -2},
                    {"name": "Hut", "lp": 1, "lpByOption": {"Big": 4, "Small": 1}},
                ])),
            ),
        ]))
    }

    #[test]
    fn sr6_points_give_the_rent() {
        let book = sixth_book();
        let quality = |id: &str, size: usize| Chosen {
            id: id.to_string(),
            size,
            ..Default::default()
        };
        let rent = |grand: usize, qualities: Vec<Chosen>| {
            let plan = Plan {
                levels: levels(&[("Attic", grand)]),
                qualities,
                ..Default::default()
            };
            let home = sixth(&book, plan).unwrap();
            let level = text(&home.item.data, "level").to_string();
            (
                home.points,
                text(&home.item.data, "cost").to_string(),
                level,
            )
        };
        let is =
            |points: i32, cost: &str, level: &str| (points, cost.to_string(), level.to_string());
        assert_eq!(rent(0, vec![]), is(0, "10", "Bare"));
        assert_eq!(rent(0, vec![quality("moat", 1)]), is(2, "70", "Fine"));
        // Two points above the table.
        assert_eq!(rent(1, vec![quality("moat", 1)]), is(7, "88", "Fine"));
        assert_eq!(rent(0, vec![quality("draught", 0)]), is(-2, "10", "Bare"));
        assert_eq!(rent(0, vec![quality("hut", 0)]), is(4, "70", "Fine"));
    }

    #[test]
    fn a_part_can_bring_a_quality_of_its_own() {
        let mut book = sixth_book();
        let parts = book.0.get_mut("lifestyles/components").unwrap();
        parts[0].1["builtIn"] = json!("draught");
        let plan = |grand: usize, draught: bool| Plan {
            levels: levels(&[("Attic", grand)]),
            qualities: draught
                .then(|| Chosen {
                    id: "draught".to_string(),
                    ..Default::default()
                })
                .into_iter()
                .collect(),
            ..Default::default()
        };
        let home = sixth(&book, plan(0, false)).unwrap();
        // It doesn't count again.
        assert_eq!((home.points, home.problems.len()), (0, 0));
        let [draught] = &home.item.children[..] else {
            panic!("{:?}", home.item.children)
        };
        assert!(draught.included && draught.name == "Draught");
        let again = read(&book, Edition::SR6, &home.item).unwrap();
        assert_eq!(again.qualities, []);
        assert_eq!(sixth(&book, plan(0, true)).unwrap().problems.len(), 1);
        let grand = sixth(&book, plan(1, true)).unwrap();
        assert_eq!((grand.problems.len(), grand.item.children.len()), (0, 1));
    }

    #[test]
    fn a_lifestyle_can_be_changed_later() {
        let book = sixth_book();
        let plan = Plan {
            id: "home".to_string(),
            name: "The Loft".to_string(),
            levels: levels(&[("Attic", 1), ("Cellar", 1)]),
            qualities: vec![Chosen {
                id: "moat".to_string(),
                size: 2,
                ..Default::default()
            }],
            months: 1,
            ..Default::default()
        };
        let home = sixth(&book, plan).unwrap();
        let again = read(&book, Edition::SR6, &home.item).unwrap();
        assert_eq!(sixth(&book, again).unwrap().plan, home.plan);
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn sr4_lifestyles_cost_what_their_points_say() {
        let pool = game().await;
        let mut wanted = Plan {
            base: "Advanced".to_string(),
            // Middle everywhere, 3 points each.
            levels: levels(&[
                ("Neighborhood", 4),
                ("Necessities", 3),
                ("Comforts", 3),
                ("Security", 3),
                ("Entertainment", 3),
            ]),
            name: "Den".to_string(),
            roommates: 1,
            months: 2,
            ..Default::default()
        };
        let home = plan(&pool, &human(Edition::SR4), wanted.clone())
            .await
            .unwrap();
        assert_eq!(
            (home.points, home.price, home.cost),
            (15, 5_500.0, 11_000.0)
        );
        assert_eq!(text(&home.item.data, "dice"), "4");
        let again = plan_of(&pool, Edition::SR4, &home.item).await.unwrap();
        assert_eq!(again, home.plan);
        // Runner's Companion p. 159: a part for good is its share of a hundred months.
        let mut human = human(Edition::SR4);
        wanted.roommates = 0;
        wanted.bought = vec!["Entertainment".to_string()];
        let den = plan(&pool, &human, wanted.clone()).await.unwrap();
        let rent = |points: i32| {
            let wanted = wanted.clone();
            let (pool, human) = (&pool, &human);
            async move {
                let levels = levels(&[("Neighborhood", 4), ("Necessities", 3), ("Comforts", 3)]);
                let mut other = Plan {
                    bought: vec![],
                    ..wanted
                };
                if points == 12 {
                    other.levels = levels;
                    other.levels.insert("Security".to_string(), 3);
                    other.levels.insert("Entertainment".to_string(), 0);
                }
                let home = plan(pool, human, other).await.unwrap();
                assert_eq!(home.points, points);
                home.price
            }
        };
        let (whole, less) = (rent(15).await, rent(12).await);
        assert_eq!((den.price, den.once), (less, whole * 20.0));
        assert_eq!(den.cost, 2.0 * less + den.once);
        assert_eq!(den.notes.len(), 1, "{:?}", den.notes);
        human.items = vec![OwnedItem {
            id: "den".to_string(),
            ..den.item
        }];
        let rents = rents(&human).unwrap();
        assert_eq!((rents[0].price, rents[0].for_good), (less, false));
        assert_eq!(rents[0].buying, Some(less * 100.0));
        let mut open = plan_of(&pool, Edition::SR4, &human.items[0]).await.unwrap();
        assert_eq!(open.bought, ["Entertainment"]);
        let same = plan(&pool, &human, open.clone()).await.unwrap();
        assert_eq!(
            (same.once, same.more, same.problems.len()),
            (den.once, 0.0, 0)
        );
        open.levels.insert("Comforts".to_string(), 1);
        let worse = plan(&pool, &human, open.clone()).await.unwrap();
        assert_eq!((worse.once, worse.problems.len()), (den.once, 0));
        open.bought.clear();
        assert_eq!(plan(&pool, &human, open).await.unwrap().problems.len(), 1);

        // p. 158: a hotel is paid by the day. p. 160: a fake SIN allows a point more than its rating.
        human.items = vec![OwnedItem {
            name: "Fake SIN".to_string(),
            rating: 1,
            ..Default::default()
        }];
        wanted.bought.clear();
        let den = plan(&pool, &human, wanted.clone()).await.unwrap();
        assert_eq!(den.notes.len(), 5);
        human.items[0].rating = 2;
        assert!(
            plan(&pool, &human, wanted.clone())
                .await
                .unwrap()
                .notes
                .is_empty()
        );
        human.items.clear();
        let inn = Plan {
            base: "Hotel".to_string(),
            ..wanted.clone()
        };
        let inn = plan(&pool, &human, inn).await.unwrap();
        assert_eq!(
            (inn.price, inn.per.as_str()),
            ((whole / 30.0).round(), "day")
        );
        let again = plan_of(&pool, Edition::SR4, &inn.item).await.unwrap();
        assert_eq!(again, inn.plan);

        // Everything of the best: 31 points, one more than the table's last row.
        for at in wanted.levels.values_mut() {
            *at = 9;
        }
        wanted.roommates = 1;
        let best = plan(&pool, &human, wanted).await.unwrap();
        assert_eq!((best.points, best.price), (31, 137_500.0));
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn sr5_lifestyles_have_points_to_spend() {
        let pool = game().await;
        let empty = |base: &str| Plan {
            base: base.to_string(),
            name: "Den".to_string(),
            ..Default::default()
        };
        let low = plan(&pool, &human(Edition::SR5), empty("Low"))
            .await
            .unwrap();
        assert_eq!((low.points, low.most, low.price), (0, Some(3), 2_000.0));
        assert!(!low.bases.iter().any(|b| b.starts_with("ID ERROR")));
        let id = |name: &str| {
            let extra = low.extras.iter().find(|e| e.name == name);
            extra.unwrap().id.clone()
        };
        let mut wanted = empty("Low");
        // Comforts from 2 to 3: a point, and a tenth more. A negative quality gives a point.
        wanted.levels = levels(&[("Comforts", 1)]);
        wanted.city = "Seattle".to_string();
        wanted.district = "A new one".to_string();
        wanted.qualities = vec![Chosen {
            id: id("Rough Neighborhood"),
            ..Default::default()
        }];
        let home = plan(&pool, &human(Edition::SR5), wanted.clone())
            .await
            .unwrap();
        assert_eq!((home.points, home.most, home.price), (1, Some(4), 2_200.0));
        assert_eq!(home.problems, Vec::<Said>::new());
        let again = plan_of(&pool, Edition::SR5, &home.item).await.unwrap();
        assert_eq!(again, home.plan);
        // It costs the same anywhere, and the data only suggests names.
        assert_eq!(home.item.field("city"), "Seattle");
        assert_eq!(home.item.field("district"), "A new one");
        let known = home.cities.iter().find(|c| c.name == "Seattle").unwrap();
        let rated = known.districts.iter().flat_map(|d| &d.boroughs);
        assert!(rated.clone().count() > 0 && rated.clone().all(|b| !b.security.is_empty()));
        wanted.qualities.push(Chosen {
            id: id("Safety Third"),
            choice: "Fire".to_string(),
            ..Default::default()
        });
        let home = plan(&pool, &human(Edition::SR5), wanted).await.unwrap();
        assert!(home.problems[0].starts_with("Safety Third needs Garage"));
        assert_eq!(home.problems[0].template(), "{name} needs {names}.");
    }

    /// The core book's lifestyles cost what the Companion asks for one with every part like it.
    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn sr6_parts_of_one_level_make_that_lifestyle() {
        let pool = game().await;
        let draft = human(Edition::SR6);
        let mut tenant = draft.clone();
        let mut empty = plan(&pool, &draft, Plan::default()).await.unwrap().item;
        empty.id = "home".to_string();
        empty.data["cost"] = json!("300");
        // The rent has run out.
        empty.quantity = 0.0;
        tenant.items.push(empty);
        let rent = rents(&tenant).unwrap().remove(0);
        assert_eq!((rent.months, rent.price), (0, 300.0));
        assert_eq!(tenant.items_price(), (0.0, vec![]));

        let known = shop::catalogue(&pool, Edition::SR6, LIFESTYLE).await;
        let known = known.unwrap();
        assert!(known.len() > 3);
        let parts = plan(&pool, &draft, Plan::default()).await.unwrap().aspects;
        for (listing, data) in known {
            let like = parts.iter().flat_map(|a| &a.levels);
            let like = like.into_iter().find(|l| l.name == listing.name);
            let points = like.unwrap().points;
            let at = |a: &Aspect| a.levels.iter().position(|l| l.points == points).unwrap();
            let wanted = Plan {
                levels: parts.iter().map(|a| (a.name.clone(), at(a))).collect(),
                ..Default::default()
            };
            let home = plan(&pool, &draft, wanted).await.unwrap();
            assert_eq!(
                home.price,
                f64::from(whole(&data, "cost").unwrap()),
                "{}",
                listing.name
            );
            assert_eq!(home.item.field("level"), listing.name);
        }
    }
}
