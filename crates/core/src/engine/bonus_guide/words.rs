//! What an effect does, as a sentence.

use super::super::effects::{Effect, EffectKind as K, skills};
use super::{PICKED, PICKED_CODE};
use crate::model::{
    edition::Edition,
    said::{Arg, IntoArg, Joint, Said, k, list, name, skill_name, word},
};
use crate::say;

const ATTRIBUTES: [(&str, &str); 14] = [
    ("BOD", k("Body")),
    ("AGI", k("Agility")),
    ("REA", k("Reaction")),
    ("STR", k("Strength")),
    ("CHA", k("Charisma")),
    ("INT", k("Intuition")),
    ("LOG", k("Logic")),
    ("WIL", k("Willpower")),
    ("EDG", k("Edge")),
    ("MAG", k("Magic")),
    ("RES", k("Resonance")),
    ("DEP", k("Depth")),
    ("ESS", k("Essence")),
    ("INI", k("Initiative")),
];
const SKILL_CATEGORY: &str = "skills/categories";
const SPELL_CATEGORY: &str = "spells/categories";

/// "BOD" is Body. Anything else stays as it is.
pub fn attribute(code: &str) -> &str {
    match ATTRIBUTES.iter().find(|a| a.0.eq_ignore_ascii_case(code)) {
        Some(found) => found.1,
        None if code == PICKED_CODE => k("The attribute picked"),
        None => code,
    }
}

fn number(value: f64) -> Arg {
    ((value * 100.0).round() / 100.0).into_arg()
}

fn signed(value: f64) -> Arg {
    match value < 0.0 {
        true => number(value),
        false => say!("+{n}", n = number(value)).into_arg(),
    }
}

/// "+2 dice"
fn dice(value: f64) -> Said {
    match value.abs() == 1.0 {
        true => say!("{n} die", n = signed(value)),
        false => say!("{n} dice", n = signed(value)),
    }
}

fn and(mut parts: Vec<Arg>) -> Arg {
    let last = parts.pop();
    match parts.is_empty() {
        true => list(last, Joint::And),
        false => list(
            [Some(list(parts, Joint::Comma)), last]
                .into_iter()
                .flatten(),
            Joint::And,
        ),
    }
}

/// The name of something, or that it will be picked.
fn called(kind: &str, n: &str) -> Arg {
    match n == PICKED {
        true => word(k("what is picked")),
        false => name(kind, n),
    }
}

/// `all` when nothing is named.
fn named(kind: &str, n: &str, all: &'static str) -> Arg {
    match n {
        "" => word(all),
        n => called(kind, n),
    }
}

fn percent(value: f64, what: Said) -> Said {
    say!("{what}: {n}% of the usual", what, n = number(value))
}

fn limits(e: &Effect) -> impl Iterator<Item = Arg> {
    let min = (e.min != 0.0).then(|| say!("{n} to the lowest value", n = signed(e.min)));
    let max = (e.max != 0.0).then(|| say!("{n} to the highest value", n = signed(e.max)));
    let aug = (e.aug != 0.0).then(|| say!("{n} to the augmented maximum", n = signed(e.aug)));
    [min, max, aug].into_iter().flatten().map(Said::into_arg)
}

/// The effect in words, without a full stop.
pub fn sentence(e: &Effect, edition: Edition) -> Said {
    let sr4 = edition == Edition::SR4;
    let n = e.name.as_str();
    let v = e.value;
    let plus = || signed(v);
    let it = |kind: &str| called(kind, n);
    let out = match e.kind {
        K::Attribute => {
            let mut parts = vec![];
            if v != 0.0 {
                parts.push(match e.to_base {
                    true => say!("{n} to its natural value", n = plus()).into_arg(),
                    false => plus(),
                });
            }
            parts.extend(limits(e));
            if parts.is_empty() {
                parts.push(word(k("what it is for")));
            }
            say!(
                "{what}: {parts}",
                what = word(attribute(n)),
                parts = and(parts)
            )
        }
        K::ReplaceAttributeLimits => say!(
            "{what}: between {least} and {most}, {augmented} with bonuses",
            what = word(attribute(n)),
            least = number(e.min),
            most = number(e.max),
            augmented = number(e.aug)
        ),
        K::EnableAttribute => say!("Has {what}", what = word(attribute(n))),
        K::Skill | K::SkillGroup | K::SkillCategory | K::SkillAttribute => skill(e),
        K::PhysicalSkills => say!("Physical skills: {dice}", dice = dice(v)),
        K::SkillDisabled => say!("{name} can't be used", name = it("skills/skills")),
        K::SkillGroupDisabled => say!(
            "Skills of the group {name} can't be used",
            name = it("skills/skillgroups")
        ),
        K::NoDefaulting => say!(
            "{name} skills can't be tried untrained",
            name = it(SKILL_CATEGORY)
        ),
        K::AllowDefaulting => say!(
            "{name} can be tried untrained",
            name = named("skills/skills", n, k("Every skill"))
        ),
        K::Skillwire => say!("Runs skill software up to rating {n}", n = number(v)),
        K::SkillsoftAccess => say!("Reads skill software up to rating {n}", n = number(v)),
        K::Activesoft => say!(
            "{name} at rating {n} from software",
            name = it("skills/skills"),
            n = number(v)
        ),
        K::Hardwire | K::KnowledgeHardwire => {
            say!(
                "{name} is at least {n}",
                name = it("skills/skills"),
                n = number(v)
            )
        }
        K::Knowsoft => say!(
            "Knows {name} at rating {n} from software",
            name = it("skills/skills"),
            n = number(v)
        ),
        K::Test => say!("{what}: {dice}", what = word(n), dice = dice(v)),
        K::Immunity => say!("{what}: always succeeds", what = word(n)),
        K::Armor if sr4 => say!(
            "Armor: {ballistic} ballistic, {impact} impact",
            ballistic = plus(),
            impact = signed(e.aug)
        ),
        K::Armor => say!("Armor: {n}", n = plus()),
        K::DamageResistance => say!("Resisting damage: {dice}", dice = dice(v)),
        K::ArmorEncumbrance => say!("Penalty for heavy armor: {n}", n = plus()),
        K::Dodge => say!("Defending against attacks: {dice}", dice = dice(v)),
        K::Reach if n.is_empty() => say!("Reach: {n}", n = plus()),
        K::Reach => say!("Reach of {name}: {n}", name = it(""), n = plus()),
        K::UnarmedDamage => say!("Unarmed damage: {n}", n = plus()),
        K::UnarmedPhysical => say!("Unarmed attacks do Physical damage"),
        K::UnarmedPenetration => say!("AP of unarmed attacks: {n}", n = plus()),
        K::UnarmedReach => say!("Reach of unarmed attacks: {n}", n = plus()),
        K::WeaponDamage => say!(
            "Damage of {name}: {n}",
            name = it("weapons/categories"),
            n = plus()
        ),
        K::WeaponDice => say!(
            "Attacks with {name}: {dice}",
            name = it("weapons/categories"),
            dice = dice(v)
        ),
        K::OwnWeaponDice => say!(
            "Attacks with {name}: {dice}",
            name = it("weapons/weapons"),
            dice = dice(v)
        ),
        K::WeaponAccuracy => match n.strip_prefix("[contains]") {
            Some(part) => say!(
                "Accuracy of weapons with \"{part}\" in the name: {n}",
                part,
                n = plus()
            ),
            None => say!(
                "Accuracy of {name}: {n}",
                name = it("weapons/weapons"),
                n = plus()
            ),
        },
        K::SkillAccuracy => say!(
            "Accuracy of weapons used with {name}: {n}",
            name = it("skills/skills"),
            n = plus()
        ),
        K::Smartlink => say!("Attacks with a smartgun: {dice}", dice = dice(v)),
        K::ThrowStrength => say!("Strength for the damage of thrown weapons: {n}", n = plus()),
        K::ThrowRange => say!("Strength for how far weapons are thrown: {n}", n = plus()),
        K::Concealability => say!("Concealability of what is worn: {n}", n = plus()),
        K::SpecialArmor => say!("Armor against {what}: {n}", what = word(n), n = plus()),
        K::SoftWeave => say!("This armor weighs less for the strong"),
        K::Initiative => say!("Initiative: {n}", n = plus()),
        K::InitiativeDice if sr4 => {
            say!(
                "Initiative passes: {n}; only the best source counts",
                n = plus()
            )
        }
        K::InitiativeDice => {
            say!(
                "Initiative: {dice}; only the best source counts",
                dice = dice(v)
            )
        }
        K::InitiativeDiceExtra if sr4 => {
            say!("Initiative passes: {n}, on top of others", n = plus())
        }
        K::InitiativeDiceExtra => say!("Initiative: {dice}, on top of others", dice = dice(v)),
        K::PhysicalMonitor => say!("Boxes of Physical damage: {n}", n = plus()),
        K::StunMonitor => say!("Boxes of Stun damage: {n}", n = plus()),
        K::MonitorOverflow => say!("Boxes beyond the Physical monitor: {n}", n = plus()),
        K::WoundThreshold => say!("Boxes for each die lost to damage: {n}", n = plus()),
        K::WoundOffset => say!("The first {n} boxes of damage take no dice", n = number(v)),
        K::WoundShared => say!(
            "{n} boxes of damage take no dice, both kinds together",
            n = number(v)
        ),
        K::PhysicalLimit => say!("Physical limit: {n}", n = plus()),
        K::MentalLimit => say!("Mental limit: {n}", n = plus()),
        K::SocialLimit => say!("Social limit: {n}", n = plus()),
        K::Essence if n.is_empty() => say!("Essence: {n}", n = signed(v / 100.0)),
        K::Essence => say!("Essence: {n}, for Magic only", n = signed(v / 100.0)),
        K::EssenceMaximum => say!("Highest Essence: {n}", n = signed(v / 100.0)),
        K::WareEssence | K::WareEssenceTotal => {
            percent(v, say!("Essence that {ware} costs", ware = ware(n)))
        }
        K::FreeBioware => say!(
            "Essence of bioware that costs nothing: {n}",
            n = number(v / 100.0)
        ),
        K::CyborgEssence => say!("Next to no Essence is left"),
        K::SpecialBurn => percent(v, say!("Magic or Resonance lost with Essence")),
        K::RestrictedGear => match v == 0.0 {
            true => say!(
                "{n} things can be harder to get than allowed",
                n = number(e.aug)
            ),
            false => say!(
                "{n} things can be harder to get, up to availability {most}",
                n = number(e.aug),
                most = number(v)
            ),
        },
        K::Availability => say!("Availability of everything: {n}", n = plus()),
        K::GradeDisabled => match n.split_once('/') {
            Some((what, "")) => say!("Can't have {what}", what = ware(what)),
            Some((what, grade)) => say!(
                "Can't have {what} of the grade {grade}",
                what = ware(what),
                grade = name(&format!("{what}/grades"), grade)
            ),
            None => say!("Can't have {what}", what = ware(n)),
        },
        K::BlackMarket => say!(
            "10% off {what} on the black market",
            what = named("", n, k("everything"))
        ),
        K::DealerConnection => say!("10% off {what}", what = named("", n, k("vehicles"))),
        K::ContactDiscount => say!("10% off {what} from a contact", what = word(n)),
        K::LookUp => say!("To look up: {what}", what = n),
        K::ExtraLimbs => say!("Limbs ({which}): {n}", which = limb(n), n = plus()),
        K::Overclocker => say!("One attribute of a cyberdeck can be raised"),
        K::DrugAttributes => say!(
            "Attributes that {what} raise: another {n}",
            what = drugs(n),
            n = plus()
        ),
        K::Notoriety => say!("Notoriety: {n}", n = plus()),
        K::PublicAwareness => say!("Public awareness: {n}", n = plus()),
        K::AstralReputation => say!("Astral reputation: {n}", n = plus()),
        K::WildReputation => say!("Reputation with wild spirits: {n}", n = plus()),
        K::StreetCred => say!("Street cred: {n}", n = plus()),
        K::StreetCredKarma => say!("Karma for a point of street cred: {n}", n = plus()),
        K::Erased => say!("Hardly anyone can find out about the character"),
        K::ContactPoints => say!("Price of each contact: {n}", n = plus()),
        K::ContactMinimum => say!("Lowest price of a contact: {n}", n = plus()),
        K::Composure => say!("Composure: {dice}", dice = dice(v)),
        K::JudgeIntentions => say!("Judge intentions: {dice}", dice = dice(v)),
        K::Memory => say!("Memory: {dice}", dice = dice(v)),
        K::LifestyleCost if n.is_empty() => say!("Price of a lifestyle: {n}%", n = plus()),
        K::LifestyleCost => say!(
            "Price of the lifestyle {name}: {n}%",
            name = it("lifestyles/lifestyles"),
            n = plus()
        ),
        K::BasicLifestyleCost => say!("Price of a standard lifestyle: {n}%", n = plus()),
        K::GenetechCost => percent(v, say!("Price of genetic work")),
        K::TransgenicsCost => percent(v, say!("Price of transgenics")),
        K::Nuyen => say!("Nuyen for a new character: {n}", n = plus()),
        K::NuyenMaximum if sr4 => say!("Up to {n} points can become nuyen", n = number(v)),
        K::NuyenMaximum => say!("Karma that can become nuyen: {n}", n = plus()),
        K::Income if n == "job" => say!("{n} nuyen every month from work", n = number(v)),
        K::Income => say!("{n} nuyen every month", n = number(v)),
        K::Wages => say!("Work pays {n} times as much", n = number(v)),
        K::TrustFund => say!(
            "A trust fund of level {n} pays for a lifestyle",
            n = number(v)
        ),
        K::EnableFeature => say!("Has: {what}", what = word(n)),
        K::LimbSynergy => say!(
            "{what} grows with every full cyberlimb",
            what = word(attribute(n))
        ),
        K::Choice if n == PICKED => say!("The player says what it is for"),
        K::Choice => say!("For {what}", what = it("")),
        K::ActiveKarma => levels(e, say!("Karma to raise a skill: {n}", n = plus())),
        K::KnowledgeKarma => levels(e, say!("Karma to raise a knowledge skill: {n}", n = plus())),
        K::KnowledgeKarmaMinimum => say!(
            "Lowest price of a knowledge skill in karma: {n}",
            n = number(v)
        ),
        K::CategoryKarma => {
            let name = it(SKILL_CATEGORY);
            levels(
                e,
                say!("Karma to raise {name} skills: {n}", name, n = plus()),
            )
        }
        K::CategoryKarmaPercent => percent(
            v,
            say!("Karma for {name} skills", name = it(SKILL_CATEGORY)),
        ),
        K::CategoryPointPercent => percent(
            v,
            say!("Points for {name} skills", name = it(SKILL_CATEGORY)),
        ),
        K::SpecializationKarmaPercent => {
            let name = it(SKILL_CATEGORY);
            percent(v, say!("Karma for specializations of {name} skills", name))
        }
        K::GroupKarmaPercent => {
            let name = it(SKILL_CATEGORY);
            percent(v, say!("Karma for groups with {name} skills", name))
        }
        K::AttributeKarma => say!(
            "Karma to raise {what}: {n}",
            what = word(attribute(n)),
            n = plus()
        ),
        K::KnowledgePoints => say!("Free knowledge points: {n}", n = plus()),
        K::NativeLanguages => say!("Native languages: {n}", n = plus()),
        K::FreeFirstLevel => say!(
            "The first level of each {name} skill costs nothing",
            name = it(SKILL_CATEGORY)
        ),
        K::NoGroups => say!(
            "Groups with {name} skills can't be bought",
            name = it(SKILL_CATEGORY)
        ),
        K::NoSpecializations => {
            say!(
                "Specializations of {name} don't help",
                name = it("skills/skills")
            )
        }
        K::SwapAttribute => say!(
            "Skills used with {from} use {to} instead",
            from = word(attribute(n.split(" (").next().unwrap_or(n))),
            to = word(attribute(&e.detail))
        ),
        K::RollWith => {
            let attribute = word(attribute(&e.detail));
            let name = it("skills/skills");
            return match e.condition.as_str() {
                "" => say!("{name} can be used with {attribute}", name, attribute),
                only => say!(
                    "{name} ({only}) can be used with {attribute}",
                    name,
                    only,
                    attribute
                ),
            };
        }
        K::SpecializationOption => say!(
            "{name} can be specialized in {what}",
            name = it("skills/skills"),
            what = name("skills/specs", &e.detail)
        ),
        K::Expertise => say!(
            "{name}: expertise in {what}, +3 dice",
            name = named("skills/skills", n, k("A skill")),
            what = called("skills/specs", &e.detail)
        ),
        K::UnlockSkills => say!("Can learn the skills of: {what}", what = word(n)),
        K::MartialArt => say!(
            "Knows the martial art {name}",
            name = it("martialarts/martialarts")
        ),
        K::SpellCategory => say!(
            "{name} spells: {dice}",
            name = it(SPELL_CATEGORY),
            dice = dice(v)
        ),
        K::SpellDice => say!(
            "The spell {name}: {dice}",
            name = it("spells/spells"),
            dice = dice(v)
        ),
        K::DrainResistance => say!("Resisting drain: {dice}", dice = dice(v)),
        K::DrainValue => say!(
            "Drain of {name}: {n}",
            name = named("spells/spells", n, k("every spell")),
            n = plus()
        ),
        K::CategoryDrain => {
            say!(
                "Drain of {name} spells: {n}",
                name = it(SPELL_CATEGORY),
                n = plus()
            )
        }
        K::DescriptorDrain => {
            say!(
                "Drain of spells that are {what}: {n}",
                what = word(n),
                n = plus()
            )
        }
        K::CategoryDamage => {
            say!(
                "Damage of {name} spells: {n}",
                name = it(SPELL_CATEGORY),
                n = plus()
            )
        }
        K::DescriptorDamage => {
            say!(
                "Damage of spells that are {what}: {n}",
                what = word(n),
                n = plus()
            )
        }
        K::PowerPoints => say!("Power points: {n}", n = plus()),
        K::PowerFreeLevels if v == 0.0 => {
            say!(
                "The adept power {name} for free",
                name = it("powers/powers")
            )
        }
        K::PowerFreeLevels => say!(
            "The adept power {name}: {n} levels for free",
            name = it("powers/powers"),
            n = number(v)
        ),
        K::PowerFreePoints => say!(
            "{n} power points towards {name}",
            n = number(v),
            name = it("powers/powers")
        ),
        K::WayDiscount => say!("Adept powers of its way cost less"),
        K::FocusBonding => {
            let name = it("gear/gears");
            return match e.condition.as_str() {
                "" => say!("Karma to bond a {name}: {n}", name, n = plus()),
                only => say!(
                    "Karma to bond a {name} for {only}: {n}",
                    name,
                    only,
                    n = plus()
                ),
            };
        }
        K::SpellKarma => say!("Karma to learn {what}: {n}", what = learned(n), n = plus()),
        K::FreeSpells => {
            let what = word(attribute(n));
            return match e.condition.as_str() {
                "" => say!("As many free spells as {what}", what),
                limit if limit.contains("half") => {
                    say!("As many free spells as {what}, half of them", what)
                }
                _ => say!("As many free spells as {what}, touch spells only", what),
            };
        }
        K::SpiritType => say!("Can summon: {name}", name = it("traditions/spirits")),
        K::OnlySpiritType => say!(
            "Of spirits, can only summon: {name}",
            name = it("traditions/spirits")
        ),
        K::LivingPersona => say!("Living persona, {what}: {n}", what = word(n), n = plus()),
        K::MatrixInitiative => say!("Matrix initiative: {n}", n = plus()),
        K::MatrixInitiativeDice if sr4 => say!(
            "Matrix initiative passes: {n}; only the best source counts",
            n = plus()
        ),
        K::MatrixInitiativeDice => say!(
            "Matrix initiative: {dice}; only the best source counts",
            dice = dice(v)
        ),
        K::MatrixInitiativeDiceExtra if sr4 => {
            say!(
                "Matrix initiative passes: {n}, on top of others",
                n = plus()
            )
        }
        K::MatrixInitiativeDiceExtra => {
            say!(
                "Matrix initiative: {dice}, on top of others",
                dice = dice(v)
            )
        }
        K::FadingValue => say!(
            "Fading of {name}: {n}",
            name = named("complexforms/complexforms", n, k("every complex form")),
            n = plus()
        ),
        K::SpriteType => say!("Can compile: {name}", name = it("streams/spirits")),
        K::SpriteFettering => say!("Can fetter sprites"),
        K::ResonanceRecovery => say!("Submerging gives lost Resonance back"),
        K::Quickening => say!("Can quicken spells"),
        K::FreeSustain => say!(
            "{n} spells or forms sustained without a penalty",
            n = number(v)
        ),
        K::Movement => {
            let mut parts = vec![];
            if v != 0.0 {
                parts.push(say!("{n} m", n = plus()).into_arg());
            }
            if e.aug != 0.0 {
                parts.push(say!("{n}%", n = signed(e.aug)).into_arg());
            }
            say!("{what}: {parts}", what = way(e), parts = and(parts))
        }
        K::MovementRate => say!(
            "{what}: {parts}",
            what = way(e),
            parts = say!("{n} m", n = number(v))
        ),
        K::NoAugmentedMaximum => say!(
            "Nothing raises {what} above its natural maximum",
            what = word(attribute(n))
        ),
        K::EssenceHeals => say!("{what}: Essence is added", what = word(n)),
        K::RecorderEasesGroup => {
            say!("Skills in the group of a reflex recorder's skill can be tried untrained")
        }
        K::Ambidextrous => say!("Uses both hands alike"),
        K::OnlySpellCategory => say!("Can only learn {name} spells", name = it(SPELL_CATEGORY)),
        K::SpellCategoryAllowed => {
            say!("Can learn {name} in any case", name = it(SPELL_CATEGORY))
        }
        K::SpellRangeAllowed => {
            say!(
                "Can learn spells of the range {what} in any case",
                what = word(n)
            )
        }
        K::SpellDescriptorBlocked => say!("Can't learn: {what}", what = word(n)),
        K::OnlyMetamagic => say!(
            "Learns {name} at grade {n}",
            name = it("metamagic/metamagics"),
            n = number(v)
        ),
        K::FreeQuality => say!(
            "The quality {name} costs nothing",
            name = it("qualities/qualities")
        ),
        K::FreePositiveQualities => {
            say!("Points of positive qualities not counted: {n}", n = plus())
        }
        K::FreeNegativeQualities => {
            say!("Points of negative qualities not counted: {n}", n = plus())
        }
        K::MetagenicLimit => say!("Karma of mutations, each way: up to {n}", n = number(v)),
        K::SpecialModifications => say!("Special modifications of weapons: {n}", n = plus()),
        K::CritterPowerCategory => say!(
            "Of critter powers, only those of: {name}",
            name = it("critterpowers/categories")
        ),
        K::CritterPowerPoints => say!("Points for powers of a free spirit: {n}", n = plus()),
        K::AiProgram => say!(
            "An A.I. has the program {name} without learning it",
            name = it("programs/programs")
        ),
    };
    let out = when(out, &e.condition);
    let better = e
        .group
        .as_ref()
        .is_some_and(|g| g.starts_with("precedence"));
    let told = [K::InitiativeDice, K::MatrixInitiativeDice, K::Smartlink].contains(&e.kind);
    match better && !told {
        true => say!(
            "{effect}, in place of other bonuses to it if it is better",
            effect = out
        ),
        false => out,
    }
}

fn skill(e: &Effect) -> Said {
    let n = e.name.as_str();
    let what = match e.kind {
        K::Skill => called("skills/skills", n),
        K::SkillGroup => say!(
            "Skills of the group {name}",
            name = called("skills/skillgroups", n)
        )
        .into_arg(),
        K::SkillCategory => say!("{name} skills", name = called(SKILL_CATEGORY, n)).into_arg(),
        _ => say!("Skills used with {what}", what = word(attribute(n))).into_arg(),
    };
    let mut parts = vec![];
    if e.value != 0.0 || e.max == 0.0 {
        parts.push(match e.to_base {
            true => say!("{n} to the rating", n = signed(e.value)),
            false => dice(e.value),
        });
    }
    if e.max != 0.0 {
        parts.push(say!("{n} to the highest rating", n = signed(e.max)));
    }
    let parts = list(parts, Joint::And);
    match e.exclude.as_str() {
        "" => say!("{what}: {parts}", what, parts),
        not => say!(
            "{what}, but not {not}: {parts}",
            what,
            not = skill_name(not),
            parts
        ),
    }
}

fn ware(n: &str) -> Arg {
    match n {
        "cyberware" => word(k("cyberware")),
        "bioware" => word(k("bioware")),
        n => word(n),
    }
}

fn limb(n: &str) -> Arg {
    match n {
        "" => word(k("any")),
        "arm" => word(k("arm")),
        "leg" => word(k("leg")),
        n => n.into_arg(),
    }
}

fn drugs(n: &str) -> Arg {
    match n {
        "" | "Drugs" => word(k("drugs")),
        "Custom Drugs" => word(k("custom drugs")),
        n => n.to_lowercase().into_arg(),
    }
}

fn learned(n: &str) -> Arg {
    match n {
        "" => word(k("a spell")),
        "Spells" => word(k("spells")),
        "Rituals" => word(k("rituals")),
        "Preparations" => word(k("preparations")),
        n => n.to_lowercase().into_arg(),
    }
}

fn levels(e: &Effect, what: Said) -> Said {
    match (e.min, e.max) {
        (0.0, 0.0) => what,
        (min, 0.0) => say!("{what}, from level {n}", what, n = number(min)),
        (0.0, max) => say!("{what}, up to level {n}", what, n = number(max)),
        (min, max) => say!(
            "{what}, for levels {least} to {most}",
            what,
            least = number(min),
            most = number(max)
        ),
    }
}

fn way(e: &Effect) -> Said {
    let speed = word(match e.detail.as_str() {
        "walk" => k("walking"),
        "run" => k("running"),
        "sprint" => k("each hit of a sprint"),
        _ => k("walking and running"),
    });
    match e.name.as_str() {
        "Swim" => say!("Swimming, {speed}", speed),
        "Fly" => say!("Flying, {speed}", speed),
        _ => say!("On the ground, {speed}", speed),
    }
}

fn when(effect: Said, condition: &str) -> Said {
    let mut probe = Effect::new(K::Memory, "", 0.0);
    probe.condition = condition.to_string();
    match condition {
        "" => effect,
        _ if skills::counts(&probe, true) => say!("{effect}, only in play", effect),
        _ if skills::counts(&probe, false) => {
            say!("{effect}, only for a new character", effect)
        }
        // Keys of texts, such as "LimitCondition_Visible".
        key if key.starts_with("LimitCondition_") => {
            let words = spaced(key.trim_start_matches("LimitCondition_"));
            say!("{effect}, in some situations ({words})", effect, words)
        }
        text => say!("{effect}, only then: {text}", effect, text),
    }
}

/// "SpellResistance" → "spell resistance"
pub fn spaced(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_uppercase() && !out.is_empty() && !out.ends_with([' ', '-']) {
            out.push(' ');
        }
        match c {
            '_' => out.push(' '),
            c => out.extend(c.to_lowercase()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_read_like_sentences() {
        let e = |kind, name: &str, value| Effect::new(kind, name, value);
        let say = |e: &Effect| sentence(e, Edition::SR5);
        assert_eq!(say(&e(K::Attribute, "REA", 2.0)), "Reaction: +2");
        let mut higher = e(K::Attribute, "BOD", -1.0);
        higher.max = 1.0;
        assert_eq!(say(&higher), "Body: -1 and +1 to the highest value");
        let mut skill = e(K::Skill, "Pistols", 1.0);
        skill.condition = "in rain".to_string();
        assert_eq!(say(&skill), "Pistols: +1 die, only then: in rain");
        skill.condition = "/character/created".to_string();
        assert_eq!(say(&skill), "Pistols: +1 die, only in play");
        assert_eq!(say(&e(K::Essence, "", -50.0)), "Essence: -0.5");
        let mut armor = e(K::Armor, "", 2.0);
        armor.aug = 1.0;
        assert_eq!(
            sentence(&armor, Edition::SR4),
            "Armor: +2 ballistic, +1 impact"
        );
        assert_eq!(spaced("SkillsActive_Shooting"), "skills active shooting");
    }
}
