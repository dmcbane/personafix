//! Drugs and toxins: what one does, how addictive it is, and SR5's home-made ones.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use super::{
    availability,
    effects::{Effect, EffectKind},
    expr::{self, Availability, Legality},
    habits,
};
use crate::ledger::events::DOSES;
use crate::model::{
    character::{CharacterBase, ComputedCharacter},
    edition::Edition,
    items::{self, OwnedItem},
    said::{Arg, IntoArg, Joint, Said, k, list, name, word},
};
use crate::{say, say_n};

pub const DRUG: &str = "drugs/drugs";
pub const CUSTOM: &str = "Custom Drugs";

/// A drug the character owns.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DrugSheet {
    pub item_id: String,
    pub name: String,
    pub quantity: f64,
    pub taken: bool,
    /// Lines for display: what it does, how it is taken, how addictive it is and how it ends.
    pub facts: Vec<Said>,
    /// How many doses work now.
    pub doses: u32,
    /// What taking one, or another one, does now.
    pub overdose: Option<Overdose>,
}

/// SR5: Stun damage (p. 415). SR4: boxes by the guideline on SR4A p. 257.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Overdose {
    pub boxes: i32,
    /// Dice of Body and Willpower against it. 0: nothing resists it.
    pub resist: i32,
    /// What it overlaps with, by name.
    pub with: Vec<String>,
}

pub fn is_drug(item: &OwnedItem) -> bool {
    let sold_as = item.field("category");
    item.kind == DRUG
        || (item.kind == "gear/gears"
            && (sold_as.ends_with("Drugs") || matches!(sold_as, "Toxins" | "BTLs")))
}

fn text(data: &Value, field: &str) -> String {
    let value = &data[field];
    let value = value.get("$text").unwrap_or(value);
    value.as_str().unwrap_or_default().trim().to_string()
}

fn each(data: &Value, field: &str) -> Vec<Value> {
    match data.get(field) {
        Some(Value::Array(all)) => all.clone(),
        Some(Value::Null | Value::String(_)) if field != "quality" => vec![],
        Some(one) => vec![one.clone()],
        None => vec![],
    }
}

fn signed(name: Arg, value: &str) -> Said {
    let sign = if value.starts_with('-') { "" } else { "+" };
    say!("{name} {value}", name, value = format!("{sign}{value}"))
}

/// "3 hours", from a number of seconds or a formula of one.
fn time(formula: &str, body: i32) -> Result<Said, String> {
    if let Some(seconds) = formula.strip_prefix("{D6}*") {
        return time(seconds, body).map(|time| say!("1D6 × {time}", time));
    }
    let vars = [("BOD", f64::from(body))];
    let seconds = expr::evaluate(formula, &vars).map_err(|e| e.to_string())?;
    let seconds = seconds.max(0.0) as i64;
    Ok(match seconds {
        0..3 => say!("at once"),
        s if s % 86400 == 0 => say_n!(s / 86400, "{n} day", "{n} days"),
        s if s % 3600 == 0 => say_n!(s / 3600, "{n} hour", "{n} hours"),
        s if s % 60 == 0 => say_n!(s / 60, "{n} minute", "{n} minutes"),
        s if s % 3 == 0 => say_n!(s / 3, "{n} combat turn", "{n} combat turns"),
        s => say_n!(s, "{n} second", "{n} seconds"),
    })
}

/// The good and the bad of it: "REA +1".
fn does(bonus: &Value) -> Vec<Said> {
    let mut does = vec![];
    for change in each(bonus, "attribute") {
        does.push(signed(word(text(&change, "name")), &text(&change, "value")));
    }
    for change in each(bonus, "limit") {
        let name = match text(&change, "name").as_str() {
            "Physical" => word(k("Physical limit")),
            "Mental" => word(k("Mental limit")),
            "Social" => word(k("Social limit")),
            other => format!("{other} limit").into_arg(),
        };
        does.push(signed(name, &text(&change, "value")));
    }
    for (field, name) in [
        ("initiative", k("Initiative")),
        ("initiativedice", k("initiative dice")),
        ("initiativepass", k("Initiative Passes")),
    ] {
        if !text(bonus, field).is_empty() {
            does.push(signed(word(name), &text(bonus, field)));
        }
    }
    for skill in each(bonus, "specificskill") {
        let known = name("skills/skills", text(&skill, "name"));
        does.push(signed(known, &text(&skill, "bonus")));
    }
    for skills in each(bonus, "skillattribute") {
        let attribute = say!(
            "skills with {attribute}",
            attribute = word(text(&skills, "name"))
        );
        does.push(signed(attribute.into_arg(), &text(&skills, "bonus")));
    }
    let ignored = text(&bonus["conditionmonitor"], "thresholdoffset");
    if let Ok(boxes) = ignored.parse::<i64>() {
        does.push(say_n!(
            boxes,
            "ignores {n} box of damage",
            "ignores {n} boxes of damage"
        ));
    }
    for quality in each(bonus, "quality") {
        let one = json!({ "it": quality });
        let level = quality["@rating"].as_str().unwrap_or_default();
        let quality = name("qualities/qualities", text(&one, "it"));
        does.push(match level {
            "" => say!("{name}", name = quality),
            level => say!("{name} {level}", name = quality, level),
        });
    }
    does
}

fn facts(item: &OwnedItem, body: i32) -> Vec<Said> {
    let data = &item.data;
    let mut out = vec![];
    let does = does(&data["bonus"]);
    if !does.is_empty() {
        out.push(say!("Effect: {what}", what = list(does, Joint::Comma)));
    }
    let ways = text(data, "vectors");
    if !ways.is_empty() {
        let ways = ways.split(',').map(|way| match way.trim() {
            "Ingestion" => word(k("Ingestion")),
            "Inhalation" => word(k("Inhalation")),
            "Injection" => word(k("Injection")),
            // Not the word for people.
            other => other.into_arg(),
        });
        out.push(say!("Taken by: {ways}", ways = list(ways, Joint::Comma)));
    }
    let shown = |field: &str| {
        let written = text(data, field);
        let shown = time(&written, body).unwrap_or_else(|_| Said::untranslated(&written));
        (!written.is_empty()).then_some(shown)
    };
    out.extend(shown("speed").map(|time| say!("Starts after: {time}", time)));
    out.extend(shown("duration").map(|time| say!("Lasts: {time}", time)));
    let rating = text(data, "rating");
    if !matches!(rating.as_str(), "" | "0") {
        let threshold = text(data, "threshold");
        let kind = match text(data, "addictiontype").as_str() {
            "" => None,
            "Both" => Some(word(k("physiological and psychological"))),
            "Physiological" => Some(word(k("physiological"))),
            "Psychological" => Some(word(k("psychological"))),
            kind => Some(kind.to_lowercase().into_arg()),
        };
        out.push(match kind {
            None => say!(
                "Addiction: rating {rating}, threshold {threshold}",
                rating,
                threshold
            ),
            Some(kind) => say!(
                "Addiction: rating {rating}, threshold {threshold} ({kind})",
                rating,
                threshold,
                kind
            ),
        });
    }
    let threshold = text(data, "threshold");
    if matches!(rating.as_str(), "" | "0") && !matches!(threshold.as_str(), "" | "0") {
        // SR4 has no ratings.
        out.push(say!("Addiction: threshold {threshold}", threshold));
    }
    let crash = text(data, "crashdamage");
    if !matches!(crash.as_str(), "" | "0") {
        out.push(say!(
            "When it wears off: {damage} boxes of Stun damage",
            damage = crash
        ));
    }
    let info = text(data, "info");
    if !info.is_empty() {
        out.push(say!("Also: {info}", info));
    }
    out
}

/// Its name without how many there are, so that it can be translated.
fn called(item: &OwnedItem) -> String {
    let one = OwnedItem {
        quantity: 1.0,
        ..item.clone()
    };
    one.label()
}

pub fn of(c: &ComputedCharacter) -> Vec<DrugSheet> {
    fn gather(items: &[OwnedItem], body: i32, out: &mut Vec<DrugSheet>) {
        for item in items {
            if is_drug(item) {
                let mut facts = facts(item, body);
                if item.data["bonus"].is_null() {
                    facts.insert(0, say!("The game data has no effects for it."));
                }
                out.push(DrugSheet {
                    item_id: item.id.clone(),
                    name: called(item),
                    quantity: item.quantity,
                    taken: item.active,
                    facts,
                    doses: doses(item),
                    overdose: None,
                });
            }
            gather(&item.children, body, out);
        }
    }
    let mut out = vec![];
    let body = c.computed_attributes.body.into();
    gather(&c.base.items, body, &mut out);
    for sheet in &mut out {
        let Some(item) = items::find(&c.base.items, &sheet.item_id) else {
            continue;
        };
        sheet.overdose = overdose(c, item);
        let tolerance = habits::tolerance(&c.base, &item.name);
        if let Some(n) = tolerance.filter(|_| c.base.edition == Edition::SR4) {
            sheet.facts.push(say!(
                "with tolerance, an optional rule, {n} doses at once do what one did (Arsenal p. 73)",
                n
            ));
        }
    }
    out
}

fn doses(item: &OwnedItem) -> u32 {
    match item.active {
        true => text(&item.data, DOSES).parse().unwrap_or(1),
        false => 0,
    }
}

/// What a drug changes, whether for better or worse: "attribute REA".
fn touches(item: &OwnedItem) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (tag, _) in item.data["bonus"].as_object().into_iter().flatten() {
        for one in each(&item.data["bonus"], tag) {
            let of = match &one {
                Value::Object(o) if o.contains_key("name") => text(&one, "name"),
                _ if tag == "quality" => {
                    let called = one.get("$text").unwrap_or(&one);
                    called.as_str().unwrap_or_default().to_string()
                }
                _ => String::new(),
            };
            out.insert(format!("{tag} {of}"));
        }
        let bare = item.data["bonus"][tag].is_string();
        if bare && tag != "quality" {
            out.insert(format!("{tag} "));
        }
    }
    out
}

/// What the next dose does on top of what works already.
fn overdose(c: &ComputedCharacter, item: &OwnedItem) -> Option<Overdose> {
    if item.field("category") == "Toxins" {
        return None;
    }
    let working = taken(&c.base);
    let a = &c.computed_attributes;
    let rating = |item: &OwnedItem| text(&item.data, "rating").parse().unwrap_or(0);
    match c.base.edition {
        Edition::SR4 => {
            let same = working.iter().filter(|i| i.name == item.name);
            let so_far: u32 = same.map(|i| doses(i)).sum();
            let every = u32::from(a.body).max(1);
            let much = so_far > 0 && (so_far + 1).is_multiple_of(every);
            much.then(|| Overdose {
                boxes: 1,
                resist: 0,
                with: vec![item.name.clone()],
            })
        }
        Edition::SR5 => {
            let own = touches(item);
            let shared =
                |other: &&OwnedItem| other.name == item.name || !own.is_disjoint(&touches(other));
            let toxin = |other: &&OwnedItem| other.field("category") == "Toxins";
            let over: Vec<_> = (working.into_iter())
                .filter(|other| !toxin(other) && shared(other))
                .collect();
            let boxes: i32 = rating(item)
                + over
                    .iter()
                    .map(|i| rating(i) * doses(i) as i32)
                    .sum::<i32>();
            (!over.is_empty() && boxes > 0).then(|| Overdose {
                boxes,
                resist: i32::from(a.body) + i32::from(a.willpower),
                with: over.iter().map(|i| i.name.clone()).collect(),
            })
        }
        Edition::SR6 => None,
    }
}

/// What the character adds to the good a drug does to attributes, by the drug's category.
pub(super) fn strengthen(effects: &mut [Effect], from: &[(usize, String)]) {
    let more: Vec<(String, f64)> = (effects.iter())
        .filter(|e| e.kind == EffectKind::DrugAttributes)
        .map(|e| (e.name.clone(), e.value))
        .collect();
    for (i, category) in from {
        let e = &mut effects[*i];
        if e.kind == EffectKind::InitiativeDice {
            // The most dice from any one source count, implants included.
            e.group = Some("precedence0".to_string());
        }
        if e.kind == EffectKind::Attribute && e.value > 0.0 {
            let fits = more
                .iter()
                .filter(|(name, _)| name == category || name.is_empty());
            e.value += fits.map(|(_, value)| value).sum::<f64>();
        }
    }
}

/// What drugs that were taken should do and don't, worded for display.
pub(super) fn problems(base: &CharacterBase) -> Vec<Said> {
    let missing = |item: &OwnedItem| {
        let named = each(&item.data["bonus"], "quality").len();
        let known = item.data["brings"].as_array().map_or(0, Vec::len);
        match item.data["bonus"].is_null() {
            true => Some(say!("the game data has no effects for it")),
            false if known < named => Some(say!("a quality it gives isn't known")),
            false => None,
        }
        .map(|problem| {
            say!(
                "{name}: {problem}",
                name = name(&item.kind, &item.name),
                problem
            )
        })
    };
    taken(base).into_iter().filter_map(missing).collect()
}

fn taken(base: &CharacterBase) -> Vec<&OwnedItem> {
    fn gather<'a>(items: &'a [OwnedItem], out: &mut Vec<&'a OwnedItem>) {
        for item in items {
            if item.active && is_drug(item) {
                out.push(item);
            }
            gather(&item.children, out);
        }
    }
    let mut out = vec![];
    gather(&base.items, &mut out);
    out
}

/// One part of a home-made drug, with its level from 0.
pub struct Component {
    pub data: Value,
    pub level: usize,
}

impl Component {
    fn category(&self) -> String {
        text(&self.data, "category")
    }

    fn name(&self) -> String {
        text(&self.data, "name")
    }

    fn effects(&self) -> Vec<Value> {
        each(&self.data["effects"], "effect")
    }

    pub fn levels(&self) -> usize {
        self.effects().len()
    }

    /// How many times it can be used in one drug.
    pub fn most(&self) -> Result<usize, String> {
        match text(&self.data, "limit") {
            none if none.is_empty() => Ok(1),
            limit => limit
                .parse()
                .map_err(|_| format!("{}: limit {limit}", self.name())),
        }
    }

    /// What it does at a level.
    pub fn describe(&self, level: usize) -> Said {
        let one = Component {
            data: self.data.clone(),
            level,
        };
        let effect = one.effect().unwrap_or_default();
        let mut does = does(&effect);
        for (field, name) in [
            ("duration", k("Duration")),
            ("speed", k("Speed")),
            ("crashdamage", k("Crash damage")),
        ] {
            if !matches!(text(&effect, field).as_str(), "" | "0") {
                does.push(signed(word(name), &text(&effect, field)));
            }
        }
        let info = text(&effect, "info");
        if !info.is_empty() {
            does.push(say!("{info}", info));
        }
        match does.is_empty() {
            true => Said::default(),
            false => say!("{what}", what = list(does, Joint::Comma)),
        }
    }

    /// Its effect at its level. Enhancers have one, without a level.
    fn effect(&self) -> Option<Value> {
        let level = self.level.to_string();
        let mut all = self.effects().into_iter();
        all.find(|e| e.get("level").is_none() || text(e, "level") == level)
    }
}

/// Attributes a component raises.
fn raises(effect: &Value) -> Vec<String> {
    let all = each(effect, "attribute").into_iter();
    all.filter(|a| !text(a, "value").starts_with('-'))
        .map(|a| text(&a, "name"))
        .collect()
}

/// A drug made of components, as if it were in the game data. `grade` is from the data too.
pub fn combine(name: &str, components: &[Component], grade: &Value) -> Result<Value, String> {
    let mut foundations = components.iter().filter(|c| c.category() == "Foundation");
    let foundation = foundations.next().ok_or("choose a foundation first")?;
    if foundations.next().is_some() {
        return Err("only one foundation can be used".to_string());
    }
    for part in components {
        let limit = part.most()?;
        let used = components
            .iter()
            .filter(|c| c.name() == part.name())
            .count();
        if used > limit {
            return Err(format!("{} can be used {limit} time(s)", part.name()));
        }
        let effect = part.effect();
        let effect = effect.ok_or_else(|| format!("{} has no such level", part.name()))?;
        let base = raises(&foundation.effect().unwrap_or_default());
        if part.category() == "Block" && part.level >= 2 {
            let twice = raises(&effect).into_iter().find(|a| base.contains(a));
            if let Some(attribute) = twice {
                return Err(format!(
                    "{} can't be level 3: {} raises {attribute} already",
                    part.name(),
                    foundation.name()
                ));
            }
        }
    }

    let mut attributes: Vec<(String, i64)> = vec![];
    let mut limits: Vec<(String, i64)> = vec![];
    let mut sums = [("initiativedice", 0), ("crashdamage", 0), ("speed", 9)];
    let mut extra_time = 0;
    let (mut qualities, mut info) = (vec![], vec![]);
    let whole = |part: &Component, text: String| -> Result<i64, String> {
        match text.as_str() {
            "" => Ok(0),
            text => text
                .parse()
                .map_err(|_| format!("{}: '{text}' isn't a number", part.name())),
        }
    };
    let add = |list: &mut Vec<(String, i64)>, name: String, value: i64| match list
        .iter_mut()
        .find(|(own, _)| *own == name)
    {
        Some((_, sum)) => *sum += value,
        None => list.push((name, value)),
    };
    let (mut rating, mut threshold, mut cost) = (0, 0, 0.0);
    let mut avail = Availability {
        value: 0,
        legality: Legality::Legal,
        is_modifier: false,
    };
    for part in components {
        let effect = part.effect().unwrap_or_default();
        for change in each(&effect, "attribute") {
            add(
                &mut attributes,
                text(&change, "name"),
                whole(part, text(&change, "value"))?,
            );
        }
        for change in each(&effect, "limit") {
            add(
                &mut limits,
                text(&change, "name"),
                whole(part, text(&change, "value"))?,
            );
        }
        for (field, sum) in &mut sums {
            *sum += whole(part, text(&effect, field))?;
        }
        extra_time += whole(part, text(&effect, "duration"))?;
        qualities.extend(each(&effect, "quality"));
        info.extend(Some(text(&effect, "info")).filter(|i| !i.is_empty()));
        rating += whole(part, text(&part.data, "rating"))?;
        threshold += whole(part, text(&part.data, "threshold"))?;
        cost += whole(part, text(&part.data, "cost"))? as f64;
        let own = expr::availability(&text(&part.data, "availability"), &[("Rating", 1.0)]);
        avail = availability::plus(avail, own.map_err(|e| format!("{}: {e}", part.name()))?);
    }
    let number = |field: &str, default: f64| match text(grade, field).as_str() {
        "" => Ok(default),
        text => text
            .parse::<f64>()
            .map_err(|_| format!("the grade's {field} is '{text}'")),
    };
    cost *= number("cost", 1.0)?;
    threshold += number("addictionthreshold", 0.0)? as i64;
    if extra_time > 0 {
        info.push(format!("lasts longer ({extra_time}×)"));
    }

    let named = |list: Vec<(String, i64)>| -> Vec<Value> {
        let all = list.into_iter().filter(|(_, value)| *value != 0);
        all.map(|(name, value)| json!({"name": name, "value": value.to_string()}))
            .collect()
    };
    let [dice, crash, speed] = sums.map(|(_, sum)| sum);
    let mut bonus = json!({"attribute": named(attributes), "limit": named(limits)});
    if dice > 0 {
        bonus["initiativedice"] = dice.to_string().into();
    }
    if !qualities.is_empty() {
        bonus["quality"] = qualities.into();
    }
    let parts: Vec<String> = (components.iter())
        .map(|c| match c.effects().len() {
            1 => c.name(),
            _ => format!("{} {}", c.name(), c.level + 1),
        })
        .collect();
    let recipe = components.iter().map(|c| {
        let mut data = c.data.clone();
        data["level"] = c.level.to_string().into();
        data
    });
    Ok(json!({
        "name": name,
        "drugcomponents": {"drugcomponent": recipe.collect::<Vec<_>>()},
        "category": CUSTOM,
        "components": parts.join(", "),
        "drug_grade": text(grade, "name"),
        "source": "",
        "cost": cost.to_string(),
        "avail": availability::shown(avail),
        "rating": rating.to_string(),
        "threshold": threshold.max(0).to_string(),
        "speed": speed.max(0).to_string(),
        "crashdamage": crash.to_string(),
        "info": info.join(", "),
        "bonus": bonus,
    }))
}

/// The effect of a tag drugs have, or one about them.
pub fn effect(tag: &str, edition: Edition, name: &str, value: f64) -> Option<Effect> {
    let kind = match (tag, name) {
        _ if edition == Edition::SR4 => return None,
        ("limit", "Mental") => EffectKind::MentalLimit,
        ("limit", "Social") => EffectKind::SocialLimit,
        ("limit", _) => EffectKind::PhysicalLimit,
        ("drugpositiveattributemodifier", _) => {
            return Some(Effect::new(EffectKind::DrugAttributes, name, value));
        }
        // What it does comes with the drug.
        ("quality", _) => return Some(Effect::new(EffectKind::EnableFeature, name, value)),
        _ => return None,
    };
    Some(Effect::new(kind, "", value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::{self, tests::base};
    use crate::model::qualities::Quality;

    fn drug(bonus: Value) -> OwnedItem {
        OwnedItem {
            id: "jazz".to_string(),
            kind: DRUG.to_string(),
            name: "Jazz".to_string(),
            quantity: 3.0,
            active: true,
            data: json!({
                "category": "Drugs", "bonus": bonus, "rating": "8", "threshold": "3",
                "addictiontype": "Both", "speed": "0", "duration": "{D6}*600",
                "vectors": "Ingestion,Inhalation",
            }),
            ..Default::default()
        }
    }

    #[test]
    fn taking_a_drug_turns_its_effects_on() {
        let mut c = base(Edition::SR5);
        let bonus = json!({
            "attribute": [{"name": "REA", "value": "1"}, {"name": "LOG", "value": "-1"}],
            "initiativedice": "2", "limit": {"name": "Physical", "value": "1"},
            "quality": {"$text": "High Pain Tolerance", "@rating": "3"},
        });
        let mut jazz = drug(bonus);
        jazz.data["brings"] = json!([{
            "name": "High Pain Tolerance", "rating": 3,
            "bonus": {"conditionmonitor": {"thresholdoffset": "1"}},
        }]);
        c.items = vec![jazz];
        let sheet = sheet::compute(&c, None);
        assert_eq!((sheet.attributes.reaction, sheet.attributes.logic), (4, 2));
        let total = |kind| sheet.total(kind, Edition::SR5);
        assert_eq!(total(EffectKind::InitiativeDice), 2);
        assert_eq!(total(EffectKind::PhysicalLimit), 1);
        assert_eq!(total(EffectKind::WoundOffset), 3);
        assert_eq!(sheet.unapplied, Vec::<String>::new());

        let narco = json!({"drugpositiveattributemodifier": [
            {"$text": "1", "@category": "Drugs"}, {"$text": "1", "@category": "Custom Drugs"},
        ]});
        c.qualities = vec![Quality {
            data: Some(json!({ "bonus": narco })),
            ..Default::default()
        }];
        let sheet = sheet::compute(&c, None);
        assert_eq!((sheet.attributes.reaction, sheet.attributes.logic), (5, 2));

        c.items[0].active = false;
        assert_eq!(sheet::compute(&c, None).attributes.reaction, 3);
    }

    #[test]
    fn a_drug_says_what_to_expect() {
        let facts = facts(
            &drug(json!({"attribute": {"name": "REA", "value": "1"}})),
            3,
        );
        assert_eq!(
            facts,
            [
                "Effect: REA +1",
                "Taken by: Ingestion, Inhalation",
                "Starts after: at once",
                "Lasts: 1D6 × 10 minutes",
                "Addiction: rating 8, threshold 3 (physiological and psychological)",
            ]
        );
        assert_eq!(facts[3].template(), "Lasts: {time}");
        assert_eq!(facts[1].template(), "Taken by: {ways}");
        let cram = "(((12-{BOD}) >= 1)*(12-{BOD}) + ((12-{BOD}) < 1)*1)*3600";
        assert_eq!(time(cram, 3).unwrap(), "9 hours");
        assert_eq!(time(cram, 14).unwrap(), "1 hour");
    }

    #[test]
    fn a_drug_of_sr4_works_the_same_way() {
        let mut one = drug(json!({
            "attribute": {"name": "REA", "value": "1"}, "initiativepass": "1",
            "specificskill": {"name": "Juggling", "bonus": "1"},
            "skillattribute": [{"name": "AGI", "bonus": "-1"}, {"name": "LOG", "bonus": "1"}],
            "conditionmonitor": {"thresholdoffset": {"$text": "4", "@precedence": "0"}},
        }));
        one.kind = "gear/gears".to_string();
        one.data["rating"] = json!("0");
        let said = facts(&one, 3);
        assert_eq!(
            said[0],
            "Effect: REA +1, Initiative Passes +1, Juggling +1, skills with AGI -1, \
             skills with LOG +1, ignores 4 boxes of damage"
        );
        // Without a rating there is still a threshold.
        assert_eq!(said[4], "Addiction: threshold 3");
        let mut c = base(Edition::SR4);
        c.items = vec![one];
        let sheet = sheet::compute(&c, None);
        assert_eq!(sheet.attributes.reaction, 4);
        assert_eq!(sheet.total(EffectKind::WoundOffset, Edition::SR4), 4);
        assert_eq!(sheet.unapplied, Vec::<String>::new());
        c.items[0].active = false;
        let sheet = sheet::compute(&c, None);
        assert_eq!(sheet.attributes.reaction, 3);
        assert_eq!(sheet.total(EffectKind::WoundOffset, Edition::SR4), 0);
    }

    fn component(name: &str, category: &str, level: usize, effects: Value) -> Component {
        let (cost, avail, rating) = match category {
            "Foundation" => ("75", "+4R", "6"),
            "Block" => ("20", "+1", ""),
            _ => ("50", "+1", "1"),
        };
        Component {
            data: json!({
                "name": name, "category": category, "effects": {"effect": effects},
                "cost": cost, "availability": avail, "rating": rating, "threshold": rating,
            }),
            level,
        }
    }

    #[test]
    fn home_made_drugs_add_up() {
        let tank = || {
            component(
                "Tank",
                "Foundation",
                0,
                json!({
                    "level": "0", "attribute": [{"name": "BOD", "value": "2"}, {"name": "CHA", "value": "-2"}],
                }),
            )
        };
        let block = |name: &str, level, attribute: &str| {
            let at = |level: &str, value: &str, crash: &str| {
                json!({"level": level, "crashdamage": crash,
                       "attribute": {"name": attribute, "value": value}})
            };
            component(
                name,
                "Block",
                level,
                json!([at("0", "1", "0"), at("1", "2", "2"), at("2", "3", "2")]),
            )
        };
        let fast = || component("Speed Enhancer", "Enhancer", 0, json!({"speed": "-3"}));
        let grade = json!({"name": "Pharmaceutical", "cost": "2", "addictionthreshold": "-1"});
        let made = combine("Mix", &[tank(), block("Brute", 1, "BOD"), fast()], &grade).unwrap();
        assert_eq!(made["cost"], "290"); // (75 + 20 + 50) × 2
        assert_eq!(made["avail"], "6R");
        assert_eq!(
            (&made["rating"], &made["threshold"]),
            (&json!("7"), &json!("6"))
        );
        assert_eq!(
            (&made["speed"], &made["crashdamage"]),
            (&json!("6"), &json!("2"))
        );
        assert_eq!(
            made["bonus"]["attribute"][0],
            json!({"name": "BOD", "value": "4"})
        );

        let err = |parts: &[Component]| combine("Mix", parts, &grade).unwrap_err();
        assert_eq!(err(&[fast()]), "choose a foundation first");
        assert!(err(&[tank(), tank()]).contains("one foundation"));
        assert!(err(&[tank(), fast(), fast()]).contains("1 time"));
        assert!(err(&[tank(), block("Brute", 2, "BOD")]).contains("raises BOD already"));
        assert!(combine("Mix", &[tank(), block("Crush", 2, "STR")], &grade).is_ok());
    }
}
