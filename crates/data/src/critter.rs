//! Powers of critters: those that come with a metatype, a quality or a metamagic, and those a
//! character can take.

use personafix_core::engine::{
    critter::{self, POWER},
    may_take::Gate,
    sheet,
};
use personafix_core::model::{
    character::CharacterDraft,
    edition::Edition,
    items::{MADE_UP, OwnedItem},
    qualities::GRANTED,
    said::{Said, name},
};
use personafix_core::say;
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult, critters, metatypes,
    shop::{self, text},
};

/// A power something brings.
#[derive(Debug, Clone, PartialEq)]
pub struct Wanted {
    pub id: String,
    pub name: String,
    pub rating: i32,
    pub choice: String,
}

fn many(node: &Value) -> Vec<&Value> {
    match node {
        Value::Null => vec![],
        Value::Array(all) => all.iter().collect(),
        one => vec![one],
    }
}

fn named(node: &Value) -> &str {
    node.as_str().unwrap_or_else(|| text(node, "$text"))
}

/// `<power rating="1" select="Hearing">`. A number that is selected is a rating.
fn wanted(node: &Value, id: String) -> Wanted {
    let select = text(node, "@select");
    let number = |key: &str| text(node, key).parse::<i32>().ok();
    let selected = number("@select");
    Wanted {
        id,
        name: named(node).to_string(),
        rating: number("@rating").or(selected).unwrap_or(0),
        choice: match selected {
            Some(_) => String::new(),
            None => select.to_string(),
        },
    }
}

/// How the player sees one of the powers to choose from.
fn label(node: &Value) -> String {
    match text(node, "@select") {
        "" => named(node).to_string(),
        select => format!("{} ({select})", named(node)),
    }
}

/// Every power that spirits with these names have or could have.
pub async fn spirit_powers(
    pool: &SqlitePool,
    edition: Edition,
    spirits: &[String],
) -> DataResult<Vec<String>> {
    let mut out = std::collections::BTreeSet::new();
    for (listing, data) in shop::catalogue(pool, edition, "critters/metatypes").await? {
        if !spirits.contains(&listing.name) {
            continue;
        }
        let own = many(&data["powers"]["power"]);
        let more = many(&data["optionalpowers"]["power"]);
        out.extend(own.into_iter().chain(more).map(label));
        out.extend(optional(&data["bonus"]));
    }
    Ok(out.into_iter().collect())
}

/// The powers a quality leaves to choose from.
pub(crate) fn optional(bonus: &Value) -> Vec<String> {
    let all = many(&bonus["optionalpowers"]["optionalpower"]);
    all.into_iter().map(label).collect()
}

/// What a `<bonus>` brings, with what the player chose for it.
fn from_bonus(source: &str, bonus: &Value, choice: &str, out: &mut Vec<Wanted>) {
    let always = many(&bonus["critterpowers"]["power"]);
    let options = many(&bonus["optionalpowers"]["optionalpower"]);
    // Chummer's files say only the name of the one chosen.
    let is = |name: &str| choice == name || choice.ends_with(&format!(", {name}"));
    let picked = options.iter().find(|o| is(&label(o)));
    let picked = picked.or_else(|| options.iter().find(|o| is(named(o))));
    for (n, node) in always.into_iter().chain(picked.copied()).enumerate() {
        out.push(wanted(node, format!("{GRANTED}{source}:power{n}")));
    }
}

/// The powers of bonuses that the player wrote, while they count.
fn by_hand(item: &OwnedItem, out: &mut Vec<Wanted>) {
    if !item.in_use() {
        return;
    }
    if item.kind == MADE_UP {
        from_bonus(&item.id, &item.data["bonus"], "", out);
    }
    from_bonus(&format!("{}:own", item.id), &item.by_hand.bonus, "", out);
    for part in &item.children {
        by_hand(part, out);
    }
}

/// The powers the character's metatype and qualities bring. A drug's come and go with it.
pub async fn brought(pool: &SqlitePool, character: &CharacterDraft) -> DataResult<Vec<Wanted>> {
    let mut out = vec![];
    let edition = character.edition;
    match edition {
        Edition::SR4 | Edition::SR5 => {}
        Edition::SR6 => return Ok(out),
    }
    if let Some(limits) = &character.racial_limits {
        let powers = match &limits.critter {
            Some(critter) => critters::powers(pool, limits, critter).await?,
            None => metatypes::powers(pool, edition, limits.into()).await?,
        };
        for (n, node) in powers.iter().enumerate() {
            out.push(wanted(node, format!("{GRANTED}metatype:power{n}")));
        }
    }
    for q in &character.qualities {
        if let Some(data) = &q.data {
            from_bonus(&q.id, &data["bonus"], &q.choice, &mut out);
            // SR4 has them beside the bonus.
            for (n, node) in many(&data["powers"]["power"]).into_iter().enumerate() {
                out.push(wanted(node, format!("{GRANTED}{}:own{n}", q.id)));
            }
        }
    }
    for item in &character.items {
        if item.file() == "metamagic" {
            from_bonus(&item.id, &item.data["bonus"], &item.choice, &mut out);
        }
        by_hand(item, &mut out);
    }
    Ok(out)
}

/// Those the character doesn't have. What the game data doesn't know is noted.
pub(crate) async fn missing(
    pool: &SqlitePool,
    character: &CharacterDraft,
    wanted: Vec<Wanted>,
    notes: &mut Vec<Said>,
) -> DataResult<Vec<OwnedItem>> {
    let mut out: Vec<OwnedItem> = vec![];
    for want in wanted {
        let same = |i: &OwnedItem| {
            let alike = i.name == want.name && (i.choice == want.choice || want.rating > 0);
            i.id == want.id || (i.kind == POWER && alike)
        };
        if character.items.iter().chain(&out).any(same) {
            continue;
        }
        let data = match shop::describe(pool, character.edition, POWER, &want.name).await {
            Ok(entry) => entry.data,
            Err(e) => {
                notes.push(e.problem()?);
                continue;
            }
        };
        out.push(OwnedItem {
            id: want.id,
            kind: POWER.to_string(),
            catalog_id: text(&data, "id").to_string(),
            name: want.name,
            rating: want.rating,
            choice: want.choice,
            data,
            ..Default::default()
        });
    }
    Ok(out)
}

/// The powers a drug's bonus names, for [`personafix_core::engine::critter`].
pub(crate) async fn of_drug(
    pool: &SqlitePool,
    edition: Edition,
    bonus: &Value,
) -> DataResult<Vec<Value>> {
    let mut out = vec![];
    for node in many(&bonus["critterpowers"]["power"]) {
        let Wanted {
            name,
            rating,
            choice,
            ..
        } = wanted(node, String::new());
        let mut power = shop::entry(pool, edition, POWER, &name).await?.1;
        // Nobody is asked what a drug's power is for: it works on whatever the drug says.
        if let (true, Some(bonus)) = (choice.is_empty(), power["bonus"].as_object_mut()) {
            bonus.remove("selecttext");
        }
        out.push(json!({"power": power, "rating": rating, "choice": choice}));
    }
    Ok(out)
}

/// A power the character could take.
#[derive(Debug, Clone, Serialize)]
pub struct PowerOffer {
    /// Catalogue id, as some share a name.
    pub id: String,
    pub name: String,
    pub category: String,
    pub karma: i32,
    /// For those that pay with power points.
    pub points: Option<f64>,
    /// What this one is for, if the critter can only have it for that.
    pub choice: String,
    /// One of the optional powers of its kind.
    pub optional: bool,
    /// Why it can't be taken. Empty: it can.
    pub blocked: Vec<Said>,
}

pub async fn offers(pool: &SqlitePool, draft: &CharacterDraft) -> DataResult<Vec<PowerOffer>> {
    let edition = draft.edition;
    let base = draft.as_base();
    let effects = sheet::compute(&base, draft.racial_limits.as_ref()).effects;
    if !critter::is_open(&effects) {
        return Ok(vec![]);
    }
    let categories = critter::categories(&effects);
    let prices = points(pool, draft).await?;
    let gate = Gate::new(draft, POWER, None, false);
    let kind = kind_of_critter(draft);
    let left = critter_points(draft);
    let optional = optional_of(pool, draft, left).await?;
    let mut out = vec![];
    for (listing, data) in shop::catalogue(pool, edition, POWER).await? {
        let fits = categories.is_empty() || categories.contains(&listing.category);
        let price = prices.iter().find(|(name, _)| *name == listing.name);
        if !fits || !kind.can_have(&listing.category) || (!prices.is_empty() && price.is_none()) {
            continue;
        }
        let mut blocked = gate.check(&data).blocked;
        // Some are for one strain only.
        if let Some(strain) = data.pointer("/required/parentdetails/name") {
            let strain = strain.as_str().unwrap_or_default();
            let is = |q: &str| q.strip_prefix("Infected: ") == Some(strain);
            if !draft.qualities.iter().any(|q| is(&q.name)) {
                blocked.push(say!("Needs {what}", what = name("", strain)));
            }
        }
        let points = match price {
            Some((_, cost)) => Some(*cost),
            None => own_price(draft, left, &data, false),
        };
        let offer = PowerOffer {
            karma: critter::karma(&data, edition),
            points,
            choice: String::new(),
            optional: false,
            id: listing.id,
            name: listing.name,
            category: listing.category,
            blocked,
        };
        let mine = optional.iter().filter(|o| o.name == offer.name);
        let mine = mine.map(|o| PowerOffer {
            karma: 0,
            points: own_price(draft, left, &data, true),
            choice: o.choice.clone(),
            optional: true,
            ..offer.clone()
        });
        let mine: Vec<_> = mine.collect();
        match mine.is_empty() {
            true => out.push(offer),
            false => out.extend(mine),
        }
    }
    // What its kind usually has comes first.
    out.sort_by_key(|o| !o.optional);
    Ok(out)
}

/// The optional powers of a critter's kind that it has room for.
async fn optional_of(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    left: Option<f64>,
) -> DataResult<Vec<Wanted>> {
    let Some(limits) = &draft.racial_limits else {
        return Ok(vec![]);
    };
    let Some(critter) = &limits.critter else {
        return Ok(vec![]);
    };
    // SR5 lets it have only so many; more are bought like any other power.
    if draft.edition == Edition::SR5 && left.is_none_or(|left| left < 1.0) {
        return Ok(vec![]);
    }
    let all = critters::optional(pool, limits, critter).await?;
    Ok(all.iter().map(|n| wanted(n, String::new())).collect())
}

/// Power points a critter has left. None: it isn't one, or has none.
fn critter_points(draft: &CharacterDraft) -> Option<f64> {
    draft.racial_limits.as_ref()?.critter.as_ref()?;
    critter::points_left(draft)
}

/// Power points a critter pays. None: it has none to pay with.
fn own_price(
    draft: &CharacterDraft,
    left: Option<f64>,
    data: &Value,
    optional: bool,
) -> Option<f64> {
    let limits = draft.racial_limits.as_ref()?;
    left?;
    let sprite = limits.category == critter::FREE_SPRITE;
    match draft.edition {
        Edition::SR5 if !optional && !sprite => None,
        _ if text(data, "category") == "Weakness" => Some(0.0),
        _ => Some(1.0),
    }
}

/// Which powers are for whom.
struct Kind {
    critter: bool,
    category: String,
    name: String,
}

fn kind_of_critter(draft: &CharacterDraft) -> Kind {
    let limits = draft.racial_limits.as_ref();
    Kind {
        critter: limits.is_some_and(|l| l.critter.is_some()),
        category: limits.map_or(String::new(), |l| l.category.clone()),
        name: draft.metatype.name().to_string(),
    }
}

impl Kind {
    fn can_have(&self, category: &str) -> bool {
        let digital = ["Technocritters", "Protosapients", "A.I.s"];
        let sprite = self.category.ends_with("Sprites") || self.category == critter::FREE_SPRITE;
        match category {
            // Others learn these elsewhere.
            "Echoes" => self.critter && self.category == critter::FREE_SPRITE,
            "Emergent" => self.critter && (sprite || digital.contains(&self.category.as_str())),
            "Free Spirit" => !self.critter || self.name == "Free Spirit",
            "Shapeshifter" => !self.critter || self.category == "Shapeshifter",
            _ => true,
        }
    }
}

/// What each power costs a free spirit. Empty: it isn't one.
async fn points(pool: &SqlitePool, draft: &CharacterDraft) -> DataResult<Vec<(String, f64)>> {
    match draft.edition {
        Edition::SR4 => {}
        Edition::SR5 | Edition::SR6 => return Ok(vec![]),
    }
    let metatype = draft.metatype.name();
    // Among the critters it pays one point for each.
    if metatype != "Free Spirit" || kind_of_critter(draft).critter {
        return Ok(vec![]);
    }
    let data = shop::entry(pool, draft.edition, "metatypes/metatypes", metatype).await?;
    let all = many(&data.1["optionalpowers"]["power"]).into_iter();
    all.map(|node| {
        let cost = text(node, "@cost");
        let price = cost
            .parse()
            .map_err(|_| DataError::Invalid(format!("{}: it costs '{cost}'", named(node))))?;
        Ok((named(node).to_string(), price))
    })
    .collect()
}

/// Puts with a power what it costs whoever pays with power points.
pub(crate) async fn price(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    data: &mut Value,
) -> DataResult<()> {
    let prices = points(pool, draft).await?;
    let mine = prices.iter().find(|(name, _)| name == text(data, "name"));
    if let Some((_, cost)) = mine {
        data["points"] = Value::from(cost.to_string());
        return Ok(());
    }
    let left = critter_points(draft);
    let optional = optional_of(pool, draft, left).await?;
    let optional = optional.iter().any(|o| o.name == text(data, "name"));
    if let Some(points) = own_price(draft, left, data, optional) {
        data["points"] = Value::from(points.to_string());
        data["karma"] = Value::from("0");
    }
    Ok(())
}
