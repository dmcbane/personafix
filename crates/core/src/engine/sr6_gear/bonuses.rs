//! What the things an SR6 character uses add to it.

use std::collections::BTreeMap;

use super::data::{Effect, When, effects, number, rules};
use crate::engine::{
    pools::{Pool, Pools, Situational},
    sr6::ATTRIBUTES,
    sr6_fighting::is_art,
    sr6_magic::{
        foci,
        tradition::{PREPARATION, SPIRIT},
    },
    sr6_matrix::devices,
    sr6_traits::{note, play::Sr6Wounds},
};
use crate::model::rule_table::{Rule, Rules};
use crate::model::said::{self, Said, k, word};
use crate::model::{attributes::Attributes, character::CharacterBase, items::OwnedItem};
use crate::say;

/// No attribute or skill can be raised by more (p. 37, 39).
const MOST: i32 = 4;
/// Initiative dice a character can have (p. 39).
pub const MOST_DICE: i32 = 5;

#[derive(Default)]
pub struct Bonuses<'a> {
    /// Without the effects that don't work now.
    all: Vec<(&'a OwnedItem, Effect)>,
    /// What it wears, has implanted or carries, with the parts.
    pub used: Vec<&'a OwnedItem>,
    /// Data that couldn't be read, and effects that aren't applied.
    pub notes: Vec<Said>,
    /// None: the rulebook's.
    rules: Option<Rules<'a>>,
}

/// Drugs list what they change by name.
fn drug(item: &OwnedItem) -> Result<Vec<Effect>, Said> {
    let mut e = Effect::default();
    for change in item.data["modifiers"].as_array().into_iter().flatten() {
        let target = change["target"].as_str().unwrap_or_default();
        let by = change["value"].as_i64();
        let by = by.ok_or_else(|| {
            say!(
                "{name}: {change} has no number",
                name = said::name(&item.kind, &item.name),
                change = change.to_string()
            )
        })?;
        let by = by.clamp(-100, 100) as i32;
        match ATTRIBUTES.iter().find(|a| a.2 == target) {
            Some(a) => drop(e.attributes.insert(a.0.to_string(), by)),
            None if target == "Initiative Dice" => e.initiative_dice = by,
            None if target == "Perception" => drop(e.skills.insert(target.to_string(), by)),
            None => {
                return Err(say!(
                    "{name}: {by} to {target} isn't applied",
                    name = said::name(&item.kind, &item.name),
                    by,
                    target = word(target)
                ));
            }
        }
    }
    Ok(vec![e])
}

/// Everything that works, of one kind of number. Things in a group don't add up, and nor do two of
/// the same.
fn combine<'a>(values: impl Iterator<Item = (&'a OwnedItem, &'a Effect, i32)>) -> i32 {
    let (mut usual, mut together) = (BTreeMap::new(), BTreeMap::new());
    let (mut alone, mut less, mut drugs) = (0, 0, 0i32);
    for (item, e, value) in values {
        let group = match e.group.as_str() {
            "" => &item.name,
            group => group,
        };
        let best = |of: &mut BTreeMap<String, i32>| {
            let now = of.entry(group.to_string()).or_default();
            *now = value.max(*now);
        };
        if item.kind == DRUG {
            drugs = drugs.saturating_add(value);
        } else if value < 0 {
            less += value;
        } else if e.alone {
            alone = value.max(alone);
            if e.adds_when_wireless && item.wireless {
                best(&mut together);
            }
        } else {
            best(&mut usual);
        }
    }
    let sum = |of: BTreeMap<String, i32>| of.into_values().fold(0, i32::saturating_add);
    let best = sum(usual).max(alone).max(sum(together));
    best.saturating_add(less).saturating_add(drugs)
}

/// Half of what there is, rounded up, so that it comes to 1.5 times as much (p. 157).
fn limited(e: &Effect, value: i32, natural: i32) -> i32 {
    match e.half_again {
        true => value.min((natural + 1) / 2),
        false => value,
    }
}

const DRUG: &str = "drugs/drugs";

impl<'a> Bonuses<'a> {
    pub fn of(items: &'a [OwnedItem]) -> Self {
        let mut out = Bonuses::default();
        // What techniques do counts once, however often they are there: they come as extras.
        for item in items.iter().filter(|i| !is_art(i)) {
            out.add(item);
        }
        if let Some(network) = devices::network(items) {
            out.add_one(network);
            for app in network.children.iter().filter(|a| a.active) {
                out.add(app);
            }
        }
        out
    }

    /// Of a character, by the rules of its table.
    pub fn at_table(base: &'a CharacterBase) -> Self {
        Bonuses {
            rules: Some(base.rules()),
            ..Self::of(&base.items)
        }
    }

    /// Whether an optional rule is in use.
    pub fn plays(&self, rule: Rule) -> bool {
        self.rules.is_some_and(|r| r.on(rule))
    }

    /// With powers and qualities, which are items too when it comes to what they do.
    pub fn with(mut self, extras: &'a [OwnedItem]) -> Self {
        for extra in extras {
            self.add(extra);
        }
        self
    }

    /// Whether what this item does counts for whoever has it.
    pub fn uses(&self, id: &str) -> bool {
        self.used.iter().any(|i| i.id == id)
    }

    /// What is said about a home is for whoever lives there. Nothing of it changes a number.
    fn live_in(&mut self, home: &'a OwnedItem) {
        for part in &home.children {
            self.notes.extend(note(part));
            self.used.push(part);
        }
    }

    fn add(&mut self, item: &'a OwnedItem) {
        if item.file() == "lifestyles" && item.in_use() {
            self.live_in(item);
        }
        let of_weapon = item.file() == "weapons";
        if !item.in_use()
            || !foci::is_awake(item)
            || of_weapon
            || ["vehicles", "lifestyles"].contains(&item.file())
        {
            return;
        }
        // `of` adds the one that the character is linked to.
        if devices::is_network(item) {
            return;
        }
        // They do nothing to whoever has them.
        if [SPIRIT, PREPARATION].contains(&item.kind.as_str()) {
            return;
        }
        if item.kind == DRUG && !item.active {
            return;
        }
        self.add_one(item);
        // What is in a camera or a box does nothing for whoever carries it.
        let worn = match rules(item) {
            Ok(rules) => rules.holds.is_empty() || !rules.worn_on.is_empty(),
            Err(e) => {
                self.notes.push(e);
                false
            }
        };
        if worn || item.is_ware() || item.kind == ARMOR {
            for part in &item.children {
                self.add(part);
            }
        }
    }

    /// Without what is in it.
    fn add_one(&mut self, item: &'a OwnedItem) {
        let own = match item.kind.as_str() {
            DRUG => drug(item).and_then(|own| Ok([own, effects(item)?].concat())),
            _ => effects(item),
        };
        self.notes.extend(note(item));
        match own {
            Ok(own) => {
                let works = |e: &Effect| match e.when {
                    When::Always => true,
                    When::Wireless => item.wireless,
                    When::Active => item.active,
                };
                let own = own.into_iter().filter(works);
                self.all.extend(own.map(|e| (item, e)));
            }
            Err(e) => self.notes.push(e),
        }
        self.used.push(item);
    }

    fn effects(&self) -> impl Iterator<Item = (&'a OwnedItem, &Effect)> {
        self.all.iter().map(|(item, e)| (*item, e))
    }

    fn attribute(&self, field: &str, natural: u8) -> i32 {
        let all = self.effects().map(|(i, e)| {
            let chosen = i.choice.eq_ignore_ascii_case(field);
            let chosen = if chosen { e.chosen_attribute } else { 0 };
            let own = e.attributes.get(field).copied().unwrap_or(0);
            (i, e, own.saturating_add(limited(e, chosen, natural.into())))
        });
        // Companion p. 149
        let apart = self.plays(Rule::StackingGland);
        let (gland, others): (Vec<_>, Vec<_>) = all.partition(|a| apart && a.1.stacks_by_rule);
        let sum = combine(others.into_iter()).saturating_add(combine(gland.into_iter()));
        sum.min(MOST)
    }

    /// The attributes with everything that raises or lowers them.
    pub fn augmented(&self, natural: &Attributes) -> Attributes {
        let mut out = natural.clone();
        for (value, field) in [
            (&mut out.body, "body"),
            (&mut out.agility, "agility"),
            (&mut out.reaction, "reaction"),
            (&mut out.strength, "strength"),
            (&mut out.willpower, "willpower"),
            (&mut out.logic, "logic"),
            (&mut out.intuition, "intuition"),
            (&mut out.charisma, "charisma"),
        ] {
            let now = i32::from(*value) + self.attribute(field, *value);
            *value = now.clamp(0, 255) as u8;
        }
        out
    }

    pub fn initiative_dice(&self) -> i32 {
        combine(self.effects().map(|(i, e)| (i, e, e.initiative_dice)))
    }

    pub fn initiative(&self) -> i32 {
        self.sum(|e| e.initiative)
    }

    /// Percent added to the price of armor, and of lifestyles.
    pub fn prices(&self) -> (i32, i32) {
        (
            self.sum(|e| e.armor_percent),
            self.sum(|e| e.lifestyle_percent),
        )
    }

    pub fn physical_boxes(&self) -> i32 {
        self.sum(|e| e.physical_boxes)
    }

    /// Everything in all effects adds up.
    fn sum(&self, of: fn(&Effect) -> i32) -> i32 {
        let all = self.effects().map(|(_, e)| of(e));
        all.fold(0, i32::saturating_add)
    }

    pub fn stun_boxes(&self) -> i32 {
        self.sum(|e| e.stun_boxes)
    }

    pub fn overflow(&self) -> i32 {
        self.sum(|e| e.overflow)
    }

    pub fn minor_actions(&self) -> i32 {
        self.sum(|e| e.minor_actions)
    }

    pub fn wounds(&self) -> Sr6Wounds {
        let any = |of: fn(&Effect) -> bool| self.effects().any(|(_, e)| of(e));
        Sr6Wounds {
            less: combine(self.effects().map(|(i, e)| (i, e, e.wound_less))),
            double: any(|e| e.double_wounds),
            ignored: any(|e| e.ignores_wounds),
            boxes: combine(self.effects().map(|(i, e)| (i, e, e.wound_boxes))),
        }
    }

    pub fn unarmed_attack_rating(&self) -> i32 {
        let all = self.effects().map(|(i, e)| (i, e, e.unarmed_attack_rating));
        combine(all)
    }

    /// From everything but armor.
    pub fn defense_rating(&self) -> i32 {
        let mut groups: BTreeMap<String, i32> = BTreeMap::new();
        for (i, (item, e)) in self.effects().enumerate() {
            if item.kind == ARMOR {
                continue;
            }
            // Those without a group all count.
            let group = match e.group.as_str() {
                "" => format!("{i}"),
                group => format!("group {group}"),
            };
            let best = groups.entry(group).or_default();
            *best = e.defense_rating.max(*best);
        }
        let sum = groups.into_values().fold(0, i32::saturating_add);
        sum.saturating_add(self.of_bones("defenseRating"))
    }

    /// What a piece of armor adds to its own rating.
    pub fn of_armor(&self, armor: &OwnedItem) -> i32 {
        let own = self.effects().filter(|(i, _)| std::ptr::eq(*i, armor));
        own.map(|(_, e)| e.defense_rating).sum()
    }

    /// Fields of augmentations to the bones, of which only one can be had (p. 286, 291).
    pub fn of_bones(&self, field: &str) -> i32 {
        let ware = self.used.iter().filter(|i| i.is_ware());
        let all = ware.filter_map(|i| number(i, field).ok().flatten());
        all.fold(0.0, f64::max).clamp(0.0, 1e3) as i32
    }

    pub fn gives(&self, what: &str) -> bool {
        self.effects()
            .any(|(_, e)| e.gives.iter().any(|g| g == what))
    }

    /// Effects of things that aren't weapons on weapons.
    pub fn on_weapons(&self) -> impl Iterator<Item = &Effect> {
        let all = self.effects().map(|(_, e)| e);
        all.filter(|e| e.attack_rating != 0 || e.dice != 0)
    }

    /// Bonuses to skills or tests, by name: those that always count, and the others.
    fn dice(&self, of: fn(&Effect) -> &BTreeMap<String, i32>) -> Vec<(String, i32, Situational)> {
        let mut out: Vec<(String, i32, Situational)> = vec![];
        let mut groups: BTreeMap<(String, String), usize> = BTreeMap::new();
        for (item, e) in self.effects() {
            for (name, value) in of(e) {
                let group = match e.group.as_str() {
                    "" => &item.name,
                    group => group,
                };
                let entry = (name.clone(), group.to_string());
                let always = if e.situation.is_empty() { *value } else { 0 };
                let new = (
                    name.clone(),
                    always,
                    Situational {
                        value: value - always,
                        when: Said::of(said::name("", &e.situation)),
                        source: item.name.clone(),
                    },
                );
                let sum = |x: &(String, i32, Situational)| x.1 + x.2.value;
                match groups.get(&entry) {
                    Some(at) if sum(&out[*at]) >= sum(&new) => {}
                    Some(at) => out[*at] = new,
                    None => {
                        groups.insert(entry, out.len());
                        out.push(new);
                    }
                }
            }
        }
        out
    }

    /// Ranks added to a skill chosen for something.
    fn ranks(&self, skill: &str, rank: i32) -> i32 {
        let all = self.effects().filter(|(i, _)| i.choice == skill);
        combine(all.map(|(i, e)| (i, e, limited(e, e.chosen_skill, rank))))
    }

    /// Boxes on each monitor before damage takes dice.
    pub fn wound_offset(&self) -> i32 {
        combine(self.effects().map(|(i, e)| (i, e, e.wound_offset)))
    }

    pub fn astral_defense_rating(&self) -> i32 {
        combine(self.effects().map(|(i, e)| (i, e, e.astral_defense_rating)))
    }

    pub fn unarmed_damage(&self) -> i32 {
        combine(self.effects().map(|(i, e)| (i, e, e.unarmed_damage)))
    }

    /// Damage from Strength with weapons of one category or skill.
    pub fn strength_with(&self, kinds: [&str; 2], strength: i32) -> i32 {
        let all = self.effects();
        let all = all.filter(|(i, e)| {
            e.chosen_kind_strength > 0 && kinds.iter().any(|k| i.choice.eq_ignore_ascii_case(k))
        });
        let more = |by: i32| (strength + by - 1) / by;
        let most = all.map(|(_, e)| more(e.chosen_kind_strength)).max();
        most.unwrap_or(0)
    }

    pub fn melee_damage(&self) -> i32 {
        combine(self.effects().map(|(i, e)| (i, e, e.melee_damage)))
    }

    pub fn wielded_attack_rating(&self) -> i32 {
        combine(self.effects().map(|(i, e)| (i, e, e.wielded_attack_rating)))
    }

    /// Dice for attacks with one weapon.
    pub fn with_weapon(&self, name: &str) -> i32 {
        let all = self.effects();
        let all = all.filter(|(i, _)| i.choice.eq_ignore_ascii_case(name));
        all.map(|(_, e)| e.chosen_weapon).max().unwrap_or(0)
    }

    /// What one weapon gets: damage, and attack ratings by range.
    pub fn of_weapon(&self, name: &str) -> (i32, [i32; 5]) {
        let mut out = (0i32, [0i32; 5]);
        let all = self.effects();
        for (_, e) in all.filter(|(i, _)| i.choice.eq_ignore_ascii_case(name)) {
            out.0 = out.0.saturating_add(e.chosen_weapon_damage);
            for (i, rating) in out.1.iter_mut().enumerate() {
                if e.ranges.is_empty() || e.ranges.get(i) == Some(&true) {
                    *rating = rating.saturating_add(e.chosen_weapon_rating);
                }
            }
        }
        out
    }

    /// Dice for initiative disturb whoever has to be careful (Companion p. 153).
    fn twitch(&self, pools: &mut Pools) {
        let dice = self.initiative_dice().clamp(0, MOST_DICE - 1);
        for skill in pools.skills.iter_mut().filter(|_| dice > 0) {
            match skill.name.as_str() {
                "Con" | "Influence" => {
                    skill.bonus -= dice;
                    skill.pool = skill.pool.map(|p| (p - dice).max(0));
                }
                "Engineering" | "Stealth" | "Biotech" => skill.situational.push(Situational {
                    value: -dice,
                    when: say!("for locks and other work that takes a steady hand"),
                    source: k("Twitching").to_string(),
                }),
                _ => {}
            }
        }
    }

    /// Damage and recoil that great Strength changes (Companion p. 150).
    pub fn strong(&self, rule: Rule, strength: i32) -> i32 {
        match strength {
            _ if !self.plays(rule) => 0,
            10.. => 2,
            7.. => 1,
            _ => 0,
        }
    }

    /// Adds what skills and tests get.
    pub fn add_to(&self, pools: &mut Pools) {
        pools.wound_offset = self.wound_offset();
        let skills = self.dice(|e| &e.skills);
        for skill in &mut pools.skills {
            let mine = skills.iter().filter(|(name, _, _)| *name == skill.name);
            let always: i32 = mine.clone().map(|(_, v, _)| v).sum();
            // Only a skill that it has can be improved.
            let ranks = match skill.rating {
                0 => 0,
                rank => self.ranks(&skill.name, rank),
            };
            skill.bonus = (ranks + always).min(MOST);
            skill.pool = skill.pool.map(|p| (p + skill.bonus).max(0));
            let other = mine.map(|(_, _, s)| s).filter(|s| s.value != 0);
            skill.situational.extend(other.cloned());
        }
        if self.plays(Rule::TwitchyReflexes) {
            self.twitch(pools);
        }
        for test in &mut pools.tests {
            if test.name == "Resist damage" {
                test.bonus = self.of_bones("bodyBonus");
                test.value += test.bonus;
            }
        }
        for (name, always, other) in self.dice(|e| &e.tests) {
            // "Healing" is for all kinds of it: "Healing: Stun".
            let part = format!("{name}:");
            let fits = |t: &Pool| t.name == name || t.name.starts_with(&part);
            if !pools.tests.iter().any(fits) {
                pools.tests.push(Pool {
                    name: name.clone(),
                    ..Default::default()
                });
            }
            for test in pools.tests.iter_mut().filter(|t| fits(t)) {
                test.value += always;
                test.bonus += always;
                if other.value != 0 {
                    test.situational.push(other.clone());
                }
            }
        }
    }
}

pub const ARMOR: &str = "armor/armors";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{pools::SkillPool, sheet::tests::base};
    use crate::model::edition::Edition;
    use serde_json::{Value, json};

    fn ware(name: &str, data: Value) -> OwnedItem {
        OwnedItem {
            kind: "cyberware/cyberwares".to_string(),
            name: name.to_string(),
            rating: 2,
            wireless: true,
            data,
            ..Default::default()
        }
    }

    fn agility(items: &[OwnedItem]) -> i32 {
        Bonuses::of(items).attribute("agility", 3)
    }

    #[test]
    fn some_augmentations_do_not_add_up() {
        let e = |more: Value| {
            let mut e = json!({"attributes": {"agility": 1}, "perRating": true});
            let more = more.as_object().unwrap().clone();
            e.as_object_mut().unwrap().extend(more);
            json!({"effects": e})
        };
        let plain = ware("Springs", e(json!({})));
        let other = ware("Oil", json!({"effects": {"attributes": {"agility": 1}}}));
        assert_eq!(agility(&[plain.clone(), other.clone()]), 3);
        assert_eq!(agility(&[plain.clone(), plain.clone()]), 2);
        let alone = ware("Pistons", e(json!({"alone": true})));
        assert_eq!(agility(&[alone, other.clone()]), 2);
        let group = |name| ware(name, e(json!({"group": "legs"})));
        assert_eq!(agility(&[group("a"), group("b"), other]), 3);

        let radio = |name, wireless| OwnedItem {
            wireless,
            ..ware(name, e(json!({"alone": true, "addsWhenWireless": true})))
        };
        assert_eq!(agility(&[radio("a", true), radio("b", true)]), 4);
        assert_eq!(agility(&[radio("a", true), radio("b", false)]), 2);
        let much = OwnedItem {
            rating: 90,
            ..plain
        };
        assert_eq!(agility(&[much]), 4);
    }

    #[test]
    fn only_what_is_used_counts() {
        let mut pill = OwnedItem {
            kind: DRUG.to_string(),
            ..ware(
                "Pep",
                json!({"modifiers": [
                    {"target": "Agility", "value": 1}, {"target": "Initiative Dice", "value": 2}]}),
            )
        };
        assert_eq!(agility(&[pill.clone()]), 0);
        pill.active = true;
        assert_eq!(Bonuses::of(&[pill.clone()]).initiative_dice(), 2);
        assert_eq!(agility(&[pill.clone()]), 1);
        pill.data["modifiers"][0]["target"] = json!("Luck");
        assert_eq!(Bonuses::of(&[pill]).notes.len(), 1);

        let lens = ware("Lens", json!({"effects": {"gives": ["aim"]}}));
        let mut frame = ware("Frame", json!({"rules": {"holds": ["x"]}}));
        frame.kind = "gear/gears".to_string();
        frame.children = vec![lens];
        assert!(!Bonuses::of(&[frame.clone()]).gives("aim"));
        frame.data["rules"]["wornOn"] = json!("nose");
        assert!(Bonuses::of(&[frame.clone()]).gives("aim"));
        frame.stored = "home".to_string();
        assert!(!Bonuses::of(&[frame]).gives("aim"));
    }

    #[test]
    fn says_what_is_not_applied() {
        let prose = |data: Value| Bonuses::of(&[ware("Wings", data)]).notes;
        let mut data = json!({"effectInProse": true, "source": "XX", "page": "9"});
        assert_eq!(prose(data.clone()), ["Wings: not applied, see XX p. 9"]);
        data["rules"] = json!({"partly": true});
        assert_eq!(
            prose(data.clone()),
            ["Wings: only partly applied, see XX p. 9"]
        );
        data["rules"] = json!({"plain": true});
        assert!(prose(data.clone()).is_empty());
        data["effects"] = json!({"lift": 1});
        assert!(prose(data)[0].contains("can't be read"));
    }

    #[test]
    fn skills_and_tests_get_dice() {
        let nose = ware(
            "Nose",
            json!({"effects": [
                {"skills": {"Sniff": 1}, "perRating": true, "situation": "in the dark"},
                {"skills": {"Sniff": 1}, "tests": {"Sneeze": 1}},
                {"chosenSkill": 1}]}),
        );
        let mut nose = OwnedItem {
            choice: "Sniff".to_string(),
            ..nose
        };
        nose.data["bodyBonus"] = json!(3);
        let items = [nose];
        let c = base(Edition::SR6);
        let mut pools = Pools {
            skills: vec![SkillPool {
                name: "Sniff".to_string(),
                rating: 2,
                pool: Some(5),
                ..Default::default()
            }],
            tests: vec![crate::engine::pools::Pool {
                name: "Resist damage".to_string(),
                value: i32::from(c.attributes.body),
                ..Default::default()
            }],
            ..Default::default()
        };
        let before = pools.tests[0].value;
        Bonuses::of(&items).add_to(&mut pools);
        let sniff = &pools.skills[0];
        assert_eq!(sniff.situational[0].value, 2);
        assert_eq!(pools.tests[0].value, before + 3);
        assert_eq!(
            (pools.tests[1].name.as_str(), pools.tests[1].value),
            ("Sneeze", 1)
        );
        // The same thing does both, so the better one is shown and the rank counts.
        assert_eq!((sniff.pool, sniff.bonus), (Some(6), 1));
    }

    #[test]
    fn powers_raise_what_was_picked_by_half_at_most() {
        let effects = json!({"effects": {"chosenAttribute": 1, "perRating": true,
            "halfAgain": true, "woundOffset": 1, "meleeDamage": 1}});
        let power = |choice: &str, rating| OwnedItem {
            choice: choice.to_string(),
            rating,
            ..ware("Growth", effects.clone())
        };
        let powers = [power("Agility", 4)];
        let of = |field, natural| Bonuses::of(&[]).with(&powers).attribute(field, natural);
        assert_eq!([of("agility", 3), of("agility", 6)], [2, 3]);
        assert_eq!(of("agility", 9), 4);
        assert_eq!(of("body", 6), 0);
        let bonuses = Bonuses::of(&powers);
        assert_eq!((bonuses.wound_offset(), bonuses.melee_damage()), (4, 4));
    }

    #[test]
    fn a_skill_gains_from_different_things_but_no_more_than_half() {
        let of = |name: &str, rating, half: bool| OwnedItem {
            choice: "Sniff".to_string(),
            rating,
            ..ware(
                name,
                json!({"effects": {"chosenSkill": 1, "perRating": true, "halfAgain": half}}),
            )
        };
        let items = [of("Snout", 1, false), of("Knack", 3, true)];
        let bonuses = Bonuses::of(&items);
        assert_eq!(
            [bonuses.ranks("Sniff", 2), bonuses.ranks("Sniff", 6)],
            [2, 4]
        );
        assert_eq!(bonuses.ranks("Dig", 6), 0);
    }
}
