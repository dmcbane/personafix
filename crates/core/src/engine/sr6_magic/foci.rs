//! Foci: bonding them, how many someone can have, and what they add. p. 153-155.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{data::rules, powers, spells::RITUALS};
use crate::engine::sr6_gear::data::number;
use crate::model::said::{self, Said};
use crate::model::{character::CharacterBase, items::OwnedItem};
use crate::say;

/// What the Force of a focus is added to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Use {
    Spells,
    Rituals,
    /// Defending others against spells, and ending them.
    Counterspelling,
    /// Nothing: it keeps up a spell instead.
    Sustaining,
    Preparations,
    Disenchanting,
    /// The dice of a grade of initiation when resisting drain.
    Drain,
    /// Every test with Magic.
    Magic,
    Summoning,
    /// Nothing: it gives Edge.
    Banishing,
    /// Nothing: it holds an adept power.
    Power,
    /// Attacks with a weapon.
    Weapon,
    /// Something that the app doesn't work out.
    Told,
}

/// What it does, and the kind of spell or spirit it is made for.
fn purpose(item: &OwnedItem) -> Result<Option<(Use, &str)>, Said> {
    let uses: BTreeMap<String, Use> = rules(Some(&item.data), &item.name)?.focus;
    if uses.is_empty() {
        return Ok(None);
    }
    if let Some(only) = uses.get("") {
        return Ok(Some((*only, item.choice.as_str())));
    }
    let (what, of) = item.choice.split_once(": ").unwrap_or((&item.choice, ""));
    let found = uses.get(what);
    let found = found.ok_or_else(|| {
        say!(
            "{name}: choose what it is for",
            name = said::name(&item.kind, &item.name)
        )
    })?;
    Ok(Some((*found, of)))
}

pub fn is_focus(item: &OwnedItem) -> bool {
    !matches!(purpose(item), Ok(None))
}

/// It works now. Anything that isn't a focus does without being bonded.
pub fn is_awake(item: &OwnedItem) -> bool {
    !is_focus(item) || (item.bonded && item.active && item.in_use())
}

/// The book says more about it than the app applies.
pub fn is_told(item: &OwnedItem) -> bool {
    matches!(purpose(item), Ok(Some((Use::Told, _))))
}

/// Karma to bond it.
pub fn bonding(item: &OwnedItem) -> Result<i32, Said> {
    let price = number(item, "bondingKarma")?;
    let price = price.filter(|p| (1.0..=10_000.0).contains(p));
    price.map(|p| p as i32).ok_or_else(|| {
        say!(
            "{name}: the data doesn't say what bonding it costs",
            name = said::name(&item.kind, &item.name)
        )
    })
}

/// All foci someone has along or at home.
fn all(items: &[OwnedItem]) -> Vec<&OwnedItem> {
    let mut out = vec![];
    for item in items {
        if is_focus(item) {
            out.push(item);
        }
        out.extend(all(&item.children));
    }
    out
}

/// It, or something in it, is bonded already.
pub fn has_bonded(item: &OwnedItem) -> bool {
    item.bonded || item.children.iter().any(has_bonded)
}

/// Karma that a new character spends on bonding. What has no price is among the [`problems`].
pub fn karma(items: &[OwnedItem]) -> i32 {
    let bonded = all(items).into_iter().filter(|i| i.bonded);
    let each = bonded.map(|i| bonding(i).unwrap_or(0));
    each.fold(0, i32::saturating_add)
}

/// Levels of the power in a qi focus: its Force is four times the points that they cost.
fn levels(item: &OwnedItem, each: i32) -> Result<i32, Said> {
    let force = item.rating.clamp(0, 100) * 100;
    match each > 0 && force > 0 && force % (4 * each) == 0 {
        true => Ok(force / (4 * each)),
        false => Err(say!(
            "{name} ({choice}): its Force must be a multiple of {each}",
            name = said::name(&item.kind, &item.name),
            choice = said::name("", &item.choice),
            each = f64::from(4 * each) / 100.0
        )),
    }
}

/// The power that a focus holds, with its levels.
pub fn held(item: &OwnedItem) -> Result<Vec<(powers::Given, i32)>, Said> {
    if !matches!(purpose(item)?, Some((Use::Power, _))) {
        return Ok(vec![]);
    }
    let given = powers::given(item)?;
    if given.is_empty() {
        return Err(say!(
            "{name}: choose the power in it",
            name = said::name(&item.kind, &item.name)
        ));
    }
    let with_levels = |g: powers::Given| {
        let each = powers::each(&g.data, &g.name, &g.choice)?;
        let levels = levels(item, each)?;
        if levels > 1 && !powers::has_levels(&g.data) {
            let force = each * 4 / 100;
            return Err(say!(
                "{name} takes a focus of Force {force}",
                name = said::name("powers/powers", &g.name),
                force
            ));
        }
        Ok((g, levels))
    };
    given.into_iter().map(with_levels).collect()
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FocusLine {
    pub id: String,
    pub name: String,
    pub force: i32,
    pub bonded: bool,
    /// Bonded, along and switched on.
    pub active: bool,
    /// Karma to bond it.
    pub karma: i32,
    /// The kind of spell it can keep up. None: it isn't for that.
    pub sustains: Option<String>,
}

pub fn lines(base: &CharacterBase) -> Vec<FocusLine> {
    let line = |item: &OwnedItem| FocusLine {
        id: item.id.clone(),
        name: item.label(),
        force: item.rating,
        bonded: item.bonded,
        active: is_awake(item),
        // What can't be read is among the problems.
        karma: bonding(item).unwrap_or(0),
        sustains: match purpose(item) {
            Ok(Some((Use::Sustaining, of))) => Some(of.to_string()),
            _ => None,
        },
    };
    all(&base.items).into_iter().map(line).collect()
}

/// The foci that work now.
#[derive(Default)]
pub struct Awake<'a>(Vec<(Use, &'a str, i32)>);

impl<'a> Awake<'a> {
    pub fn of(items: &'a [OwnedItem]) -> Self {
        let awake = all(items).into_iter().filter(|i| is_awake(i));
        let read = awake.filter_map(|i| {
            let (what, of) = purpose(i).ok()??;
            Some((what, of, i.rating.max(0)))
        });
        Awake(read.collect())
    }

    /// Dice for a test with Magic. Only one focus counts for each (p. 154).
    pub fn dice(&self, what: Use, category: &str) -> i32 {
        let counts = |f: &&(Use, &str, i32)| {
            f.0 == Use::Magic || (f.0 == what && (f.1.is_empty() || f.1 == category))
        };
        self.0.iter().filter(counts).map(|f| f.2).max().unwrap_or(0)
    }

    /// Dice for a ritual, given the category of its spell. Any ritual focus helps with a ritual that
    /// uses no spell, and one for rituals in general with all of them (p. 155).
    pub fn ritual(&self, spell: &str) -> i32 {
        let counts = |f: &&(Use, &str, i32)| match f.0 {
            Use::Magic => true,
            Use::Rituals => spell.is_empty() || ["", RITUALS, spell].contains(&f.1),
            _ => false,
        };
        self.0.iter().filter(counts).map(|f| f.2).max().unwrap_or(0)
    }

    /// Dice of the best focus of one kind, without those that help every test.
    pub fn only(&self, what: Use) -> i32 {
        let all = self.0.iter().filter(|f| f.0 == what);
        all.map(|f| f.2).max().unwrap_or(0)
    }

    /// Dice for one kind of spell or spirit only, on top of what [`Self::dice`] gives without one.
    pub fn by_kind(&self, what: Use) -> Vec<(String, i32)> {
        let general = self.dice(what, "");
        let mut best: BTreeMap<&str, i32> = BTreeMap::new();
        for (_, of, force) in self.0.iter().filter(|f| f.0 == what && !f.1.is_empty()) {
            let now = best.entry(*of).or_default();
            *now = (*now).max(*force);
        }
        let more = best
            .into_iter()
            .map(|(of, f)| (of.to_string(), f - general));
        more.filter(|(_, dice)| *dice > 0).collect()
    }

    /// Foci that give Edge against weaker spirits of one kind.
    pub fn banishing(&self) -> Vec<Said> {
        let all = self.0.iter().filter(|f| f.0 == Use::Banishing);
        all.map(|(_, of, force)| {
            say!(
                "1 Edge against {of} below Force {force}",
                of = said::name("", *of),
                force
            )
        })
        .collect()
    }
}

/// What can't be, with what Essence leaves of Magic.
pub fn problems(base: &CharacterBase) -> Vec<Said> {
    let all = all(&base.items);
    let bonded = all.iter().filter(|i| i.bonded);
    let magic = i32::from(super::grades::magic(base));
    let mut out = vec![];
    for item in bonded.clone() {
        let force = item.rating;
        if force > magic {
            out.push(say!(
                "{name}: Force {force} is above Magic {magic}",
                name = item.said(),
                force,
                magic
            ));
        }
        out.extend(bonding(item).err());
    }
    for item in &all {
        out.extend(held(item).err());
        let for_adepts = matches!(purpose(item), Ok(Some((Use::Power, _))));
        if item.bonded && for_adepts && !super::has_powers(base.magic_tradition) {
            out.push(say!("{name} only works for adepts", name = item.said()));
        }
    }
    let count = bonded.clone().count();
    if count as i64 > i64::from(magic) {
        out.push(say!(
            "{count} foci are bonded; Magic allows {magic}",
            count,
            magic
        ));
    }
    let force = bonded.map(|i| i.rating).fold(0, i32::saturating_add);
    if force > magic * 5 {
        let most = magic * 5;
        out.push(say!(
            "The bonded foci have Force {force} of {most}",
            force,
            most
        ));
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::grades::tests::initiate;
    use super::*;
    use crate::model::magic::MagicTradition;
    use serde_json::{Value, json};

    pub(crate) fn focus(force: i32, choice: &str, uses: Value) -> OwnedItem {
        OwnedItem {
            id: format!("{choice} {force}"),
            kind: "gear/gears".to_string(),
            name: "Bauble".to_string(),
            choice: choice.to_string(),
            rating: force,
            equipped: true,
            bonded: true,
            active: true,
            data: json!({"bondingKarma": "Rating * 2", "ratingIs": "force",
                "magic": {"focus": uses}}),
            ..Default::default()
        }
    }

    fn casting(force: i32, category: &str) -> OwnedItem {
        let uses = json!({"Casting": "spells", "Ending": "banishing"});
        focus(force, &format!("Casting: {category}"), uses)
    }

    #[test]
    fn only_the_best_focus_counts() {
        let items = [
            casting(2, "Soup"),
            casting(3, "Soup"),
            casting(5, "Salad"),
            focus(1, "", json!({"": "magic"})),
        ];
        let awake = Awake::of(&items);
        assert_eq!(awake.dice(Use::Spells, "Soup"), 3);
        assert_eq!(awake.dice(Use::Spells, "Bread"), 1);
        assert_eq!(awake.dice(Use::Summoning, "Salad"), 1);
        assert_eq!(awake.only(Use::Magic), 1);
        let more = [("Salad".to_string(), 4), ("Soup".to_string(), 2)];
        assert_eq!(awake.by_kind(Use::Spells), more);
    }

    #[test]
    fn a_focus_sleeps_until_it_is_bonded_and_switched_on() {
        let dice = |change: fn(&mut OwnedItem)| {
            let mut item = casting(3, "Soup");
            change(&mut item);
            Awake::of(&[item]).dice(Use::Spells, "Soup")
        };
        assert_eq!(dice(|_| ()), 3);
        assert_eq!(dice(|i| i.bonded = false), 0);
        assert_eq!(dice(|i| i.active = false), 0);
        assert_eq!(dice(|i| i.equipped = false), 0);
        assert!(is_awake(&OwnedItem::default()));
        let mut bag = OwnedItem::default();
        assert!(!has_bonded(&bag));
        bag.children = vec![casting(1, "Soup")];
        assert!(has_bonded(&bag));
    }

    #[test]
    fn magic_limits_what_can_be_bonded() {
        let mut c = initiate(3, 0);
        c.items = vec![casting(3, "Soup"), casting(3, "Salad"), casting(3, "Bread")];
        assert!(problems(&c).is_empty());
        assert_eq!(karma(&c.items), 18);
        c.items.push(casting(1, "Tea"));
        assert_eq!(problems(&c), ["4 foci are bonded; Magic allows 3"]);
        c.items[3].bonded = false;
        assert!(problems(&c).is_empty());
        c.items = vec![casting(4, "Soup")];
        assert_eq!(problems(&c).len(), 1);
        c.items = vec![focus(2, "Nonsense", json!({"Casting": "spells"}))];
        assert_eq!(problems(&c), ["Bauble: choose what it is for"]);
        c.magic_tradition = None;
        c.items[0].bonded = false;
        assert_eq!(lines(&c)[0].karma, 4);
    }

    #[test]
    fn a_focus_can_hold_a_power() {
        let hop = json!({"points": "0.5", "levels": "True"});
        let with = |force, data: &Value| {
            let mut item = focus(force, "Hop", json!({"": "power"}));
            item.data["given"] = json!([{"name": "Hop", "data": data}]);
            item
        };
        assert_eq!(held(&with(4, &hop)).unwrap()[0].1, 2);
        assert!(held(&with(3, &hop)).unwrap_err().contains("multiple of 2"));
        let once = json!({"points": "0.5", "levels": "False"});
        assert_eq!(held(&with(2, &once)).unwrap()[0].1, 1);
        assert!(held(&with(4, &once)).is_err());

        let mut c = initiate(4, 0);
        c.items = vec![with(4, &hop)];
        assert_eq!(problems(&c).len(), 1);
        c.magic_tradition = Some(MagicTradition::Adept);
        assert!(problems(&c).is_empty());
        let levels = |c: &CharacterBase| powers::as_items(c).first().map(|p| p.rating);
        assert_eq!(levels(&c), Some(2));
        c.adept_powers = vec![powers::tests::power("Hop", 1, "", hop.clone())];
        assert_eq!(levels(&c), Some(3));
        c.items[0].active = false;
        assert_eq!(levels(&c), Some(1));
        assert_eq!(powers::points(&c).used, 50);
    }
}
