//! Whether a character may take an item: its `required` and `forbidden` rules, copy limit and
//! creation/career flags. Behaviour is specified in `docs/parity/requirements.md`.
//!
//! Unlike Chummer, every rule in the data is applied: `forbidden/allof`, conditions placed directly
//! under `required`, and the SR4 rules its forms never read. An empty `oneof` restricts nothing.
//!
//! Conditions about something the caller didn't supply are reported in [`Check::unknown`] and never
//! block an item.

use crate::model::said::{Arg, IntoArg, Joint, Said, k, list, name, names, word};
use crate::say;
use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::{ai, critter, expr, magic, resonance};
use crate::model::{
    augmentations::AugmentationType, character::CharacterDraft, edition::Edition, items::OwnedItem,
    magic::MagicTradition, qualities::Quality,
};
use crate::rules::martial_arts;

/// Something the character has, such as a quality or a piece of ware.
#[derive(Debug, Clone, Default)]
pub struct Owned {
    pub name: String,
    pub id: String,
    /// The player's selection for it.
    pub choice: String,
    pub rating: f64,
}

impl Owned {
    pub fn named(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    fn is(&self, text: &str) -> bool {
        self.name == text || (!self.id.is_empty() && self.id.eq_ignore_ascii_case(text))
    }
}

#[derive(Debug, Clone, Default)]
pub struct SkillFact {
    pub name: String,
    pub rating: f64,
    pub specializations: Vec<String>,
}

/// What is known about the character. Leave out what isn't tracked instead of passing a default.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    /// Named facts, by data tag: `metatype`, `metavariant`, `metatypecategory`, `tradition`,
    /// `gameplayoption`...
    pub identity: BTreeMap<&'static str, String>,
    /// Owned items by data tag: `quality`, `cyberware`, `spell`... An empty list means "has none".
    pub owned: BTreeMap<&'static str, Vec<Owned>>,
    /// Numbers by data tag: `ess`, `careerkarma`, `initiategrade`...
    pub numbers: BTreeMap<&'static str, f64>,
    /// Attribute code → (augmented, natural).
    pub attributes: BTreeMap<String, (f64, f64)>,
    /// Kind and descriptors of each spell known.
    pub spells: Option<Vec<(String, String)>>,
    pub skills: Option<Vec<SkillFact>>,
    pub knowledge_skills: Option<Vec<SkillFact>>,
    /// The table does without arts, so none is missing.
    pub ignore_arts: bool,
    /// SR4 has no limit on how often a piece of ware is taken.
    pub ware_repeats: bool,
    /// What counts towards the limit of the item asked about, if that isn't everything of its kind.
    pub counted: Option<Vec<Owned>>,
    /// What formulas for limits can name, such as how many arms there are.
    pub limits: BTreeMap<&'static str, f64>,
    /// Whether the character is past creation.
    pub career: bool,
    /// Whether the character is built from a priority table.
    pub priority_build: bool,
}

/// Qualities that make a character magical or a technomancer.
const AWAKENED: [&str; 9] = [
    "Magician",
    "Adept",
    "Mystic Adept",
    "Aspected Magician",
    "Enchanter",
    "Explorer",
    "Apprentice",
    "Aware",
    "Technomancer",
];

impl Facts {
    /// Facts about a character being created. `essence` is what is left after installed ware.
    pub fn from_draft(draft: &CharacterDraft, essence: f64) -> Self {
        let limits = draft.racial_limits.as_ref();
        let ware = |kind: AugmentationType| -> Vec<Owned> {
            let old = draft.augmentations.iter();
            let old = old.filter(|a| a.augmentation_type == kind);
            let mut out: Vec<_> = old.map(|a| Owned::named(&a.name)).collect();
            let file = match kind {
                AugmentationType::Bioware => "bioware",
                _ => "cyberware",
            };
            installed(&draft.items, file, &mut out);
            out
        };
        let a = &draft.attributes;
        let attributes = [
            ("BOD", Some(a.body)),
            ("AGI", Some(a.agility)),
            ("REA", Some(a.reaction)),
            ("STR", Some(a.strength)),
            ("CHA", Some(a.charisma)),
            ("INT", Some(a.intuition)),
            ("LOG", Some(a.logic)),
            ("WIL", Some(a.willpower)),
            ("EDG", Some(a.edge)),
            ("MAG", a.magic.or(Some(0))),
            ("RES", a.resonance.or(Some(0))),
        ];
        let skill = |name: &str, rating: u8| SkillFact {
            name: name.to_string(),
            rating: rating.into(),
            specializations: vec![],
        };
        let learned = |kind: &str| {
            let all = draft.items.iter().filter(|i| i.kind == kind);
            all.map(owned).collect::<Vec<_>>()
        };
        let arts = draft.items.iter().filter(|i| i.kind == martial_arts::ART);
        let techniques = arts.flat_map(|a| &a.children).map(owned).collect();
        let named = |kind: &str| draft.items.iter().find(|i| i.kind == kind);
        let name = |kind: &str| named(kind).map(|i| i.name.clone()).unwrap_or_default();
        let grade = draft.purchases.initiations.len();
        let submersion = draft.purchases.submersions.len();
        // Bought with a priority, it isn't among the qualities, but counts as one.
        let talent = draft.magic_tradition.filter(|_| {
            let known = |q: &Quality| AWAKENED.contains(&q.name.as_str());
            draft.priority_selection.is_some() && !draft.qualities.iter().any(known)
        });
        let talent = talent.map(|t| Quality {
            name: match t {
                MagicTradition::Magician => "Magician",
                MagicTradition::Adept => "Adept",
                MagicTradition::MysticAdept | MagicTradition::AlternateMystic => "Mystic Adept",
                MagicTradition::Technomancer => "Technomancer",
                MagicTradition::AspectedSorcery
                | MagicTradition::AspectedConjuring
                | MagicTradition::AspectedEnchanting => "Aspected Magician",
                MagicTradition::Apprentice => "Apprentice",
                MagicTradition::Enchanter => "Enchanter",
                MagicTradition::Explorer => "Explorer",
                MagicTradition::Aware => "Aware",
            }
            .to_string(),
            ..Default::default()
        });
        Facts {
            identity: [
                ("tradition", name(magic::TRADITION)),
                (
                    "traditionspiritform",
                    named(magic::TRADITION).map_or(String::new(), |t| t.field("spiritform").into()),
                ),
                ("metatype", draft.metatype.name().to_string()),
                (
                    "metavariant",
                    limits
                        .and_then(|l| l.metavariant.clone())
                        .unwrap_or_default(),
                ),
                (
                    "metatypecategory",
                    limits.map_or("Metahuman".to_string(), |l| l.category.clone()),
                ),
            ]
            .into(),
            owned: [
                (
                    "quality",
                    draft
                        .qualities
                        .iter()
                        .chain(&talent)
                        .map(|q| Owned {
                            choice: match (q.name.as_str(), q.choice.as_str()) {
                                ("Mentor Spirit", "") => name(magic::MENTOR),
                                ("Paragon", "") => name(resonance::PARAGON),
                                (_, choice) => choice.to_string(),
                            },
                            ..Owned::named(&q.name)
                        })
                        .collect(),
                ),
                ("cyberware", ware(AugmentationType::Cyberware)),
                ("bioware", ware(AugmentationType::Bioware)),
                (
                    "spell",
                    draft.spells.iter().map(|s| Owned::named(&s.name)).collect(),
                ),
                (
                    "power",
                    draft
                        .adept_powers
                        .iter()
                        .map(|p| Owned::named(&p.name))
                        .collect(),
                ),
                ("metamagic", learned("metamagic/metamagics")),
                ("art", learned("metamagic/arts")),
                ("echo", learned(resonance::ECHO)),
                ("critterpower", learned(critter::POWER)),
                ("martialart", learned(martial_arts::ART)),
                ("martialtechnique", techniques),
                ("gear", learned("gear/gears")),
                (
                    "program",
                    ai::known(draft)
                        .iter()
                        .map(String::as_str)
                        .map(Owned::named)
                        .collect(),
                ),
            ]
            .into(),
            numbers: [
                ("magenabled", f64::from(u8::from(a.magic.is_some()))),
                ("resenabled", f64::from(u8::from(a.resonance.is_some()))),
                ("depenabled", f64::from(u8::from(a.depth.is_some()))),
                ("ess", essence),
                ("careerkarma", 0.0),
                ("initiategrade", grade as f64),
                ("submersiongrade", submersion as f64),
            ]
            .into(),
            attributes: attributes
                .into_iter()
                .filter_map(|(code, v)| v.map(|v| (code.to_string(), (v.into(), v.into()))))
                .collect(),
            skills: Some(
                draft
                    .skills
                    .iter()
                    .map(|s| SkillFact {
                        name: s.name.clone(),
                        rating: s.rating.into(),
                        specializations: s.specializations.iter().map(|x| x.name.clone()).collect(),
                    })
                    .chain(
                        draft
                            .skill_groups
                            .iter()
                            .flat_map(|g| g.skills.iter().map(|name| skill(name, g.rating))),
                    )
                    .collect(),
            ),
            knowledge_skills: Some(
                draft
                    .knowledge_skills
                    .iter()
                    .map(|k| skill(&k.name, k.rating))
                    .collect(),
            ),
            spells: Some(
                draft
                    .spells
                    .iter()
                    .map(|s| {
                        let data = s.data.as_ref();
                        let kind = data.map_or("", |d| field(d, "category"));
                        (kind.to_string(), s.descriptors.clone())
                    })
                    .collect(),
            ),
            ware_repeats: draft.edition == Edition::SR4,
            counted: None,
            limits: [
                ("arm", 2.0),
                ("leg", 2.0),
                ("skull", 1.0),
                ("torso", 1.0),
                ("BODUnaug", a.body.into()),
            ]
            .into(),
            ignore_arts: draft.rules().on(crate::model::rule_table::Rule::IgnoreArts),
            career: false,
            priority_build: draft.priority_selection.is_some(),
        }
    }
}

fn owned(item: &OwnedItem) -> Owned {
    Owned {
        name: item.name.clone(),
        id: item.catalog_id.clone(),
        choice: item.choice.clone(),
        rating: item.rating.into(),
    }
}

/// Ware of one kind, at any depth. That of drones is their own.
fn installed(items: &[OwnedItem], file: &str, out: &mut Vec<Owned>) {
    for item in items.iter().filter(|i| i.file() != "vehicles") {
        if item.is_ware() && item.file() == file && item.field("modularmount").is_empty() {
            out.push(owned(item));
        }
        installed(&item.children, file, out);
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct Check {
    /// Why the item can't be taken. Empty: it can.
    pub blocked: Vec<Said>,
    /// Conditions that couldn't be evaluated.
    pub unknown: BTreeSet<String>,
}

impl Check {
    pub fn allowed(&self) -> bool {
        self.blocked.is_empty()
    }
}

/// Check an item from the catalogue. `kind` is the tag it is owned under, e.g. `quality`.
pub fn check(item: &Value, kind: &str, facts: &Facts) -> Check {
    let mut out = Check::default();
    if item.get("hide").is_some() {
        out.blocked.push(say!("Only comes with other choices"));
    }
    if item.get("chargenonly").is_some() && facts.career {
        out.blocked.push(say!("Only during creation"));
    }
    if item.get("careeronly").is_some() && !facts.career {
        out.blocked.push(say!("Only after creation"));
    }
    if item.get("onlyprioritygiven").is_some() && facts.priority_build && !facts.career {
        out.blocked.push(say!("Only comes with a priority choice"));
    }
    check_limit(item, kind, facts, &mut out);

    for block in each(item.get("forbidden")) {
        for (tag, group) in children(block) {
            let result = match tag {
                "oneof" => any(group, facts, &mut out.unknown),
                "allof" => all_of_some(group, facts, &mut out.unknown),
                _ => test(tag, group, facts, &mut out.unknown),
            };
            if result == Some(true) {
                let culprits: Vec<_> = match tag {
                    "oneof" => children(group)
                        .filter(|(t, n)| test(t, n, facts, &mut BTreeSet::new()) == Some(true))
                        .map(|(t, n)| describe(t, n))
                        .collect(),
                    _ => vec![describe(tag, group)],
                };
                out.blocked.push(say!(
                    "Not allowed with {culprits}",
                    culprits = list(culprits, Joint::Comma)
                ));
            }
        }
    }
    for block in each(item.get("required")) {
        for (tag, group) in children(block) {
            match tag {
                "oneof" if children(group).next().is_some() => {
                    if any(group, facts, &mut out.unknown) == Some(false) {
                        let options: Vec<_> =
                            children(group).map(|(t, n)| describe(t, n)).collect();
                        out.blocked.push(match options.as_slice() {
                            [only] => say!("Needs {what}", what = only),
                            [first @ .., _] if options.len() > 8 => say!(
                                "Needs one of: {first} and {options} more",
                                first = list(first[..6].to_vec(), Joint::Comma),
                                options = options.len() - 6
                            ),
                            _ => say!(
                                "Needs one of: {options}",
                                options = list(options, Joint::Comma)
                            ),
                        });
                    }
                }
                "oneof" => {}
                "allof" => {
                    for (t, n) in children(group) {
                        if test(t, n, facts, &mut out.unknown) == Some(false) {
                            out.blocked
                                .push(say!("Needs {what}", what = describe(t, n)));
                        }
                    }
                }
                _ => {
                    if test(tag, group, facts, &mut out.unknown) == Some(false) {
                        out.blocked
                            .push(say!("Needs {what}", what = describe(tag, group)));
                    }
                }
            }
        }
    }
    out
}

struct LimitNames<'a>(&'a BTreeMap<&'static str, f64>);

impl expr::Variables for LimitNames<'_> {
    fn get(&self, name: &str) -> Option<f64> {
        self.0
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| *v)
    }
}

fn check_limit(item: &Value, kind: &str, facts: &Facts, out: &mut Check) {
    // Gear has no limits.
    let Some(owned) = facts.owned.get(kind).filter(|_| kind != "gear") else {
        return;
    };
    let owned = facts.counted.as_ref().unwrap_or(owned);
    if facts.ware_repeats && matches!(kind, "cyberware" | "bioware") {
        return;
    }
    let own_limit = if facts.career {
        None
    } else {
        item.get("chargenlimit")
    };
    let limit = match own_limit.or_else(|| item.get("limit")).map(text) {
        None if matches!(kind, "quality" | "cyberware" | "bioware" | "martialart") => 1.0,
        None | Some("False" | "no") => return,
        Some(formula) => match expr::evaluate(formula, &LimitNames(&facts.limits)) {
            Ok(n) => n.round(),
            Err(_) => {
                out.unknown.insert(format!("limit {formula}"));
                return;
            }
        },
    };
    let count = |name: &str| owned.iter().filter(|o| o.is(name)).count() as f64;
    let name = item.get("name").map(text).unwrap_or_default();
    let own = count(name);
    if own >= limit {
        out.blocked.push(if limit == 1.0 {
            say!("Already taken")
        } else {
            say!("Can be taken {limit} times at most", limit)
        });
        return;
    }
    if let Some(others) = item.get("includeinlimit") {
        let others: Vec<_> = each(others.get("name")).into_iter().map(text).collect();
        let shared = match item.get("limitwithinclusions").map(text) {
            None => limit,
            Some(t) => match t.parse() {
                Ok(n) => n,
                Err(_) => {
                    out.unknown.insert(format!("limitwithinclusions {t}"));
                    return;
                }
            },
        };
        if own + others.iter().map(|o| count(o)).sum::<f64>() >= shared {
            out.blocked.push(say!(
                "Shares a limit with {others}",
                others = names("qualities/qualities", others)
            ));
        }
    }
}

// Conditions are true, false, or None when they can't be told.

fn any(group: &Value, facts: &Facts, unknown: &mut BTreeSet<String>) -> Option<bool> {
    let mut result = Some(false);
    for (tag, node) in children(group) {
        match test(tag, node, facts, unknown) {
            Some(true) => return Some(true),
            Some(false) => {}
            None => result = None,
        }
    }
    result
}

fn all(group: &Value, facts: &Facts, unknown: &mut BTreeSet<String>) -> Option<bool> {
    let mut result = Some(true);
    for (tag, node) in children(group) {
        match test(tag, node, facts, unknown) {
            Some(false) => return Some(false),
            Some(true) => {}
            None => result = None,
        }
    }
    result
}

/// An empty group forbids nothing.
fn all_of_some(group: &Value, facts: &Facts, unknown: &mut BTreeSet<String>) -> Option<bool> {
    if children(group).next().is_none() {
        return Some(false);
    }
    all(group, facts, unknown)
}

fn test(tag: &str, node: &Value, facts: &Facts, unknown: &mut BTreeSet<String>) -> Option<bool> {
    let result = evaluate(tag, node, facts, unknown);
    if result.is_none() && !matches!(tag, "group" | "allof" | "grouponeof" | "oneof") {
        unknown.insert(tag.to_string());
    }
    result
}

fn evaluate(
    tag: &str,
    node: &Value,
    facts: &Facts,
    unknown: &mut BTreeSet<String>,
) -> Option<bool> {
    let wanted = text(node);
    let at_least = |have: f64| wanted.parse::<f64>().ok().map(|want| have >= want);
    match tag {
        "group" | "allof" => all(node, facts, unknown),
        "grouponeof" | "oneof" => any(node, facts, unknown),
        "metatype"
        | "metavariant"
        | "metatypecategory"
        | "tradition"
        | "gameplayoption"
        | "traditionspiritform" => facts.identity.get(tag).map(|have| have == wanted),
        "magenabled" | "resenabled" | "depenabled" => {
            facts.numbers.get(tag).map(|enabled| *enabled != 0.0)
        }
        "quality" | "characterquality" => owns(facts, &["quality"], node, false),
        "metamagic" => owns(facts, &["metamagic", "echo"], node, false),
        "art" | "metamagicart" if facts.ignore_arts => Some(true),
        "metamagicart" => owns(facts, &["art", "metamagic"], node, false),
        "cyberware" | "bioware" | "critterpower" | "power" | "spell" | "echo" | "martialart"
        | "martialtechnique" | "program" | "gear" | "art" | "lifestyle" | "lifestylequality"
        | "armormod" | "accessory" => owns(facts, &[tag], node, false),
        "cyberwarecontains" => owns(facts, &["cyberware"], node, true),
        "biowarecontains" => owns(facts, &["bioware"], node, true),
        "ess" => {
            // Essence spent on one grade of ware isn't known here.
            if node.get("@grade").is_some() {
                return None;
            }
            let have = *facts.numbers.get("ess")?;
            match wanted.strip_prefix('-') {
                Some(limit) => limit.parse::<f64>().ok().map(|l| have < l),
                None => at_least(have),
            }
        }
        "careerkarma" | "initiategrade" | "submersiongrade" | "damageresistance" => {
            at_least(*facts.numbers.get(tag)?)
        }
        "attribute" => {
            let (total, natural) = *facts.attributes.get(field(node, "name"))?;
            let have = if node.get("natural").is_some() {
                natural
            } else {
                total
            };
            let want: f64 = field(node, "total").parse().ok()?;
            Some(have >= want)
        }
        "attributetotal" => {
            let naturals: Vec<(&str, f64)> = facts
                .attributes
                .iter()
                .map(|(code, (_, natural))| (code.as_str(), *natural))
                .collect();
            let have = expr::evaluate(field(node, "attributes"), naturals.as_slice()).ok()?;
            let want: f64 = field(node, "val").parse().ok()?;
            Some(have >= want)
        }
        "spellcategory" | "spelldescriptor" => {
            let wanted = field(node, "name");
            let want: usize = match field(node, "count") {
                "" => 1,
                n => n.parse().ok()?,
            };
            let mut have = facts.spells.as_ref()?.iter();
            Some(match tag {
                "spellcategory" => have.filter(|(kind, _)| kind == wanted).count() >= want,
                _ => have.by_ref().filter(|(_, of)| of.contains(wanted)).count() >= want,
            })
        }
        "skill" => {
            let list = if node.get("type").is_some() {
                &facts.knowledge_skills
            } else {
                &facts.skills
            };
            let list = list.as_ref()?;
            let want: f64 = match field(node, "val") {
                "" => 0.0,
                v => v.parse().ok()?,
            };
            let spec = field(node, "spec");
            Some(list.iter().any(|s| {
                s.name == field(node, "name")
                    && s.rating >= want
                    && (spec.is_empty() || s.specializations.iter().any(|x| x == spec))
            }))
        }
        _ => None,
    }
}

fn owns(facts: &Facts, kinds: &[&str], node: &Value, contains: bool) -> Option<bool> {
    let wanted = text(node);
    let extra = field(node, "@extra");
    let choice = field(node, "@select");
    let min_rating: f64 = match field(node, "@minrating") {
        "" => f64::NEG_INFINITY,
        r => r.parse().ok()?,
    };
    let matches = |o: &Owned| {
        (if contains {
            o.name.contains(wanted)
        } else {
            o.is(wanted)
        }) && (extra.is_empty() || o.choice == extra)
            && (choice.is_empty() || o.choice == choice)
            && o.rating >= min_rating
    };
    // Having it settles the matter; not having it needs every list to be known.
    let mut complete = true;
    for kind in kinds {
        match facts.owned.get(kind) {
            Some(items) if items.iter().any(matches) => return Some(true),
            Some(_) => {}
            None => complete = false,
        }
    }
    complete.then_some(false)
}

/// Whether a `parentdetails`, `weapondetails`, `vehicledetails` or `geardetails` filter accepts the
/// item something is being installed in. `parent` is that item's catalogue entry.
pub fn details_match(filter: &Value, parent: Option<&Value>) -> bool {
    children(filter).all(|(tag, node)| detail(tag, node, parent))
}

fn detail(tag: &str, node: &Value, parent: Option<&Value>) -> bool {
    let negate = is_true(field(node, "@NOT"));
    let result = match tag {
        "OR" => children(node).any(|(t, n)| detail(t, n, parent)),
        "AND" => children(node).all(|(t, n)| detail(t, n, parent)),
        "NONE" => parent.is_none(),
        _ => {
            let Some(parent) = parent else {
                return negate;
            };
            let operation = field(node, "@operation");
            let present = parent.get(tag);
            if operation == "exists" {
                return present.is_some() != negate;
            }
            // A field the parent doesn't have never matches, negated or not.
            let Some(value) = present else { return false };
            if children(node).next().is_some() {
                each(Some(value))
                    .into_iter()
                    .any(|v| details_match(node, Some(v)))
            } else {
                each(Some(value))
                    .into_iter()
                    .any(|v| compare(text(v), operation, text(node)))
            }
        }
    };
    result != negate
}

fn compare(have: &str, operation: &str, want: &str) -> bool {
    let equal = have == want;
    let not_equal = matches!(operation, "!=" | "notequals" | "doesnotequal" | "<>");
    if have.is_empty() || want.is_empty() {
        return if not_equal { !equal } else { equal };
    }
    let numbers = have.parse::<i64>().ok().zip(want.parse::<i64>().ok());
    match operation {
        _ if not_equal => !equal,
        "contains" | "like" => have.to_lowercase().contains(&want.to_lowercase()),
        "greaterthan" | ">" => numbers.is_some_and(|(h, w)| h > w),
        "greaterthanequals" | "greaterthanorequals" | ">=" => numbers.is_some_and(|(h, w)| h >= w),
        "lessthan" | "<" => numbers.is_none_or(|(h, w)| h < w),
        "lessthanequals" | "lessthanorequals" | "<=" => numbers.is_none_or(|(h, w)| h <= w),
        _ => equal,
    }
}

// -- Wording --

pub(super) fn describe(tag: &str, node: &Value) -> Arg {
    let wanted = text(node);
    let joined = |with| list(children(node).map(|(t, n)| describe(t, n)), with);
    let said = match tag {
        "group" | "allof" => return joined(Joint::And),
        "grouponeof" | "oneof" => return joined(Joint::Or),
        "magenabled" => return word(k("Magic")),
        "resenabled" => return word(k("Resonance")),
        "depenabled" => return word(k("Depth")),
        "metatypecategory" => say!(
            "a {wanted} metatype",
            wanted = name("metatypes/categories", wanted)
        ),
        "cyberwarecontains" | "biowarecontains" => say!("ware called \"{wanted}\"", wanted),
        "ess" => match wanted.strip_prefix('-') {
            Some(limit) => say!("Essence below {limit}", limit),
            None => say!("Essence {wanted}", wanted),
        },
        "careerkarma" => say!("{wanted} career karma", wanted),
        "initiategrade" => say!("initiate grade {wanted}", wanted),
        "submersiongrade" => say!("submersion grade {wanted}", wanted),
        "spellcategory" | "spelldescriptor" => {
            let kind = match tag {
                "spellcategory" => name("spells/categories", field(node, "name")),
                _ => word(field(node, "name")),
            };
            let count = match field(node, "count") {
                "" => "1",
                n => n,
            };
            say!("spells of the kind {kind}: {count}", kind, count)
        }
        "attribute" => say!(
            "{attribute} {total}",
            attribute = word(field(node, "name")),
            total = field(node, "total")
        ),
        "attributetotal" => say!(
            "{attributes} of {total}",
            attributes = field(node, "attributes"),
            total = field(node, "val")
        ),
        "skill" => {
            let skill = name("skills/skills", field(node, "name"));
            let mut parts = vec![skill];
            if !field(node, "val").is_empty() {
                parts.push(field(node, "val").into_arg());
            }
            if !field(node, "spec").is_empty() {
                parts.push(name("skills/specs", field(node, "spec")));
            }
            return list(parts, Joint::Space);
        }
        _ if wanted.is_empty() => return tag.into_arg(),
        _ => return name(kind_of(tag), wanted),
    };
    said.into_arg()
}

/// Where the catalogue has what a condition names.
fn kind_of(tag: &str) -> &'static str {
    match tag {
        "quality" | "characterquality" => "qualities/qualities",
        "metatype" => "metatypes/metatypes",
        "metavariant" => "metatypes/metavariants",
        "metamagic" => "metamagic/metamagics",
        "echo" => "echoes/echoes",
        "art" | "metamagicart" => "metamagic/arts",
        "tradition" => "traditions/traditions",
        "power" => "powers/powers",
        "critterpower" => "critterpowers/powers",
        "spell" => "spells/spells",
        "cyberware" => "cyberware/cyberwares",
        "bioware" => "bioware/biowares",
        "martialart" => "martialarts/martialarts",
        "martialtechnique" => "martialarts/techniques",
        "gear" => "gear/gears",
        "program" => "programs/programs",
        "accessory" => "weapons/accessories",
        "armormod" => "armor/mods",
        _ => "",
    }
}

// -- Catalogue JSON --

fn each(v: Option<&Value>) -> Vec<&Value> {
    match v {
        None => vec![],
        Some(Value::Array(items)) => items.iter().collect(),
        Some(one) => vec![one],
    }
}

/// Child elements, with repeated ones listed separately.
pub(super) fn children(node: &Value) -> impl Iterator<Item = (&str, &Value)> {
    node.as_object()
        .into_iter()
        .flatten()
        .filter(|(tag, _)| !tag.starts_with(['@', '$']))
        .flat_map(|(tag, v)| each(Some(v)).into_iter().map(move |n| (tag.as_str(), n)))
}

pub(super) fn text(node: &Value) -> &str {
    node.as_str()
        .or_else(|| node.get("$text").and_then(Value::as_str))
        .unwrap_or_default()
        .trim()
}

fn field<'a>(node: &'a Value, name: &str) -> &'a str {
    node.get(name).map(text).unwrap_or_default()
}

fn is_true(s: &str) -> bool {
    s.eq_ignore_ascii_case("true")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn elf_mage() -> Facts {
        Facts {
            identity: [("metatype", "Elf".to_string())].into(),
            owned: [("quality", vec![Owned::named("Magician")])].into(),
            numbers: [("magenabled", 1.0), ("resenabled", 0.0), ("ess", 5.0)].into(),
            attributes: [("BOD".to_string(), (5.0, 3.0))].into(),
            skills: Some(vec![SkillFact {
                name: "Spellcasting".to_string(),
                rating: 4.0,
                specializations: vec!["Combat".to_string()],
            }]),
            ..Facts::default()
        }
    }

    fn reasons(item: Value) -> Vec<Said> {
        let check = check(&item, "quality", &elf_mage());
        assert!(check.unknown.is_empty(), "{:?}", check.unknown);
        check.blocked
    }

    #[test]
    fn required_groups_must_all_be_satisfied() {
        let ok = json!({"required": {"oneof": {"metatype": ["Ork", "Elf"]}, "allof": {"magenabled": ""}}});
        assert!(reasons(ok).is_empty());
        let wrong =
            json!({"required": {"oneof": [{"metatype": "Elf"}, {"metatype": ["Ork", "Troll"]}]}});
        assert_eq!(reasons(wrong), ["Needs one of: Ork, Troll"]);
        let wrong = json!({"required": {"allof": {"resenabled": "", "quality": "Magician"}}});
        assert_eq!(reasons(wrong), ["Needs Resonance"]);
    }

    #[test]
    fn long_lists_are_shortened() {
        let item = json!({"required": {"oneof": {"metatype": ["A", "B", "C", "D", "E", "F", "G", "H", "I"]}}});
        assert_eq!(reasons(item), ["Needs one of: A, B, C, D, E, F and 3 more"]);
    }

    #[test]
    fn forbidden_names_the_culprit() {
        let item = json!({"forbidden": {"oneof": {"quality": ["Adept", "Magician"]}}});
        assert_eq!(reasons(item), ["Not allowed with Magician"]);
        let item = json!({"forbidden": {"allof": {"quality": ["Adept", "Magician"]}}});
        assert!(reasons(item).is_empty());
        assert!(reasons(json!({"forbidden": {"oneof": "", "allof": ""}})).is_empty());
    }

    #[test]
    fn empty_oneof_restricts_nothing() {
        assert!(reasons(json!({"required": {"oneof": ""}})).is_empty());
    }

    #[test]
    fn nested_groups() {
        let item = |spec: &str| {
            json!({"required": {"oneof": {"group": {
                "skill": {"name": "Spellcasting", "val": "4", "spec": spec},
                "grouponeof": {"quality": ["Adept", "Magician"]}
            }}}})
        };
        assert!(reasons(item("Combat")).is_empty());
        assert_eq!(
            reasons(item("Health")),
            ["Needs Adept or Magician and Spellcasting 4 Health"]
        );
    }

    #[test]
    fn numbers_and_signs() {
        assert!(reasons(json!({"required": {"allof": {"ess": "5"}}})).is_empty());
        assert!(reasons(json!({"required": {"allof": {"ess": "-5.0001"}}})).is_empty());
        assert_eq!(
            reasons(json!({"required": {"allof": {"ess": "-5"}}})),
            ["Needs Essence below 5"]
        );
        let body = |natural: bool| {
            let mut a = json!({"name": "BOD", "total": "4"});
            if natural {
                a["natural"] = json!("");
            }
            json!({"required": {"allof": {"attribute": a}}})
        };
        assert!(reasons(body(false)).is_empty());
        assert_eq!(reasons(body(true)), ["Needs BOD 4"]);
    }

    #[test]
    fn untracked_facts_are_reported_and_never_block() {
        let item = json!({"required": {"oneof": {"spell": "Heal"}}, "forbidden": {"oneof": {"newtag": "x"}}});
        let result = check(&item, "quality", &elf_mage());
        assert!(result.allowed());
        assert_eq!(
            result.unknown.into_iter().collect::<Vec<_>>(),
            ["newtag", "spell"]
        );
    }

    #[test]
    fn copy_limits() {
        assert_eq!(reasons(json!({"name": "Magician"})), ["Already taken"]);
        assert!(reasons(json!({"name": "Magician", "limit": "False"})).is_empty());
        assert!(reasons(json!({"name": "Magician", "limit": "2"})).is_empty());
        assert_eq!(
            reasons(json!({"name": "Magician", "limit": "2", "chargenlimit": "1"})),
            ["Already taken"]
        );
        assert_eq!(
            reasons(json!({"name": "Adept", "includeinlimit": {"name": "Magician"}})),
            ["Shares a limit with Magician"]
        );
    }

    #[test]
    fn creation_and_career_flags() {
        let mut facts = elf_mage();
        facts.priority_build = true;
        let blocked = |item: Value, facts: &Facts| !check(&item, "quality", facts).allowed();
        assert!(blocked(json!({"careeronly": ""}), &facts));
        assert!(blocked(json!({"onlyprioritygiven": ""}), &facts));
        assert!(!blocked(json!({"chargenonly": ""}), &facts));
        facts.career = true;
        assert!(blocked(json!({"chargenonly": ""}), &facts));
        assert!(!blocked(json!({"onlyprioritygiven": ""}), &facts));
    }

    #[test]
    fn details_compare_the_parent_item() {
        let rifle = json!({"category": "Sniper Rifles", "conceal": "6", "ammo": ["30(c)", "belt"]});
        let ok = |filter: Value| details_match(&filter, Some(&rifle));
        assert!(ok(
            json!({"category": "Sniper Rifles", "conceal": {"$text": "4", "@operation": "greaterthan"}})
        ));
        assert!(ok(
            json!({"OR": {"category": ["Pistols", "Sniper Rifles"]}})
        ));
        assert!(ok(
            json!({"ammo": {"$text": "BELT", "@operation": "contains"}})
        ));
        assert!(!ok(
            json!({"category": {"$text": "Sniper Rifles", "@NOT": "True"}})
        ));
        // A missing field never matches, unless its absence is what's asked for.
        assert!(!ok(json!({"mode": {"$text": "SA", "@NOT": "True"}})));
        assert!(ok(
            json!({"mode": {"@operation": "exists", "@NOT": "True"}})
        ));
        assert!(details_match(&json!({"NONE": ""}), None));
        assert!(!details_match(&json!({"category": "Pistols"}), None));
    }
}
