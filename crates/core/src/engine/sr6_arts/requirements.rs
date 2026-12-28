//! Who may have which quality. Racial qualities are taken as they come.

use super::{
    data::{QualityRules, entry, is, rules},
    infected,
};
use crate::engine::sr6::{SPECIALIZED, Traits};
use crate::engine::sr6_gear::bonuses::Bonuses;
use crate::engine::sr6_traits;
use crate::model::said::{self, Said, k, word};
use crate::model::{
    character::CharacterBase,
    items::OwnedItem,
    magic::MagicTradition,
    qualities::{Quality, QualityType},
};
use crate::say;

/// Most karma that the metagenic qualities of a new character come to: those that cost some, and
/// those that give some (Companion p. 118).
const METAGENIC: i32 = 30;

#[derive(Debug, Default, PartialEq)]
pub struct Findings {
    pub errors: Vec<Said>,
    /// What the rules leave to the players.
    pub warnings: Vec<Said>,
}

fn matches(item: &OwnedItem, names: &[String]) -> bool {
    let category = item.data["category"].as_str().unwrap_or_default();
    let mut names = names.iter();
    names.any(|n| [&item.kind, &item.catalog_id, category].contains(&n.as_str()))
}

fn ware(items: &[OwnedItem]) -> Vec<&OwnedItem> {
    let mut all = vec![];
    for item in items.iter().filter(|i| i.is_ware()) {
        all.push(item);
        all.extend(ware(&item.children));
    }
    all
}

struct Who<'a> {
    base: &'a CharacterBase,
    creation: bool,
    ware: Vec<&'a OwnedItem>,
    essence: i32,
    minor_actions: i32,
}

impl Who<'_> {
    fn check(&self, q: &Quality, r: &QualityRules, out: &mut Findings) {
        let label = q.said();
        let mut error = |problem: Said| {
            out.errors
                .push(say!("{name}: {problem}", name = &label, problem))
        };
        let base = self.base;
        if r.creation_only && !self.creation {
            error(say!("only new characters can have it"));
        }
        if r.play_only && self.creation {
            error(say!("it only comes in play"));
        }
        if let Some(rule) = r.house_rule
            && !base.rules().on(rule)
        {
            error(say!(
                "only with the house rule \"{rule}\"",
                rule = word(rule.label())
            ));
        }
        if let Some(most) = r.essence_at_most
            && self.essence > most
        {
            let most = f64::from(most) / 100.0;
            error(say!("it takes an Essence of {most} or less", most));
        }
        for need in &r.needs {
            let mut own = base.qualities.iter();
            if !own.any(|o| entry(o) == need.id && o.level >= need.level) {
                let name = said::name("qualities/qualities", &need.name);
                error(match need.level {
                    0 => say!("it takes {name}", name),
                    level => say!("it takes {name} at level {level}", name, level),
                });
            }
        }
        let has_magic = |which: &str| match which {
            "magic" => base.attributes.magic.is_some(),
            _ => base.attributes.resonance.is_some(),
        };
        if r.mundane && (has_magic("magic") || has_magic("resonance")) {
            error(say!("not for those with Magic or Resonance"));
        }
        use MagicTradition::*;
        if r.magic_users && matches!(base.magic_tradition, None | Some(Adept | Technomancer)) {
            error(say!("only for those who work magic, and not for adepts"));
        }
        if let Some(needed) = r.choice_needs.get(&q.choice)
            && !has_magic(needed)
        {
            let needed = word(match needed.as_str() {
                "magic" => k("magic"),
                _ => k("resonance"),
            });
            error(say!("it can't be learned without {needed} anyway", needed));
        }
        if r.specialized {
            let mut special = base.skills.iter().flat_map(|s| &s.specializations);
            if !special.any(|s| s.bonus >= SPECIALIZED) {
                error(say!("it takes a specialization or an expertise"));
            }
        }
        if self.minor_actions < r.minor_actions {
            error(say!("it takes {n} Minor Actions", n = r.minor_actions));
        }
        if let Some(most) = r.most_loyalty {
            for c in base.contacts.iter().filter(|c| c.loyalty > most) {
                error(say!(
                    "{name} can't have a Loyalty above {most}",
                    name = &c.name,
                    most
                ));
            }
        }
        if r.least_maximum > 0
            && let Some(limits) = &base.racial_limits
        {
            let field = q.choice.to_lowercase();
            let most = Traits::of(&base.qualities)
                .attribute_range(limits, &field)
                .1;
            if most < r.least_maximum {
                let least = r.least_maximum;
                error(say!("the maximum can't be below {least}", least));
            }
        }
        for item in &self.ware {
            if matches(item, &r.forbids_ware) && !matches(item, &r.allows_ware) {
                error(say!(
                    "it doesn't go with {name}",
                    name = said::name(&item.kind, &item.name)
                ));
            }
            let grade = item.grade.as_ref().map_or("", |g| g.name.as_str());
            // What was there before the virus is rejected once it is in play.
            let known = infected::was_carried(base, &item.id);
            if !r.only_grade.is_empty() && grade != r.only_grade && !known {
                error(say!(
                    "the body only accepts {grade}, not {name}",
                    grade = said::name("cyberware/grades", &r.only_grade),
                    name = said::name(&item.kind, &item.name)
                ));
            }
        }
        let cyberware = self.ware.iter().find(|i| i.file() == "cyberware");
        if let Some(item) = cyberware.filter(|_| r.minds_cyberware) {
            out.warnings.push(say!(
                "{name}: cyberware can't change the same part of the body. Look at {ware}",
                name = &label,
                ware = said::name(&item.kind, &item.name)
            ));
        }
        let metatype = base.metatype.name();
        if !r.suits.is_empty() && !r.suits.iter().any(|s| s == metatype) {
            let suits = said::names("metatypes/metatypes", &r.suits);
            out.warnings.push(say!(
                "{name}: usual for {suits}. Ask the gamemaster",
                name = label,
                suits
            ));
        }
    }
}

/// Everything about a character's qualities that the rules don't allow.
pub fn check(base: &CharacterBase, creation: bool) -> Findings {
    let mut out = Findings::default();
    let more = sr6_traits::extras(base);
    let dice = Bonuses::of(&base.items).with(&more).initiative_dice();
    let who = Who {
        base,
        creation,
        ware: ware(&base.items),
        essence: base.essence().essence.0,
        minor_actions: (2 + dice).min(5),
    };
    let mut all = vec![];
    for q in &base.qualities {
        match rules(q) {
            Ok(r) => all.push((q, r)),
            Err(problem) => out.errors.push(problem),
        }
    }
    for (i, (q, r)) in all.iter().enumerate() {
        // A package answers for its parts, and a metatype for its qualities.
        if !q.free {
            who.check(q, r, &mut out);
        }
        for (other, theirs) in &all[..i] {
            let (id, other_id) = (entry(q), entry(other));
            let clash =
                r.forbids.iter().any(|f| f == other_id) || theirs.forbids.iter().any(|f| f == id);
            // Creation looks for doubles itself. Of some powers there can be more.
            let double = !creation && id == other_id && q.choice == other.choice;
            if double && !r.infected_power && !(q.free && other.free) {
                out.errors
                    .push(say!("{name} is there twice", name = q.said()));
            }
            if clash && !(q.free && other.free) {
                let (a, b) = (other.said(), q.said());
                out.errors.push(say!("{a} and {b} don't go together", a, b));
            }
        }
    }
    if creation {
        let own = base.qualities.iter();
        let own: Vec<&Quality> = own.filter(|q| !q.free && is(q, "metagenic")).collect();
        let sum = |kind| -> i32 {
            let some = own.iter().filter(|q| q.quality_type == kind);
            some.map(|q| q.cost.abs()).sum()
        };
        let (karma, most) = (sum(QualityType::Positive), METAGENIC);
        if karma > most {
            out.errors.push(say!(
                "Metagenic qualities cost {karma} karma. {most} is the most",
                karma,
                most
            ));
        }
        let karma = sum(QualityType::Negative);
        if karma > most {
            out.errors.push(say!(
                "Negative metagenic qualities give {karma} karma. {most} is the most",
                karma,
                most
            ));
        }
    }
    infected::check(base, creation, &mut out);
    out
}

pub(super) fn awakened(talent: Option<MagicTradition>) -> bool {
    talent.is_some_and(|t| t != MagicTradition::Technomancer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::model::character::CharacterDraft;
    use crate::model::rule_table::Rule;
    use crate::model::{
        contacts::Contact,
        edition::Edition,
        skills::{Skill, Specialization},
    };
    use crate::rules::{sr6::SR6Rules, sr6_creation::tests::blank, traits::CharacterRules};
    use serde_json::{Value, json};

    fn with(all: Vec<(&str, i32, Value)>) -> CharacterBase {
        let mut c = base(Edition::SR6);
        c.qualities = all
            .into_iter()
            .map(|(id, cost, data)| {
                let mut data = data;
                data["id"] = json!(id);
                Quality {
                    id: id.to_string(),
                    name: id.to_string(),
                    cost,
                    quality_type: match cost < 0 {
                        true => QualityType::Negative,
                        false => QualityType::Positive,
                    },
                    data: Some(data),
                    ..Default::default()
                }
            })
            .collect();
        c
    }

    fn errors(c: &CharacterBase, creation: bool) -> Vec<Said> {
        check(c, creation).errors
    }

    fn chrome(id: &str, kind: &str, essence: f64) -> OwnedItem {
        OwnedItem {
            kind: kind.to_string(),
            catalog_id: id.to_string(),
            name: id.to_string(),
            equipped: true,
            quantity: 1.0,
            data: json!({"ess": essence, "category": "Skinware"}),
            ..Default::default()
        }
    }

    #[test]
    fn nothing_is_wrong_without_rules() {
        assert_eq!(
            check(&with(vec![("a", 3, json!({}))]), true),
            Findings::default()
        );
        let c = with(vec![("a", 3, json!({"arts": {"sparkle": true}}))]);
        assert_eq!(errors(&c, true).len(), 1);
    }

    #[test]
    fn two_that_clash_are_found_from_either_side_unless_both_were_born_with() {
        let rule = json!({"arts": {"forbids": ["fur"]}});
        let mut c = with(vec![("fur", 3, json!({})), ("shell", 3, rule.clone())]);
        assert_eq!(errors(&c, true), ["fur and shell don't go together"]);
        c.qualities.reverse();
        assert_eq!(errors(&c, false).len(), 1);
        c.qualities[0].free = true;
        assert_eq!(errors(&c, false).len(), 1);
        c.qualities[1].free = true;
        assert!(errors(&c, false).is_empty());
    }

    #[test]
    fn a_double_is_found_in_play_unless_both_were_born_with() {
        let mut c = with(vec![("fur", 3, json!({})), ("fur", 3, json!({}))]);
        assert_eq!(errors(&c, false), ["fur is there twice"]);
        c.qualities[0].choice = "Red".to_string();
        assert!(errors(&c, false).is_empty());
        c.qualities[0].choice = String::new();
        c.qualities.iter_mut().for_each(|q| q.free = true);
        assert!(errors(&c, false).is_empty());
        let mut draft = blank();
        draft.qualities = c.qualities;
        let twice = |draft: &CharacterDraft| {
            let found = SR6Rules.validate_creation(draft);
            found.iter().any(|e| e.message.contains("twice"))
        };
        assert!(!twice(&draft));
        draft.qualities[0].free = false;
        assert!(twice(&draft));
    }

    #[test]
    fn some_are_only_for_new_characters_and_some_only_for_play() {
        let c = with(vec![
            ("young", 3, json!({"arts": {"creationOnly": true}})),
            ("old", 3, json!({"arts": {"playOnly": true}})),
        ]);
        assert!(errors(&c, true)[0].starts_with("old"));
        assert!(errors(&c, false)[0].starts_with("young"));
    }

    #[test]
    fn some_are_only_for_tables_with_an_optional_rule() {
        let mut c = with(vec![(
            "tag",
            3,
            json!({"arts": {"houseRule": "sin_kinds"}}),
        )]);
        c.build = blank().build;
        assert!(errors(&c, true)[0].starts_with("tag: only with the house rule"));
        let build = c.build.as_mut().unwrap();
        build.house.rules.insert(Rule::SinKinds, 1);
        assert!(errors(&c, true).is_empty());
    }

    #[test]
    fn another_quality_can_be_needed_at_a_level() {
        let need = json!({"arts": {"needs": [{"id": "root", "name": "Root", "level": 3}]}});
        let mut c = with(vec![("tree", 3, need), ("root", 3, json!({}))]);
        c.qualities[1].level = 2;
        assert_eq!(errors(&c, true), ["tree: it takes Root at level 3"]);
        c.qualities[1].level = 3;
        assert!(errors(&c, true).is_empty());
    }

    #[test]
    fn essence_can_be_too_high() {
        let mut c = with(vec![("tin", 3, json!({"arts": {"essenceAtMost": 450}}))]);
        assert_eq!(
            errors(&c, true),
            ["tin: it takes an Essence of 4.5 or less"]
        );
        c.items.push(chrome("plate", "cyberware/cyberwares", 1.5));
        assert!(errors(&c, true).is_empty());
    }

    #[test]
    fn augmentations_can_clash() {
        let rule =
            json!({"arts": {"forbidsWare": ["Skinware"], "allowsWare": ["silk"], "onlyGrade": ""}});
        let mut c = with(vec![("scale", 3, rule)]);
        c.items.push(chrome("silk", "bioware/biowares", 0.1));
        assert!(errors(&c, true).is_empty());
        c.items.push(chrome("plate", "cyberware/cyberwares", 0.1));
        assert_eq!(errors(&c, true), ["scale: it doesn't go with plate"]);
        let mut c = with(vec![("knit", 3, json!({"arts": {"onlyGrade": "Fine"}}))]);
        c.items.push(chrome("plate", "cyberware/cyberwares", 0.1));
        assert_eq!(errors(&c, true).len(), 1);
    }

    #[test]
    fn magic_skills_and_people_count_too() {
        let mut c = with(vec![
            ("dull", -3, json!({"arts": {"mundane": true}})),
            (
                "clumsy",
                -3,
                json!({"arts": {"choiceNeeds": {"Hexing": "magic"}}}),
            ),
            ("picky", -3, json!({"arts": {"specialized": true}})),
            ("slow", -3, json!({"arts": {"minorActions": 4}})),
            ("shy", -3, json!({"arts": {"mostLoyalty": 3}})),
        ]);
        c.qualities[1].choice = "Hexing".to_string();
        let starts =
            |c: &CharacterBase, name: &str| errors(c, true).iter().any(|e| e.starts_with(name));
        assert!(!starts(&c, "dull") && starts(&c, "clumsy") && starts(&c, "picky"));
        assert!(starts(&c, "slow") && !starts(&c, "shy"));
        c.attributes.magic = Some(2);
        c.skills.push(Skill {
            name: "Digging".to_string(),
            specializations: vec![Specialization {
                bonus: SPECIALIZED,
                ..Default::default()
            }],
            ..Default::default()
        });
        c.contacts.push(Contact {
            loyalty: 4,
            ..Default::default()
        });
        assert!(starts(&c, "dull") && !starts(&c, "clumsy") && !starts(&c, "picky"));
        assert!(starts(&c, "shy"));
    }

    #[test]
    fn metagenic_qualities_are_limited_for_new_characters_only() {
        let gene = || json!({"metagenic": true});
        let mut c = with(vec![
            ("a", 20, gene()),
            ("b", 10, gene()),
            ("c", -30, gene()),
        ]);
        assert!(errors(&c, true).is_empty());
        c.qualities[1].cost = 11;
        assert_eq!(errors(&c, true).len(), 1);
        assert!(errors(&c, false).is_empty());
        // A collective pays for what comes with it.
        c.qualities[1].free = true;
        assert!(errors(&c, true).is_empty());
    }

    #[test]
    fn what_the_gamemaster_decides_is_only_a_warning() {
        let c = with(vec![("mask", -3, json!({"arts": {"suits": ["Troll"]}}))]);
        let found = check(&c, true);
        assert!(found.errors.is_empty());
        assert_eq!(found.warnings.len(), 1);
    }
}
