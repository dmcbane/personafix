//! Qualities that come with a metatype, an implant or another quality. They are worked out again
//! from what the character has each time, so nothing is left behind when that changes.

use personafix_core::engine::{
    magic::SPIRIT,
    people::contacts,
    requirements::{Facts, check},
};
use personafix_core::model::said::{self, Joint, Said, list};
use personafix_core::model::{
    character::CharacterDraft,
    edition::Edition,
    items::{self, MADE_UP, OwnedItem},
    magic::MagicTradition,
    qualities::{GRANTED, Quality, QualityType},
    rule_table::Rules,
};
use personafix_core::say;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{DataError, DataResult, magic, metatypes, shop};

/// More of one quality than the game data ever brings. Ratings can come from a character file.
const MOST_COPIES: u8 = 50;

/// One quality that something brings.
struct Grant {
    from: String,
    /// Id of what brings it.
    source: String,
    quality: String,
    choice: String,
    /// Comes even if the character couldn't take it.
    forced: bool,
    /// It has to be paid for, with this much karma off. None: it is free.
    discount: Option<i32>,
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// What a `<bonus>` brings.
fn from_bonus(from: &str, source: &str, data: &Value, picked: &str, out: &mut Vec<Grant>) {
    out.extend(chosen(
        from,
        source,
        &data["bonus"]["selectquality"],
        picked,
    ));
    for node in many(&data["bonus"]["addqualities"]["addquality"]) {
        let name = name_of(node);
        let copies: u64 = text(node, "@rating").parse().unwrap_or(1);
        for _ in 0..copies.min(MOST_COPIES.into()) {
            out.push(Grant {
                from: from.to_string(),
                source: source.to_string(),
                quality: name.to_string(),
                choice: text(node, "@select").to_string(),
                forced: text(node, "@forced") == "True",
                discount: None,
            });
        }
    }
}

fn many(node: &Value) -> Vec<&Value> {
    match node {
        Value::Null => vec![],
        Value::Array(all) => all.iter().collect(),
        one => vec![one],
    }
}

fn name_of(node: &Value) -> &str {
    node.as_str().unwrap_or_else(|| text(node, "$text"))
}

/// For the second pick of [`quality_picks`]: nothing.
const NONE: &str = "None";

/// What there is to choose from when a bonus lets the player pick a quality. A second list is of
/// drawbacks that make the first cheaper.
pub(crate) fn quality_picks(bonus: &Value) -> Vec<Vec<String>> {
    let node = &bonus["selectquality"];
    let names = |node: &Value| {
        many(node)
            .into_iter()
            .map(|n| name_of(n).to_string())
            .collect()
    };
    let mut out: Vec<Vec<String>> = vec![names(&node["quality"])];
    let mut cheaper: Vec<String> = names(&node["discountqualities"]["quality"]);
    if !cheaper.is_empty() {
        cheaper.insert(0, NONE.to_string());
        out.push(cheaper);
    }
    out.retain(|list| !list.is_empty());
    out
}

/// The qualities the player picked.
fn chosen(from: &str, source: &str, node: &Value, picked: &str) -> Vec<Grant> {
    let cheaper = many(&node["discountqualities"]["quality"]);
    let (first, second) = match cheaper.is_empty() {
        true => (picked, NONE),
        false => picked.split_once(", ").unwrap_or((picked, NONE)),
    };
    let grant = |node: &Value, discount| Grant {
        from: from.to_string(),
        source: source.to_string(),
        quality: name_of(node).to_string(),
        choice: text(node, "@select").to_string(),
        forced: text(node, "@forced") == "True",
        discount,
    };
    let drawback = cheaper.into_iter().find(|n| name_of(n) == second);
    let off = drawback.map_or(0, |n| text(n, "@discount").parse().unwrap_or(0));
    let mut out = vec![];
    for node in many(&node["quality"]) {
        if name_of(node) == first {
            let paid = text(node, "@contributetobp") == "True";
            out.push(grant(node, paid.then_some(off)));
        }
    }
    out.extend(drawback.map(|n| grant(n, None)));
    out
}

fn from_items(items: &[OwnedItem], out: &mut Vec<Grant>) {
    let worn = items.iter().filter(|i| i.in_use());
    let worn = worn.filter(|i| !matches!(i.file(), "weapons" | "vehicles" | "drugs"));
    // What a spirit has is its own.
    for item in worn.filter(|i| i.kind != SPIRIT) {
        from_bonus(&item.name, &item.id, &item.data, &item.choice, out);
        written(item, out);
        from_items(&item.children, out);
    }
}

/// What the player wrote on a thing brings.
fn written(item: &OwnedItem, out: &mut Vec<Grant>) {
    let bonus = json!({"bonus": item.by_hand.bonus});
    from_bonus(&item.name, &item.id, &bonus, "", out);
}

/// What the bonuses written by hand on this thing and its parts, or as it, bring now.
fn by_hand(character: &CharacterDraft, id: &str) -> Vec<Grant> {
    fn add(item: &OwnedItem, out: &mut Vec<Grant>) {
        if !item.in_use() {
            return;
        }
        if item.kind == MADE_UP {
            from_bonus(&item.name, &item.id, &item.data, &item.choice, out);
        }
        written(item, out);
        item.children.iter().for_each(|part| add(part, out));
    }
    let mut out = vec![];
    if let Some(item) = items::find(&character.items, id) {
        add(item, &mut out);
    }
    out
}

/// Whether the player has written a bonus on this thing or its parts, or as it.
pub fn has_by_hand(character: &CharacterDraft, id: &str) -> bool {
    fn has(item: &OwnedItem) -> bool {
        item.kind == MADE_UP || !item.by_hand.bonus.is_null() || item.children.iter().any(has)
    }
    items::find(&character.items, id).is_some_and(has)
}

/// Qualities that come and go because what is written by hand changes: those are brought while it
/// counts. What else a thing brought stays, as it did so when it was acquired.
#[derive(Debug, Default)]
pub struct Rewritten {
    pub gained: Vec<Quality>,
    pub lost: Vec<Quality>,
    pub notes: Vec<Said>,
}

/// `id`: the thing that changed between the two.
pub async fn rewritten(
    pool: &SqlitePool,
    before: &CharacterDraft,
    after: &CharacterDraft,
    id: &str,
    essence: f64,
) -> DataResult<Rewritten> {
    let mut out = Rewritten::default();
    let mut new = by_hand(after, id);
    for old in by_hand(before, id) {
        let came_with = format!("{GRANTED}{}:", old.source);
        let same = |n: &Grant| n.quality == old.quality && n.choice == old.choice;
        if let Some(at) = new.iter().position(same) {
            new.remove(at);
            continue;
        }
        let mut own = after.qualities.iter();
        let gone = own.find(|q| {
            q.id.starts_with(&came_with)
                && q.name == old.quality
                && q.choice == old.choice
                && !out.lost.iter().any(|l| l.id == q.id)
        });
        out.lost.extend(gone.cloned());
    }
    let mut left = after.clone();
    left.qualities.retain(|q| !out.lost.contains(q));
    (out.gained, out.notes) = give(pool, &left, new, essence, true).await?;
    out.gained.retain(|g| !had_already(&left, g));
    Ok(out)
}

/// One that can be had only once, which the character has.
fn had_already(character: &CharacterDraft, new: &Quality) -> bool {
    let once = new.data.as_ref().is_some_and(|d| most(d) == Some(1));
    once && character.qualities.iter().any(|q| same(new, q))
}

/// How many times a quality can be taken. None: any number.
pub fn most(data: &Value) -> Option<u32> {
    match text(data, "limit") {
        "False" | "no" => None,
        // One is `{arm} - 1`, which is 1 with the usual number of arms.
        limit => Some(limit.parse().unwrap_or(1)),
    }
}

/// A free quality made from its catalogue entry.
pub(crate) fn quality(edition: Edition, data: Value, choice: String) -> DataResult<Quality> {
    let name = text(&data, "name").to_string();
    let cost = text(
        &data,
        if edition == Edition::SR4 {
            "bp"
        } else {
            "karma"
        },
    );
    Ok(Quality {
        cost: cost
            .parse()
            .map_err(|_| DataError::Invalid(format!("{name}: it costs '{cost}'")))?,
        quality_type: match text(&data, "category").contains("Negative") {
            true => QualityType::Negative,
            false => QualityType::Positive,
        },
        source: text(&data, "source").to_string(),
        page: text(&data, "page").to_string(),
        free: true,
        choice,
        name,
        data: Some(data),
        ..Default::default()
    })
}

/// Gives the draft the qualities, powers, spells and metamagics that come with what it has, and
/// takes back those that no longer do. Says which couldn't be given.
pub async fn settle(
    pool: &SqlitePool,
    draft: &mut CharacterDraft,
    essence: f64,
) -> DataResult<Vec<Said>> {
    let granted = |q: &Quality| q.id.starts_with(GRANTED);
    let before: Vec<Quality> = draft
        .qualities
        .iter()
        .filter(|q| granted(q))
        .cloned()
        .collect();
    draft.qualities.retain(|q| !granted(q));
    let edition = draft.edition;
    let mut waiting = vec![];
    if let Some(limits) = &draft.racial_limits {
        let race = limits.metatype.to_string();
        let all = metatypes::qualities(pool, edition, limits.into()).await?;
        for (quality, choice) in all {
            waiting.push(Grant {
                from: race.clone(),
                source: "metatype".to_string(),
                quality,
                choice,
                forced: true,
                discount: None,
            });
        }
    }
    // With priorities the talent brings its quality; else the quality brings the talent.
    let talent = draft.magic_tradition.and_then(MagicTradition::quality);
    if let (Some(quality), Some(_)) = (talent, &draft.priority_selection) {
        waiting.push(Grant {
            from: quality.to_string(),
            source: "talent".to_string(),
            quality: quality.to_string(),
            choice: String::new(),
            forced: true,
            discount: None,
        });
    }
    for q in &draft.qualities {
        if let Some(data) = &q.data {
            from_bonus(&q.name, &q.id, data, &q.choice, &mut waiting);
        }
    }
    from_items(&draft.items, &mut waiting);

    let (mut given, mut notes) = give(pool, draft, waiting, essence, false).await?;
    // What it is for is up to the player, unless whatever brings it says so.
    for q in &mut given {
        let asks = q
            .data
            .as_ref()
            .is_some_and(|d| shop::needs_choice(d, edition));
        if let (true, true, Some(data)) = (asks, q.choice.is_empty(), &mut q.data) {
            data["asks"] = true.into();
            let old = before.iter().find(|b| b.id == q.id && b.name == q.name);
            q.choice = old.map_or(String::new(), |b| b.choice.clone());
        }
    }
    // Whoever paid for one that can be had only once gets that back.
    draft.qualities.retain(|q| {
        let once = q.data.as_ref().map_or(1, |d| most(d).unwrap_or(0)) == 1;
        !(once && given.iter().any(|g| same(g, q)))
    });
    draft.qualities.extend(given);
    contacts::settle(&mut draft.contacts, &draft.qualities);
    notes.extend(magic::settle(pool, draft).await?);
    Ok(notes)
}

/// Karma for a quality that came with something in play. Few of those aren't free.
pub fn karma_in_play(quality: &Quality, rules: Rules) -> i32 {
    let data = quality.data.as_ref();
    let single = data.is_some_and(|d| text(d, "doublecareer") == "False");
    match quality.free {
        true => 0,
        false => quality.cost.max(0) * rules.quality_in_play(single),
    }
}

fn same(a: &Quality, b: &Quality) -> bool {
    a.name == b.name && a.choice == b.choice
}

/// What something new brings to a character in play, who keeps what they have. `character` has it
/// already.
pub async fn brought_by(
    pool: &SqlitePool,
    character: &CharacterDraft,
    new: New<'_>,
    essence: f64,
) -> DataResult<(Vec<Quality>, Vec<Said>)> {
    let mut waiting = vec![];
    match new {
        New::Item(item) => from_items(std::slice::from_ref(item), &mut waiting),
        New::Quality(Quality {
            id,
            name,
            data: Some(data),
            choice,
            ..
        }) => from_bonus(name, id, data, choice, &mut waiting),
        New::Quality(_) => {}
    }
    let (mut given, notes) = give(pool, character, waiting, essence, true).await?;
    given.retain(|g| !had_already(character, g));
    Ok((given, notes))
}

pub enum New<'a> {
    Item(&'a OwnedItem),
    Quality(&'a Quality),
}

/// The qualities these grants come to, with what those bring in turn.
async fn give(
    pool: &SqlitePool,
    character: &CharacterDraft,
    mut waiting: Vec<Grant>,
    essence: f64,
    career: bool,
) -> DataResult<(Vec<Quality>, Vec<Said>)> {
    let edition = character.edition;
    // With what is given so far, which can rule out what comes next.
    let mut with = character.clone();
    let mut given: Vec<Quality> = vec![];
    let mut notes = vec![];
    while !waiting.is_empty() {
        let grant = waiting.remove(0);
        let Grant {
            from,
            quality: name,
            ..
        } = &grant;
        let found = shop::describe(pool, edition, "qualities/qualities", name).await?;
        if !grant.forced {
            let mut open = found.data.clone();
            // Hidden ones can't be chosen, but do come with things.
            open.as_object_mut().map(|o| o.remove("hide"));
            let mut facts = Facts::from_draft(&with, essence);
            facts.career = career;
            let blocked = check(&open, "quality", &facts).blocked;
            if !blocked.is_empty() {
                notes.push(say!(
                    "{from} doesn't bring {name}: {why}",
                    from = said::name("", from),
                    name = said::name("qualities/qualities", name),
                    why = list(blocked, Joint::Semicolon)
                ));
                continue;
            }
        }
        let mut quality = quality(edition, found.data, grant.choice.clone())?;
        let once = quality.data.as_ref().is_some_and(|d| most(d) == Some(1));
        if once && given.iter().any(|g| same(g, &quality)) {
            continue;
        }
        // Nothing in the data goes round in circles; this is for data that does.
        if given.len() > 100 {
            return Err(DataError::Invalid(format!(
                "{from} brings qualities without end"
            )));
        }
        if let Some(discount) = grant.discount {
            quality.free = false;
            quality.cost = (quality.cost + discount).max(0);
        }
        // Some may have come with it before.
        let free = (given.len() + 1..)
            .map(|n| format!("{GRANTED}{}:{n}", grant.source))
            .find(|id| with.qualities.iter().all(|q| q.id != *id));
        quality.id = free.unwrap_or_default();
        if let Some(data) = &quality.data {
            from_bonus(name, &quality.id, data, &quality.choice, &mut waiting);
        }
        with.qualities.push(quality.clone());
        given.push(quality);
    }
    Ok((given, notes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quality_is_not_given_without_end() {
        let copies = |rating: &str| {
            let quality = json!({"$text": "Again", "@rating": rating});
            let data = json!({"bonus": {"addqualities": {"addquality": quality}}});
            let mut out = vec![];
            from_bonus("Endless", "", &data, "", &mut out);
            out.len()
        };
        assert_eq!(copies("3"), 3);
        assert_eq!(copies("60000"), usize::from(MOST_COPIES));
    }
}
