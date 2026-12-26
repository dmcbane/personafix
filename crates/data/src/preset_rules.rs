//! What Chummer's ways of making an SR5 character change in the rules, in our own terms. The list
//! of all its options is in `docs/parity/house-rules.md`.

use std::collections::BTreeMap;

use personafix_core::model::{
    edition::Edition,
    rule_table::{Rule, Rules},
};
use serde_json::Value;

use crate::{DataError, DataResult};

type Values = BTreeMap<Rule, i32>;

/// Fields with a number.
const NUMBERS: [(&str, Rule); 14] = [
    ("maxmartialarts", Rule::ArtsAtCreation),
    ("maxmartialtechniques", Rule::TechniquesAtCreation),
    ("nuyencarryover", Rule::NuyenKept),
    ("cyberlimbattributebonuscap", Rule::LimbBonus),
    ("maxinitiativedice", Rule::InitiativeDiceMost),
    ("mininitiativedice", Rule::InitiativeDiceLeast),
    ("mincoldsiminitiativedice", Rule::ColdSimDice),
    ("maxcoldsiminitiativedice", Rule::ColdSimDiceMost),
    ("minhotsiminitiativedice", Rule::HotSimDice),
    ("maxhotsiminitiativedice", Rule::HotSimDiceMost),
    ("maxskillratingcreate", Rule::SkillAtCreation),
    ("maxknowledgeskillratingcreate", Rule::KnowledgeAtCreation),
    ("maxskillrating", Rule::SkillInPlay),
    ("maxnumbermaxattributescreate", Rule::AttributesAtMaximum),
];

/// Fields that say yes or no, and what a yes means.
const SWITCHES: [(&str, Rule, bool); 13] = [
    ("exceedpositivequalities", Rule::UnlimitedPositive, true),
    (
        "exceedpositivequalitiescostdoubled",
        Rule::DoubleBeyondLimit,
        true,
    ),
    ("exceednegativequalities", Rule::UnlimitedNegative, true),
    (
        "exceednegativequalitiesnobonus",
        Rule::NothingBeyondLimit,
        true,
    ),
    // What older files call it.
    (
        "exceednegativequalitieslimit",
        Rule::NothingBeyondLimit,
        true,
    ),
    ("dontdoublequalities", Rule::DoubleQualities, false),
    (
        "alternatemetatypeattributekarma",
        Rule::AttributesFromOne,
        true,
    ),
    ("esslossreducesmaximumonly", Rule::LossLowersMaximum, true),
    ("dontusecyberlimbcalculation", Rule::IgnoreLimbs, true),
    ("cyberlegmovement", Rule::MoveWithLegs, true),
    ("noarmorencumbrance", Rule::Encumbrance, false),
    ("enforcecapacity", Rule::EnforceCapacity, true),
    // It says that two may start at the maximum.
    ("allow2ndmaxattribute", Rule::AttributesAtMaximum, true),
];

/// What things cost in karma.
const KARMA: [(&str, Rule); 41] = [
    ("karmaattribute", Rule::AttributeKarma),
    ("karmanewactiveskill", Rule::NewSkillKarma),
    ("karmaimproveactiveskill", Rule::SkillKarma),
    ("karmanewskillgroup", Rule::NewGroupKarma),
    ("karmaimproveskillgroup", Rule::GroupKarma),
    ("karmanewknowledgeskill", Rule::NewKnowledgeKarma),
    ("karmaimproveknowledgeskill", Rule::KnowledgeKarma),
    ("karmaspecialization", Rule::SpecializationKarma),
    ("karmaknospecialization", Rule::KnowledgeSpecializationKarma),
    ("karmaspell", Rule::SpellKarma),
    ("karmanewcomplexform", Rule::NewFormKarma),
    ("karmainitiationflat", Rule::GradeKarma),
    ("karmainitiation", Rule::GradeStepKarma),
    ("karmametamagic", Rule::MetamagicKarma),
    ("karmaenhancement", Rule::EnhancementKarma),
    ("karmamysadpp", Rule::PowerPointKarma),
    ("karmaspirit", Rule::SpiritKarma),
    ("karmaspiritfettering", Rule::FetteringKarma),
    ("karmanewaiprogram", Rule::ProgramKarma),
    ("karmanewaiadvancedprogram", Rule::AdvancedProgramKarma),
    ("karmaquality", Rule::QualityKarma),
    ("karmacontact", Rule::ContactKarma),
    ("karmacarryover", Rule::KarmaKept),
    ("karmatechnique", Rule::TechniqueKarma),
    // The same, as older files have it.
    ("karmamaneuver", Rule::TechniqueKarma),
    ("karmaalchemicalfocus", Rule::AlchemicalFocus),
    ("karmabanishingfocus", Rule::BanishingFocus),
    ("karmabindingfocus", Rule::BindingFocus),
    ("karmacenteringfocus", Rule::CenteringFocus),
    ("karmacounterspellingfocus", Rule::CounterspellingFocus),
    ("karmadisenchantingfocus", Rule::DisenchantingFocus),
    ("karmaflexiblesignaturefocus", Rule::SignatureFocus),
    ("karmamaskingfocus", Rule::MaskingFocus),
    ("karmapowerfocus", Rule::PowerFocus),
    ("karmaqifocus", Rule::QiFocus),
    ("karmaritualspellcastingfocus", Rule::RitualFocus),
    ("karmaspellcastingfocus", Rule::SpellcastingFocus),
    ("karmaspellshapingfocus", Rule::ShapingFocus),
    ("karmasummoningfocus", Rule::SummoningFocus),
    ("karmasustainingfocus", Rule::SustainingFocus),
    ("karmaweaponfocus", Rule::WeaponFocus),
];

const GRADES: [(&str, Rule); 3] = [
    ("Betaware", Rule::BetaAtCreation),
    ("Deltaware", Rule::DeltaAtCreation),
    ("Gammaware", Rule::GammaAtCreation),
];

/// The rules for whether a limb counts in averages, and for those who want many of them.
const LIMBS: [(&str, Rule, Rule); 2] = [
    ("skull", Rule::SkullCounts, Rule::SkullForSeekers),
    ("torso", Rule::TorsoCounts, Rule::TorsoForSeekers),
];

/// Fields this file reads that aren't in the lists above.
const OTHERS: [&str; 7] = [
    "redlinerexclusion",
    "bannedwaregrades",
    "excludelimbslot",
    "knowledgepointsexpression",
    "chargenkarmatonuyenexpression",
    "metatypecostskarmamultiplier",
    // Nothing in Chummer reads it.
    "metatypecostskarma",
];

fn known(field: &str) -> bool {
    OTHERS.contains(&field)
        || NUMBERS.iter().any(|(name, _)| *name == field)
        || SWITCHES.iter().any(|(name, ..)| *name == field)
}

/// The texts in a node that is one of them or a list.
fn texts<'a>(node: &'a Value, field: &str) -> Vec<&'a str> {
    match &node[field] {
        Value::Array(all) => all.iter().filter_map(Value::as_str).collect(),
        one => one.as_str().into_iter().collect(),
    }
}

struct Reader<'a> {
    name: &'a str,
    out: Values,
}

impl Reader<'_> {
    fn number(&self, field: &str, text: &str) -> DataResult<i32> {
        let wrong = || DataError::Invalid(format!("{}: {field} is '{text}'", self.name));
        text.trim().parse().map_err(|_| wrong())
    }

    /// Keeps it if the rulebook says something else.
    fn set(&mut self, rule: Rule, value: i32) {
        if Rules::from(Edition::SR5).get(rule) != value {
            self.out.insert(rule, value);
        }
    }

    /// `before` and `after` are what is around the number.
    fn within(&self, field: &str, text: &str, before: &str, after: &str) -> DataResult<i32> {
        let inner = text.strip_prefix(before);
        let inner = inner.and_then(|t| t.strip_suffix(after));
        self.number(field, inner.unwrap_or(text))
    }
}

/// The rules a preset changes.
pub(crate) fn read(item: &Value, name: &str) -> DataResult<Values> {
    let mut r = Reader {
        name,
        out: Values::new(),
    };
    let field = |field: &str| item[field].as_str().filter(|t| !t.is_empty());
    for (key, rule) in NUMBERS {
        if let Some(text) = field(key) {
            let value = r.number(key, text)?;
            r.set(rule, value);
        }
    }
    for (key, rule, yes) in SWITCHES {
        match (field(key), key) {
            (None, _) => {}
            (Some("True"), "allow2ndmaxattribute") => r.set(rule, 2),
            // The newer field, if there is one, has said it already.
            (Some("False"), "allow2ndmaxattribute" | "exceednegativequalitieslimit") => {}
            (Some("True"), _) => r.set(rule, yes.into()),
            (Some("False"), _) => r.set(rule, (!yes).into()),
            (Some(text), _) => {
                return Err(DataError::Invalid(format!("{name}: {key} is '{text}'")));
            }
        }
    }
    let prices = &item["karmacost"];
    for (key, rule) in KARMA {
        if let Some(text) = prices[key].as_str() {
            let value = r.number(key, text)?;
            r.set(rule, value);
        }
    }
    if !item["bannedwaregrades"].is_null() {
        let banned = texts(&item["bannedwaregrades"], "grade");
        for (grade, rule) in GRADES {
            r.set(rule, (!banned.contains(&grade)).into());
        }
    }
    let excluded = field("excludelimbslot").unwrap_or_default();
    for (limb, average, seekers) in LIMBS {
        let left_out = excluded.split(',').any(|l| l.trim() == limb);
        r.set(average, (!left_out).into());
        if !item["redlinerexclusion"].is_null() {
            let left_out = texts(&item["redlinerexclusion"], "limb");
            r.set(seekers, (!left_out.contains(&limb)).into());
        }
    }
    for (key, rule, before, after) in [
        (
            "knowledgepointsexpression",
            Rule::FreeKnowledge,
            "({INTUnaug} + {LOGUnaug}) * ",
            "",
        ),
        (
            "chargenkarmatonuyenexpression",
            Rule::NuyenPerKarma,
            "{Karma} * ",
            " + {PriorityNuyen}",
        ),
    ] {
        if let Some(text) = field(key) {
            let value = r.within(key, text, before, after)?;
            r.set(rule, value);
        }
    }
    if let Some(text) = field("metatypecostskarmamultiplier") {
        let times = r.number("metatypecostskarmamultiplier", text)?;
        r.set(Rule::MetatypePrice, times.saturating_mul(100));
    }
    for (kind, rule) in [
        ("restricted", Rule::RestrictedPrice),
        ("forbidden", Rule::ForbiddenPrice),
    ] {
        let key = format!("{kind}costmultiplier");
        if field(&format!("multiply{kind}cost")) == Some("True")
            && let Some(text) = field(&key)
        {
            let times = r.number(&key, text)?;
            r.set(rule, times.saturating_mul(100));
        }
    }
    Ok(r.out)
}

/// Whether [`read`] deals with a field that isn't as the first preset has it. `karmacost` is looked
/// at price by price.
pub(crate) fn applies(field: &str) -> bool {
    known(field)
        || [
            "multiplyrestrictedcost",
            "multiplyforbiddencost",
            "restrictedcostmultiplier",
            "forbiddencostmultiplier",
        ]
        .contains(&field)
}

/// Prices that aren't as in the first preset, and that nothing here uses.
pub(crate) fn unused_prices(item: &Value, standard: &Value) -> Vec<String> {
    let (Some(own), usual) = (item["karmacost"].as_object(), &standard["karmacost"]) else {
        return vec![];
    };
    let changed = own.iter().filter(|(k, v)| usual[k.as_str()] != **v);
    let unused = changed.filter(|(k, _)| !KARMA.iter().any(|(name, _)| name == k));
    unused.map(|(k, _)| k.clone()).collect()
}

/// What the settings are about that nothing here uses, where a preset of Chummer's own has them.
const UNUSED: [(&str, &str); 8] = [
    ("dronemods", "drones modified by their own rules"),
    (
        "allowcyberwareessdiscounts",
        "Essence discounts of your own choice",
    ),
    (
        "registeredspriteexpression",
        "registered sprites limited by Logic",
    ),
    ("minastralinitiativedice", "initiative dice in astral space"),
    ("nuyenperbpwftm", "karma turned into nuyen in play"),
    ("nuyenperbpwftp", "nuyen turned into karma in play"),
    (
        "allowpointbuyspecializationsonkarmaskills",
        "skill points for specializations of skills bought with karma",
    ),
    ("customdatadirectorynames", "changes to the game data"),
];

/// Settings that change no rule here, whatever they say.
const HARMLESS: [&str; 7] = [
    // The value beside it counts.
    "cyberlimbattributebonuscapoverride",
    "allowskilldicerolling",
    "uncappedarmoraccessorybonuses",
    "karmacomplexformoption",
    "karmaimprovecomplexform",
    "karmacomplexformskillsoft",
    "karmaenemy",
];

/// How a setting that isn't applied is called on screen. None: it doesn't matter.
pub(crate) fn unused(field: &str) -> Option<String> {
    if HARMLESS.contains(&field) {
        return None;
    }
    let words = UNUSED.iter().find(|(name, _)| *name == field);
    Some(words.map_or(field, |w| w.1).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_differs_from_the_rulebook_is_kept() {
        let item = json!({
            "karmacost": {"karmaattribute": "5", "karmaknospecialization": "3"},
            "bannedwaregrades": {"grade": ["Deltaware", "Gammaware"]},
            "excludelimbslot": "skull",
            "exceednegativequalities": "True",
            "enforcecapacity": "True",
            "knowledgepointsexpression": "({INTUnaug} + {LOGUnaug}) * 3",
            "chargenkarmatonuyenexpression": "{Karma} * 2500 + {PriorityNuyen}",
            "metatypecostskarmamultiplier": "2",
            "multiplyrestrictedcost": "True", "restrictedcostmultiplier": "3",
            "multiplyforbiddencost": "False", "forbiddencostmultiplier": "9"
        });
        let expected: Values = [
            (Rule::KnowledgeSpecializationKarma, 3),
            (Rule::BetaAtCreation, 1),
            (Rule::SkullCounts, 0),
            (Rule::UnlimitedNegative, 1),
            (Rule::FreeKnowledge, 3),
            (Rule::NuyenPerKarma, 2500),
            (Rule::MetatypePrice, 200),
            (Rule::RestrictedPrice, 300),
        ]
        .into();
        assert_eq!(read(&item, "Mine").unwrap(), expected);
    }

    #[test]
    fn values_that_cannot_be_read_are_errors() {
        for (field, value) in [
            ("maxinitiativedice", "many"),
            ("enforcecapacity", "maybe"),
            ("knowledgepointsexpression", "{LOG}"),
        ] {
            assert!(read(&json!({ field: value }), "Mine").is_err(), "{field}");
        }
    }
}
