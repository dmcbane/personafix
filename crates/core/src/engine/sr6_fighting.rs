//! Martial arts of SR6 (Firing Squad p. 96-106). A style is an item with its techniques in it, the
//! one that comes with it `included`. They cost karma and nuyen, which each entry says itself.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::sr6_gear::data::rules_of;
use crate::ledger::events::LedgerEvent;
use crate::model::{
    character::CharacterBase,
    items::{OwnedItem, find},
    qualities::Quality,
    said::{self, Said},
};
pub use crate::rules::martial_arts::{ART, TECHNIQUE};
use crate::say;

/// Techniques of this category go with any style.
pub const GENERAL: &str = "General";

/// An entry's `art`, of a style or a technique.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct ArtFacts {
    pub karma: i32,
    /// What a style teaches, or what a technique belongs to.
    pub categories: Vec<String>,
    /// The technique that comes with a style.
    pub signature: Option<Signature>,
    /// What a technique can be learned for, once each.
    pub picks: Vec<String>,
    /// Techniques that have to be known first, by id.
    pub requires: Vec<String>,
    /// Uses of Edge that cost a point less, by id.
    pub less_edge: Vec<String>,
    /// And those that cost none.
    pub free_edge: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Signature {
    pub id: String,
    pub choice: String,
}

/// A use of Edge that this character pays less for.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6CheaperEdge {
    /// The entry in `edge/uses`.
    pub id: String,
    pub less: i32,
    /// It costs nothing.
    pub free: bool,
}

fn named(item: &OwnedItem) -> said::Arg {
    said::name(&item.kind, item.label())
}

pub fn is_art(item: &OwnedItem) -> bool {
    item.file() == "martialarts"
}

pub fn facts(item: &OwnedItem) -> Result<ArtFacts, Said> {
    let read = ArtFacts::deserialize(&item.data["art"]);
    read.map_err(|e| {
        say!(
            "{name}: the game data can't be read: {problem}",
            name = named(item),
            problem = e.to_string()
        )
    })
}

fn same(a: &OwnedItem, b: &OwnedItem) -> bool {
    a.catalog_id == b.catalog_id && a.choice == b.choice
}

fn styles(items: &[OwnedItem]) -> impl Iterator<Item = &OwnedItem> {
    items.iter().filter(|i| i.kind == ART)
}

/// With the style that taught each.
fn learned(items: &[OwnedItem]) -> impl Iterator<Item = (&OwnedItem, &OwnedItem)> {
    styles(items).flat_map(|style| style.children.iter().map(move |t| (style, t)))
}

/// Every technique once, even if two styles come with it.
pub fn techniques(items: &[OwnedItem]) -> Vec<OwnedItem> {
    let mut out: Vec<OwnedItem> = vec![];
    for (_, technique) in learned(items) {
        if !out.iter().any(|o| same(o, technique)) {
            out.push(OwnedItem {
                id: technique.id.clone(),
                catalog_id: technique.catalog_id.clone(),
                kind: technique.kind.clone(),
                name: technique.name.clone(),
                choice: technique.choice.clone(),
                data: technique.data.clone(),
                ..Default::default()
            });
        }
    }
    out
}

/// How much less karma each of them costs because of qualities.
pub fn less_karma(qualities: &[Quality]) -> i32 {
    let data = qualities.iter().filter_map(|q| Some((q, q.data.as_ref()?)));
    // What can't be read is reported with what the quality does.
    let less = data.map(|(q, d)| rules_of(d, &q.name).unwrap_or_default().art_karma_less);
    less.max().unwrap_or(0).clamp(0, 100)
}

fn price(item: &OwnedItem, less: i32) -> Result<i32, Said> {
    match item.included {
        true => Ok(0),
        false => Ok((facts(item)?.karma.clamp(0, 1000) - less).max(0)),
    }
}

/// What all of them cost. Those that can't be read are among the problems.
pub fn karma(items: &[OwnedItem], qualities: &[Quality]) -> i32 {
    let less = less_karma(qualities);
    let all = styles(items).chain(learned(items).map(|(_, t)| t));
    all.map(|i| price(i, less).unwrap_or(0)).sum()
}

/// What is wrong with learning a technique with a style.
fn problem(style: &OwnedItem, technique: &OwnedItem, items: &[OwnedItem]) -> Result<(), Said> {
    let (teaches, own) = (facts(style)?, facts(technique)?);
    if technique.included {
        let fits = |s: &Signature| s.id == technique.catalog_id && s.choice == technique.choice;
        return match teaches.signature.as_ref().is_some_and(fits) {
            true => Ok(()),
            false => Err(say!(
                "{style} doesn't come with {name}",
                style = named(style),
                name = named(technique)
            )),
        };
    }
    let taught = |c: &String| c == GENERAL || teaches.categories.contains(c);
    if technique.kind != TECHNIQUE || !own.categories.iter().any(taught) {
        return Err(say!(
            "{style} doesn't teach {name}",
            style = named(style),
            name = named(technique)
        ));
    }
    if own.picks.is_empty() != technique.choice.is_empty()
        || !own.picks.is_empty() && !own.picks.contains(&technique.choice)
    {
        return Err(say!(
            "{name}: choose what it is for",
            name = named(technique)
        ));
    }
    let known = |id: &&String| learned(items).any(|(_, t)| t.catalog_id == **id);
    if own.requires.iter().any(|id| !known(&id)) {
        return Err(say!(
            "{name} needs another technique first, see {source} p. {page}",
            name = named(technique),
            source = said::name("", technique.field("source")),
            page = technique.field("page")
        ));
    }
    Ok(())
}

/// What breaks the rules when a character is made.
pub fn problems(items: &[OwnedItem]) -> Vec<Said> {
    let mut out = vec![];
    let all: Vec<&OwnedItem> = styles(items).collect();
    for (at, style) in all.iter().enumerate() {
        if all[..at].iter().any(|s| s.catalog_id == style.catalog_id) {
            out.push(say!("{name} is listed twice", name = named(style)));
        }
        out.extend(facts(style).err());
    }
    let known: Vec<_> = learned(items).collect();
    for (at, (style, technique)) in known.iter().enumerate() {
        out.extend(problem(style, technique, items).err());
        let again = known
            .iter()
            .enumerate()
            .any(|(other, (_, t))| same(t, technique) && (t.included || other < at) && other != at);
        if again && !technique.included {
            out.push(say!(
                "{name} is known already, and learned once only",
                name = named(technique)
            ));
        }
    }
    out
}

/// The price in karma of learning something in play, and what is paid. None: it isn't about this.
pub fn learn(base: &CharacterBase, event: &LedgerEvent) -> Result<Option<(i32, i32)>, Said> {
    let LedgerEvent::ItemAcquired {
        item,
        parent_id,
        karma,
        ..
    } = event
    else {
        return Ok(None);
    };
    if !is_art(item) {
        return Ok(None);
    }
    match parent_id {
        None if item.kind == ART => {
            if styles(&base.items).any(|s| s.catalog_id == item.catalog_id) {
                return Err(say!("{name} is known already", name = named(item)));
            }
            facts(item)?;
            for technique in &item.children {
                if !technique.included {
                    return Err(say!(
                        "{name} is learned after its style",
                        name = named(technique)
                    ));
                }
                problem(item, technique, &base.items)?;
            }
        }
        _ => {
            let style = parent_id.as_ref().and_then(|id| find(&base.items, id));
            let style = style
                .filter(|s| s.kind == ART)
                .ok_or_else(|| say!("{name} is learned as part of a style", name = named(item)))?;
            if learned(&base.items).any(|(_, t)| same(t, item)) {
                return Err(say!(
                    "{name} is known already, and learned once only",
                    name = named(item)
                ));
            }
            // Only what comes with a style is free.
            let bought = OwnedItem {
                included: false,
                ..item.as_ref().clone()
            };
            problem(style, &bought, &base.items)?;
            return Ok(Some((price(&bought, less_karma(&base.qualities))?, *karma)));
        }
    }
    Ok(Some((price(item, less_karma(&base.qualities))?, *karma)))
}

/// Uses of Edge that cost less. Several techniques don't add up.
pub fn cheaper_edge(items: &[OwnedItem]) -> Vec<Sr6CheaperEdge> {
    let mut out: BTreeMap<String, Sr6CheaperEdge> = BTreeMap::new();
    // What can't be read is among the notes.
    let all = techniques(items).into_iter().filter_map(|t| facts(&t).ok());
    for facts in all {
        let less = facts.less_edge.into_iter().map(|id| (id, false));
        for (id, free) in less.chain(facts.free_edge.into_iter().map(|id| (id, true))) {
            let entry = out.entry(id.clone()).or_default();
            entry.id = id;
            entry.less = 1;
            entry.free |= free;
        }
    }
    out.into_values().collect()
}

/// What can't be read.
pub fn notes(items: &[OwnedItem]) -> Vec<Said> {
    let all = styles(items).chain(learned(items).map(|(_, t)| t));
    all.filter_map(|i| facts(i).err()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::engine::sr6_traits::tests::{quality, show};
    use crate::model::edition::Edition;
    use serde_json::{Value, json};

    fn entry(kind: &str, name: &str, art: Value) -> OwnedItem {
        OwnedItem {
            id: format!("own-{name}"),
            catalog_id: name.to_string(),
            kind: kind.to_string(),
            name: name.to_string(),
            data: json!({"cost": "300", "source": "XX", "page": "3", "art": art}),
            ..Default::default()
        }
    }

    fn technique(name: &str, more: Value) -> OwnedItem {
        let mut art = json!({"karma": 4, "categories": ["Splashing"]});
        for (field, value) in more.as_object().into_iter().flatten() {
            art[field] = value.clone();
        }
        entry(TECHNIQUE, name, art)
    }

    /// Comes with the Mop Swing.
    fn style(name: &str, more: Vec<OwnedItem>) -> OwnedItem {
        let art = json!({"karma": 9, "categories": ["Splashing", "Wiping"],
            "signature": {"id": "Mop Swing"}});
        let mut out = entry(ART, name, art);
        let mut free = technique(
            "Mop Swing",
            json!({"categories": ["Mopping"],
            "requires": ["Bucket Lift"], "lessEdge": ["dash"]}),
        );
        free.included = true;
        out.children = vec![free];
        out.children.extend(more);
        out
    }

    fn told(items: &[OwnedItem]) -> Vec<String> {
        problems(items).iter().map(Said::to_string).collect()
    }

    fn chosen(choice: &str) -> OwnedItem {
        let mut out = technique("Sponge Aim", json!({"picks": ["Walls", "Floors"]}));
        out.choice = choice.to_string();
        out
    }

    #[test]
    fn a_style_and_what_it_does_not_bring_cost_karma() {
        let items = [style("Janitor", vec![technique("Rinse", json!({}))])];
        assert_eq!(karma(&items, &[]), 9 + 4);
        assert_eq!(told(&items), Vec::<String>::new());
        let gifted = quality("Gifted", 1, "", json!({"rules": {"artKarmaLess": 3}}));
        assert_eq!(karma(&items, &[gifted]), 6 + 1);
    }

    #[test]
    fn what_comes_with_a_style_needs_nothing_else() {
        let items = [style("Janitor", vec![])];
        assert!(told(&items).is_empty());
        let bought = technique("Dive", json!({"requires": ["Bucket Lift"]}));
        let found = told(&[style("Janitor", vec![bought])]);
        assert_eq!(found, ["Dive needs another technique first, see XX p. 3"]);
        let other = technique("Mop Swing", json!({"categories": ["Mopping"]}));
        let mut wrong = style("Janitor", vec![]);
        wrong.children = vec![OwnedItem {
            included: true,
            catalog_id: "Other".into(),
            ..other
        }];
        assert_eq!(told(&[wrong]), ["Janitor doesn't come with Mop Swing"]);
    }

    #[test]
    fn a_style_teaches_its_categories_and_what_is_general() {
        let of = |category: &str| technique("Rinse", json!({"categories": [category]}));
        let told = |t| told(&[style("Janitor", vec![t])]);
        assert!(told(of("Wiping")).is_empty() && told(of("General")).is_empty());
        assert_eq!(told(of("Juggling")), ["Janitor doesn't teach Rinse"]);
    }

    #[test]
    fn two_styles_can_come_with_the_same_technique() {
        let items = [style("Janitor", vec![]), style("Butler", vec![])];
        assert!(told(&items).is_empty());
        assert_eq!(techniques(&items).len(), 1);
        let cheaper = cheaper_edge(&items);
        assert_eq!(cheaper.len(), 1);
        assert_eq!((cheaper[0].id.as_str(), cheaper[0].less), ("dash", 1));
        assert!(!cheaper[0].free);
        let twice = [style("Janitor", vec![]), style("Janitor", vec![])];
        assert_eq!(told(&twice), ["Janitor is listed twice"]);
    }

    #[test]
    fn a_technique_is_learned_once_for_each_choice() {
        let rinse = || technique("Rinse", json!({}));
        let twice = [
            style("Janitor", vec![rinse()]),
            style("Butler", vec![rinse()]),
        ];
        assert_eq!(
            told(&twice),
            ["Rinse is known already, and learned once only"]
        );
        let both = [style("Janitor", vec![chosen("Walls"), chosen("Floors")])];
        assert!(told(&both).is_empty());
        assert_eq!(techniques(&both).len(), 3);
        let unsaid = told(&[style("Janitor", vec![chosen("")])]);
        assert_eq!(unsaid, ["Sponge Aim: choose what it is for"]);
        let odd = told(&[style("Janitor", vec![chosen("Roofs")])]);
        assert_eq!(odd.len(), 1);
    }

    fn acquired(item: OwnedItem, parent: Option<&str>, karma: i32) -> LedgerEvent {
        LedgerEvent::ItemAcquired {
            item: Box::new(item),
            parent_id: parent.map(str::to_string),
            nuyen: 300,
            karma,
        }
    }

    #[test]
    fn in_play_a_style_comes_first() {
        let mut base = base(Edition::SR6);
        let event = acquired(style("Janitor", vec![]), None, 9);
        assert_eq!(learn(&base, &event).unwrap(), Some((9, 9)));
        let more = style("Janitor", vec![technique("Rinse", json!({}))]);
        assert!(learn(&base, &acquired(more, None, 9)).is_err());
        let rinse = technique("Rinse", json!({}));
        assert!(learn(&base, &acquired(rinse.clone(), None, 4)).is_err());
        base.items = vec![style("Janitor", vec![])];
        assert!(learn(&base, &event).is_err());
        let event = acquired(rinse.clone(), Some("own-Janitor"), 4);
        assert_eq!(learn(&base, &event).unwrap(), Some((4, 4)));
        // Nobody can say that it came with the style.
        let free = OwnedItem {
            included: true,
            ..rinse.clone()
        };
        let event = acquired(free, Some("own-Janitor"), 0);
        assert_eq!(learn(&base, &event).unwrap(), Some((4, 0)));
        base.items[0].children.push(rinse.clone());
        let again = learn(&base, &acquired(rinse, Some("own-Janitor"), 4));
        assert!(again.unwrap_err().to_string().contains("known already"));
        // A style is still worth learning if its own technique was bought before.
        let swing = technique("Mop Swing", json!({}));
        base.items[0].children = vec![swing];
        let event = acquired(style("Butler", vec![]), None, 9);
        assert_eq!(learn(&base, &event).unwrap(), Some((9, 9)));
    }

    #[test]
    fn techniques_change_numbers_once() {
        let mut hard = technique("Mop Swing", json!({}));
        hard.data["effects"] = json!({"unarmedDamage": 2});
        hard.data["play"] = json!({"lines": [{"at": ["Attacks"], "text": "mind the floor"}]});
        hard.included = true;
        let of = |name: &str| OwnedItem {
            children: vec![hard.clone()],
            ..style(name, vec![])
        };
        let damage = |items| {
            let c = show(vec![], items);
            assert_eq!(c.unapplied, Vec::<Said>::new());
            let sheet = c.sr6.unwrap();
            (sheet.weapons[0].damage.clone(), sheet.play.reminders.len())
        };
        let (plain, none) = damage(vec![]);
        let (one, line) = damage(vec![of("Janitor")]);
        let value = |s: &str| s.trim_end_matches('S').parse::<i32>().unwrap();
        assert_eq!(value(&one), value(&plain) + 2);
        assert_eq!(line, none + 1);
        assert_eq!(damage(vec![of("Janitor"), of("Butler")]), (one, line));
    }

    #[test]
    fn strength_adds_to_weapons_of_the_kind_that_was_picked() {
        let mop = |category: &str| OwnedItem {
            id: category.to_string(),
            kind: "weapons/weapons".to_string(),
            name: category.to_string(),
            data: json!({"category": category, "damageValue": 3, "damageType": "S",
                "damageText": "3S", "attackRatings": [5, null, null, null, null],
                "rules": {"skill": "Close Combat"}}),
            quantity: 1.0,
            ..Default::default()
        };
        let mut aim = chosen("Mops");
        aim.data["effects"] = json!({"chosenKindStrength": 3});
        let damage = |items: Vec<OwnedItem>, which: &str| {
            let sheet = show(vec![], items).sr6.unwrap();
            let found = sheet.weapons.into_iter().find(|w| w.name == which);
            found.unwrap().damage
        };
        let known = style("Janitor", vec![aim]);
        let all = || vec![known.clone(), mop("Mops"), mop("Brooms")];
        let strength: i32 = i32::from(show(vec![], vec![]).computed_attributes.strength);
        let more = (strength + 2) / 3;
        assert!(more > 0);
        assert_eq!(damage(all(), "Mops"), format!("{}S", 3 + more));
        assert_eq!(damage(all(), "Brooms"), "3S");
    }
}
