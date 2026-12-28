//! SR4 characters made by priorities (Runner's Companion p. 38-40). Each category has an account of
//! its own, and nothing moves from one to another.

use serde_json::Value;

use super::{martial_arts, sr4_bp, sr5_priority::validate_priority_selection};
use crate::engine::{learning, natural_magic};
use crate::model::{
    attributes::RacialLimits,
    build::{Budget, BuildMethod, BuildSettings},
    character::CharacterDraft,
    edition::Edition,
    magic::MagicTradition,
    priority::{PriorityLevel, PrioritySelection},
    qualities::{Quality, QualityType},
    said::{Said, k, name, word},
    sr4_priorities::{Sr4Priorities, Sr4SkillPoints, Sr4Talent},
};
use crate::say;

const QUALITY: &str = "qualities/qualities";
/// Categories of metatypes in the game data.
const METAHUMAN: &str = "Metahuman";
const SAPIENT: &str = "Sapient Critter";

/// A character made this way.
pub struct ByPriority<'a> {
    draft: &'a CharacterDraft,
    limits: &'a RacialLimits,
    build: &'a BuildSettings,
    table: &'a Sr4Priorities,
    chosen: &'a PrioritySelection,
}

/// Whether it should be made this way.
pub fn chosen(draft: &CharacterDraft) -> bool {
    let method = draft.build.as_ref().map(|b| b.method);
    draft.edition == Edition::SR4 && method == Some(BuildMethod::Priority)
}

/// None: it is made some other way, or what the priorities give is missing.
pub fn of<'a>(draft: &'a CharacterDraft, limits: &'a RacialLimits) -> Option<ByPriority<'a>> {
    let build = draft.build.as_ref().filter(|_| chosen(draft))?;
    Some(ByPriority {
        draft,
        limits,
        build,
        table: build.sr4.as_ref()?,
        chosen: draft.priority_selection.as_ref()?,
    })
}

/// Special attribute points for the metatype with this letter. None: it can't be had with it.
pub fn special_points(
    table: &Sr4Priorities,
    limits: &RacialLimits,
    letter: PriorityLevel,
) -> Option<i32> {
    if limits.category == SAPIENT {
        return table.sapient.get(&letter).copied();
    }
    if !limits.category.is_empty() && limits.category != METAHUMAN {
        return None;
    }
    // A metavariant gets what stands one letter lower.
    let at = PriorityLevel::ALL.iter().position(|l| *l == letter)?;
    let row = PriorityLevel::ALL.get(at + usize::from(limits.metavariant.is_some()))?;
    let row = table.heritage.get(row)?;
    row.get(limits.metatype.name()).copied()
}

/// The tab that a quality opens in Chummer's data says what talent it is.
fn opens(quality: &Quality, tab: &str) -> bool {
    let data = quality.data.as_ref();
    match data.map(|d| &d["bonus"]["enabletab"]["name"]) {
        Some(Value::String(one)) => one == tab,
        Some(Value::Array(all)) => all.iter().any(|t| t == tab),
        _ => false,
    }
}

fn is_talent(quality: &Quality) -> bool {
    ["magician", "adept", "technomancer"]
        .iter()
        .any(|tab| opens(quality, tab))
}

/// It gives a point of Magic, which can't be raised.
fn is_knack(quality: &Quality) -> bool {
    let bonus = quality.data.as_ref().map(|d| &d["bonus"]["addattribute"]);
    bonus.is_some_and(|b| b["name"] == "MAG" && b["max"] == "1")
}

impl ByPriority<'_> {
    /// None: the letter doesn't have what was chosen, or nothing was.
    fn talent(&self) -> Option<&Sr4Talent> {
        let all = self.table.talents.get(&self.chosen.magic_or_resonance)?;
        let own = self.draft.magic_tradition?;
        all.iter().find(|t| t.tradition == own)
    }

    fn skill_points(&self) -> Sr4SkillPoints {
        let all = &self.table.skills;
        all.get(&self.chosen.skills).copied().unwrap_or_default()
    }

    fn special_spent(&self) -> i32 {
        let a = &self.draft.attributes;
        let natural = natural_magic::of(&self.draft.as_base()).map_or(0, |n| n.start);
        let start = self.talent().map_or(0, |t| t.rating).max(natural);
        let talent = a.magic.or(a.resonance).unwrap_or(0);
        i32::from(a.edge) - i32::from(self.limits.edge.0)
            + (i32::from(talent) - i32::from(start)).max(0)
    }

    fn attributes_spent(&self) -> i32 {
        let all = sr4_bp::primary(self.draft, self.limits).into_iter();
        all.map(|(_, value, (min, _))| i32::from(value) - i32::from(min))
            .sum()
    }

    /// Points for each level and each specialization, and for knowledge beyond the free points.
    fn skills_spent(&self) -> i32 {
        let effects = learning::effects_of(self.draft);
        let active = self.draft.skills.iter().map(|s| {
            let own = if s.exotic { 0 } else { s.specializations.len() };
            sr4_bp::price(&s.category, &effects) * i32::from(s.rating) / 100 + own as i32
        });
        let groups = self.draft.skill_groups.iter().map(|g| i32::from(g.rating));
        let knowledge = sr4_bp::knowledge_needed(self.draft) - sr4_bp::knowledge_pool(self.draft);
        active.sum::<i32>() + groups.sum::<i32>() + knowledge.max(0)
    }

    /// Without those that the letter for talent gives.
    fn positive(&self) -> i32 {
        let knacks = self.draft.qualities.iter();
        let knacks = knacks.filter(|q| is_knack(q) && !q.free).map(|q| q.cost);
        let arts = martial_arts::cost(&self.draft.items, &[], self.draft.rules(), false);
        sr4_bp::quality_points(self.draft, QualityType::Positive, false) + arts
            - knacks.sum::<i32>()
    }

    pub fn budget(&self) -> Vec<Budget> {
        let draft = self.draft;
        let special = special_points(self.table, self.limits, self.chosen.metatype);
        let attributes = self.table.attributes.get(&self.chosen.attributes);
        let skills = self.skill_points();
        let groups = draft.skill_groups.iter().filter(|g| g.rating > 0).count();
        let contacts = self.table.contacts.get(&self.chosen.resources);
        let contacts = contacts.copied().unwrap_or(0) * self.table.contact_points;
        let known = draft.contacts.iter().filter(|c| !c.enemy);
        let known: i32 = known.map(sr4_bp::contact_ratings).sum();
        let gear = draft.gear_account();
        let nuyen = self.build.resources.get(&self.chosen.resources);
        let nuyen = nuyen.copied().unwrap_or(0) + gear.extra_nuyen;
        let line =
            |key, label, spent: i32, available: i32| Budget::new(key, label, spent, available);
        let mut lines = vec![
            line(
                "attributes",
                k("Attr"),
                self.attributes_spent(),
                attributes.copied().unwrap_or(0),
            ),
            line(
                "special",
                k("Special"),
                self.special_spent(),
                special.unwrap_or(0),
            ),
            line("skills", k("Skills"), self.skills_spent(), skills.points),
            line("skill_groups", k("Groups"), groups as i32, skills.groups),
            line(
                "knowledge_points",
                k("Free knowledge"),
                sr4_bp::knowledge_needed(draft),
                sr4_bp::knowledge_pool(draft),
            )
            .soft(),
            line(
                "qualities",
                k("Qual"),
                self.positive(),
                sr4_bp::quality_points(draft, QualityType::Negative, false),
            ),
            line("contacts", k("Contacts"), known, contacts),
        ];
        let talent = self.talent();
        let spells = talent.map_or(0, |t| t.spells);
        if spells > 0 || !draft.spells.is_empty() {
            lines.push(line(
                "spells",
                k("Spells"),
                draft.spells.len() as i32,
                spells,
            ));
        }
        let forms = talent.map_or(0, |t| t.forms);
        if forms > 0 || !draft.complex_forms.is_empty() {
            let spent = sr4_bp::cost_complex_forms(draft);
            lines.push(line("complex_forms", k("Forms"), spent, forms));
        }
        lines.push(Budget::new("nuyen", "¥", gear.cost, nuyen));
        lines
    }

    /// What the priorities don't allow, by field.
    pub fn problems(&self) -> Vec<(&'static str, Said)> {
        let draft = self.draft;
        let mut out: Vec<(&'static str, Said)> = vec![];
        let letters = validate_priority_selection(self.chosen, self.build);
        out.extend(letters.into_iter().map(|p| ("priority", p)));
        let level = |letter: PriorityLevel| format!("{letter:?}");
        if special_points(self.table, self.limits, self.chosen.metatype).is_none() {
            let who = self.limits.metavariant.as_deref();
            let who = who.unwrap_or(self.limits.metatype.name());
            out.push((
                "metatype",
                say!(
                    "{metatype} isn't available at priority {level}",
                    metatype = name("metatypes/metatypes", who),
                    level = level(self.chosen.metatype)
                ),
            ));
        }
        for line in self.budget() {
            if line.soft || !line.is_over() {
                continue;
            }
            let (field, what) = match line.key.as_str() {
                "attributes" => ("attributes", k("Attribute points")),
                "special" => ("special_attribute_pool", k("Special attribute points")),
                "skills" => ("skills", k("Skill points")),
                "skill_groups" => ("skill_groups", k("Skill groups")),
                "qualities" => {
                    out.push((
                        "qualities.positive",
                        say!(
                            "Positive qualities cost {spent} BP, and negative ones only give {available}",
                            spent = line.spent,
                            available = line.available.unwrap_or(0)
                        ),
                    ));
                    continue;
                }
                "contacts" => ("contacts", k("Contact points")),
                "spells" => ("spells", k("Spells")),
                "complex_forms" => ("complex_forms", k("Points for complex forms")),
                _ => ("nuyen", k("Nuyen")),
            };
            out.push((
                field,
                say!(
                    "{what} spent ({spent}) exceed {available}",
                    what = word(what),
                    spent = line.spent,
                    available = line.available.unwrap_or(0)
                ),
            ));
        }
        self.talent_problems(&mut out);
        for (_, label, cost) in sr4_bp::cost_magic(draft) {
            if cost > 0 {
                out.push((
                    "priority",
                    say!("Priorities can't pay for this: {what}", what = word(label)),
                ));
            }
        }
        out
    }

    fn talent_problems(&self, out: &mut Vec<(&'static str, Said)>) {
        let draft = self.draft;
        let letter = self.chosen.magic_or_resonance;
        if let Some(own) = draft.magic_tradition.filter(|_| self.talent().is_none()) {
            let own = match own {
                MagicTradition::Technomancer => k("Technomancer"),
                MagicTradition::Adept => k("Adept"),
                MagicTradition::MysticAdept => k("Mystic Adept"),
                _ => k("Magician"),
            };
            out.push((
                "magic_resonance",
                say!(
                    "{talent} isn't available at priority {level}",
                    talent = word(own),
                    level = format!("{letter:?}")
                ),
            ));
        }
        let knack = draft.qualities.iter().any(is_knack);
        for quality in &draft.qualities {
            let called = name(QUALITY, &quality.name);
            if is_talent(quality) {
                out.push((
                    "qualities",
                    say!("{name} comes with the priority for talent", name = called),
                ));
            } else if opens(quality, "critter") {
                out.push((
                    "qualities",
                    say!("{name} can't be had with priorities", name = called),
                ));
            } else if is_knack(quality) && Some(letter) != self.table.knack {
                let level = self.table.knack.map_or(String::new(), |l| format!("{l:?}"));
                out.push((
                    "qualities",
                    say!(
                        "{name} needs priority {level} for talent",
                        name = called,
                        level
                    ),
                ));
            }
        }
        let a = &draft.attributes;
        if knack && draft.magic_tradition.is_some() {
            out.push((
                "qualities",
                say!("The priority for talent only gives one talent"),
            ));
        } else if knack && a.magic.unwrap_or(0) > 1 {
            out.push((
                "attributes.magic",
                say!("Magic from a knack can't be raised"),
            ));
        }
        if let Some(talent) = self.talent() {
            let (field, now) = match talent.tradition {
                MagicTradition::Technomancer => ("attributes.resonance", a.resonance),
                _ => ("attributes.magic", a.magic),
            };
            let (least, now) = (talent.rating, now.unwrap_or(0));
            if now < least {
                out.push((
                    field,
                    say!("The priority gives {least}, not {now}", least, now),
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        attributes::{Attributes, Metatype},
        contacts::Contact,
        skills::{KnowledgeSkill, Skill, SkillGroup},
    };
    use crate::rules::{sr4::SR4Rules, traits::CharacterRules};
    use PriorityLevel::{A, B, C, D, E};
    use serde_json::json;

    /// None of these numbers are from a book.
    fn table() -> Sr4Priorities {
        serde_json::from_value(json!({
            "heritage": {"A": {"Human": 9, "Ork": 7}, "B": {"Human": 7, "Ork": 4}, "C": {"Human": 5}, "D": {"Human": 2}, "E": {"Human": 1}},
            "sapient": {"A": 3},
            "talents": {
                "A": [{"tradition": "Magician", "rating": 4, "spells": 6}, {"tradition": "Technomancer", "rating": 4, "forms": 11}],
                "C": [{"tradition": "Adept", "rating": 2}]
            },
            "attributes": {"A": 19, "B": 16, "C": 11, "D": 8, "E": 6},
            "skills": {"A": {"points": 33, "groups": 3}, "B": {"points": 27, "groups": 2}, "C": {"points": 21, "groups": 1}, "D": {"points": 14, "groups": 0}, "E": {"points": 9, "groups": 0}},
            "contacts": {"A": 7, "B": 5, "C": 4, "D": 2, "E": 1},
            "contactPoints": 4,
            "knack": "D"
        }))
        .unwrap()
    }

    /// Heritage, talent, attributes, skills and resources.
    fn draft(letters: [PriorityLevel; 5]) -> CharacterDraft {
        let build = BuildSettings {
            method: BuildMethod::Priority,
            points: 0,
            priority_array: PriorityLevel::ALL.to_vec(),
            resources: [
                (A, 90_000),
                (B, 60_000),
                (C, 30_000),
                (D, 9_000),
                (E, 2_000),
            ]
            .into(),
            sr4: Some(table()),
            ..BuildSettings::standard(Edition::SR4)
        };
        let mut limits = SR4Rules.racial_limits(&Metatype::Human).unwrap();
        limits.category = METAHUMAN.to_string();
        CharacterDraft {
            name: "Rivet".to_string(),
            edition: Edition::SR4,
            metatype: Metatype::Human,
            racial_limits: Some(limits),
            build: Some(build),
            attributes: Attributes {
                body: 1,
                agility: 1,
                reaction: 1,
                strength: 1,
                willpower: 1,
                logic: 1,
                intuition: 1,
                charisma: 1,
                edge: 2,
                essence: 600,
                magic: None,
                resonance: None,
                depth: None,
            },
            priority_selection: Some(PrioritySelection {
                metatype: letters[0],
                magic_or_resonance: letters[1],
                attributes: letters[2],
                skills: letters[3],
                resources: letters[4],
            }),
            ..blank()
        }
    }

    fn blank() -> CharacterDraft {
        serde_json::from_value(json!({
            "name": "", "edition": "SR4", "metatype": "Human", "racial_limits": null,
            "attributes": {"body": 1, "agility": 1, "reaction": 1, "strength": 1, "willpower": 1, "logic": 1,
                "intuition": 1, "charisma": 1, "edge": 1, "essence": 600, "magic": null, "resonance": null},
            "skills": [], "skill_groups": [], "knowledge_skills": [], "qualities": [], "augmentations": [], "spells": [],
            "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [], "gear": [],
            "vehicles": [], "priority_selection": null, "magic_tradition": null,
            "creation_points_spent": 0, "nuyen_spent": 0
        }))
        .unwrap()
    }

    fn skill(name: &str, rating: u8) -> Skill {
        Skill {
            name: name.to_string(),
            linked_attribute: "AGI".to_string(),
            rating,
            ..Default::default()
        }
    }

    fn quality(name: &str, cost: i32, bonus: Value) -> Quality {
        Quality {
            id: name.to_string(),
            name: name.to_string(),
            quality_type: if cost < 0 {
                QualityType::Negative
            } else {
                QualityType::Positive
            },
            cost: cost.abs(),
            data: Some(json!({"bonus": bonus})),
            ..Default::default()
        }
    }

    fn line(draft: &CharacterDraft, key: &str) -> (i64, i64) {
        let all = SR4Rules.budget(draft);
        let found = all.iter().find(|l| l.key == key);
        found.map(|l| (l.spent, l.available.unwrap())).unwrap()
    }

    fn errors(draft: &CharacterDraft) -> Vec<String> {
        let all = SR4Rules.validate_creation(draft).into_iter();
        all.map(|e| e.message.to_string()).collect()
    }

    #[test]
    fn every_category_has_its_own_account() {
        let mut d = draft([D, A, B, C, E]);
        assert_eq!(errors(&d), Vec::<String>::new());
        assert_eq!(line(&d, "special"), (0, 2));
        d.attributes.edge = 4;
        d.attributes.body = 4;
        // The maximum costs no more than any other level.
        d.attributes.logic = 6;
        assert_eq!(line(&d, "special"), (2, 2));
        assert_eq!(line(&d, "attributes"), (8, 16));
        d.skills = vec![skill("Whittling", 6), skill("Yodelling", 3)];
        d.skill_groups = vec![SkillGroup {
            name: "Noise".to_string(),
            rating: 4,
            ..Default::default()
        }];
        assert_eq!(line(&d, "skills"), (13, 21));
        assert_eq!(line(&d, "skill_groups"), (1, 1));
        assert_eq!(line(&d, "nuyen"), (0, 2_000));
        assert_eq!(errors(&d), Vec::<String>::new());
        assert!(SR4Rules.budget(&d).iter().all(|l| l.key != "bp_total"));
        d.attributes.edge = 5;
        d.skill_groups.push(SkillGroup {
            name: "Smells".to_string(),
            rating: 1,
            ..Default::default()
        });
        assert_eq!(
            errors(&d),
            [
                "Special attribute points spent (3) exceed 2",
                "Skill groups spent (2) exceed 1"
            ]
        );
    }

    #[test]
    fn knowledge_beyond_the_free_points_takes_skill_points() {
        let mut d = draft([D, A, B, C, E]);
        d.attributes.logic = 2;
        d.knowledge_skills = vec![KnowledgeSkill {
            name: "Moss".to_string(),
            rating: 4,
            ..Default::default()
        }];
        // Twice Intuition and Logic, as the table says three times for build points.
        let free = line(&d, "knowledge_points").1;
        d.knowledge_skills[0].rating = 6;
        d.knowledge_skills.push(KnowledgeSkill {
            name: "Lichen".to_string(),
            rating: 5,
            ..Default::default()
        });
        assert_eq!(line(&d, "skills").0, 11 - free);
    }

    #[test]
    fn the_letter_says_who_can_be_had() {
        let mut d = draft([B, E, A, C, D]);
        let limits =
            |d: &mut CharacterDraft, metatype: Metatype, category: &str, variant: Option<&str>| {
                let mut limits = SR4Rules
                    .racial_limits(&metatype)
                    .unwrap_or_else(|| SR4Rules.racial_limits(&Metatype::Human).unwrap());
                limits.metatype = metatype.clone();
                limits.category = category.to_string();
                limits.metavariant = variant.map(str::to_string);
                d.attributes.body = limits.body.0;
                d.attributes.strength = limits.strength.0;
                d.attributes.edge = limits.edge.0;
                d.metatype = metatype;
                d.racial_limits = Some(limits);
            };
        limits(&mut d, Metatype::Ork, METAHUMAN, None);
        assert_eq!(line(&d, "special"), (0, 4));
        assert_eq!(errors(&d), Vec::<String>::new());
        // A metavariant gets a letter less, and there is no ork at C.
        limits(&mut d, Metatype::Ork, METAHUMAN, Some("Mossy"));
        assert_eq!(errors(&d), ["Mossy isn't available at priority B"]);
        limits(&mut d, Metatype::Human, METAHUMAN, Some("Mossy"));
        assert_eq!(line(&d, "special").1, 5);
        limits(&mut d, Metatype::Other("Walrus".to_string()), SAPIENT, None);
        assert_eq!(errors(&d), ["Walrus isn't available at priority B"]);
        d.priority_selection.as_mut().unwrap().metatype = A;
        d.priority_selection.as_mut().unwrap().attributes = B;
        assert_eq!(line(&d, "special").1, 3);
        limits(
            &mut d,
            Metatype::Other("Ghost".to_string()),
            "Special",
            None,
        );
        assert_eq!(errors(&d), ["Ghost isn't available at priority A"]);
    }

    #[test]
    fn talent_comes_with_its_letter() {
        let mut d = draft([D, A, B, C, E]);
        d.magic_tradition = Some(MagicTradition::Magician);
        d.attributes.magic = Some(4);
        assert_eq!(line(&d, "special").0, 0);
        assert_eq!(line(&d, "spells"), (0, 6));
        assert_eq!(errors(&d), Vec::<String>::new());
        d.attributes.magic = Some(6);
        assert_eq!(line(&d, "special"), (2, 2));
        d.attributes.magic = Some(3);
        assert_eq!(errors(&d), ["The priority gives 4, not 3"]);
        d.magic_tradition = Some(MagicTradition::Adept);
        d.attributes.magic = Some(4);
        assert!(errors(&d).contains(&"Adept isn't available at priority A".to_string()));
        let own = quality("Wizard", 15, json!({"enabletab": {"name": "magician"}}));
        let sick = quality("Moon fever", 5, json!({"enabletab": {"name": ["critter"]}}));
        let mut d = draft([D, A, B, C, E]);
        d.qualities = vec![own, sick];
        let said = errors(&d).join("\n");
        assert!(
            said.contains("Wizard comes with the priority for talent"),
            "{said}"
        );
        assert!(
            said.contains("Moon fever can't be had with priorities"),
            "{said}"
        );
    }

    #[test]
    fn a_knack_is_a_talent_of_its_own() {
        let knack = quality(
            "Hunch",
            5,
            json!({"addattribute": {"name": "MAG", "max": "1", "val": "1"}}),
        );
        let mut d = draft([C, D, B, A, E]);
        d.qualities = vec![knack.clone()];
        d.attributes.magic = Some(1);
        assert_eq!(line(&d, "qualities"), (0, 0));
        assert_eq!(errors(&d), Vec::<String>::new());
        d.attributes.magic = Some(2);
        assert!(errors(&d).contains(&"Magic from a knack can't be raised".to_string()));
        let mut d = draft([D, C, B, A, E]);
        d.qualities = vec![knack];
        d.attributes.magic = Some(1);
        assert_eq!(errors(&d), ["Hunch needs priority D for talent"]);
    }

    #[test]
    fn good_qualities_are_paid_with_bad_ones() {
        let mut d = draft([D, E, B, C, A]);
        d.qualities = vec![
            quality("Tall", 10, json!({})),
            quality("Loud", -5, json!({})),
        ];
        assert_eq!(
            errors(&d),
            ["Positive qualities cost 10 BP, and negative ones only give 5"]
        );
        d.qualities.push(quality("Late", -15, json!({})));
        assert_eq!(line(&d, "qualities"), (10, 20));
        assert_eq!(errors(&d), Vec::<String>::new());
    }

    #[test]
    fn contacts_share_the_points_of_so_many() {
        let mut d = draft([D, E, B, C, A]);
        d.contacts = vec![Contact {
            connection: 6,
            loyalty: 3,
            ..Default::default()
        }];
        // Seven of them, with 4 points each.
        assert_eq!(line(&d, "contacts"), (9, 28));
    }

    #[test]
    fn without_its_table_nothing_is_allowed() {
        let whole = draft([D, A, B, C, E]);
        let mut no_table = whole.clone();
        no_table.build.as_mut().unwrap().sr4 = None;
        let mut no_letters = whole;
        no_letters.priority_selection = None;
        for d in [no_table, no_letters] {
            assert_eq!(errors(&d), ["The priorities of this character are missing"]);
        }
    }

    fn spells(n: usize) -> Vec<crate::model::magic::Spell> {
        let one = |i| {
            json!({"id": format!("s{i}"), "name": format!("Hiccup {i}"), "category": "Health", "spell_type": "Mana",
            "range": "", "damage": "", "duration": "", "drain": "", "source": "", "page": ""})
        };
        (0..n)
            .map(|i| serde_json::from_value(one(i)).unwrap())
            .collect()
    }

    fn form(name: &str, rating: u8) -> crate::model::magic::ComplexForm {
        serde_json::from_value(json!({"id": name, "name": name, "rating": rating,
            "target": "", "duration": "", "fading": "", "source": "", "page": ""}))
        .unwrap()
    }

    #[test]
    fn a_magician_has_the_spells_of_the_letter() {
        let mut d = draft([D, A, B, C, E]);
        d.magic_tradition = Some(MagicTradition::Magician);
        d.attributes.magic = Some(4);
        d.spells = spells(6);
        assert_eq!(errors(&d), Vec::<String>::new());
        d.spells = spells(7);
        assert_eq!(errors(&d), ["Spells spent (7) exceed 6"]);
    }

    #[test]
    fn a_technomancer_has_points_for_forms() {
        let mut d = draft([D, A, B, C, E]);
        d.magic_tradition = Some(MagicTradition::Technomancer);
        d.attributes.resonance = Some(4);
        d.attributes.logic = 3;
        d.complex_forms = vec![form("Drip", 4), form("Drop", 4), form("Splash", 3)];
        assert_eq!(line(&d, "complex_forms"), (11, 11));
        assert_eq!(errors(&d), Vec::<String>::new());
        d.complex_forms[2].rating = 4;
        assert_eq!(
            errors(&d),
            ["Points for complex forms spent (12) exceed 11"]
        );
        d.complex_forms = vec![form("Drip", 5)];
        let said = errors(&d).join("\n");
        assert!(said.contains("exceeds Resonance 4"), "{said}");
        // At most two for each point of Logic.
        d.complex_forms = (0..7).map(|i| form(&format!("Drip {i}"), 1)).collect();
        assert_eq!(errors(&d).len(), 1);
        d.complex_forms.pop();
        assert_eq!(errors(&d), Vec::<String>::new());
    }

    #[test]
    fn an_adept_has_powers_for_magic() {
        let mut d = draft([D, C, B, A, E]);
        d.magic_tradition = Some(MagicTradition::Adept);
        d.attributes.magic = Some(2);
        let power = |cost| json!({"id": "p", "name": "Loud Whistle", "cost": cost, "levels": false, "source": "", "page": ""});
        d.adept_powers = vec![serde_json::from_value(power(200)).unwrap()];
        assert_eq!(errors(&d), Vec::<String>::new());
        d.adept_powers = vec![serde_json::from_value(power(225)).unwrap()];
        assert!(!errors(&d).is_empty());
    }

    #[test]
    fn a_specialization_is_a_point() {
        let mut d = draft([D, E, B, C, A]);
        let mut one = skill("Whittling", 4);
        one.specializations =
            serde_json::from_value(json!([{"name": "Spoons", "bonus": 2}])).unwrap();
        d.skills = vec![one];
        assert_eq!(line(&d, "skills").0, 5);
    }

    #[test]
    fn every_letter_is_used_once() {
        let d = draft([D, D, B, C, E]);
        let said = errors(&d).join("\n");
        assert!(said.contains("Priority level D is used 2 times"), "{said}");
        assert!(said.contains("Priority level A is not assigned"), "{said}");
    }
}
