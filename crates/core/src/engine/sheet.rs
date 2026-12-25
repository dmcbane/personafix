//! What a character's belongings do to it: gathers the effects of everything it has, and works out
//! the attributes and derived values. Rules are in `docs/parity/effects-sr4.md` and
//! `effects-sr5.md`.

use serde_json::Value;

use super::armor::{self, Worn};
use super::effects::{
    Context, Effect, EffectKind, Limits, attribute_total, compile, effective_limits, total,
};
use super::limbs::{self, LimbAttribute};
use super::magic::{self, FETTER, SPIRIT};
use super::resonance::{ECHO, SPRITE};
use crate::model::{
    attributes::{Attributes, RacialLimits},
    character::CharacterBase,
    edition::Edition,
    items::OwnedItem,
    magic::AdeptPower,
};

/// Attributes an effect can change here. Essence, and the Magic and Resonance it burns, are worked
/// out by the edition's rules.
const CODES: [&str; 9] = [
    "BOD", "AGI", "REA", "STR", "CHA", "INT", "LOG", "WIL", "EDG",
];

/// Something with a `<bonus>`.
struct Source<'a> {
    label: String,
    bonus: &'a Value,
    rating: f64,
    choice: &'a str,
    software: bool,
    power: Option<&'a AdeptPower>,
    /// Part of armor: what it adds against one kind of damage counts with that piece.
    armor: bool,
}

fn push<'a>(
    out: &mut Vec<Source<'a>>,
    label: &str,
    data: &'a Value,
    rating: i32,
    choice: &'a str,
    wireless: bool,
) {
    for (field, on) in [("bonus", true), ("wirelessbonus", wireless)] {
        if let (true, Some(bonus @ Value::Object(_))) = (on, data.get(field)) {
            out.push(Source {
                label: label.to_string(),
                bonus,
                rating: f64::from(rating.max(1)),
                choice,
                software: data["category"] == "Skillsofts",
                power: None,
                armor: false,
            });
        }
    }
}

fn from_item<'a>(item: &'a OwnedItem, out: &mut Vec<Source<'a>>) {
    // Weapons and vehicles, and what is fitted to them, affect themselves and not the character.
    // Drugs do nothing until taken.
    if !item.equipped || matches!(item.file(), "weapons" | "vehicles" | "lifestyles" | "drugs") {
        return;
    }
    if matches!(item.kind.as_str(), SPIRIT | FETTER | SPRITE) {
        return;
    }
    let asleep = item.field("category").contains("Foci") && !item.bonded;
    if !asleep {
        let (data, choice) = (&item.data, item.choice.as_str());
        let start = out.len();
        push(out, &item.name, data, item.rating, choice, item.wireless);
        for source in &mut out[start..] {
            source.armor = item.file() == "armor";
        }
    }
    for child in &item.children {
        from_item(child, out);
    }
}

/// Everything that can have effects. Entries saved before they carried their game data have none;
/// their `improvements` are applied separately.
fn sources(base: &CharacterBase) -> Vec<Source<'_>> {
    let mut out = vec![];
    if let Some(limits) = &base.racial_limits
        && let Some(bonus @ Value::Object(_)) = &limits.bonus
    {
        out.push(Source {
            label: limits.metatype.to_string(),
            bonus,
            rating: 1.0,
            choice: "",
            software: false,
            power: None,
            armor: false,
        });
    }
    for q in &base.qualities {
        if let Some(data) = &q.data {
            push(&mut out, &q.name, data, 0, &q.choice, false);
        }
    }
    for item in &base.items {
        let first = out.len();
        from_item(item, &mut out);
        // Echoes go by the grade the character has now, not the one they were learned at.
        for source in out[first..].iter_mut().filter(|_| item.kind == ECHO) {
            source.rating = base.purchases.submersions.len().max(1) as f64;
        }
    }
    for form in &base.complex_forms {
        if let Some(data) = &form.data {
            let (rating, choice) = (form.rating.into(), form.choice.as_str());
            push(&mut out, &form.name, data, rating, choice, false);
        }
    }
    // Last, because the rest can add to their levels.
    for p in &base.adept_powers {
        if let Some(data) = &p.data {
            let first = out.len();
            push(&mut out, &p.name, data, p.rating.into(), &p.choice, false);
            for source in &mut out[first..] {
                source.power = Some(p);
            }
        }
    }
    out
}

/// Weapons that come with something the character has: its own natural weapons, and the names of
/// others in the game data.
pub(super) fn weapons_given(base: &CharacterBase) -> (Vec<Value>, Vec<String>) {
    let all = |node: Option<&Value>| match node {
        Some(Value::Array(all)) => all.clone(),
        Some(one) => vec![one.clone()],
        None => vec![],
    };
    let (mut own, mut named) = (vec![], vec![]);
    for q in &base.qualities {
        let list = q
            .data
            .as_ref()
            .and_then(|d| d.pointer("/naturalweapons/naturalweapon"));
        own.extend(all(list));
    }
    for source in sources(base) {
        own.extend(all(source.bonus.get("naturalweapon")));
        let more = all(source.bonus.get("addweapon")).into_iter();
        let name = |w: Value| w.get("name").unwrap_or(&w).as_str().map(str::to_string);
        named.extend(more.filter_map(name));
    }
    (own, named)
}

/// Full limbs, looking inside connectors for the limb attached to them.
fn limb(ware: &OwnedItem, edition: Edition) -> Option<(u32, &OwnedItem)> {
    if ware.kind != "cyberware/cyberwares" || ware.field("limbslot").is_empty() {
        return None;
    }
    let slots = ware.field("limbslotcount").parse().unwrap_or(1).max(1);
    let inherits = edition != Edition::SR4 && ware.field("inheritattributes") == "True";
    let inner = |c: &&OwnedItem| inherits && c.field("category") == "Cyberlimb";
    Some((slots, ware.children.iter().find(inner).unwrap_or(ware)))
}

fn limbs_with(base: &CharacterBase, attribute: &str) -> Vec<LimbAttribute> {
    let installed = base.items.iter().filter_map(|i| limb(i, base.edition));
    installed
        .map(|(slots, limb)| {
            let parts = limb.children.iter().map(|p| (p.name.as_str(), p.rating));
            limbs::from_parts(attribute, slots, parts)
        })
        .collect()
}

/// Strength and Agility of a cyberlimb. None: it isn't one.
pub(super) fn limb_strength_and_agility(
    base: &CharacterBase,
    limits: Option<&RacialLimits>,
    effects: &[Effect],
    ware: &OwnedItem,
) -> Option<(i32, i32)> {
    let edition = base.edition;
    let (slots, limb) = limb(ware, edition)?;
    let value = |code: &str, name: &str| {
        let parts = limb.children.iter().map(|p| (p.name.as_str(), p.rating));
        let own = natural(&base.attributes).into_iter().find(|a| a.0 == code);
        let own = own.map_or(0, |a| a.1);
        let range = metatype_limits(limits, code, own, edition);
        let range = effective_limits(effects, code, range);
        limbs::from_parts(name, slots, parts).value(range.max as i32, range.aug as i32, edition)
    };
    Some((value("STR", "Strength"), value("AGI", "Agility")))
}

pub(super) fn natural(a: &Attributes) -> [(&'static str, u8); 11] {
    [
        ("BOD", a.body),
        ("AGI", a.agility),
        ("REA", a.reaction),
        ("STR", a.strength),
        ("CHA", a.charisma),
        ("INT", a.intuition),
        ("LOG", a.logic),
        ("WIL", a.willpower),
        ("EDG", a.edge),
        ("MAG", a.magic.unwrap_or(0)),
        ("RES", a.resonance.unwrap_or(0)),
    ]
}

fn metatype_limits(
    limits: Option<&RacialLimits>,
    code: &str,
    value: u8,
    edition: Edition,
) -> Limits {
    let (min, max) = limits.map_or((0, value), |l| match code {
        "BOD" => l.body,
        "AGI" => l.agility,
        "REA" => l.reaction,
        "STR" => l.strength,
        "CHA" => l.charisma,
        "INT" => l.intuition,
        "LOG" => l.logic,
        "WIL" => l.willpower,
        _ => l.edge,
    });
    // A value above the maximum was allowed by something not recorded, so it stands.
    let max = f64::from(max.max(value));
    let aug = match (code, edition) {
        ("EDG", _) => max,
        (_, Edition::SR4) => (max * 1.5).floor(),
        _ => max + 4.0,
    };
    Limits {
        min: f64::from(min.min(value)),
        max,
        aug,
    }
}

/// Totals under one set of effects.
fn totals(
    base: &CharacterBase,
    limits: Option<&RacialLimits>,
    effects: &[Effect],
) -> Vec<(&'static str, i32)> {
    let edition = base.edition;
    let limb_count = base.build.as_ref().map_or(6, |b| b.limb_count);
    let mut out = vec![];
    for (code, value) in natural(&base.attributes) {
        if !CODES.contains(&code) {
            out.push((code, i32::from(value)));
            continue;
        }
        let range = metatype_limits(limits, code, value, edition);
        let points = f64::from(value) - range.min;
        let mut total = attribute_total(effects, code, points, range, edition);
        let limb_attribute = match code {
            "AGI" => Some("Agility"),
            "STR" => Some("Strength"),
            "BOD" if edition == Edition::SR4 => Some("Body"),
            _ => None,
        };
        if let Some(name) = limb_attribute {
            let range = effective_limits(effects, code, range);
            let (max, aug) = (range.max as i32, range.aug as i32);
            let limbs = limbs_with(base, name);
            total = limbs::average(total, &limbs, limb_count, max, aug, edition);
        }
        out.push((code, total));
    }
    out
}

pub struct Sheet {
    pub attributes: Attributes,
    pub effects: Vec<Effect>,
    pub worn: Worn,
    /// What the game data says that isn't applied, worded for display.
    pub unapplied: Vec<String>,
}

impl Sheet {
    pub fn total(&self, kind: EffectKind, edition: Edition) -> i32 {
        total(&self.effects, kind, edition) as i32
    }
}

pub fn compute(base: &CharacterBase, limits: Option<&RacialLimits>) -> Sheet {
    let sources = sources(base);
    let edition = base.edition;
    let compile_all = |values: &[(&str, i32)]| {
        let mut effects = vec![];
        let mut unapplied = vec![];
        for s in &sources {
            let magic = base.attributes.magic.unwrap_or(0).into();
            let rating = s.power.map(|p| magic::power_level(p, &effects, magic));
            if rating == Some(0) {
                continue;
            }
            let mut vars = vec![("Rating", rating.map_or(s.rating, f64::from))];
            vars.extend(values.iter().map(|(code, v)| (*code, f64::from(*v))));
            let mut compiled = compile(
                s.bonus,
                &Context {
                    edition,
                    vars: vars.as_slice(),
                    choice: Some(s.choice),
                },
            );
            let missing = compiled.choices_needed.iter();
            let missing = missing.map(|tag| format!("{tag}: nothing was chosen"));
            let problems = compiled.problems.into_iter().chain(missing);
            unapplied.extend(problems.map(|p| format!("{}: {p}", s.label)));
            if s.armor {
                let elsewhere = EffectKind::SpecialArmor;
                compiled.effects.retain(|e| e.kind != elsewhere);
            }
            for e in &mut compiled.effects {
                e.source = s.label.clone();
                // SR4 skill software only names its skill; the rating is the item's.
                if s.software && e.kind == EffectKind::Skill {
                    (e.kind, e.value) = (EffectKind::Activesoft, s.rating);
                }
                if s.software && edition == Edition::SR4 && e.kind == EffectKind::Choice {
                    (e.kind, e.value) = (EffectKind::Knowsoft, s.rating);
                    if s.label.starts_with("Linguasoft") {
                        e.detail = "Language".to_string();
                    }
                }
                let attribute = matches!(
                    e.kind,
                    EffectKind::Attribute | EffectKind::ReplaceAttributeLimits
                );
                if attribute && !CODES.iter().any(|c| c.eq_ignore_ascii_case(&e.name)) {
                    unapplied.push(format!("{}: changes to {} aren't applied", s.label, e.name));
                }
            }
            effects.extend(compiled.effects);
        }
        effects.extend(super::effects::skills::by_name(&base.qualities));
        let full = limbs_with(base, "Agility").len() as u32;
        effects.extend(limbs::seeker_effects(&effects, full));
        let value = |code: &str| values.iter().find(|(c, _)| *c == code).map_or(0, |v| v.1);
        let eased = -total(&effects, EffectKind::ArmorEncumbrance, edition) as i32;
        let soft = effects.iter().any(|e| e.kind == EffectKind::SoftWeave);
        let soft = soft.then(|| armor::bonus(&effects, edition));
        let worn = armor::worn(base, value("BOD"), value("STR"), eased, soft);
        effects.extend(armor::encumbrance(worn));
        (effects, unapplied, worn)
    };
    let start = natural(&base.attributes).map(|(code, v)| (code, i32::from(v)));
    let (mut effects, mut unapplied, mut worn) = compile_all(&start);
    let mut values = totals(base, limits, &effects);
    // Some bonuses depend on augmented attributes, so repeat until nothing changes. Data that
    // never settles is reported instead of looping.
    let mut settled = values == start;
    for _ in 0..10 {
        if settled {
            break;
        }
        (effects, unapplied, worn) = compile_all(&values);
        let next = totals(base, limits, &effects);
        settled = next == values;
        values = next;
    }
    if !settled {
        unapplied.push("bonuses that depend on each other don't settle on a value".to_string());
    }
    unapplied.extend(armor::problems(base));
    unapplied.dedup();

    let get = |code: &str| {
        let found = values.iter().find(|(c, _)| *c == code);
        found.map_or(0, |(_, v)| (*v).clamp(0, 255) as u8)
    };
    let attributes = Attributes {
        body: get("BOD"),
        agility: get("AGI"),
        reaction: get("REA"),
        strength: get("STR"),
        charisma: get("CHA"),
        intuition: get("INT"),
        logic: get("LOG"),
        willpower: get("WIL"),
        edge: get("EDG"),
        ..base.attributes.clone()
    };
    Sheet {
        attributes,
        effects,
        worn,
        unapplied,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::model::{attributes::Metatype, qualities::Quality};
    use serde_json::json;

    pub(crate) fn base(edition: Edition) -> CharacterBase {
        let json = json!({
            "id": "", "campaign_id": "", "name": "", "edition": edition,
            "metatype": Metatype::Human,
            "attributes": {
                "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 3, "logic": 3,
                "intuition": 3, "charisma": 3, "edge": 3, "essence": 600,
                "magic": null, "resonance": null,
            },
            "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
            "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
            "gear": [], "vehicles": [], "priority_selection": null,
        });
        serde_json::from_value(json).unwrap()
    }

    fn ware(name: &str, rating: i32, bonus: Value) -> OwnedItem {
        OwnedItem {
            kind: "cyberware/cyberwares".to_string(),
            name: name.to_string(),
            rating,
            data: json!({ "bonus": bonus }),
            ..Default::default()
        }
    }

    #[test]
    fn a_character_without_items_is_unchanged() {
        let sheet = compute(&base(Edition::SR5), None);
        assert_eq!(sheet.attributes.agility, 3);
        assert!(sheet.effects.is_empty() && sheet.unapplied.is_empty());
    }

    #[test]
    fn a_drug_in_the_pocket_does_nothing() {
        let mut c = base(Edition::SR5);
        let bonus = json!({"attribute": {"name": "REA", "value": "1"}});
        let mut jazz = ware("Jazz", 0, bonus);
        jazz.kind = "drugs/drugs".to_string();
        jazz.equipped = true;
        c.items.push(jazz);
        assert_eq!(compute(&c, None).attributes.reaction, 3);
    }

    #[test]
    fn bonuses_count_only_while_in_use() {
        let bonus = json!({"specificattribute": {"name": "AGI", "val": "Rating"}});
        let mut character = base(Edition::SR5);
        character.items = vec![ware("Muscle Replacement", 2, bonus.clone())];
        assert_eq!(compute(&character, None).attributes.agility, 5);
        character.items[0].equipped = false;
        assert_eq!(compute(&character, None).attributes.agility, 3);

        let focus = OwnedItem {
            kind: "gear/gears".to_string(),
            data: json!({"category": "Foci", "bonus": bonus}),
            ..Default::default()
        };
        character.items = vec![focus];
        assert_eq!(compute(&character, None).attributes.agility, 3);
        character.items[0].bonded = true;
        assert_eq!(compute(&character, None).attributes.agility, 4);
    }

    #[test]
    fn bonuses_see_what_other_bonuses_did() {
        let mut character = base(Edition::SR5);
        let strong = json!({"specificattribute": {"name": "STR", "val": "2"}});
        let quick = json!({"specificattribute": {"name": "REA", "val": "STR - 3"}});
        character.items = vec![ware("Quick", 0, quick), ware("Strong", 0, strong)];
        let a = compute(&character, None).attributes;
        assert_eq!((a.strength, a.reaction), (5, 5));
    }

    #[test]
    fn bonuses_that_chase_each_other_are_reported() {
        let mut character = base(Edition::SR5);
        // Each makes the other swap between two values.
        let one = json!({"specificattribute": {"name": "STR", "val": "3 - REA"}});
        let two = json!({"specificattribute": {"name": "REA", "val": "STR - 2"}});
        character.items = vec![ware("One", 0, one), ware("Two", 0, two)];
        let sheet = compute(&character, None);
        assert!(sheet.unapplied.iter().any(|u| u.contains("don't settle")));
    }

    #[test]
    fn what_is_not_applied_is_named() {
        let mut character = base(Edition::SR5);
        character.qualities = vec![Quality {
            name: "Odd".to_string(),
            data: Some(json!({"bonus": {
                "madeuptag": "1", "specificattribute": {"name": "MAG", "val": "1"},
            }})),
            ..Default::default()
        }];
        let unapplied = compute(&character, None).unapplied;
        assert_eq!(unapplied.len(), 2, "{unapplied:?}");
        assert!(unapplied.iter().all(|u| u.starts_with("Odd: ")));
    }
}
