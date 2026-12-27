//! Adept powers, metamagics and spells that come with a mentor spirit, a tradition, a focus or a
//! quality.

use std::collections::BTreeMap;

use personafix_core::engine::{
    critter::POWER, effects::EffectKind, magic::SPIRIT, resonance::ECHO, sheet, spell_limits,
};
use personafix_core::model::said::Said;
use personafix_core::model::{
    character::CharacterDraft,
    edition::Edition,
    items::OwnedItem,
    magic::{AdeptPower, CHOICE, MagicTradition, Spell},
    qualities::GRANTED,
};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult, catalog,
    choices::{Pick, options},
    critter, presents, shop,
};

/// What a character should have and doesn't yet.
#[derive(Debug, Default)]
pub struct Gifts {
    pub powers: Vec<AdeptPower>,
    pub items: Vec<OwnedItem>,
    pub spells: Vec<Spell>,
    /// What the game data doesn't have.
    pub notes: Vec<Said>,
}

const METAMAGIC: &str = "metamagic/metamagics";

/// Tags that bring something learned at a grade, and its kind.
const LESSONS: [(&str, &str); 2] = [("addmetamagic", METAMAGIC), ("addecho", ECHO)];

/// Powers something gives free levels of, and how often. One that comes without saying what it is
/// for is matched by its name alone, so the player can pick that.
fn powers_wanted(character: &CharacterDraft) -> BTreeMap<String, usize> {
    use MagicTradition::*;
    let mut wanted = BTreeMap::new();
    if !matches!(character.magic_tradition, Some(Adept | MysticAdept)) {
        return wanted;
    }
    let sheet = sheet::compute(&character.as_base(), character.racial_limits.as_ref());
    for e in sheet.effects {
        let times = match e.kind {
            EffectKind::PowerFreeLevels => 1,
            EffectKind::PowerFreePoints => 0,
            _ => continue,
        };
        *wanted.entry(e.name).or_default() += times;
    }
    wanted
}

/// What a lookup found. None: the game data doesn't have it, which is noted.
fn found<T>(looked_up: DataResult<T>, notes: &mut Vec<Said>) -> DataResult<Option<T>> {
    match looked_up {
        Ok(found) => Ok(Some(found)),
        Err(e) => {
            notes.push(e.problem()?);
            Ok(None)
        }
    }
}

fn is_for(power: &AdeptPower, wanted: &str) -> bool {
    power.key() == wanted || (power.id.starts_with(GRANTED) && power.name == wanted)
}

/// Something a bonus brings.
struct Brought {
    id: String,
    name: String,
    alchemical: bool,
}

/// Everything the bonuses with this tag bring.
fn brought(character: &CharacterDraft, tag: &str) -> Vec<Brought> {
    fn add(source: &str, data: &Value, tag: &str, out: &mut Vec<Brought>) {
        let nodes = match data["bonus"].get(tag) {
            None => return,
            Some(Value::Array(all)) => all.iter().collect(),
            Some(one) => vec![one],
        };
        for (n, node) in nodes.into_iter().enumerate() {
            let name = node.as_str().or_else(|| node["$text"].as_str());
            out.push(Brought {
                id: format!("{GRANTED}{source}:{tag}{n}"),
                name: name.unwrap_or_default().to_string(),
                alchemical: node["@alchemical"] == "True",
            });
        }
    }
    fn from(items: &[OwnedItem], tag: &str, out: &mut Vec<Brought>) {
        for item in items.iter().filter(|i| i.equipped && i.kind != SPIRIT) {
            add(&item.id, &item.data, tag, out);
            if !item.by_hand.bonus.is_null() {
                let own = json!({"bonus": item.by_hand.bonus});
                add(&format!("{}:own", item.id), &own, tag, out);
            }
            from(&item.children, tag, out);
        }
    }
    let mut out = vec![];
    for q in &character.qualities {
        if let Some(data) = &q.data {
            add(&q.id, data, tag, &mut out);
        }
    }
    from(&character.items, tag, &mut out);
    out
}

/// Spells that a power of an adept or critter lets the character choose. One that is chosen anew
/// is another gift.
fn innate(character: &CharacterDraft) -> Vec<Brought> {
    let powers = character.adept_powers.iter();
    let powers = powers.filter_map(|p| Some((&p.id, p.data.as_ref()?, &p.choice)));
    let critter = character.items.iter().filter(|i| i.kind == POWER);
    let all = powers.chain(critter.map(|i| (&i.id, &i.data, &i.choice)));
    let picked = all.filter(|(_, data, choice)| {
        let asks = data["bonus"].get("selectspell");
        asks.is_some_and(|node| node.get("@category").is_none()) && !choice.trim().is_empty()
    });
    let spells = picked.map(|(source, _, choice)| Brought {
        id: format!("{GRANTED}{source}:selectspell:{}", choice.trim()),
        name: choice.trim().to_string(),
        alchemical: false,
    });
    spells.collect()
}

/// Everything that comes with something: its id and name.
async fn reasons(
    pool: &SqlitePool,
    character: &CharacterDraft,
) -> DataResult<Vec<(String, String)>> {
    let mut all: Vec<Brought> = vec![];
    for tag in ["addmetamagic", "addecho", "addspell"] {
        all.extend(brought(character, tag));
    }
    all.extend(innate(character));
    let mut out: Vec<(String, String)> = all.into_iter().map(|b| (b.id, b.name)).collect();
    let powers = critter::brought(pool, character).await?;
    out.extend(powers.into_iter().map(|w| (w.id, w.name)));
    Ok(out)
}

/// What came with something that no longer brings it. Only what `before` still had a reason for.
pub async fn outdated(
    pool: &SqlitePool,
    before: &CharacterDraft,
    after: &CharacterDraft,
) -> DataResult<Gifts> {
    let (was, is) = (reasons(pool, before).await?, reasons(pool, after).await?);
    let gone = |id: &str, name: &str| {
        let brings = |all: &[(String, String)]| all.iter().any(|(i, n)| i == id && n == name);
        brings(&was) && !brings(&is)
    };
    let (was, is) = (powers_wanted(before), powers_wanted(after));
    let lost: Vec<&String> = was.keys().filter(|p| !is.contains_key(*p)).collect();
    let items = after.items.iter().filter(|i| gone(&i.id, &i.name));
    let spells = after.spells.iter().filter(|s| gone(&s.id, &s.name));
    // One with levels of its own stays: the player has paid for those.
    let powers = after.adept_powers.iter();
    let powers = powers.filter(|p| p.granted && p.rating == 0 && lost.iter().any(|l| is_for(p, l)));
    Ok(Gifts {
        items: items.cloned().collect(),
        spells: spells.cloned().collect(),
        powers: powers.cloned().collect(),
        notes: vec![],
    })
}

/// What the character's belongings, qualities and tradition bring that it doesn't have.
pub async fn missing(pool: &SqlitePool, character: &CharacterDraft) -> DataResult<Gifts> {
    let edition = character.edition;
    let mut gifts = Gifts::default();
    let lessons = LESSONS
        .into_iter()
        .flat_map(|(tag, kind)| brought(character, tag).into_iter().map(move |b| (kind, b)));
    for (kind, Brought { id, name, .. }) in lessons {
        let known = |i: &OwnedItem| i.id == id || (i.kind == kind && i.name == name);
        if !character.items.iter().any(known) {
            let entry = shop::describe(pool, edition, kind, &name).await;
            let Some(entry) = found(entry, &mut gifts.notes)? else {
                continue;
            };
            let data = entry.data;
            let catalog_id = data["id"].as_str().unwrap_or_default().to_string();
            gifts.items.push(OwnedItem {
                id,
                kind: kind.to_string(),
                catalog_id,
                name,
                data,
                ..Default::default()
            });
        }
    }
    let powers = critter::brought(pool, character).await?;
    let powers = critter::missing(pool, character, powers, &mut gifts.notes).await?;
    gifts.items.extend(powers);
    let presents = presents::missing(pool, character, &mut gifts.notes).await?;
    gifts.items.extend(presents);
    for Brought {
        id,
        name,
        alchemical,
    } in brought(character, "addspell")
        .into_iter()
        .chain(innate(character))
    {
        let known = |s: &Spell| s.id == id || (s.name == name && s.alchemical == alchemical);
        if !character.spells.iter().any(known) {
            let entry = shop::describe(pool, edition, "spells/spells", &name).await;
            let Some(entry) = found(entry, &mut gifts.notes)? else {
                continue;
            };
            let spell = Spell::new(id, entry.data).map_err(DataError::Invalid)?;
            gifts.spells.push(Spell {
                free: true,
                alchemical,
                ..spell
            });
        }
    }
    for (wanted, times) in powers_wanted(character) {
        let known = character.adept_powers.iter();
        let known = known.filter(|p| is_for(p, &wanted)).count();
        if known >= times.max(1) {
            continue;
        }
        // "Improved Ability (skill)" is a name; "Improved Ability (skill) (Pistols)" isn't.
        let (name, choice) = match shop::describe(pool, edition, "powers/powers", &wanted).await {
            Ok(_) => (wanted.as_str(), ""),
            Err(e) => {
                e.problem()?;
                let split = wanted.strip_suffix(')').and_then(|w| w.rsplit_once(" ("));
                split.unwrap_or((&wanted, ""))
            }
        };
        let entry = shop::describe(pool, edition, "powers/powers", name).await;
        let Some(entry) = found(entry, &mut gifts.notes)? else {
            continue;
        };
        let power = AdeptPower::new(String::new(), entry.data).map_err(DataError::Invalid)?;
        // One without levels comes again, for something else.
        let times = if power.levels { 1 } else { times.max(1) };
        let ids = (1..).map(|n| match n {
            1 => format!("{GRANTED}power:{wanted}"),
            n => format!("{GRANTED}power:{wanted}:{n}"),
        });
        let free = ids.filter(|id| character.adept_powers.iter().all(|p| p.id != *id));
        for id in free.take(times.saturating_sub(known)) {
            gifts.powers.push(AdeptPower {
                id,
                choice: choice.to_string(),
                granted: true,
                rating: 0,
                ..power.clone()
            });
        }
    }
    Ok(gifts)
}

/// Gives a draft what comes with what it has, and takes back what no longer does. Says what the
/// game data doesn't have.
pub async fn settle(pool: &SqlitePool, draft: &mut CharacterDraft) -> DataResult<Vec<Said>> {
    let named = reasons(pool, draft).await?;
    let presents = presents::ids(draft);
    // Something else can come in its place under the same id.
    let stays = |id: &str, name: &str| {
        !id.starts_with(GRANTED)
            || presents.iter().any(|p| p == id)
            || named.iter().any(|(i, n)| i == id && n == name)
    };
    draft.items.retain(|i| stays(&i.id, &i.name));
    draft.spells.retain(|s| stays(&s.id, &s.name));
    let wanted = powers_wanted(draft);
    draft
        .adept_powers
        .retain(|p| !p.granted || wanted.keys().any(|w| is_for(p, w)));
    let gifts = missing(pool, draft).await?;
    draft.items.extend(gifts.items);
    draft.spells.extend(gifts.spells);
    draft.adept_powers.extend(gifts.powers);
    Ok(gifts.notes)
}

/// Names of the spells the character can learn. None: every one.
pub async fn spells_allowed(
    pool: &SqlitePool,
    draft: &CharacterDraft,
) -> DataResult<Option<Vec<String>>> {
    let base = draft.as_base();
    let effects = sheet::compute(&base, draft.racial_limits.as_ref()).effects;
    let all = shop::catalogue(pool, draft.edition, "spells/spells").await?;
    let count = all.len();
    let can = |(_, data): &(_, Value)| spell_limits::allows_entry(&base, &effects, data);
    let can: Vec<_> = all.into_iter().filter(can).collect();
    let limited = can.len() < count;
    Ok(limited.then(|| can.into_iter().map(|(listing, _)| listing.name).collect()))
}

/// One of the bonuses a mentor spirit or paragon offers. The player has one of each set.
#[derive(Debug, Serialize)]
pub struct MentorChoice {
    pub set: String,
    /// Goes in the mentor when chosen.
    pub item: OwnedItem,
    pub pick: Option<Pick>,
}

pub async fn mentor_choices(
    pool: &SqlitePool,
    edition: Edition,
    kind: &str,
    name: &str,
    new_id: &mut (dyn FnMut() -> String + Send),
) -> DataResult<Vec<MentorChoice>> {
    let mentor = shop::describe(pool, edition, kind, name).await?.data;
    let all = match &mentor["choices"]["choice"] {
        Value::Array(all) => all.clone(),
        Value::Null => vec![],
        one => vec![one.clone()],
    };
    let mut out = vec![];
    for mut data in all {
        // Some only say in words what they give, and ask for text there is no use for.
        let only_text = data["bonus"].as_object();
        if only_text.is_some_and(|b| b.keys().all(|tag| tag == "selecttext")) {
            data["bonus"] = Value::Null;
        }
        out.push(MentorChoice {
            set: data["@set"].as_str().unwrap_or("1").to_string(),
            pick: options(pool, edition, &data).await?,
            item: OwnedItem {
                id: new_id(),
                kind: CHOICE.to_string(),
                name: data["name"].as_str().unwrap_or_default().to_string(),
                data,
                ..Default::default()
            },
        });
    }
    Ok(out)
}

/// Names of everything of one kind.
pub(crate) async fn names(
    pool: &SqlitePool,
    edition: Edition,
    kind: &str,
) -> DataResult<Vec<String>> {
    let all = catalog::listed(pool, edition, kind).await?.into_iter();
    let mut names: Vec<String> = all.map(|item| item.name).collect();
    names.sort();
    Ok(names)
}
