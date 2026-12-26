//! What a settings file of the SR4 Chummer changes in the rules.

use personafix_core::model::{edition::Edition, rule_table::Rule};
use serde_json::Value;

use super::{DEADLY, Reader, filled};

const PRICES: [(&str, Rule); 15] = [
    ("bpattribute", Rule::AttributePoints),
    ("bpattributemax", Rule::MaximumPoints),
    ("bpcontact", Rule::ContactPoints),
    ("bpmartialart", Rule::ArtPoints),
    ("bpmartialartmaneuver", Rule::ManeuverPoints),
    ("bpskillgroup", Rule::GroupPoints),
    ("bpactiveskill", Rule::SkillPoints),
    ("bpactiveskillspecialization", Rule::SpecializationPoints),
    ("bpknowledgeskill", Rule::KnowledgePoints),
    ("bpspell", Rule::SpellPoints),
    ("bpfocus", Rule::FocusPoints),
    ("bpspirit", Rule::SpiritPoints),
    ("bpcomplexform", Rule::FormPoints),
    ("bpcomplexformoption", Rule::FormOptionPoints),
    ("nuyenperbp", Rule::NuyenPerPoint),
];

const KARMA: [(&str, Rule); 42] = [
    ("karmaattribute", Rule::AttributeKarma),
    ("karmaquality", Rule::QualityKarma),
    ("karmaspecialization", Rule::SpecializationKarma),
    // One price for both kinds of skill.
    ("karmaspecialization", Rule::KnowledgeSpecializationKarma),
    ("karmanewknowledgeskill", Rule::NewKnowledgeKarma),
    ("karmanewactiveskill", Rule::NewSkillKarma),
    ("karmanewskillgroup", Rule::NewGroupKarma),
    ("karmaimproveknowledgeskill", Rule::KnowledgeKarma),
    ("karmaimproveactiveskill", Rule::SkillKarma),
    ("karmaimproveskillgroup", Rule::GroupKarma),
    ("karmaspell", Rule::SpellKarma),
    ("karmanewcomplexform", Rule::NewFormKarma),
    ("karmaimprovecomplexform", Rule::FormKarma),
    ("karmacomplexformskillsoft", Rule::SkillsoftFormKarma),
    ("karmacomplexformoption", Rule::FormOptionKarma),
    ("karmajoingroup", Rule::JoinGroupKarma),
    ("karmaleavegroup", Rule::LeaveGroupKarma),
    ("karmanuyenper", Rule::NuyenPerKarma),
    ("karmacontact", Rule::ContactKarma),
    ("karmacarryover", Rule::KarmaKept),
    ("karmaspirit", Rule::SpiritKarma),
    ("karmamaneuver", Rule::ManeuverKarma),
    ("karmainitiation", Rule::GradeStepKarma),
    ("karmametamagic", Rule::MetamagicKarma),
    ("karmaanchoringfocus", Rule::AnchoringFocus),
    ("karmabanishingfocus", Rule::BanishingFocus),
    ("karmabindingfocus", Rule::BindingFocus),
    ("karmacenteringfocus", Rule::CenteringFocus),
    ("karmacounterspellingfocus", Rule::CounterspellingFocus),
    ("karmadiviningfocus", Rule::DiviningFocus),
    ("karmadowsingfocus", Rule::DowsingFocus),
    ("karmainfusionfocus", Rule::InfusionFocus),
    ("karmamaskingfocus", Rule::MaskingFocus),
    ("karmapowerfocus", Rule::PowerFocus),
    ("karmashieldingfocus", Rule::ShieldingFocus),
    ("karmaspellcastingfocus", Rule::SpellcastingFocus),
    ("karmasummoningfocus", Rule::SummoningFocus),
    ("karmasustainingfocus", Rule::SustainingFocus),
    ("karmasymboliclinkfocus", Rule::SymbolicLinkFocus),
    ("karmaweaponfocus", Rule::WeaponFocus),
    ("limbcount", Rule::LimbCount),
    ("essencedecimals", Rule::EssenceDecimals),
];

/// Fields that say yes or no, and what a yes means.
const SWITCHES: [(&str, Rule, bool); 38] = [
    ("spiritforcebasedontotalmag", Rule::SpiritForceByTotal, true),
    ("allowcyberwareessdiscounts", Rule::EssenceDiscount, true),
    ("allowcustomtransgenics", Rule::CustomTransgenics, true),
    ("allowbiowaresuites", Rule::BiowareSuites, true),
    ("allowobsolescentupgrade", Rule::Modernize, true),
    ("automaticcopyprotection", Rule::CopyProtection, true),
    ("automaticregistration", Rule::Registration, true),
    ("ergonomicprogramlimit", Rule::ErgonomicPrograms, true),
    ("calculatecommlinkresponse", Rule::CrowdedCommlink, true),
    (
        "usecalculatedvehiclesensorratings",
        Rule::AverageSensor,
        true,
    ),
    ("enforceskillmaximummodifiedrating", Rule::BonusCap, true),
    ("capskillrating", Rule::PoolCap, true),
    (
        "skilldefaultingincludesmodifiers",
        Rule::UntrainedBonuses,
        true,
    ),
    ("extendanydetectionspell", Rule::ExtendAnyDetection, true),
    ("technomancerallowautosoft", Rule::AutosoftForms, true),
    ("alternatematrixattribute", Rule::FormsWithAttribute, true),
    ("allowhigherstackedfoci", Rule::HigherStacks, true),
    ("restrictrecoil", Rule::RecoilGroups, true),
    // Their spelling.
    ("armordegredation", Rule::ArmorWears, true),
    ("maximumarmormodifications", Rule::ArmorRoom, true),
    ("armorsuitcapacity", Rule::SuitRoom, true),
    ("nosinglearmorencumbrance", Rule::SingleEncumbrance, false),
    ("ignorearmorencumbrance", Rule::Encumbrance, false),
    (
        "alternatearmorencumbrance",
        Rule::StrengthCarriesArmor,
        true,
    ),
    ("strengthaffectsrecoil", Rule::StrengthRecoil, true),
    ("esslossreducesmaximumonly", Rule::LossLowersMaximum, true),
    ("exceedpositivequalities", Rule::UnlimitedPositive, true),
    ("exceednegativequalities", Rule::UnlimitedNegative, true),
    (
        "exceednegativequalitieslimit",
        Rule::NothingBeyondLimit,
        true,
    ),
    ("breakskillgroupsincreatemode", Rule::SkillsAboveGroup, true),
    ("allowskillregrouping", Rule::Regroup, true),
    ("alternatecomplexformcost", Rule::FormsLikeSpells, true),
    (
        "specialkarmacostbasedonshownvalue",
        Rule::SpecialAfterLoss,
        true,
    ),
    // On, only the other attributes count for the half.
    ("specialattributekarmalimit", Rule::SpecialInHalf, false),
    ("enforcecapacity", Rule::EnforceCapacity, true),
    ("allowexceedattributebp", Rule::HalfOnAttributes, false),
    ("freekarmaknowledge", Rule::KnowledgeWithKarma, true),
    (
        "alternatemetatypeattributekarma",
        Rule::AttributesFromOne,
        true,
    ),
];

/// A switch, the number that counts while it is on, and what the number is multiplied by.
const SWITCHED: [(&str, &str, Rule, i32); 3] = [
    (
        "freekarmacontacts",
        "freekarmacontactsmultiplier",
        Rule::FreeContacts,
        1,
    ),
    (
        "freecontactsflat",
        "freecontactsflatnumber",
        Rule::FreeContactPoints,
        1,
    ),
    (
        "metatypecostskarma",
        "metatypecostskarmamultiplier",
        Rule::MetatypePrice,
        100,
    ),
];

/// Fields that change no number here: what is shown and printed, and what new characters start
/// with, which a character that has been made knows by itself.
const HARMLESS: [&str; 21] = [
    "name",
    "books",
    "defaultbuild",
    "bpcost",
    "karmacost",
    "confirmdelete",
    "confirmkarmaexpense",
    "createbackuponcareer",
    "printzeroratingskills",
    "printexpenses",
    "printleadershipalternates",
    "printarcanaalternates",
    "printnotes",
    "allowskilldicerolling",
    "alloweditpartofbaseweapon",
    "excludelimbslot",
    "unrestrictednuyen",
    "multiplyrestrictedcost",
    "multiplyforbiddencost",
    "restrictedcostmultiplier",
    "forbiddencostmultiplier",
];

/// The most that can be written down, so in effect no limit.
pub(crate) const NO_LIMIT: i32 = 100_000;

pub(crate) fn read(item: &Value) -> Reader {
    let mut r = Reader::new(Edition::SR4);
    for node in [item, &item["bpcost"], &item["karmacost"]] {
        r.numbers(node, &PRICES);
        r.numbers(node, &KARMA);
    }
    r.switches(item, &SWITCHES);
    for (switch, number, rule, times) in SWITCHED {
        if let Some(text) = filled(item, switch)
            && r.switch(switch, text) == Some(true)
            && let Some(text) = filled(item, number)
            && let Some(value) = r.number(number, text)
        {
            r.set(rule, value.saturating_mul(times));
        }
    }
    if let Some(text) = filled(item, "unrestrictednuyen")
        && r.switch("unrestrictednuyen", text) == Some(true)
    {
        r.set(Rule::MostForNuyen, NO_LIMIT);
    }
    r.limbs_left_out(item);
    r.illegal(item);
    r.deadlier(item);
    r
}

/// Whether [`read`] deals with a field, or need not.
pub(crate) fn known(field: &str) -> bool {
    HARMLESS.contains(&field)
        || field == DEADLY
        || PRICES.iter().any(|(name, _)| *name == field)
        || KARMA.iter().any(|(name, _)| *name == field)
        || SWITCHES.iter().any(|(name, ..)| *name == field)
        || SWITCHED.iter().any(|(a, b, ..)| [*a, *b].contains(&field))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_differs_from_the_rulebook_is_kept() {
        let read = read(&json!({
            "nuyenperbp": "2500", "strengthaffectsrecoil": "True",
            "nosinglearmorencumbrance": "True", "enforcecapacity": "True",
            "freekarmacontacts": "False", "freekarmacontactsmultiplier": "7",
            "freecontactsflat": "True", "freecontactsflatnumber": "12",
            "metatypecostskarma": "True", "metatypecostskarmamultiplier": "2",
            "specialattributekarmalimit": "True", "alternatecomplexformcost": "True",
            "unrestrictednuyen": "True", "limbcount": "many",
            "bpcost": {"bpspell": "5", "bpattribute": "10"},
            "karmacost": {"karmaspecialization": "3", "karmajoingroup": "7"}
        }));
        let expected = [
            (Rule::NuyenPerPoint, 2500),
            (Rule::StrengthRecoil, 1),
            (Rule::SingleEncumbrance, 0),
            (Rule::FreeContactPoints, 12),
            (Rule::MetatypePrice, 200),
            (Rule::MostForNuyen, NO_LIMIT),
            (Rule::SpellPoints, 5),
            (Rule::SpecialInHalf, 0),
            (Rule::FormsLikeSpells, 1),
            (Rule::JoinGroupKarma, 7),
            (Rule::SpecializationKarma, 3),
            (Rule::KnowledgeSpecializationKarma, 3),
        ];
        assert_eq!(read.out, expected.into());
        assert_eq!(read.problems, ["limbcount is 'many'"]);
    }
}
