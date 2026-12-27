//! Martial arts: what they cost, and how much of them can be learned.
//!
//! They are kept among a character's items: an art, with its techniques (SR5) or advantages (SR4)
//! in it, and SR4's maneuvers beside it. Their price is in karma or build points, never nuyen.

use crate::model::said::{Said, name};
use crate::{say, say_n};
use serde::{Deserialize, Serialize};
use serde_json::json;
use ts_rs::TS;

use crate::engine::effects::{Effect, EffectKind};
use crate::engine::requirements::{self, Facts};
use crate::ledger::events::LedgerEvent;
use crate::model::{
    character::{CharacterDraft, ComputedCharacter},
    edition::Edition,
    items::{OwnedItem, find_mut},
    rule_table::{Rule, Rules},
};

pub const ART: &str = "martialarts/martialarts";
pub const MANEUVER: &str = "martialarts/maneuvers";
/// Or an SR4 art's advantage.
pub const TECHNIQUE: &str = "martialarts/techniques";

/// What a player pays, in karma or build points.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Prices {
    /// Each rating of an SR4 art, or an SR5 art that doesn't have a price of its own.
    pub art: i32,
    /// Each SR5 technique after an art's first.
    pub technique: i32,
    pub maneuver: i32,
    /// Arts that a quality gives.
    pub free: Vec<String>,
    /// SR6: how much less karma than each entry says.
    pub less: i32,
}

/// What an art and a maneuver cost, before anything else changes it.
fn each(rules: Rules, karma: bool) -> (i32, i32) {
    use Rule::*;
    match karma || rules.edition != Edition::SR4 {
        true => (rules.get(ArtKarma), rules.get(ManeuverKarma)),
        false => (rules.get(ArtPoints), rules.get(ManeuverPoints)),
    }
}

pub fn prices(effects: &[Effect], rules: Rules, karma: bool) -> Prices {
    let given = effects.iter().filter(|e| e.kind == EffectKind::MartialArt);
    let free = given.map(|e| e.name.clone()).collect();
    let (art, maneuver) = each(rules, karma);
    Prices {
        art,
        technique: rules.get(Rule::TechniqueKarma),
        maneuver,
        free,
        less: 0,
    }
}

fn of_kind<'a>(items: &'a [OwnedItem], kind: &'a str) -> impl Iterator<Item = &'a OwnedItem> {
    items.iter().filter(move |i| i.kind == kind)
}

fn techniques(art: &OwnedItem) -> usize {
    of_kind(&art.children, TECHNIQUE).count()
}

/// Whether a quality gives it.
fn granted(art: &OwnedItem, effects: &[Effect]) -> bool {
    let mut all = effects.iter();
    all.any(|e| e.kind == EffectKind::MartialArt && e.name == art.name)
}

/// One that only a quality can give.
fn only_granted(art: &OwnedItem) -> bool {
    art.field("isquality") == "True"
}

/// Ratings of SR4 arts, which count against the limit on positive qualities.
pub fn sr4_ratings(items: &[OwnedItem], rules: Rules, karma: bool) -> i32 {
    let ratings: i32 = of_kind(items, ART).map(|a| a.rating.max(0)).sum();
    ratings * each(rules, karma).0
}

/// Everything together. `karma`: not build points.
pub fn cost<'a>(
    items: &[OwnedItem],
    effects: &[Effect],
    rules: impl Into<Rules<'a>>,
    karma: bool,
) -> i32 {
    let rules = rules.into();
    if rules.edition == Edition::SR4 {
        let maneuvers = of_kind(items, MANEUVER).count() as i32;
        return sr4_ratings(items, rules, karma) + maneuvers * each(rules, karma).1;
    }
    let usual = rules.get(Rule::ArtKarma);
    let technique = rules.get(Rule::TechniqueKarma);
    let art = |a: &OwnedItem| {
        let own = match granted(a, effects) {
            true => 0,
            false => a.field("cost").parse().unwrap_or(usual),
        };
        own + technique * (techniques(a) as i32 - 1).max(0)
    };
    of_kind(items, ART).map(art).sum()
}

/// What breaks the rules, worded for display.
pub fn problems(draft: &CharacterDraft, effects: &[Effect], in_play: bool) -> Vec<Said> {
    let arts: Vec<&OwnedItem> = of_kind(&draft.items, ART).collect();
    let mut out = vec![];
    for (at, art) in arts.iter().enumerate() {
        let name = name(ART, &art.name);
        if arts[..at].iter().any(|a| a.name == art.name) {
            out.push(say!("{name} is listed twice", name));
        }
    }
    if draft.edition == Edition::SR4 {
        let mut ratings = 0;
        for art in &arts {
            let (name, rating, known) = (name(ART, &art.name), art.rating, techniques(art));
            ratings += rating.max(0);
            if !(1..=4).contains(&rating) {
                out.push(say!(
                    "{name} has a rating of {rating}, not 1 to 4",
                    name,
                    rating
                ));
            }
            if known as i32 > rating {
                out.push(say!(
                    "{name} {rating} has {known} advantages; it allows {rating}",
                    name,
                    rating,
                    known
                ));
            }
        }
        let maneuvers = of_kind(&draft.items, MANEUVER).count() as i32;
        if maneuvers > 2 * ratings {
            let most = 2 * ratings;
            out.push(say!(
                "{maneuvers} maneuvers known; the martial arts allow {most}",
                maneuvers,
                most
            ));
        }
        return out;
    }

    let mut facts = Facts::from_draft(draft, 6.0);
    facts.career = in_play;
    for art in &arts {
        let free = granted(art, effects);
        if only_granted(art) && !free {
            out.push(say!(
                "{name} only comes with its quality",
                name = name(ART, &art.name)
            ));
        }
        if only_granted(art) && techniques(art) > 1 {
            out.push(say!(
                "{name} is a single technique",
                name = name(ART, &art.name)
            ));
        }
        for i in std::iter::once(*art).chain(of_kind(&art.children, TECHNIQUE)) {
            let Some(required) = i.data.get("required") else {
                continue;
            };
            let found = requirements::check(&json!({ "required": required }), "martialart", &facts);
            out.extend(found.blocked.iter().map(|b| {
                say!(
                    "{name}: {problem}",
                    name = name(&i.kind, &i.name),
                    problem = b
                )
            }));
            let unknown = found.unknown.iter();
            out.extend(unknown.map(|u| {
                say!(
                    "{name}: '{tag}' can't be checked",
                    name = name(&i.kind, &i.name),
                    tag = u
                )
            }));
        }
    }
    if !in_play {
        let bought = arts.iter().filter(|a| !granted(a, effects)).count();
        let rule = |rule| usize::try_from(draft.rules().get(rule)).unwrap_or(0);
        let most = rule(Rule::ArtsAtCreation);
        if bought > most {
            out.push(say_n!(
                most,
                "{bought} martial arts learned; one is allowed at creation",
                "{bought} martial arts learned; {n} are allowed at creation",
                bought
            ));
        }
        let known: usize = arts.iter().map(|a| techniques(a)).sum();
        let most = rule(Rule::TechniquesAtCreation);
        if known > most {
            out.push(say!(
                "{known} martial arts techniques learned; {most} are allowed at creation",
                known,
                most
            ));
        }
    }
    out
}

/// The price of an event that is about martial arts, if the rules allow it.
pub fn check(c: &ComputedCharacter, event: &LedgerEvent) -> Result<Option<i32>, Said> {
    let mut after = c.base.as_draft();
    let rules = c.base.rules();
    let paid = match event {
        LedgerEvent::ItemAcquired {
            item,
            parent_id,
            karma,
            ..
        } if item.file() == "martialarts" => {
            match parent_id {
                None => after.items.push(item.as_ref().clone()),
                Some(id) => {
                    let art = find_mut(&mut after.items, id).filter(|a| a.kind == ART);
                    let art = art.ok_or_else(|| {
                        say!(
                            "There is no art to add {name} to",
                            name = name(&item.kind, &item.name)
                        )
                    })?;
                    art.children.push(item.as_ref().clone());
                }
            }
            *karma
        }
        LedgerEvent::ItemChanged {
            item_id,
            change,
            karma,
            ..
        } => {
            let art = find_mut(&mut after.items, item_id);
            let Some(art) = art.filter(|a| a.file() == "martialarts") else {
                return Ok(None);
            };
            change.apply(art);
            *karma
        }
        _ => return Ok(None),
    };
    let before = c.base.as_draft();
    let known = problems(&before, &c.effects, true);
    let mut new = problems(&after, &c.effects, true).into_iter();
    if let Some(problem) = new.find(|p| !known.contains(p)) {
        return Err(problem);
    }
    let total = |d: &CharacterDraft| cost(&d.items, &c.effects, rules, true);
    let price = total(&after) - total(&before);
    match paid == price {
        true => Ok(Some(price)),
        false => Err(say!("That costs {price} karma, not {paid}", price, paid)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;

    fn art(name: &str, rating: i32, known: usize) -> OwnedItem {
        let one = OwnedItem {
            kind: TECHNIQUE.to_string(),
            name: "Kick Attack".to_string(),
            ..Default::default()
        };
        OwnedItem {
            id: name.to_string(),
            kind: ART.to_string(),
            name: name.to_string(),
            rating,
            data: json!({}),
            children: vec![one; known],
            ..Default::default()
        }
    }

    fn maneuver() -> OwnedItem {
        OwnedItem {
            kind: MANEUVER.to_string(),
            ..Default::default()
        }
    }

    fn found(edition: Edition, items: Vec<OwnedItem>, effects: &[Effect]) -> Vec<Said> {
        let mut c = base(edition);
        c.items = items;
        problems(&c.as_draft(), effects, false)
    }

    #[test]
    fn sr4_arts_are_paid_by_rating_and_maneuvers_each() {
        let items = [art("Karate", 3, 3), maneuver(), maneuver()];
        assert_eq!(cost(&items, &[], Edition::SR4, false), 15 + 4);
        assert_eq!(cost(&items, &[], Edition::SR4, true), 30 + 8);
        assert_eq!(sr4_ratings(&items, Edition::SR4.into(), false), 15);
        assert!(found(Edition::SR4, items.to_vec(), &[]).is_empty());
    }

    #[test]
    fn sr4_ratings_limit_what_is_known() {
        assert_eq!(found(Edition::SR4, vec![art("Karate", 1, 2)], &[]).len(), 1);
        assert_eq!(found(Edition::SR4, vec![art("Karate", 5, 0)], &[]).len(), 1);
        let items = vec![art("Karate", 1, 1), maneuver(), maneuver(), maneuver()];
        assert_eq!(found(Edition::SR4, items, &[]).len(), 1);
    }

    #[test]
    fn an_sr5_art_comes_with_one_technique() {
        let price = |known| cost(&[art("Karate", 0, known)], &[], Edition::SR5, true);
        assert_eq!([0, 1, 2, 5].map(price), [7, 7, 12, 27]);
        let mut dear = art("Unified Mana", 0, 1);
        dear.data = json!({"cost": "15"});
        assert_eq!(cost(&[dear], &[], Edition::SR5, true), 15);
    }

    #[test]
    fn sr5_creation_allows_one_art_and_five_techniques() {
        let two = vec![art("Karate", 0, 1), art("Aikido", 0, 1)];
        assert_eq!(found(Edition::SR5, two, &[]).len(), 1);
        assert_eq!(found(Edition::SR5, vec![art("Karate", 0, 6)], &[]).len(), 1);
    }

    #[test]
    fn an_art_from_a_quality_is_free_and_does_not_count() {
        let mut pony = art("One Trick Pony", 0, 1);
        pony.data = json!({"isquality": "True"});
        let items = vec![pony, art("Karate", 0, 1)];
        assert_eq!(found(Edition::SR5, items.clone(), &[]).len(), 2);
        let gift = [Effect::new(EffectKind::MartialArt, "One Trick Pony", 0.0)];
        assert!(found(Edition::SR5, items.clone(), &gift).is_empty());
        assert_eq!(cost(&items, &gift, Edition::SR5, true), 7);
    }

    #[test]
    fn some_arts_need_magic() {
        let mut mana = art("Unified Mana", 0, 1);
        mana.data = json!({"required": {"allof": {"magenabled": ""}}});
        assert_eq!(found(Edition::SR5, vec![mana], &[]).len(), 1);
    }
}
