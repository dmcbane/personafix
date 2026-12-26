//! What an effect does, as a sentence.

use super::super::effects::{Effect, EffectKind as K, skills};
use crate::model::edition::Edition;

const ATTRIBUTES: [(&str, &str); 14] = [
    ("BOD", "Body"),
    ("AGI", "Agility"),
    ("REA", "Reaction"),
    ("STR", "Strength"),
    ("CHA", "Charisma"),
    ("INT", "Intuition"),
    ("LOG", "Logic"),
    ("WIL", "Willpower"),
    ("EDG", "Edge"),
    ("MAG", "Magic"),
    ("RES", "Resonance"),
    ("DEP", "Depth"),
    ("ESS", "Essence"),
    ("INI", "Initiative"),
];

/// "BOD" is Body. Anything else stays as it is.
pub fn attribute(code: &str) -> &str {
    let found = ATTRIBUTES.iter().find(|a| a.0.eq_ignore_ascii_case(code));
    found.map_or(code, |a| a.1)
}

fn number(value: f64) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    format!("{rounded}")
}

fn signed(value: f64) -> String {
    match value < 0.0 {
        true => number(value),
        false => format!("+{}", number(value)),
    }
}

/// "+2 dice"
fn dice(value: f64) -> String {
    let word = if value.abs() == 1.0 { "die" } else { "dice" };
    format!("{} {word}", signed(value))
}

fn and(parts: Vec<String>) -> String {
    match parts.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// "of Combat", or `all` when nothing is named.
fn named(name: &str, all: &str) -> String {
    match name {
        "" => all.to_string(),
        name => name.to_string(),
    }
}

fn percent(value: f64, what: &str) -> String {
    format!("{what}: {}% of the usual", number(value))
}

fn limits(e: &Effect) -> Vec<String> {
    let all = [
        (e.min, "the lowest value"),
        (e.max, "the highest value"),
        (e.aug, "the augmented maximum"),
    ];
    let changed = all.into_iter().filter(|(v, _)| *v != 0.0);
    changed
        .map(|(v, what)| format!("{} to {what}", signed(v)))
        .collect()
}

/// The effect in words, without a full stop.
pub fn sentence(e: &Effect, edition: Edition) -> String {
    let n = e.name.as_str();
    let v = e.value;
    let plus = signed(v);
    let mut out = match e.kind {
        K::Attribute => {
            let mut parts = vec![];
            if v != 0.0 {
                parts.push(match e.to_base {
                    true => format!("{plus} to its natural value"),
                    false => plus.clone(),
                });
            }
            parts.extend(limits(e));
            if parts.is_empty() {
                parts.push("what it is for".to_string());
            }
            format!("{}: {}", attribute(n), and(parts))
        }
        K::ReplaceAttributeLimits => format!(
            "{}: between {} and {}, {} with bonuses",
            attribute(n),
            number(e.min),
            number(e.max),
            number(e.aug)
        ),
        K::EnableAttribute => format!("Has {}", attribute(n)),
        K::Skill | K::SkillGroup | K::SkillCategory | K::SkillAttribute => {
            let what = match e.kind {
                K::Skill => n.to_string(),
                K::SkillGroup => format!("Skills of the group {n}"),
                K::SkillCategory => format!("{n} skills"),
                _ => format!("Skills used with {}", attribute(n)),
            };
            let mut parts = vec![];
            if v != 0.0 || e.max == 0.0 {
                parts.push(match e.to_base {
                    true => format!("{plus} to the rating"),
                    false => dice(v),
                });
            }
            if e.max != 0.0 {
                parts.push(format!("{} to the highest rating", signed(e.max)));
            }
            let but = match e.exclude.as_str() {
                "" => String::new(),
                not => format!(", but not {not}"),
            };
            format!("{what}{but}: {}", and(parts))
        }
        K::PhysicalSkills => format!("Physical skills: {}", dice(v)),
        K::SkillDisabled => format!("{n} can't be used"),
        K::SkillGroupDisabled => format!("Skills of the group {n} can't be used"),
        K::NoDefaulting => format!("{n} skills can't be tried untrained"),
        K::AllowDefaulting => format!("{} can be tried untrained", named(n, "Every skill")),
        K::Skillwire => format!("Runs skill software up to rating {}", number(v)),
        K::SkillsoftAccess => format!("Reads skill software up to rating {}", number(v)),
        K::Activesoft => format!("{n} at rating {} from software", number(v)),
        K::Hardwire | K::KnowledgeHardwire => format!("{n} is at least {}", number(v)),
        K::Knowsoft => format!("Knows {n} at rating {} from software", number(v)),
        K::Test => format!("{n}: {}", dice(v)),
        K::Immunity => format!("{n}: always succeeds"),
        K::Armor if edition == Edition::SR4 => {
            format!("Armor: {plus} ballistic, {} impact", signed(e.aug))
        }
        K::Armor => format!("Armor: {plus}"),
        K::DamageResistance => format!("Resisting damage: {}", dice(v)),
        K::ArmorEncumbrance => format!("Penalty for heavy armor: {plus}"),
        K::Dodge => format!("Defending against attacks: {}", dice(v)),
        K::Reach => format!("Reach{}: {plus}", with(n)),
        K::UnarmedDamage => format!("Unarmed damage: {plus}"),
        K::UnarmedPhysical => "Unarmed attacks do Physical damage".to_string(),
        K::UnarmedPenetration => format!("AP of unarmed attacks: {plus}"),
        K::UnarmedReach => format!("Reach of unarmed attacks: {plus}"),
        K::WeaponDamage => format!("Damage of {n}: {plus}"),
        K::WeaponDice | K::OwnWeaponDice => format!("Attacks with {n}: {}", dice(v)),
        K::WeaponAccuracy => match n.strip_prefix("[contains]") {
            Some(part) => format!("Accuracy of weapons with \"{part}\" in the name: {plus}"),
            None => format!("Accuracy of {n}: {plus}"),
        },
        K::SkillAccuracy => format!("Accuracy of weapons used with {n}: {plus}"),
        K::Smartlink => format!("Attacks with a smartgun: {}", dice(v)),
        K::ThrowStrength => format!("Strength for the damage of thrown weapons: {plus}"),
        K::ThrowRange => format!("Strength for how far weapons are thrown: {plus}"),
        K::Concealability => format!("Concealability of what is worn: {plus}"),
        K::SpecialArmor => format!("Armor against {n}: {plus}"),
        K::SoftWeave => "This armor weighs less for the strong".to_string(),
        K::Initiative => format!("Initiative: {plus}"),
        K::InitiativeDice if edition == Edition::SR4 => {
            format!("Initiative passes: {plus}; only the best source counts")
        }
        K::InitiativeDice => format!("Initiative: {}; only the best source counts", dice(v)),
        K::InitiativeDiceExtra if edition == Edition::SR4 => {
            format!("Initiative passes: {plus}, on top of others")
        }
        K::InitiativeDiceExtra => format!("Initiative: {}, on top of others", dice(v)),
        K::PhysicalMonitor => format!("Boxes of Physical damage: {plus}"),
        K::StunMonitor => format!("Boxes of Stun damage: {plus}"),
        K::MonitorOverflow => format!("Boxes beyond the Physical monitor: {plus}"),
        K::WoundThreshold => format!("Boxes for each die lost to damage: {plus}"),
        K::WoundOffset => format!("The first {} boxes of damage take no dice", number(v)),
        K::PhysicalLimit => format!("Physical limit: {plus}"),
        K::MentalLimit => format!("Mental limit: {plus}"),
        K::SocialLimit => format!("Social limit: {plus}"),
        K::Essence => {
            let whom = if n.is_empty() { "" } else { ", for Magic only" };
            format!("Essence: {}{whom}", signed(v / 100.0))
        }
        K::EssenceMaximum => format!("Highest Essence: {}", signed(v / 100.0)),
        K::WareEssence | K::WareEssenceTotal => percent(v, &format!("Essence that {n} costs")),
        K::FreeBioware => format!(
            "Essence of bioware that costs nothing: {}",
            number(v / 100.0)
        ),
        K::CyborgEssence => "Next to no Essence is left".to_string(),
        K::SpecialBurn => percent(v, "Magic or Resonance lost with Essence"),
        K::RestrictedGear => match v == 0.0 {
            true => format!("{} things can be harder to get than allowed", number(e.aug)),
            false => format!(
                "{} things can be harder to get, up to availability {}",
                number(e.aug),
                number(v)
            ),
        },
        K::Availability => format!("Availability of everything: {plus}"),
        K::GradeDisabled => match n.split_once('/') {
            Some((ware, "")) => format!("Can't have {ware}"),
            Some((ware, grade)) => format!("Can't have {ware} of the grade {grade}"),
            None => format!("Can't have {n}"),
        },
        K::BlackMarket => format!("10% off {} on the black market", named(n, "everything")),
        K::DealerConnection => format!("10% off {}", named(n, "vehicles")),
        K::ExtraLimbs => format!("Limbs ({}): {plus}", named(n, "any")),
        K::Overclocker => "One attribute of a cyberdeck can be raised".to_string(),
        K::DrugAttributes => format!(
            "Attributes that {} raise: another {plus}",
            named(n, "drugs").to_lowercase()
        ),
        K::Notoriety => format!("Notoriety: {plus}"),
        K::PublicAwareness => format!("Public awareness: {plus}"),
        K::AstralReputation => format!("Astral reputation: {plus}"),
        K::WildReputation => format!("Reputation with wild spirits: {plus}"),
        K::StreetCred => format!("Street cred: {plus}"),
        K::StreetCredKarma => format!("Karma for a point of street cred: {plus}"),
        K::Erased => "Hardly anyone can find out about the character".to_string(),
        K::ContactPoints => format!("Price of each contact: {plus}"),
        K::ContactMinimum => format!("Lowest price of a contact: {plus}"),
        K::Composure => format!("Composure: {}", dice(v)),
        K::JudgeIntentions => format!("Judge intentions: {}", dice(v)),
        K::Memory => format!("Memory: {}", dice(v)),
        K::LifestyleCost => match n {
            "" => format!("Price of a lifestyle: {plus}%"),
            only => format!("Price of the lifestyle {only}: {plus}%"),
        },
        K::BasicLifestyleCost => format!("Price of a standard lifestyle: {plus}%"),
        K::GenetechCost => percent(v, "Price of genetic work"),
        K::TransgenicsCost => percent(v, "Price of transgenics"),
        K::Nuyen => format!("Nuyen for a new character: {plus}"),
        K::NuyenMaximum if edition == Edition::SR4 => {
            format!("Up to {} points can become nuyen", number(v))
        }
        K::NuyenMaximum => format!("Karma that can become nuyen: {plus}"),
        K::TrustFund => format!("A trust fund of level {} pays for a lifestyle", number(v)),
        K::EnableFeature => format!("Has: {n}"),
        K::LimbSynergy => format!("{} grows with every full cyberlimb", attribute(n)),
        K::Choice if e.name == super::PICKED => "The player says what it is for".to_string(),
        K::Choice => format!("For {n}"),
        K::ActiveKarma => format!("Karma to raise a skill: {plus}{}", levels(e)),
        K::KnowledgeKarma => format!("Karma to raise a knowledge skill: {plus}{}", levels(e)),
        K::KnowledgeKarmaMinimum => {
            format!("Lowest price of a knowledge skill in karma: {}", number(v))
        }
        K::CategoryKarma => format!("Karma to raise {n} skills: {plus}{}", levels(e)),
        K::CategoryKarmaPercent => percent(v, &format!("Karma for {n} skills")),
        K::CategoryPointPercent => percent(v, &format!("Points for {n} skills")),
        K::SpecializationKarmaPercent => {
            percent(v, &format!("Karma for specializations of {n} skills"))
        }
        K::GroupKarmaPercent => percent(v, &format!("Karma for groups with {n} skills")),
        K::AttributeKarma => format!("Karma to raise {}: {plus}", attribute(n)),
        K::KnowledgePoints => format!("Free knowledge points: {plus}"),
        K::NativeLanguages => format!("Native languages: {plus}"),
        K::FreeFirstLevel => format!("The first level of each {n} skill costs nothing"),
        K::NoGroups => format!("Groups with {n} skills can't be bought"),
        K::NoSpecializations => format!("Specializations of {n} don't help"),
        K::SwapAttribute => format!(
            "Skills used with {} use {} instead",
            attribute(n.split(" (").next().unwrap_or(n)),
            attribute(&e.detail)
        ),
        K::RollWith => {
            let which = match e.condition.as_str() {
                "" => n.to_string(),
                only => format!("{n} ({only})"),
            };
            return format!("{which} can be used with {}", attribute(&e.detail));
        }
        K::SpecializationOption => format!("{n} can be specialized in {}", e.detail),
        K::Expertise => format!(
            "{}: expertise in {}, +3 dice",
            named(n, "A skill"),
            e.detail
        ),
        K::UnlockSkills => format!("Can learn the skills of: {n}"),
        K::MartialArt => format!("Knows the martial art {n}"),
        K::SpellCategory => format!("{n} spells: {}", dice(v)),
        K::SpellDice => format!("The spell {n}: {}", dice(v)),
        K::DrainResistance => format!("Resisting drain: {}", dice(v)),
        K::DrainValue => format!("Drain of {}: {plus}", named(n, "every spell")),
        K::CategoryDrain => format!("Drain of {n} spells: {plus}"),
        K::DescriptorDrain => format!("Drain of spells that are {n}: {plus}"),
        K::CategoryDamage => format!("Damage of {n} spells: {plus}"),
        K::DescriptorDamage => format!("Damage of spells that are {n}: {plus}"),
        K::PowerPoints => format!("Power points: {plus}"),
        K::PowerFreeLevels if v == 0.0 => format!("The adept power {n} for free"),
        K::PowerFreeLevels => format!("The adept power {n}: {} levels for free", number(v)),
        K::PowerFreePoints => format!("{} power points towards {n}", number(v)),
        K::WayDiscount => "Adept powers of its way cost less".to_string(),
        K::FocusBonding => {
            let which = match e.condition.as_str() {
                "" => String::new(),
                only => format!(" for {only}"),
            };
            return format!("Karma to bond a {n}{which}: {plus}");
        }
        K::SpellKarma => format!(
            "Karma to learn {}: {plus}",
            named(n, "a spell").to_lowercase()
        ),
        K::FreeSpells => {
            let limit = match e.condition.as_str() {
                "" => "",
                limit if limit.contains("half") => ", half of them",
                _ => ", touch spells only",
            };
            return format!("As many free spells as {}{limit}", attribute(n));
        }
        K::SpiritType => format!("Can summon: {n}"),
        K::OnlySpiritType => format!("Of spirits, can only summon: {n}"),
        K::LivingPersona => format!("Living persona, {n}: {plus}"),
        K::MatrixInitiative => format!("Matrix initiative: {plus}"),
        K::MatrixInitiativeDice if edition == Edition::SR4 => {
            format!("Matrix initiative passes: {plus}; only the best source counts")
        }
        K::MatrixInitiativeDice => {
            format!(
                "Matrix initiative: {}; only the best source counts",
                dice(v)
            )
        }
        K::MatrixInitiativeDiceExtra if edition == Edition::SR4 => {
            format!("Matrix initiative passes: {plus}, on top of others")
        }
        K::MatrixInitiativeDiceExtra => {
            format!("Matrix initiative: {}, on top of others", dice(v))
        }
        K::FadingValue => format!("Fading of {}: {plus}", named(n, "every complex form")),
        K::SpriteType => format!("Can compile: {n}"),
        K::SpriteFettering => "Can fetter sprites".to_string(),
        K::ResonanceRecovery => "Submerging gives lost Resonance back".to_string(),
        K::FreeSustain => format!("{} spells or forms sustained without a penalty", number(v)),
        K::Movement => {
            let mut parts = vec![];
            if v != 0.0 {
                parts.push(format!("{plus} m"));
            }
            if e.aug != 0.0 {
                parts.push(format!("{}%", signed(e.aug)));
            }
            format!("{}: {}", way(e), and(parts))
        }
        K::MovementRate => format!("{}: {} m", way(e), number(v)),
        K::NoAugmentedMaximum => {
            format!("Nothing raises {} above its natural maximum", attribute(n))
        }
        K::EssenceHeals => format!("{n}: Essence is added"),
        K::RecorderEasesGroup => {
            "Skills in the group of a reflex recorder's skill can be tried untrained".to_string()
        }
        K::Ambidextrous => "Uses both hands alike".to_string(),
        K::OnlySpellCategory => format!("Can only learn {n} spells"),
        K::SpellCategoryAllowed => format!("Can learn {n} in any case"),
        K::SpellRangeAllowed => format!("Can learn spells of the range {n} in any case"),
        K::SpellDescriptorBlocked => format!("Can't learn: {n}"),
        K::OnlyMetamagic => format!("Learns {n} at grade {}", number(v)),
        K::FreeQuality => format!("The quality {n} costs nothing"),
        K::FreePositiveQualities => format!("Points of positive qualities not counted: {plus}"),
        K::FreeNegativeQualities => format!("Points of negative qualities not counted: {plus}"),
        K::MetagenicLimit => format!("Karma of mutations, each way: up to {}", number(v)),
        K::SpecialModifications => format!("Special modifications of weapons: {plus}"),
        K::CritterPowerCategory => format!("Of critter powers, only those of: {n}"),
        K::CritterPowerPoints => format!("Points for powers of a free spirit: {plus}"),
        K::AiProgram => format!("An A.I. has the program {n} without learning it"),
    };
    out.push_str(&when(&e.condition));
    if let Some(group) = &e.group
        && !matches!(
            e.kind,
            K::InitiativeDice | K::MatrixInitiativeDice | K::Smartlink
        )
        && group.starts_with("precedence")
    {
        out.push_str(", in place of other bonuses to it if it is better");
    }
    out
}

fn with(name: &str) -> String {
    match name {
        "" => String::new(),
        name => format!(" of {name}"),
    }
}

fn levels(e: &Effect) -> String {
    match (e.min, e.max) {
        (0.0, 0.0) => String::new(),
        (min, 0.0) => format!(", from level {}", number(min)),
        (0.0, max) => format!(", up to level {}", number(max)),
        (min, max) => format!(", for levels {} to {}", number(min), number(max)),
    }
}

fn way(e: &Effect) -> String {
    let speed = match e.detail.as_str() {
        "walk" => "walking",
        "run" => "running",
        "sprint" => "each hit of a sprint",
        _ => "walking and running",
    };
    match e.name.as_str() {
        "Swim" => format!("Swimming, {speed}"),
        "Fly" => format!("Flying, {speed}"),
        _ => format!("On the ground, {speed}"),
    }
}

fn when(condition: &str) -> String {
    let of = |value: f64, condition: &str| {
        let mut e = Effect::new(K::Memory, "", value);
        e.condition = condition.to_string();
        e
    };
    let probe = of(0.0, condition);
    match condition {
        "" => String::new(),
        _ if skills::counts(&probe, true) => ", only in play".to_string(),
        _ if skills::counts(&probe, false) => ", only for a new character".to_string(),
        // Keys of texts, such as "LimitCondition_Visible".
        key if key.starts_with("LimitCondition_") => {
            let words = key.trim_start_matches("LimitCondition_");
            format!(", in some situations ({})", spaced(words))
        }
        text => format!(", only then: {text}"),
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
