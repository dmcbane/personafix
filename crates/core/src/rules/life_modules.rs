//! Gives a draft what its life modules grant. `docs/parity/creation-sr5.md` section 5.
//!
//! Everything is worked out again from the whole list each time. Levels over a maximum are lost, so
//! taking one module's levels off again would take off too many.

use std::collections::BTreeMap;

use crate::model::said::{Arg, Said, skill_name, word};
use crate::model::{
    attributes::RacialLimits,
    character::CharacterDraft,
    contacts::Contact,
    life_modules::ModuleGrant,
    qualities::Quality,
    skills::{KnowledgeSkill, Skill, SkillGroup, Specialization},
};
use crate::{say, say_n};

/// Starts the ids of qualities and contacts that came from modules.
const GRANTED: &str = "life-module:";
/// Highest skill, group, Magic or Resonance rating at creation.
const MAXIMUM: i32 = 6;

#[derive(Default)]
struct Trained {
    attribute: String,
    category: String,
    levels: i32,
    native: bool,
    specializations: Vec<String>,
}

/// Sum of what all modules give.
#[derive(Default)]
struct Totals {
    attributes: BTreeMap<String, i32>,
    skills: BTreeMap<String, Trained>,
    groups: BTreeMap<String, (Vec<String>, i32)>,
    knowledge: BTreeMap<String, Trained>,
    qualities: Vec<(Quality, u8)>,
    sinner: Option<(u8, Quality)>,
    contacts: Vec<Contact>,
}

impl Totals {
    fn of(draft: &CharacterDraft) -> Self {
        let mut out = Totals::default();
        for grant in draft.purchases.life_modules.iter().flat_map(|m| &m.grants) {
            out.add(grant);
        }
        out
    }

    fn add(&mut self, grant: &ModuleGrant) {
        match grant {
            ModuleGrant::Attribute { attribute, levels } => {
                *self.attributes.entry(attribute.clone()).or_default() += i32::from(*levels);
            }
            ModuleGrant::Skill {
                name,
                linked_attribute,
                category,
                levels,
                specialization,
            } => {
                let skill = self.skills.entry(name.clone()).or_default();
                skill.attribute.clone_from(linked_attribute);
                skill.train(category, *levels, specialization);
            }
            ModuleGrant::SkillGroup {
                name,
                skills,
                levels,
            } => {
                let group = self.groups.entry(name.clone()).or_default();
                group.0.clone_from(skills);
                group.1 += i32::from(*levels);
            }
            ModuleGrant::Knowledge {
                name,
                category,
                levels,
                native,
                specialization,
            } => {
                let skill = self.knowledge.entry(name.clone()).or_default();
                skill.train(category, *levels, specialization);
                skill.native |= native;
            }
            ModuleGrant::Quality { quality, times } => {
                let same = |q: &Quality| q.name == quality.name && q.choice == quality.choice;
                match self.qualities.iter_mut().find(|(q, _)| same(q)) {
                    Some((_, most)) => *most = (*most).max(*times),
                    None => self.qualities.push((quality.as_ref().clone(), *times)),
                }
            }
            ModuleGrant::Sinner { level, quality } => {
                if self.sinner.as_ref().is_none_or(|(l, _)| l < level) {
                    self.sinner = Some((*level, quality.as_ref().clone()));
                }
            }
            ModuleGrant::Contact {
                name,
                connection,
                loyalty,
            } => self.contacts.push(Contact {
                id: format!("{GRANTED}{}", self.contacts.len()),
                name: name.clone(),
                connection: *connection,
                loyalty: *loyalty,
                free: true,
                ..Default::default()
            }),
            // Counted with the draft's accounts.
            ModuleGrant::KnowledgePoints { .. } | ModuleGrant::Nuyen { .. } => {}
        }
    }
}

impl Trained {
    fn train(&mut self, category: &str, levels: u8, specialization: &str) {
        self.category = category.to_string();
        self.levels += i32::from(levels);
        let new = !self.specializations.iter().any(|s| s == specialization);
        if new && !specialization.is_empty() {
            self.specializations.push(specialization.to_string());
        }
    }
}

fn rating(value: i32) -> u8 {
    value.clamp(0, 255) as u8
}

/// Totals are by attribute or skill.
fn name_of(what: &str) -> Arg {
    match what.starts_with(char::is_lowercase) {
        true => word(what),
        false => skill_name(what),
    }
}

/// Notes levels that are over the maximum, and returns those that count.
fn within(lost: &mut Vec<Said>, name: &str, levels: i32, room: i32) -> i32 {
    let kept = levels.min(room.max(0));
    match levels - kept {
        0 => {}
        over => lost.push(say_n!(
            over,
            "{n} level of {name} from life modules is over the maximum and lost",
            "{n} levels of {name} from life modules are over the maximum and lost",
            name = name_of(name)
        )),
    }
    kept
}

/// The specializations with those from modules changed to `granted`.
fn specialize(own: &mut Vec<Specialization>, granted: &[String]) {
    own.retain(|s| !s.free && !granted.contains(&s.name));
    own.extend(granted.iter().map(|name| Specialization {
        name: name.clone(),
        bonus: 2,
        free: true,
        ..Default::default()
    }));
}

/// Brings the draft up to date with its list of modules, keeping what was bought on top. Returns
/// what doesn't fit and is lost.
pub fn apply(draft: &mut CharacterDraft, limits: &RacialLimits) -> Vec<Said> {
    let totals = Totals::of(draft);
    let mut lost = vec![];
    attributes(draft, limits, &totals, &mut lost);
    skills(draft, &totals, &mut lost);
    knowledge(draft, &totals, &mut lost);

    draft.contacts.retain(|c| !c.id.starts_with(GRANTED));
    draft.contacts.extend(totals.contacts);

    draft.qualities.retain(|q| !q.id.starts_with(GRANTED));
    let mut granted = totals.qualities;
    let sinner = |q: &Quality| q.name.starts_with("SINner");
    // One the player chose stays.
    let chosen = draft.qualities.iter().any(sinner) || granted.iter().any(|(q, _)| sinner(q));
    granted.extend(totals.sinner.filter(|_| !chosen).map(|(_, q)| (q, 1)));
    let copies = granted
        .iter()
        .flat_map(|(q, times)| std::iter::repeat_n(q, usize::from(*times)));
    let copies: Vec<Quality> = copies
        .enumerate()
        .map(|(i, q)| Quality {
            id: format!("{GRANTED}{i}"),
            free: true,
            ..q.clone()
        })
        .collect();
    // What a module gives needn't be paid for as well.
    draft.qualities.retain(|q| {
        let same = |g: &Quality| g.name == q.name && (g.choice.is_empty() || g.choice == q.choice);
        !copies.iter().any(same)
    });
    draft.qualities.extend(copies);
    lost
}

fn attributes(
    draft: &mut CharacterDraft,
    limits: &RacialLimits,
    totals: &Totals,
    lost: &mut Vec<Said>,
) {
    let a = &mut draft.attributes;
    let free = &mut draft.purchases.attribute_free;
    let mut change = |name: &str, value: &mut u8, (min, max): (u8, u8)| {
        let (min, max) = (i32::from(min), i32::from(max));
        let old = free.remove(name).map_or(0, i32::from);
        let bought = (i32::from(*value) - min - old).max(0);
        let levels = totals.attributes.get(name).copied().unwrap_or(0);
        let new = within(lost, name, levels, max - min);
        if new > 0 {
            free.insert(name.to_string(), rating(new));
        }
        // Without modules a value out of bounds is left for validation to report.
        if old != new {
            *value = rating((min + new + bought).min(max));
        }
    };
    change("body", &mut a.body, limits.body);
    change("agility", &mut a.agility, limits.agility);
    change("reaction", &mut a.reaction, limits.reaction);
    change("strength", &mut a.strength, limits.strength);
    change("willpower", &mut a.willpower, limits.willpower);
    change("logic", &mut a.logic, limits.logic);
    change("intuition", &mut a.intuition, limits.intuition);
    change("charisma", &mut a.charisma, limits.charisma);
    change("edge", &mut a.edge, limits.edge);
    let special = (1, MAXIMUM as u8);
    if let Some(magic) = &mut a.magic {
        change("magic", magic, special);
    }
    if let Some(resonance) = &mut a.resonance {
        change("resonance", resonance, special);
    }
    for (name, missing) in [
        ("magic", a.magic.is_none()),
        ("resonance", a.resonance.is_none()),
    ] {
        if missing {
            free.remove(name);
            if totals.attributes.contains_key(name) {
                lost.push(say!(
                    "Levels of {name} from life modules are lost without the talent for it",
                    name = word(name)
                ));
            }
        }
    }
}

fn skills(draft: &mut CharacterDraft, totals: &Totals, lost: &mut Vec<Said>) {
    // A skill's rating includes its group's, so what is its own has to be known before those change.
    let group_rating = |groups: &[SkillGroup], skill: &str| {
        let group = groups.iter().find(|g| g.skills.iter().any(|s| s == skill));
        group.map_or(0, |g| i32::from(g.rating))
    };
    let own: Vec<i32> = draft
        .skills
        .iter()
        .map(|s| i32::from(s.rating) - group_rating(&draft.skill_groups, &s.name))
        .collect();

    for (name, (members, _)) in &totals.groups {
        if !draft.skill_groups.iter().any(|g| g.name == *name) {
            draft.skill_groups.push(SkillGroup {
                name: name.clone(),
                skills: members.clone(),
                ..Default::default()
            });
        }
    }
    for group in &mut draft.skill_groups {
        let bought = i32::from(group.rating) - i32::from(group.free);
        let levels = totals.groups.get(&group.name).map_or(0, |(_, l)| *l);
        let free = within(lost, &group.name, levels, MAXIMUM);
        group.free = rating(free);
        group.rating = rating((free + bought).min(MAXIMUM));
    }
    draft.skill_groups.retain(|g| g.rating > 0);

    let mut own = own.into_iter();
    draft.skills.retain_mut(|skill| {
        let group = group_rating(&draft.skill_groups, &skill.name);
        let bought = own.next().unwrap_or(0) - i32::from(skill.free) - i32::from(skill.free_karma);
        let granted = totals.skills.get(&skill.name);
        let had = skill.free_karma > 0 || skill.specializations.iter().any(|s| s.free);
        if granted.is_none() && !had {
            skill.rating = rating((group + i32::from(skill.free) + bought).min(MAXIMUM.max(group)));
            return true;
        }
        let room = MAXIMUM - group - i32::from(skill.free);
        let levels = granted.map_or(0, |t| t.levels);
        let free = within(lost, &skill.name, levels, room);
        skill.free_karma = rating(free);
        skill.rating = rating((group + i32::from(skill.free) + free + bought).min(MAXIMUM));
        let none = vec![];
        specialize(
            &mut skill.specializations,
            granted.map_or(&none, |t| &t.specializations),
        );
        i32::from(skill.rating) > group || !skill.specializations.is_empty()
    });
    for (name, trained) in &totals.skills {
        if draft.skills.iter().any(|s| s.name == *name) {
            continue;
        }
        let group = draft
            .skill_groups
            .iter()
            .find(|g| g.skills.iter().any(|s| s == name));
        let base = group.map_or(0, |g| i32::from(g.rating));
        let free = within(lost, name, trained.levels, MAXIMUM - base);
        if base + free == 0 {
            let what = trained.specializations.join(", ");
            lost.push(say!(
                "The specialization {name} ({what}) from life modules needs a level of the skill",
                name = skill_name(name),
                what
            ));
            continue;
        }
        let mut specializations = vec![];
        specialize(&mut specializations, &trained.specializations);
        if free == 0 && specializations.is_empty() {
            continue;
        }
        draft.skills.push(Skill {
            id: name.to_lowercase().replace(' ', "_"),
            name: name.clone(),
            linked_attribute: trained.attribute.clone(),
            group: group.map(|g| g.name.clone()),
            rating: rating(base + free),
            specializations,
            category: trained.category.clone(),
            exotic: name.starts_with("Exotic "),
            karma: 0,
            free: 0,
            free_karma: rating(free),
        });
    }
}

fn knowledge(draft: &mut CharacterDraft, totals: &Totals, lost: &mut Vec<Said>) {
    draft.knowledge_skills.retain_mut(|skill| {
        if !skill.granted {
            return true;
        }
        let bought = skill.rating.saturating_sub(skill.free);
        specialize(&mut skill.specializations, &[]);
        *skill = KnowledgeSkill {
            rating: bought,
            free: 0,
            native: false,
            granted: false,
            ..skill.clone()
        };
        bought > 0 || !skill.specializations.is_empty()
    });
    for (name, trained) in &totals.knowledge {
        let same = |s: &KnowledgeSkill| s.name.eq_ignore_ascii_case(name);
        let at = draft.knowledge_skills.iter().position(same);
        let at = at.unwrap_or_else(|| {
            draft.knowledge_skills.push(KnowledgeSkill {
                name: name.clone(),
                category: trained.category.clone(),
                ..Default::default()
            });
            draft.knowledge_skills.len() - 1
        });
        let skill = &mut draft.knowledge_skills[at];
        if skill.native {
            // The player's own mother tongue.
            continue;
        }
        skill.granted = true;
        skill.native = trained.native;
        if skill.native {
            // Nothing is higher.
            (skill.rating, skill.karma) = (0, 0);
            skill.specializations.clear();
            continue;
        }
        let free = within(lost, name, trained.levels, MAXIMUM);
        skill.free = rating(free);
        skill.rating = rating((free + i32::from(skill.rating)).min(MAXIMUM));
        specialize(&mut skill.specializations, &trained.specializations);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{attributes::Metatype, edition::Edition, life_modules::LifeModule};
    use crate::rules::{sr5::SR5Rules, traits::CharacterRules};

    fn draft() -> CharacterDraft {
        let base = crate::engine::sheet::tests::base(Edition::SR5);
        let mut json = serde_json::to_value(base).unwrap();
        json["creation_points_spent"] = 0.into();
        json["nuyen_spent"] = 0.into();
        let mut draft: CharacterDraft = serde_json::from_value(json).unwrap();
        let a = &mut draft.attributes;
        for value in [&mut a.body, &mut a.agility, &mut a.charisma] {
            *value = 1;
        }
        draft
    }

    fn limits() -> RacialLimits {
        SR5Rules.racial_limits(&Metatype::Human).unwrap()
    }

    fn module(grants: Vec<ModuleGrant>) -> LifeModule {
        LifeModule {
            grants,
            ..Default::default()
        }
    }

    fn attribute(name: &str, levels: u8) -> ModuleGrant {
        ModuleGrant::Attribute {
            attribute: name.to_string(),
            levels,
        }
    }

    fn skill(name: &str, levels: u8, specialization: &str) -> ModuleGrant {
        ModuleGrant::Skill {
            name: name.to_string(),
            linked_attribute: "AGI".to_string(),
            category: "Combat Active".to_string(),
            levels,
            specialization: specialization.to_string(),
        }
    }

    fn firearms(levels: u8) -> ModuleGrant {
        ModuleGrant::SkillGroup {
            name: "Firearms".to_string(),
            skills: vec!["Pistols".to_string(), "Longarms".to_string()],
            levels,
        }
    }

    fn language(name: &str, levels: u8, native: bool) -> ModuleGrant {
        ModuleGrant::Knowledge {
            name: name.to_string(),
            category: "Language".to_string(),
            levels,
            native,
            specialization: String::new(),
        }
    }

    fn quality(name: &str, times: u8) -> ModuleGrant {
        ModuleGrant::Quality {
            quality: Box::new(Quality {
                name: name.to_string(),
                cost: 7,
                ..Default::default()
            }),
            times,
        }
    }

    fn set(draft: &mut CharacterDraft, modules: Vec<LifeModule>) -> Vec<Said> {
        draft.purchases.life_modules = modules;
        apply(draft, &limits())
    }

    fn found(draft: &CharacterDraft, name: &str) -> Option<(u8, u8)> {
        let skill = draft.skills.iter().find(|s| s.name == name)?;
        Some((skill.rating, skill.free_karma))
    }

    #[test]
    fn levels_over_the_maximum_are_lost_until_a_module_goes() {
        let mut draft = draft();
        draft.attributes.body = 3; // 2 bought
        let four = || module(vec![attribute("body", 4)]);
        assert_eq!(set(&mut draft, vec![four(), four()]).len(), 1);
        assert_eq!(draft.attributes.body, 6);
        assert_eq!(draft.purchases.attribute_free["body"], 5);
        assert!(set(&mut draft, vec![four()]).is_empty());
        assert_eq!(draft.purchases.attribute_free["body"], 4);
        set(&mut draft, vec![]);
        assert_eq!(draft.attributes.body, 1);
        assert!(draft.purchases.attribute_free.is_empty());
    }

    #[test]
    fn bought_levels_stay_on_top() {
        let mut draft = draft();
        let one = || module(vec![attribute("agility", 1), skill("Pistols", 1, "")]);
        set(&mut draft, vec![one()]);
        assert_eq!(found(&draft, "Pistols"), Some((1, 1)));
        draft.attributes.agility += 1;
        draft.skills[0].rating += 2;
        // The same module twice counts twice.
        set(&mut draft, vec![one(), one()]);
        assert_eq!(draft.attributes.agility, 4);
        assert_eq!(found(&draft, "Pistols"), Some((4, 2)));
        set(&mut draft, vec![]);
        assert_eq!(draft.attributes.agility, 2);
        assert_eq!(found(&draft, "Pistols"), Some((2, 0)));
        draft.skills[0].rating = 0;
        set(&mut draft, vec![one()]);
        set(&mut draft, vec![]);
        assert_eq!(found(&draft, "Pistols"), None);
    }

    #[test]
    fn a_group_and_one_of_its_skills_add_up() {
        let mut draft = draft();
        set(
            &mut draft,
            vec![module(vec![skill("Pistols", 2, "Revolvers")])],
        );
        let both = vec![
            module(vec![skill("Pistols", 2, "Revolvers")]),
            module(vec![firearms(3)]),
        ];
        assert!(set(&mut draft, both.clone()).is_empty());
        assert_eq!(draft.skill_groups[0].rating, 3);
        assert_eq!(found(&draft, "Pistols"), Some((5, 2)));
        assert!(draft.skills[0].specializations[0].free);
        // Applying again changes nothing.
        let before = serde_json::to_value(&draft).unwrap();
        apply(&mut draft, &limits());
        assert_eq!(serde_json::to_value(&draft).unwrap(), before);
        set(&mut draft, both[1..].to_vec());
        assert_eq!(found(&draft, "Pistols"), None);
        set(&mut draft, vec![]);
        assert!(draft.skill_groups.is_empty());
    }

    #[test]
    fn languages_can_be_native() {
        let mut draft = draft();
        draft.knowledge_skills = vec![KnowledgeSkill {
            name: "French".to_string(),
            rating: 1,
            ..Default::default()
        }];
        let home = module(vec![
            language("English", 0, true),
            language("French", 2, false),
        ]);
        set(&mut draft, vec![home]);
        let of = |d: &CharacterDraft, name: &str| {
            let skill = d.knowledge_skills.iter().find(|s| s.name == name);
            skill.map(|s| (s.rating, s.free, s.native))
        };
        assert_eq!(of(&draft, "English"), Some((0, 0, true)));
        assert_eq!(of(&draft, "French"), Some((3, 2, false)));
        set(&mut draft, vec![]);
        assert_eq!(of(&draft, "English"), None);
        assert_eq!(of(&draft, "French"), Some((1, 0, false)));
    }

    #[test]
    fn qualities_come_free_and_once() {
        let mut draft = draft();
        let own = |name: &str| Quality {
            id: name.to_string(),
            name: name.to_string(),
            ..Default::default()
        };
        draft.qualities = vec![own("Paranoia"), own("Toughness")];
        let sinner = |level: u8, name: &str| ModuleGrant::Sinner {
            level,
            quality: Box::new(own(name)),
        };
        let modules = vec![
            module(vec![quality("Paranoia", 1), sinner(2, "SINner (Criminal)")]),
            module(vec![
                quality("Paranoia", 1),
                quality("High Pain Tolerance", 2),
                sinner(1, "SINner (National)"),
            ]),
        ];
        set(&mut draft, modules);
        let mut names: Vec<_> = draft
            .qualities
            .iter()
            .map(|q| (q.name.as_str(), q.free))
            .collect();
        names.sort_unstable();
        assert_eq!(
            names,
            [
                ("High Pain Tolerance", true),
                ("High Pain Tolerance", true),
                ("Paranoia", true),
                ("SINner (Criminal)", true),
                ("Toughness", false)
            ]
        );
        set(&mut draft, vec![]);
        assert_eq!(draft.qualities.len(), 1);
    }

    #[test]
    fn resonance_needs_the_talent() {
        let mut draft = draft();
        let modules = || vec![module(vec![attribute("resonance", 2)])];
        assert_eq!(set(&mut draft, modules()).len(), 1);
        draft.attributes.resonance = Some(1);
        assert!(set(&mut draft, modules()).is_empty());
        assert_eq!(draft.attributes.resonance, Some(3));
    }

    #[test]
    fn modules_are_paid_for_and_what_they_give_is_not() {
        use crate::model::build::{BuildMethod, BuildSettings};
        let mut draft = draft();
        draft.build = Some(BuildSettings {
            method: BuildMethod::LifeModules,
            points: 750,
            ..BuildSettings::standard(Edition::SR5)
        });
        let line = |draft: &CharacterDraft, key: &str| {
            let budget = SR5Rules.budget(draft);
            let line = budget.into_iter().find(|l| l.key == key).unwrap();
            (line.spent, line.available.unwrap_or(0))
        };
        let before: Vec<_> = ["karma", "knowledge", "resources"]
            .map(|k| line(&draft, k))
            .into();
        let mut taken = module(vec![
            attribute("body", 2),
            skill("Pistols", 2, "Revolvers"),
            firearms(1),
            language("French", 3, false),
            language("English", 0, true),
            quality("Toughness", 1),
            ModuleGrant::KnowledgePoints { points: 10 },
            ModuleGrant::Nuyen { amount: 16_000 },
            ModuleGrant::Contact {
                name: "Johnson".to_string(),
                connection: 4,
                loyalty: 3,
            },
        ]);
        taken.karma = 100;
        set(&mut draft, vec![taken]);
        assert_eq!(line(&draft, "karma").0, before[0].0 + 100);
        assert_eq!(line(&draft, "life_modules").0, 100);
        let knowledge = line(&draft, "knowledge");
        assert_eq!(knowledge, (before[1].0, before[1].1 + 10));
        assert_eq!(line(&draft, "resources").1, before[2].1 + 16_000);
        // One more level is bought from where the free ones end: Body 4 costs 20.
        draft.attributes.body += 1;
        assert_eq!(line(&draft, "karma").0, before[0].0 + 120);
    }
}
