//! What Chummer's ways of making an SR5 character change in the rules, in our own terms. The list
//! of all its options is in `docs/parity/house-rules.md`.

use std::collections::BTreeMap;

use personafix_core::model::{
    edition::Edition,
    rule_table::{Rule, Rules},
    said::Said,
};
use personafix_core::say;
use serde_json::Value;

use crate::DataResult;

pub(crate) mod sr4;

type Values = BTreeMap<Rule, i32>;

/// Fields with a number.
const NUMBERS: [(&str, Rule); 19] = [
    ("minastralinitiativedice", Rule::AstralDice),
    ("maxastralinitiativedice", Rule::AstralDiceMost),
    ("maxmartialarts", Rule::ArtsAtCreation),
    ("maxmartialtechniques", Rule::TechniquesAtCreation),
    ("dicepenaltysustaining", Rule::SustainDice),
    ("nuyenperbpwftm", Rule::KarmaToNuyen),
    ("nuyenperbpwftp", Rule::NuyenToKarma),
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
const SWITCHES: [(&str, Rule, bool); 41] = [
    ("dronemodsmaximumpilot", Rule::DronePilot, true),
    (
        "usecalculatedpublicawareness",
        Rule::AwarenessFromName,
        true,
    ),
    ("licenserestricted", Rule::LicenseForThings, true),
    ("allowfreegrids", Rule::FreeGrids, true),
    ("allowbiowaresuites", Rule::BiowareSuites, true),
    ("restrictrecoil", Rule::RecoilGroups, true),
    (
        "unarmedimprovementsapplytoweapons",
        Rule::UnarmedForWeapons,
        true,
    ),
    (
        "uncappedarmoraccessorybonuses",
        Rule::AddedPastStrength,
        true,
    ),
    // Their spelling.
    ("armordegredation", Rule::ArmorWears, true),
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
    // On, groups stay whole; its name says the opposite.
    (
        "breakskillgroupsincreatemode",
        Rule::SkillsAboveGroup,
        false,
    ),
    ("usepointsonbrokengroups", Rule::PointsAboveGroup, true),
    (
        "compensateskillgroupkarmadifference",
        Rule::EqualSkillsAsGroup,
        true,
    ),
    (
        "specializationsbreakskillgroups",
        Rule::SpecializationBreaksGroup,
        true,
    ),
    (
        "allowpointbuyspecializationsonkarmaskills",
        Rule::PointsForSpecialization,
        true,
    ),
    ("allowskillregrouping", Rule::Regroup, true),
    ("mysaddppcareer", Rule::PowerPointsInPlay, true),
    ("ignoreart", Rule::IgnoreArts, true),
    ("allowhigherstackedfoci", Rule::HigherStacks, true),
    (
        "increasedimprovedabilitymodifier",
        Rule::MoreImprovedAbility,
        true,
    ),
    ("mysadeptsecondmagattribute", Rule::SecondMagic, true),
    ("reverseattributepriorityorder", Rule::PointsOnTop, true),
    ("unclampattributeminimum", Rule::MinimumBelowNothing, true),
    ("enableenemytracking", Rule::Enemies, true),
    ("enemykarmaqualitylimit", Rule::EnemiesInLimit, true),
    (
        "freemartialartspecialization",
        Rule::ArtSpecializations,
        true,
    ),
    (
        "specialkarmacostbasedonshownvalue",
        Rule::CyberadeptRecovers,
        false,
    ),
    ("dontdoublequalities", Rule::DoubleQualities, false),
    ("dontdoublequalityrefunds", Rule::DoubleBuyOff, false),
    (
        "allowinitiationincreatemode",
        Rule::InitiationAtCreation,
        true,
    ),
    (
        "allowtechnomancerschooling",
        Rule::TechnomancerSchooling,
        true,
    ),
    (
        "spiritforcebasedontotalmag",
        Rule::SpiritForceWithBonuses,
        true,
    ),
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
];

/// What things cost in karma.
const KARMA: [(&str, Rule); 42] = [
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
    ("karmaenemy", Rule::EnemyKarma),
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

const GRADES: [(&str, Rule); 5] = [
    ("Greyware", Rule::GreyAtCreation),
    ("Omegaware", Rule::OmegaAtCreation),
    ("Betaware", Rule::BetaAtCreation),
    ("Deltaware", Rule::DeltaAtCreation),
    ("Gammaware", Rule::GammaAtCreation),
];

/// The rules for whether a limb counts in averages, and for those who want many of them.
const LIMBS: [(&str, Rule, Rule); 2] = [
    ("skull", Rule::SkullCounts, Rule::SkullForSeekers),
    ("torso", Rule::TorsoCounts, Rule::TorsoForSeekers),
];

/// What stands before the free contact points for each Charisma, natural or augmented.
pub(crate) const CONTACTS: [&str; 2] = ["{CHAUnaug} * ", "{CHA} * "];

/// Says that all weapons do two more damage.
const DEADLY: &str = "morelethalgameplay";

/// Fields this file reads that aren't in the lists above.
const OTHERS: [&str; 29] = [
    "essenceformat",
    "donotroundessenceinternally",
    "essencemodifierpostexpression",
    "dronemods",
    "dronearmorflatnumber",
    "dronearmormultiplierenabled",
    "carrylimitexpression",
    "liftlimitexpression",
    "encumbranceintervalexpression",
    DEADLY,
    "allow2ndmaxattribute",
    "exceednegativequalitieslimit",
    "redlinerexclusion",
    "bannedwaregrades",
    "excludelimbslot",
    "knowledgepointsexpression",
    "usetotalvalueforcontacts",
    "freecontactsmultiplierenabled",
    "freekarmacontactsmultiplier",
    "usetotalvalueforknowledge",
    "freekarmaknowledgemultiplierenabled",
    "freekarmaknowledgemultiplier",
    "contactpointsexpression",
    "boundspiritexpression",
    "registeredspriteexpression",
    "compiledspriteexpression",
    "chargenkarmatonuyenexpression",
    "metatypecostskarmamultiplier",
    // Nothing in Chummer reads it.
    "metatypecostskarma",
];

/// What each step of a load takes: whether it does, how much of it, and from what.
const LOAD: [(&str, &str, Rule); 5] = [
    (
        "doencumbrancepenaltyphysicallimit",
        "encumbrancepenaltyphysicallimit",
        Rule::LoadLimit,
    ),
    (
        "doencumbrancepenaltymovementspeed",
        "encumbrancepenaltymovementspeed",
        Rule::LoadSpeed,
    ),
    (
        "doencumbrancepenaltyagility",
        "encumbrancepenaltyagility",
        Rule::LoadAgility,
    ),
    (
        "doencumbrancepenaltyreaction",
        "encumbrancepenaltyreaction",
        Rule::LoadReaction,
    ),
    (
        "doencumbrancepenaltywoundmodifier",
        "encumbrancepenaltywoundmodifier",
        Rule::LoadDice,
    ),
];

fn known(field: &str) -> bool {
    OTHERS.contains(&field)
        || LOAD
            .iter()
            .any(|(on, much, _)| [*on, *much].contains(&field))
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

/// What could be read, and what is wrong with the rest.
#[derive(Debug)]
pub(crate) struct Reader {
    edition: Edition,
    pub out: Values,
    pub problems: Vec<Said>,
}

impl Reader {
    fn new(edition: Edition) -> Self {
        Reader {
            edition,
            out: Values::new(),
            problems: vec![],
        }
    }

    fn problem(&mut self, field: &str, text: &str) {
        self.problems.push(say!("{field} is '{text}'", field, text));
    }

    fn number(&mut self, field: &str, text: &str) -> Option<i32> {
        let value = text.trim().parse().ok();
        if value.is_none() {
            self.problem(field, text);
        }
        value
    }

    fn switch(&mut self, field: &str, text: &str) -> Option<bool> {
        match text.trim() {
            "True" => Some(true),
            "False" => Some(false),
            _ => {
                self.problem(field, text);
                None
            }
        }
    }

    /// Keeps it if the rulebook says something else.
    pub fn set(&mut self, rule: Rule, value: i32) {
        if Rules::from(self.edition).get(rule) != value {
            self.out.insert(rule, value);
        }
    }

    pub fn numbers(&mut self, node: &Value, fields: &[(&str, Rule)]) {
        for (field, rule) in fields {
            if let Some(text) = filled(node, field)
                && let Some(value) = self.number(field, text)
            {
                self.set(*rule, value);
            }
        }
    }

    fn switches(&mut self, node: &Value, fields: &[(&str, Rule, bool)]) {
        for (field, rule, yes) in fields {
            if let Some(text) = filled(node, field)
                && let Some(on) = self.switch(field, text)
            {
                self.set(*rule, (on == *yes).into());
            }
        }
    }

    /// `before` and `after` are what is around the number.
    pub fn within(&mut self, field: &str, text: &str, before: &str, after: &str) -> Option<i32> {
        let inner = text.strip_prefix(before);
        let inner = inner.and_then(|t| t.strip_suffix(after));
        self.number(field, inner.unwrap_or(text))
    }

    /// Free contact and knowledge points, for natural or augmented attributes.
    fn free_points(&mut self, item: &Value) {
        for (field, augmented, bonuses, rule) in [
            (
                "knowledgepointsexpression",
                "({INT} + {LOG}) * ",
                Rule::KnowledgeWithBonuses,
                Some(Rule::FreeKnowledge),
            ),
            (
                "contactpointsexpression",
                CONTACTS[1],
                Rule::ContactsWithBonuses,
                None,
            ),
        ] {
            let Some(text) = filled(item, field) else {
                continue;
            };
            self.set(bonuses, text.starts_with(augmented).into());
            let Some(rule) = rule else { continue };
            let natural = augmented.replace("}", "Unaug}");
            let before = match text.starts_with(augmented) {
                true => augmented,
                false => &natural,
            };
            if let Some(value) = self.within(field, text, before, "") {
                self.set(rule, value);
            }
        }
        // What older files have in place of the formulas.
        for (field, total, enabled, number, bonuses, rule) in [
            (
                "contactpointsexpression",
                "usetotalvalueforcontacts",
                "freecontactsmultiplierenabled",
                "freekarmacontactsmultiplier",
                Rule::ContactsWithBonuses,
                Rule::FreeContacts,
            ),
            (
                "knowledgepointsexpression",
                "usetotalvalueforknowledge",
                "freekarmaknowledgemultiplierenabled",
                "freekarmaknowledgemultiplier",
                Rule::KnowledgeWithBonuses,
                Rule::FreeKnowledge,
            ),
        ] {
            if filled(item, field).is_some() {
                continue;
            }
            self.switches(item, &[(total, bonuses, true)]);
            if let Some(text) = filled(item, enabled)
                && self.switch(enabled, text) == Some(true)
            {
                self.numbers(item, &[(number, rule)]);
            }
        }
    }

    /// How many bound spirits and registered sprites there can be: "{CHA}", or "{CHA} * 2".
    fn servants(&mut self, item: &Value) {
        if let Some(text) = filled(item, "boundspiritexpression")
            && let Some(times) = self.times("boundspiritexpression", text, "{CHA}")
        {
            self.set(Rule::BoundSpirits, times);
        }
        // The last is what older files call it.
        let fields = ["registeredspriteexpression", "compiledspriteexpression"].into_iter();
        let mut written = fields.filter_map(|f| Some((f, filled(item, f)?)));
        let Some((field, text)) = written.next() else {
            return;
        };
        let by_logic = text.starts_with("{LOG}");
        let attribute = if by_logic { "{LOG}" } else { "{CHA}" };
        if let Some(times) = self.times(field, text, attribute) {
            self.set(Rule::SpritesByLogic, by_logic.into());
            self.set(Rule::RegisteredSprites, times);
        }
    }

    fn times(&mut self, field: &str, text: &str, attribute: &str) -> Option<i32> {
        match text.trim() == attribute {
            true => Some(1),
            false => self.within(field, text, &format!("{attribute} * "), ""),
        }
    }

    /// What can be carried, and what carrying more costs.
    fn load(&mut self, item: &Value) {
        for (field, rule) in [
            ("carrylimitexpression", Rule::CarryPerStrength),
            ("liftlimitexpression", Rule::LiftPerStrength),
        ] {
            if let Some(text) = filled(item, field)
                && let Some(kilograms) = self.times(field, text, "{STR}")
            {
                self.set(rule, kilograms);
            }
        }
        self.numbers(item, &[("encumbranceintervalexpression", Rule::LoadStep)]);
        for (switch, number, rule) in LOAD {
            let Some(on) = filled(item, switch).and_then(|text| self.switch(switch, text)) else {
                continue;
            };
            match on {
                false => self.set(rule, 0),
                true => {
                    let much = filled(item, number).unwrap_or("1");
                    if let Some(value) = self.number(number, much) {
                        self.set(rule, value);
                    }
                }
            }
        }
    }

    /// How the Essence of an augmentation is rounded. Its format says to how many decimals.
    fn essence(&mut self, item: &Value) {
        const EXACT: i32 = 6;
        if let Some(format) = filled(item, "essenceformat") {
            let decimals = format.split_once('.').map_or(0, |(_, after)| after.len());
            self.set(Rule::EssenceDecimals, EXACT.min(decimals as i32));
        }
        let whole = "donotroundessenceinternally";
        if filled(item, whole).and_then(|text| self.switch(whole, text)) == Some(true) {
            self.set(Rule::EssenceDecimals, EXACT);
        }
        let formula = "essencemodifierpostexpression";
        if let Some(text) = filled(item, formula).filter(|t| *t != "{Modifier}") {
            self.problem(formula, text);
        }
    }

    /// The most armor of a drone. Its own rules for mods know no limit.
    fn drones(&mut self, item: &Value) {
        let mut on = |field: &str| filled(item, field).and_then(|text| self.switch(field, text));
        let (own, times) = (on("dronemods"), on("dronearmormultiplierenabled"));
        match own {
            Some(false) => {}
            Some(true) => return self.set(Rule::DroneArmor, 0),
            None => return,
        }
        let mut share = 100;
        if times == Some(true)
            && let Some(text) = filled(item, "dronearmorflatnumber")
        {
            match text.trim().parse::<f64>() {
                Ok(times) => share = (times * 100.0).round() as i32,
                Err(_) => self.problem("dronearmorflatnumber", text),
            }
        }
        self.set(Rule::DroneArmor, share.max(1));
    }

    fn deadlier(&mut self, item: &Value) {
        if let Some(text) = filled(item, DEADLY)
            && let Some(on) = self.switch(DEADLY, text)
        {
            self.set(Rule::MoreDamage, if on { 2 } else { 0 });
        }
    }

    /// How dear illegal goods are.
    fn illegal(&mut self, item: &Value) {
        for (kind, rule) in [
            ("restricted", Rule::RestrictedPrice),
            ("forbidden", Rule::ForbiddenPrice),
        ] {
            let key = format!("{kind}costmultiplier");
            if filled(item, &format!("multiply{kind}cost")) == Some("True")
                && let Some(text) = filled(item, &key)
                && let Some(times) = self.number(&key, text)
            {
                self.set(rule, times.saturating_mul(100));
            }
        }
    }

    fn limbs_left_out(&mut self, item: &Value) {
        let excluded = filled(item, "excludelimbslot").unwrap_or_default();
        for (limb, average, _) in LIMBS {
            let left_out = excluded.split(',').any(|l| l.trim() == limb);
            self.set(average, (!left_out).into());
        }
    }
}

fn filled<'a>(node: &'a Value, field: &str) -> Option<&'a str> {
    node[field].as_str().filter(|t| !t.is_empty())
}

/// The rules a preset changes.
pub(crate) fn read(item: &Value, name: &str) -> DataResult<Values> {
    let read = read_what_can_be(item);
    match read.problems.first() {
        Some(what) => Err(say!("{file}: {what}", file = name, what).into()),
        None => Ok(read.out),
    }
}

/// The same for a file that somebody may have changed by hand.
pub(crate) fn read_what_can_be(item: &Value) -> Reader {
    let mut r = Reader::new(Edition::SR5);
    r.numbers(item, &NUMBERS);
    r.switches(item, &SWITCHES);
    // The newer fields, if there are any, have said it already when these are off.
    for (key, rule, on) in [
        ("allow2ndmaxattribute", Rule::AttributesAtMaximum, 2),
        // What older files call it.
        ("exceednegativequalitieslimit", Rule::NothingBeyondLimit, 1),
    ] {
        if let Some(text) = filled(item, key)
            && r.switch(key, text) == Some(true)
        {
            r.set(rule, on);
        }
    }
    r.numbers(&item["karmacost"], &KARMA);
    if !item["bannedwaregrades"].is_null() {
        let banned = texts(&item["bannedwaregrades"], "grade");
        for (grade, rule) in GRADES {
            r.set(rule, (!banned.contains(&grade)).into());
        }
    }
    r.limbs_left_out(item);
    if !item["redlinerexclusion"].is_null() {
        let left_out = texts(&item["redlinerexclusion"], "limb");
        for (limb, _, seekers) in LIMBS {
            r.set(seekers, (!left_out.contains(&limb)).into());
        }
    }
    r.free_points(item);
    r.servants(item);
    r.load(item);
    r.drones(item);
    r.essence(item);
    let key = "chargenkarmatonuyenexpression";
    if let Some(text) = filled(item, key)
        && let Some(value) = r.within(key, text, "{Karma} * ", " + {PriorityNuyen}")
    {
        r.set(Rule::NuyenPerKarma, value);
    }
    let key = "metatypecostskarmamultiplier";
    if let Some(text) = filled(item, key)
        && let Some(times) = r.number(key, text)
    {
        r.set(Rule::MetatypePrice, times.saturating_mul(100));
    }
    r.illegal(item);
    r.deadlier(item);
    r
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

/// Settings that change no rule here, whatever they say.
const HARMLESS: [&str; 9] = [
    // Only how it is written.
    "weightformat",
    // The value beside it counts.
    "cyberlimbattributebonuscapoverride",
    "allowskilldicerolling",
    "karmacomplexformoption",
    "karmaimprovecomplexform",
    "karmacomplexformskillsoft",
    // Chummer itself doesn't use these.
    "allowcyberwareessdiscounts",
    "karmajoingroup",
    "karmaleavegroup",
];

/// How a setting that isn't applied is called on screen. None: it doesn't matter.
pub(crate) fn unused(field: &str) -> Option<String> {
    (!HARMLESS.contains(&field)).then(|| field.to_string())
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
            "contactpointsexpression": "{CHA} * 3", "nuyenperbpwftm": "1000",
            "specialkarmacostbasedonshownvalue": "True",
            "usetotalvalueforknowledge": "True",
            "minastralinitiativedice": "2", "restrictrecoil": "False",
            "morelethalgameplay": "True",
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
            (Rule::AstralDice, 2),
            (Rule::ContactsWithBonuses, 1),
            (Rule::KarmaToNuyen, 1000),
            (Rule::CyberadeptRecovers, 0),
            (Rule::RecoilGroups, 0),
            (Rule::MoreDamage, 2),
        ]
        .into();
        assert_eq!(read(&item, "Mine").unwrap(), expected);
    }

    #[test]
    fn free_points_can_go_by_augmented_attributes() {
        let new = json!({"knowledgepointsexpression": "({INT} + {LOG}) * 4"});
        let old = json!({"usetotalvalueforknowledge": "True",
            "freekarmaknowledgemultiplierenabled": "True", "freekarmaknowledgemultiplier": "4"});
        for item in [new, old] {
            let read = read(&item, "Mine").unwrap();
            let expected = [(Rule::KnowledgeWithBonuses, 1), (Rule::FreeKnowledge, 4)];
            assert_eq!(read, expected.into());
        }
    }

    #[test]
    fn servants_go_by_an_attribute() {
        let all =
            json!({"boundspiritexpression": "{CHA} * 2", "compiledspriteexpression": "{LOG}"});
        let expected = [(Rule::BoundSpirits, 2), (Rule::SpritesByLogic, 1)];
        assert_eq!(read(&all, "Mine").unwrap(), expected.into());
        assert!(read(&json!({"boundspiritexpression": "{WIL}"}), "Mine").is_err());
    }

    #[test]
    fn loads_and_drones_have_their_own_fields() {
        let all = json!({
            "carrylimitexpression": "{STR} * 12", "liftlimitexpression": "{STR} * 15",
            "encumbranceintervalexpression": "10",
            "doencumbrancepenaltyphysicallimit": "False", "encumbrancepenaltyphysicallimit": "3",
            "doencumbrancepenaltyagility": "True", "encumbrancepenaltyagility": "2",
            "doencumbrancepenaltyreaction": "False", "encumbrancepenaltyreaction": "4",
            "dronemods": "False", "dronearmormultiplierenabled": "True",
            "dronearmorflatnumber": "1.5"
        });
        let expected = [
            (Rule::CarryPerStrength, 12),
            (Rule::LoadStep, 10),
            (Rule::LoadLimit, 0),
            (Rule::LoadAgility, 2),
            (Rule::DroneArmor, 150),
        ];
        assert_eq!(read(&all, "Mine").unwrap(), expected.into());
        let of = |on: &str| read(&json!({ "dronemods": on }), "Mine").unwrap();
        assert_eq!(of("True"), [(Rule::DroneArmor, 0)].into());
        assert!(of("False").is_empty());
        assert!(read(&json!({"carrylimitexpression": "{BOD} * 2"}), "Mine").is_err());
    }

    #[test]
    fn essence_goes_by_its_format() {
        let of = |item: Value| read(&item, "Mine").unwrap();
        assert!(of(json!({"essenceformat": "#,0.00"})).is_empty());
        let finer = json!({"essenceformat": "#,0.00##"});
        assert_eq!(of(finer), [(Rule::EssenceDecimals, 4)].into());
        let exact = json!({"essenceformat": "#,0.00", "donotroundessenceinternally": "True"});
        assert_eq!(of(exact), [(Rule::EssenceDecimals, 6)].into());
        let plain = json!({"essencemodifierpostexpression": "{Modifier}"});
        assert!(of(plain).is_empty());
        let own = json!({"essencemodifierpostexpression": "{Modifier} + 1"});
        assert_eq!(read_what_can_be(&own).problems.len(), 1);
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
