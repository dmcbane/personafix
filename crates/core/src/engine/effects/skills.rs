//! Bonuses about learning skills: what they cost, which can be learned, and what they are rolled
//! with.

use serde_json::Value;

use super::{Compiler, Effect, EffectKind, Support, attr, text};
use crate::engine::expr::Variables;
use crate::model::{edition::Edition, qualities::Quality};
use crate::say;

const IN_PLAY: &str = "/character/created";
const AT_CREATION: &str = "/character/created = false";

/// Bonuses that are one number for a category, a skill or an attribute.
fn cost_kind(tag: &str) -> Option<EffectKind> {
    use EffectKind::*;
    Some(match tag {
        "activeskillkarmacost" => ActiveKarma,
        "knowledgeskillkarmacost" => KnowledgeKarma,
        "knowledgeskillkarmacostmin" => KnowledgeKarmaMinimum,
        "skillcategorykarmacost" => CategoryKarma,
        "skillcategorykarmacostmultiplier" => CategoryKarmaPercent,
        "skillcategorypointcostmultiplier" => CategoryPointPercent,
        "skillcategoryspecializationkarmacostmultiplier" => SpecializationKarmaPercent,
        "skillgroupcategorykarmacostmultiplier" => GroupKarmaPercent,
        "attributekarmacost" => AttributeKarma,
        "knowledgeskillpoints" => KnowledgePoints,
        _ => return None,
    })
}

/// SR4 qualities that make a category twice as hard to learn.
fn hard_categories(tag: &str) -> &'static [&'static str] {
    match tag {
        "uneducated" => &["Technical Active", "Academic", "Professional"],
        "uncouth" => &["Social Active"],
        "infirm" => &["Physical Active"],
        _ => &[],
    }
}

/// None: not a tag this module knows.
pub fn support(tag: &str, edition: Edition) -> Option<Support> {
    if edition == Edition::SR4 {
        let known = matches!(tag, "adeptlinguistics" | "swapskillattribute");
        return (known || !hard_categories(tag).is_empty()).then_some(Support::Applied);
    }
    match tag {
        // Nothing costs less than 1 karma anyway.
        "knowledgeskillkarmacostmin" => Some(Support::Recorded),
        // Offered where specializations are learned.
        "addskillspecializationoption" => Some(Support::Applied),
        // One power of critters has SR4's.
        "uneducated"
        | "nativelanguagelimit"
        | "selectexpertise"
        | "swapskillattribute"
        | "swapskillspecattribute"
        | "skillsoft"
        | "skillgroupcategorydisable"
        | "skillgroupdisablechoice"
        | "unlockskills"
        | "martialart" => Some(Support::Applied),
        _ => cost_kind(tag).map(|_| Support::Applied),
    }
}

/// Whether an effect that only counts at creation, or only in play, counts now.
pub fn counts(e: &Effect, in_play: bool) -> bool {
    match e.condition.as_str() {
        IN_PLAY => in_play,
        AT_CREATION => !in_play,
        _ => e.condition.is_empty(),
    }
}

/// Qualities saved before they carried their game data are known by name.
pub fn by_name(qualities: &[Quality]) -> Vec<Effect> {
    use EffectKind::*;
    let mut out = vec![];
    for q in qualities.iter().filter(|q| q.data.is_none()) {
        let mut add = |kind, categories: &[&str], percent: f64| {
            out.extend(categories.iter().map(|c| Effect::new(kind, *c, percent)));
        };
        match q.name.as_str() {
            "College Education" => {
                add(CategoryPointPercent, &["Academic"], 50.0);
                for kind in [CategoryKarmaPercent, SpecializationKarmaPercent] {
                    let mut e = Effect::new(kind, "Academic", 50.0);
                    e.condition = AT_CREATION.to_string();
                    out.push(e);
                }
            }
            "Linguist" => add(CategoryPointPercent, &["Language"], 50.0),
            "School of Hard Knocks" => add(CategoryPointPercent, &["Street"], 50.0),
            "Technical School Education" => add(CategoryPointPercent, &["Professional"], 50.0),
            "Uneducated" => {
                for kind in [CategoryKarmaPercent, SpecializationKarmaPercent] {
                    add(kind, hard_categories("uneducated"), 200.0);
                }
            }
            "Uncouth" => {
                for kind in [CategoryPointPercent, CategoryKarmaPercent] {
                    add(kind, hard_categories("uncouth"), 200.0);
                }
            }
            "Infirm" => add(CategoryKarmaPercent, hard_categories("infirm"), 200.0),
            _ => {}
        }
    }
    out
}

impl<V: Variables + ?Sized> Compiler<'_, V> {
    pub(super) fn learning(&mut self, tag: &str, node: &Value) {
        use EffectKind as K;
        let mut out = vec![];
        match tag {
            "adeptlinguistics" => out.push(Effect::new(K::FreeFirstLevel, "Language", 1.0)),
            "uneducated" | "uncouth" | "infirm" => {
                for category in hard_categories(tag) {
                    out.push(Effect::new(K::CategoryKarmaPercent, *category, 200.0));
                    match self.ctx.edition {
                        Edition::SR4 => out.push(Effect::new(K::NoGroups, *category, 0.0)),
                        Edition::SR5 | Edition::SR6 => {
                            let more = K::SpecializationKarmaPercent;
                            out.push(Effect::new(more, *category, 200.0));
                            out.push(Effect::new(K::NoDefaulting, *category, 0.0));
                        }
                    }
                }
            }
            "swapskillattribute" if self.ctx.edition == Edition::SR4 => {
                let Some(choice) = self.choice(tag) else {
                    return;
                };
                // "BOD (1)" is how levels of attributes are written.
                let mental = match choice.split(" (").next().unwrap_or_default() {
                    "BOD" => "WIL",
                    "AGI" => "LOG",
                    "REA" => "INT",
                    "STR" => "CHA",
                    _ => {
                        return self.problem(say!("{tag}: '{choice}' isn't physical", tag, choice));
                    }
                };
                out.push(Effect::new(K::SwapAttribute, choice, 0.0).with(mental));
            }
            "swapskillattribute" | "swapskillspecattribute" => {
                let mut e = Effect::new(K::RollWith, text(node, "limittoskill"), 0.0)
                    .with(text(node, "attribute"));
                e.condition = text(node, "spec");
                out.push(e);
            }
            "selectexpertise" => {
                if let Some(choice) = self.choice(tag) {
                    let skill = attr(node, "limittoskill").unwrap_or_default();
                    out.push(Effect::new(K::Expertise, skill, 3.0).with(choice));
                }
            }
            "skillsoft" => {
                if let Some(choice) = self.choice(tag) {
                    let rating = self.number(tag, node, &["", "val"]);
                    let category = attr(node, "skillcategory").unwrap_or_default();
                    out.push(Effect::new(K::Knowsoft, choice, rating).with(category));
                }
            }
            "skillgroupdisablechoice" => {
                if let Some(choice) = self.choice(tag) {
                    out.push(Effect::new(K::SkillGroupDisabled, choice, 0.0));
                }
            }
            "skillgroupcategorydisable" => out.push(Effect::new(K::NoGroups, text(node, ""), 0.0)),
            "martialart" => out.push(Effect::new(K::MartialArt, text(node, ""), 0.0)),
            "nativelanguagelimit" => {
                let more = self.number(tag, node, &["", "val"]);
                out.push(Effect::new(K::NativeLanguages, "", more));
            }
            "addskillspecializationoption" => {
                let mut skills = vec![text(node, "skill")];
                if let Some(several) = node.pointer("/skills/skill") {
                    skills = super::each(several).iter().map(|s| text(s, "")).collect();
                }
                for skill in skills {
                    let e = Effect::new(K::SpecializationOption, skill, 0.0);
                    out.push(e.with(text(node, "spec")));
                }
            }
            "unlockskills" => {
                let which = text(node, "");
                let which = match attr(node, "name") {
                    Some(skill) => skill,
                    // Several are listed to pick one of.
                    None if which.contains(',') => match self.choice(tag) {
                        Some(choice) => choice,
                        None => return,
                    },
                    None => which,
                };
                out.push(Effect::new(K::UnlockSkills, which, 0.0));
            }
            _ => {
                let Some(kind) = cost_kind(tag) else {
                    return self.unsupported(tag);
                };
                let mut e = Effect::new(kind, text(node, "name"), 0.0);
                e.value = self.number(tag, node, &["", "val"]);
                e.min = self.number(tag, node, &["min"]);
                e.max = self.number(tag, node, &["max"]);
                e.condition = match text(node, "condition").as_str() {
                    "" => "",
                    // The second of each is from older files.
                    IN_PLAY | "career" => IN_PLAY,
                    AT_CREATION | "create" => AT_CREATION,
                    other => {
                        return self.problem(say!("{tag}: '{other}' isn't understood", tag, other));
                    }
                }
                .to_string();
                out.push(e);
            }
        }
        self.out.effects.append(&mut out);
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Compiled, Context, compile};
    use super::*;
    use serde_json::json;

    fn run(edition: Edition, bonus: Value, choice: Option<&str>) -> Compiled {
        let vars: &[(&str, f64)] = &[("Rating", 3.0)];
        let context = Context {
            edition,
            vars,
            choice,
        };
        compile(&bonus, &context)
    }

    fn only(edition: Edition, bonus: Value, choice: Option<&str>) -> Effect {
        let mut all = run(edition, bonus, choice);
        assert!(all.problems.is_empty(), "{:?}", all.problems);
        assert_eq!(all.effects.len(), 1);
        all.effects.remove(0)
    }

    #[test]
    fn prices_can_count_only_in_play() {
        let e = only(
            Edition::SR5,
            json!({"skillcategorykarmacost": {
                "name": "Street", "val": "-1", "min": "3", "condition": "/character/created",
            }}),
            None,
        );
        assert_eq!((e.name.as_str(), e.value, e.min), ("Street", -1.0, 3.0));
        assert!(counts(&e, true) && !counts(&e, false));
        let old = json!({"activeskillkarmacost": {"val": "1", "condition": "create"}});
        assert!(!counts(&only(Edition::SR5, old, None), true));
        let odd = json!({"activeskillkarmacost": {"val": "1", "condition": "at night"}});
        assert_eq!(run(Edition::SR5, odd, None).problems.len(), 1);
    }

    #[test]
    fn a_price_can_depend_on_the_rating_of_what_gives_it() {
        let price = json!({"knowledgeskillkarmacost": {"min": "4", "val": "-number(Rating >= 2)"}});
        assert_eq!(only(Edition::SR5, price, None).value, -1.0);
    }

    #[test]
    fn knowledge_software_and_hardwires_name_their_skill() {
        let soft = json!({"skillsoft": {"@skillcategory": "Language", "val": "Rating"}});
        let e = only(Edition::SR5, soft, Some("Or'zet"));
        assert_eq!((e.kind, e.value), (EffectKind::Knowsoft, 3.0));
        assert_eq!((e.name.as_str(), e.detail.as_str()), ("Or'zet", "Language"));
        let wired = json!({"hardwires": {"@knowledgeskill": "True", "$text": "Rating"}});
        let e = only(Edition::SR5, wired, Some("Biology"));
        assert_eq!((e.kind, e.value), (EffectKind::KnowledgeHardwire, 3.0));
    }

    #[test]
    fn unlocking_names_a_talent_one_skill_or_a_pick() {
        let unlock = |node: Value, choice| {
            let bonus = json!({"unlockskills": node});
            only(Edition::SR5, bonus, choice).name
        };
        assert_eq!(unlock(json!("Magician"), None), "Magician");
        let one = json!({"$text": "Name", "@name": "Assensing"});
        assert_eq!(unlock(one, None), "Assensing");
        let pick = json!("Sorcery,Conjuring,Enchanting");
        assert_eq!(unlock(pick.clone(), Some("Conjuring")), "Conjuring");
        let asked = run(Edition::SR5, json!({ "unlockskills": pick }), None);
        assert_eq!(asked.choices_needed, ["unlockskills"]);
    }

    #[test]
    fn options_can_be_for_several_skills() {
        let bonus = json!({"addskillspecializationoption": {
            "skills": {"skill": ["Blades", "Clubs"]}, "spec": "Kali",
        }});
        let all = run(Edition::SR5, bonus, None).effects;
        let names: Vec<&str> = all.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Blades", "Clubs"]);
        assert!(all.iter().all(|e| e.detail == "Kali"));
    }

    #[test]
    fn sr4_mind_over_matter_pairs_attributes() {
        let swap = |choice| {
            let bonus = json!({"swapskillattribute": ""});
            run(Edition::SR4, bonus, Some(choice))
        };
        assert_eq!(swap("AGI").effects[0].detail, "LOG");
        assert_eq!(swap("CHA").problems.len(), 1);
    }

    #[test]
    fn a_shaken_skill_loses_its_specializations() {
        let bonus = json!({"selectskill": {"val": "-2", "disablespecializationeffects": ""}});
        let all = run(Edition::SR5, bonus, Some("Con")).effects;
        let kinds: Vec<EffectKind> = all.iter().map(|e| e.kind).collect();
        assert_eq!(kinds, [EffectKind::Skill, EffectKind::NoSpecializations]);
        assert!(all.iter().all(|e| e.name == "Con"));
    }
}
