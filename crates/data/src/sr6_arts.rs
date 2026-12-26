//! SR6 qualities that bring others along: collectives of changelings and the Infected. And the
//! steps of quality paths.

use personafix_core::model::said::{self, Said};
use personafix_core::say;
use personafix_core::{
    engine::people::heat,
    engine::sr6_arts::{
        data::rules,
        infected,
        paths::{self, Buys, Gain},
    },
    model::{
        character::CharacterBase,
        qualities::{GRANTED, Quality, QualityType},
    },
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult,
    sr6::{Ask, QualityOffer, QualityPrice, load, number, offered, quality, split_name, text},
};

const QUALITIES: &str = "qualities/qualities";
const POWERS: &str = "metatypes/infectedpowers";
const CHANGELINGS: &str = "metatypes/changelings";
const PATHS: &str = "qualities/paths";
/// Between the things chosen for a collective.
const AND: &str = " + ";

/// Something to pick, by its id.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Named {
    pub id: String,
    pub name: String,
}

fn find<'a>(all: &'a [Value], id: &str, whose: &str) -> DataResult<&'a Value> {
    let found = all.iter().find(|e| e["id"] == id);
    found.ok_or_else(|| {
        DataError::from(say!(
            "{name}: the game data has no {id}",
            name = said::name("", whose),
            id
        ))
    })
}

fn named(all: &[Value], ids: &[String], whose: &str) -> DataResult<Vec<Named>> {
    let one = |id: &String| {
        Ok(Named {
            id: id.clone(),
            name: text(find(all, id, whose)?, "name").to_string(),
        })
    };
    ids.iter().map(one).collect()
}

/// The free powers that one of the Infected chooses from.
pub async fn free_powers(pool: &SqlitePool, q: &Quality) -> DataResult<Vec<Named>> {
    let Some(infection) = rules(q)?.infection else {
        return Ok(vec![]);
    };
    named(&load(pool, POWERS).await?, &infection.free, &q.name)
}

/// The powers that the Infected can buy, as qualities.
pub async fn powers(pool: &SqlitePool) -> DataResult<Vec<QualityOffer>> {
    let mut offers = vec![];
    for item in &offered(pool, POWERS).await? {
        let karma: i32 = number(item, "karma")?;
        let quality = power(item);
        // Without rules there is no telling what it is.
        let rules = rules(&quality)?;
        if !rules.infected_power {
            continue;
        }
        offers.push(QualityOffer {
            prices: vec![QualityPrice {
                karma,
                level: u8::from(item["perLevel"] == true),
                ..Default::default()
            }],
            ask: (!rules.asks.is_empty()).then_some(Ask {
                what: rules.asks,
                options: rules.answers,
            }),
            quality,
            powers: vec![],
        });
    }
    Ok(offers)
}

/// Its name says all: what is in brackets isn't to be chosen.
fn power(item: &Value) -> Quality {
    Quality {
        name: text(item, "name").to_string(),
        level: u8::from(item["perLevel"] == true),
        ..quality(item)
    }
}

/// What has to be named for a quality.
pub(crate) fn asked(item: &Value) -> DataResult<Option<String>> {
    let own = rules(&quality(item))?.asks;
    let printed = split_name(text(item, "name")).1;
    Ok(printed.or((!own.is_empty()).then_some(own)))
}

/// Collectives of changelings: one price for all of their qualities.
pub async fn collectives(pool: &SqlitePool) -> DataResult<Vec<QualityOffer>> {
    let all = load(pool, QUALITIES).await?;
    let mut offers = vec![];
    for item in &offered(pool, CHANGELINGS).await? {
        let mut item = item.clone();
        item["metagenic"] = json!(true);
        item["collective"] = json!(true);
        let quality = quality(&item);
        let picks = rules(&quality)?.parts;
        // One answer for all that is open.
        let mut options: Vec<String> = vec![];
        for (i, pick) in picks.iter().enumerate() {
            let names = named(&all, &pick.options, &quality.name)?;
            options = match i {
                0 => names.into_iter().map(|n| n.name).collect(),
                _ => options
                    .iter()
                    .flat_map(|o| names.iter().map(move |n| format!("{o}{AND}{}", n.name)))
                    .collect(),
            };
        }
        let what: Vec<&str> = picks.iter().map(|p| p.part.as_str()).collect();
        let ask = (!picks.is_empty()).then(|| Ask {
            what: what.join(AND),
            options,
        });
        offers.push(QualityOffer {
            prices: vec![QualityPrice {
                karma: number(&item, "karma")?,
                ..Default::default()
            }],
            ask,
            quality,
            powers: vec![],
        });
    }
    Ok(offers)
}

/// The qualities that come with this one.
pub async fn brought(pool: &SqlitePool, q: &Quality) -> DataResult<Vec<Quality>> {
    let Some(data) = &q.data else {
        return Ok(vec![]);
    };
    let mut parts = vec![];
    let own = rules(q)?;
    if data["collective"] == true {
        let all = load(pool, QUALITIES).await?;
        let lists = ["positiveQualities", "negativeQualities"];
        for part in lists.iter().filter_map(|l| data[l].as_array()).flatten() {
            let at = own.parts.iter().position(|p| p.part == text(part, "name"));
            let item = match at {
                Some(at) => {
                    let pick = &own.parts[at];
                    let options = named(&all, &pick.options, &q.name)?;
                    let answer = q.choice.split(AND).nth(at).unwrap_or_default();
                    let chosen = options.into_iter().find(|o| o.name == answer);
                    let Some(chosen) = chosen else {
                        return Err(say!(
                            "{name}: choose {part}",
                            name = said::name(QUALITIES, &q.name),
                            part = said::name("", &pick.part)
                        )
                        .into());
                    };
                    find(&all, &chosen.id, &q.name)?
                }
                None => find(&all, text(part, "qualityId"), &q.name)?,
            };
            let level = match part.get("level") {
                Some(_) => number(part, "level")?,
                // A number in brackets is a level where there are levels.
                None if item["perLevel"] == true => text(part, "detail").parse().unwrap_or(1),
                None => 0,
            };
            // Only some of what is in brackets is an answer.
            let named = asked(item)?.is_some() && level == 0;
            parts.push(Quality {
                level,
                choice: match named {
                    true => text(part, "detail").to_string(),
                    false => String::new(),
                },
                ..quality(item)
            });
        }
    }
    if let Some(infected) = infected::read(q).filter(|i| !i.picks.power.is_empty()) {
        let all = load(pool, POWERS).await?;
        let item = find(&all, &infected.picks.power, &q.name)?;
        parts.push(power(item));
    }
    for (i, part) in parts.iter_mut().enumerate() {
        part.id = format!("{GRANTED}{}:{i}", q.id);
        part.free = true;
    }
    Ok(parts)
}

/// Gives a draft what its own qualities bring, and the price of an infection.
pub async fn settle(
    pool: &SqlitePool,
    qualities: &mut Vec<Quality>,
    metatype: &str,
    talent: Option<personafix_core::model::magic::MagicTradition>,
) -> DataResult<Vec<Said>> {
    let racial = format!("{GRANTED}metatype:");
    qualities.retain(|q| !q.id.starts_with(GRANTED) || q.id.starts_with(&racial));
    let talent = infected::first_talent(qualities, talent);
    let (mut more, mut notes) = (vec![], vec![]);
    for q in qualities.iter_mut().filter(|q| !q.free) {
        if infected::read(q).is_some() {
            q.cost = infected::price(q, metatype, talent)?;
        }
        match brought(pool, q).await {
            Ok(parts) => more.extend(parts),
            Err(e) => notes.push(e.problem()?),
        }
    }
    qualities.extend(more);
    Ok(notes)
}

// -- Quality paths --

/// A quality that a step brings, once for each level that can be picked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GainOffer {
    pub gain: Gain,
    pub qualities: Vec<Quality>,
}

/// A step that can be taken now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepOffer {
    pub name: String,
    pub path: String,
    pub place: Said,
    /// The entry, for the history.
    pub data: Value,
    pub when: String,
    pub asks: String,
    /// Empty: anything.
    pub options: Vec<String>,
    pub gains: Vec<GainOffer>,
    /// Less than 0: the character receives it.
    pub karma: i32,
    pub open_karma: bool,
    pub nuyen_at_least: i64,
    pub buys: Option<Buys>,
}

/// The steps of quality paths that the character can take now.
pub async fn steps(
    pool: &SqlitePool,
    base: &CharacterBase,
    heat: i32,
) -> DataResult<Vec<StepOffer>> {
    let all = load(pool, QUALITIES).await?;
    let mut offers = vec![];
    for data in offered(pool, PATHS).await? {
        let name = text(&data, "name").to_string();
        let step = paths::step(&data, &name)?;
        if !paths::blocked(base, &step).is_empty() {
            continue;
        }
        let Some(for_heat) = heat::price(&data, heat)? else {
            continue;
        };
        let mut gains = vec![];
        for gain in paths::gains(base, &step) {
            let item = find(&all, &gain.id, &name)?;
            let q = quality(item);
            let own = rules(&q)?;
            // Steps and events have no price of their own.
            let each: i32 = match item.get("karma") {
                Some(_) if !own.pays_later => number(item, "karma")?,
                _ => 0,
            };
            let levels = match gain.levels.as_slice() {
                [] => vec![0],
                levels => levels.to_vec(),
            };
            let of_level = |level: u8| Quality {
                level,
                cost: each * i32::from(level.max(1)),
                ..q.clone()
            };
            gains.push(GainOffer {
                qualities: levels.into_iter().map(of_level).collect(),
                gain: gain.clone(),
            });
        }
        let options = match step.weapon {
            true => paths::weapons(base),
            false => paths::open_options(base, &step),
        };
        offers.push(StepOffer {
            path: text(&data, "path").to_string(),
            place: say!(
                "{source} p. {page}",
                source = text(&data, "source"),
                page = text(&data, "page")
            ),
            karma: paths::karma(base, &step),
            when: step.when,
            asks: step.asks,
            options,
            gains,
            open_karma: step.open_karma,
            nuyen_at_least: step.nuyen_at_least.saturating_add(for_heat),
            buys: step.buys,
            name,
            data,
        });
    }
    Ok(offers)
}

/// Whether it can be chosen from the list of qualities, or why not.
pub(crate) fn unavailable(q: &Quality) -> DataResult<Option<Said>> {
    let own = rules(q)?;
    if own.infection.is_some() || own.pays_later {
        return Ok(None);
    }
    let data = q.data.as_ref();
    let is = |field: &str| data.is_some_and(|d| d.get(field).is_some());
    Ok(if is("qualityPath") {
        Some(say!("it is a step of a quality path, taken in play"))
    } else if is("infected") && q.quality_type == QualityType::Positive {
        Some(say!("the game data doesn't say what the infection does"))
    } else {
        None
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sr6::qualities;
    use crate::sr6_shop::tests::{runner, shop};
    use personafix_core::model::magic::MagicTradition;

    async fn game() -> SqlitePool {
        let rot = json!({"id": "rot", "name": "Rot", "category": "Positive", "karma": "9", "infected": true,
            "arts": {"infection": {"strain": "I", "free": ["howl"], "optional": ["howl"], "ifAwakened": -4}}});
        shop(&[
            ("qualities/qualities", json!({"id": "fur", "name": "Fur", "category": "Positive", "karma": "3"})),
            ("qualities/qualities", json!({"id": "fins", "name": "Fins", "category": "Positive", "karma": "2", "perLevel": true, "maxLevel": 3})),
            ("qualities/qualities", json!({"id": "gift", "name": "Gift (Attribute)", "category": "Positive", "karma": "4"})),
            ("qualities/qualities", json!({"id": "tail", "name": "Tail", "category": "Negative", "karma": "-3"})),
            ("qualities/qualities", json!({"id": "vow", "name": "Vow", "category": "Negative", "karma": "-6", "qualityPath": "Oath",
                "arts": {"paysLater": true, "asks": "vow"}})),
            ("qualities/qualities", json!({"id": "kept", "name": "Kept", "category": "Path Event", "qualityPath": "Oath"})),
            ("qualities/qualities", rot),
            ("metatypes/infectedpowers", json!({"id": "howl", "name": "Howl (Loud)", "karma": "7", "perLevel": true,
                "arts": {"infectedPower": true}})),
            ("metatypes/changelings", json!({"id": "otter", "name": "Otter", "karma": "8",
                "positiveQualities": [
                    {"text": "Coat", "name": "Coat", "unresolved": true},
                    {"text": "Fins (3)", "name": "Fins", "detail": "3", "qualityId": "fins"},
                    {"text": "Gift (Body)", "name": "Gift", "detail": "Body", "qualityId": "gift"}],
                "negativeQualities": [{"text": "End", "name": "End", "unresolved": true}],
                "arts": {"parts": [{"part": "Coat", "options": ["fur", "fins"]}, {"part": "End", "options": ["tail"]}]}})),
            ("qualities/paths", json!({"id": "p1", "name": "Keep It", "path": "Oath", "source": "XX", "page": "4",
                "step": {"needs": ["vow"], "karma": -6, "drops": ["vow"], "when": "it was kept", "gains": [{"id": "kept"}]}})),
            ("qualities/paths", json!({"id": "p2", "name": "Reward", "path": "Oath",
                "step": {"needs": ["kept"], "gains": [{"id": "fins", "levels": [1, 2]}]}})),
        ])
        .await
    }

    #[tokio::test]
    async fn everything_can_be_chosen_but_the_steps_of_paths() {
        let list = qualities(&game().await).await.unwrap();
        let offer = |name: &str| list.offers.iter().find(|o| o.quality.name == name).unwrap();
        assert_eq!(offer("Vow").prices[0].karma, 0);
        assert_eq!(offer("Vow").ask.as_ref().unwrap().what, "vow");
        assert_eq!(offer("Rot").powers[0].name, "Howl (Loud)");
        assert_eq!(offer("Howl (Loud)").prices[0].karma, 7);
        assert_eq!(offer("Howl (Loud)").ask, None);
        let otter = offer("Otter");
        assert_eq!(otter.prices[0].karma, 8);
        let ask = otter.ask.as_ref().unwrap();
        assert_eq!(ask.what, "Coat + End");
        assert_eq!(ask.options, ["Fur + Tail", "Fins + Tail"]);
        let not: Vec<&str> = list.unavailable.iter().map(|u| u.name.as_str()).collect();
        assert_eq!(not, ["Kept"]);
    }

    #[tokio::test]
    async fn a_collective_brings_its_qualities_for_nothing() {
        let pool = game().await;
        let list = qualities(&pool).await.unwrap();
        let otter = list.offers.into_iter().find(|o| o.quality.name == "Otter");
        let mut otter = otter.unwrap().quality;
        let refused = brought(&pool, &otter).await.unwrap_err().problem().unwrap();
        assert_eq!(refused.template(), "{name}: choose {part}");
        assert!(refused.starts_with("Otter: choose "), "{refused}");
        otter.choice = "Fur + Tail".to_string();
        let mut all = vec![otter];
        for _ in 0..2 {
            // Again and again gives the same.
            assert!(
                settle(&pool, &mut all, "Mole", None)
                    .await
                    .unwrap()
                    .is_empty()
            );
            let got: Vec<_> = all
                .iter()
                .map(|q| (q.name.as_str(), q.level, q.choice.as_str(), q.free))
                .collect();
            assert_eq!(
                got[1..],
                [
                    ("Fur", 0, "", true),
                    ("Fins", 3, "", true),
                    ("Gift", 0, "Body", true),
                    ("Tail", 0, "", true)
                ]
            );
        }
        all.remove(0);
        settle(&pool, &mut all, "Mole", None).await.unwrap();
        assert!(all.is_empty());
    }

    #[tokio::test]
    async fn an_infection_costs_what_the_character_is() {
        let pool = game().await;
        let list = qualities(&pool).await.unwrap();
        let rot = list.offers.into_iter().find(|o| o.quality.name == "Rot");
        let mut rot = rot.unwrap().quality;
        rot.data.as_mut().unwrap()["picks"] = json!({"power": "howl", "was": "Adept"});
        let mut all = vec![rot];
        settle(&pool, &mut all, "Mole", Some(MagicTradition::Adept))
            .await
            .unwrap();
        assert_eq!(all[0].cost, 5);
        assert_eq!(
            (all[1].name.as_str(), all[1].level, all[1].free),
            ("Howl (Loud)", 1, true)
        );
    }

    #[tokio::test]
    async fn only_steps_that_can_be_taken_are_offered() {
        let pool = game().await;
        let mut c = runner().as_base();
        assert!(steps(&pool, &c, 0).await.unwrap().is_empty());
        c.qualities.push(Quality {
            id: "vow".to_string(),
            ..Default::default()
        });
        let found = steps(&pool, &c, 0).await.unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].karma, found[0].when.as_str()),
            (-6, "it was kept")
        );
        assert_eq!(found[0].gains[0].qualities[0].cost, 0);
        c.qualities[0].id = "kept".to_string();
        let found = steps(&pool, &c, 0).await.unwrap();
        let costs: Vec<i32> = found[0].gains[0].qualities.iter().map(|q| q.cost).collect();
        assert_eq!(costs, [2, 4]);
    }
}
