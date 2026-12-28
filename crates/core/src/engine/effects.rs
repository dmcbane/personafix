//! Effects: what owned items do to a character.
//!
//! Game data describes them in `<bonus>` blocks. [`compile`] turns a block into [`Effect`]s, and
//! [`total`] adds effects up under the edition's stacking rules. Behaviour is specified in
//! `docs/parity/effects-sr4.md` and `effects-sr5.md`.
//!
//! Nothing is dropped quietly: tags that aren't understood, and values that can't be evaluated,
//! come back in [`Compiled::problems`].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use super::expr::{self, Variables};
use crate::model::said::{Said, k};
use crate::model::{edition::Edition, rule_table::Rules};
use crate::say;

mod critter;
mod magic;
mod movement;
mod people;
mod qualities;
mod resonance;
pub mod skills;
mod small;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum EffectKind {
    /// Changes an attribute; `name` is its code (`BOD`). Uses `value`, `min`, `max`, `aug`.
    Attribute,
    /// Replaces the metatype's limits where the numbers aren't zero.
    ReplaceAttributeLimits,
    EnableAttribute,
    Skill,
    SkillGroup,
    SkillCategory,
    /// Skills rolled with an attribute.
    SkillAttribute,
    /// Physical active skills rolled with a physical attribute.
    PhysicalSkills,
    SkillDisabled,
    SkillGroupDisabled,
    /// Skills of a category that can't be tried untrained.
    NoDefaulting,
    /// Can be tried untrained; every skill if unnamed.
    AllowDefaulting,
    /// Highest rating of active skill software that works.
    Skillwire,
    /// Highest rating of skill software that can be read.
    SkillsoftAccess,
    /// Skill software, for the skill named.
    Activesoft,
    /// A skill's rating is at least this.
    Hardwire,
    /// Adds to the test named, one of [`super::pools`]'s.
    Test,
    /// Nothing to roll: the test named always succeeds.
    Immunity,
    Armor,
    DamageResistance,
    /// Eases what wearing too much armor costs; negative.
    ArmorEncumbrance,
    Dodge,
    /// Of melee weapons; only the one named, if any.
    Reach,
    UnarmedDamage,
    /// Unarmed attacks do Physical damage.
    UnarmedPhysical,
    UnarmedPenetration,
    UnarmedReach,
    /// Damage of weapons in the category, or used with the skill, that's named.
    WeaponDamage,
    /// Dice with weapons of the category named.
    WeaponDice,
    /// Accuracy of the weapon named; `[contains]` before a part of its name.
    WeaponAccuracy,
    /// Accuracy of weapons used with the skill named.
    SkillAccuracy,
    /// Dice with one weapon the character owns.
    OwnWeaponDice,
    /// Dice with weapons that have a smartgun system.
    Smartlink,
    /// Counts as Strength for the damage of thrown weapons, or for how far they go.
    ThrowStrength,
    ThrowRange,
    /// How much harder it is to spot a weapon; negative is better.
    Concealability,
    /// Armor against the kind of damage named only.
    SpecialArmor,
    /// SR4: this armor weighs less for the strong.
    SoftWeave,
    Initiative,
    InitiativeDice,
    InitiativeDiceExtra,
    PhysicalMonitor,
    StunMonitor,
    MonitorOverflow,
    /// Boxes per wound penalty step.
    WoundThreshold,
    /// Boxes that can be filled before penalties start.
    WoundOffset,
    /// The same, shared by both monitors.
    WoundShared,
    PhysicalLimit,
    MentalLimit,
    SocialLimit,
    /// Essence gained, in hundredths; for Magic only if it's named.
    Essence,
    EssenceMaximum,
    /// Percent of the normal Essence cost of the kind of augmentation named. Several add up.
    WareEssence,
    /// The same, applied to the result.
    WareEssenceTotal,
    /// Hundredths of Essence that bioware doesn't cost.
    FreeBioware,
    /// Next to nothing is left, whatever is installed.
    CyborgEssence,
    /// Percent of the Magic or Resonance normally lost with Essence.
    SpecialBurn,
    /// `aug` new things can be harder to get than the build allows, up to availability `value`.
    RestrictedGear,
    /// Added to the availability of everything.
    Availability,
    /// Augmentations of a grade that can't be had: "bioware/Used", or "bioware/" for any.
    GradeDisabled,
    /// 10% off things of the kind named; anything if unnamed.
    BlackMarket,
    /// 10% off vehicles of the kind named.
    DealerConnection,
    /// 10% off goods of the kind named: "weapons", "armor" or "vehicles".
    ContactDiscount,
    /// No number has it: `name` says what the book has to be asked about.
    LookUp,
    /// Limbs beyond the usual ones; `name` says which.
    ExtraLimbs,
    /// One attribute of a cyberdeck can be raised.
    Overclocker,
    /// Added to each attribute that a drug of the category named raises.
    DrugAttributes,
    Notoriety,
    PublicAwareness,
    AstralReputation,
    WildReputation,
    StreetCred,
    /// Added to the karma that one point of street cred takes.
    StreetCredKarma,
    /// Hardly anyone can find out about the character.
    Erased,
    /// Points off what each contact costs at creation, and off the least it costs.
    ContactPoints,
    ContactMinimum,
    Composure,
    JudgeIntentions,
    Memory,
    /// Percentage change to lifestyle cost.
    LifestyleCost,
    /// The same, for standard lifestyles only.
    BasicLifestyleCost,
    /// Percent of the normal price of genetic work, and of transgenics.
    GenetechCost,
    TransgenicsCost,
    /// Added to the nuyen to spend at creation.
    Nuyen,
    /// SR5: added to the most karma that can become nuyen. SR4: the most points, if higher.
    NuyenMaximum,
    /// Level of a trust fund, which pays for one lifestyle.
    TrustFund,
    /// Nuyen each month; from work if `name` is "job".
    Income,
    /// What the income from work is multiplied by.
    Wages,
    EnableFeature,
    /// Bonus for having several cyberlimbs; see [`super::limbs::seeker_effects`].
    LimbSynergy,
    /// A choice the player made, such as the subject of an allergy.
    Choice,
    /// SR5: a program an A.I. has without learning it.
    AiProgram,
    /// Added to the karma for a new level of any active or knowledge skill, or of a category's.
    /// `min` and `max` are the levels it is for.
    ActiveKarma,
    KnowledgeKarma,
    CategoryKarma,
    KnowledgeKarmaMinimum,
    /// Percent of the usual price for skills of a category, their specializations, and groups.
    CategoryKarmaPercent,
    CategoryPointPercent,
    SpecializationKarmaPercent,
    GroupKarmaPercent,
    /// Added to the karma for a new level of an attribute.
    AttributeKarma,
    /// Added to the free knowledge points.
    KnowledgePoints,
    /// Native languages on top of the first.
    NativeLanguages,
    /// The first level of a category costs nothing.
    FreeFirstLevel,
    /// Groups with skills of this category can't be bought.
    NoGroups,
    /// Specializations of this skill don't help.
    NoSpecializations,
    /// Skills rolled with one attribute use another, `detail`, instead.
    SwapAttribute,
    /// A skill can be rolled with `detail` too; for one specialization only, if there is a
    /// condition.
    RollWith,
    /// A specialization, `detail`, that can be learned for a skill.
    SpecializationOption,
    /// A better specialization, `detail`, of a skill.
    Expertise,
    /// Knowledge from software; `detail` is its category, if known.
    Knowsoft,
    /// A knowledge skill's rating is at least this.
    KnowledgeHardwire,
    /// Magic or Resonance skills that can be learned: a talent's, a group's, or one by name.
    UnlockSkills,
    /// A martial art that comes free.
    MartialArt,
    /// Dice for spells of a category.
    SpellCategory,
    /// Dice for one spell, by its name or id.
    SpellDice,
    /// Dice against drain.
    DrainResistance,
    /// Changes the drain of every spell, or of the one named.
    DrainValue,
    CategoryDrain,
    /// For spells described as `name` says, such as "Direct,NOT(Area)".
    DescriptorDrain,
    CategoryDamage,
    DescriptorDamage,
    PowerPoints,
    /// Levels of an adept power that cost nothing.
    PowerFreeLevels,
    /// Power points towards one adept power.
    PowerFreePoints,
    /// Lets the character take discounted powers.
    WayDiscount,
    /// Changes the karma to bond a kind of focus; `condition` is what its choice must include.
    FocusBonding,
    /// Changes the karma to learn a spell.
    SpellKarma,
    /// Free spells, as many as an attribute or the rating of a skill; `condition` limits them.
    FreeSpells,
    /// A kind of spirit the character can summon.
    SpiritType,
    /// Of the spirits it could summon, only these.
    OnlySpiritType,
    /// A Matrix attribute of the living persona.
    LivingPersona,
    MatrixInitiative,
    /// Dice or passes in the Matrix, on top of those of simsense.
    MatrixInitiativeDice,
    MatrixInitiativeDiceExtra,
    /// Changes the fading of every complex form, or of the one named.
    FadingValue,
    /// A kind of sprite the character can compile.
    SpriteType,
    SpriteFettering,
    /// Gets back Resonance lost to cyberware by submerging.
    ResonanceRecovery,
    /// Complex forms and spells sustained without a penalty.
    FreeSustain,
    /// The character can make spells sustain themselves.
    Quickening,
    /// Added to how fast the character moves the way named, and `aug` percent on top. `detail` is
    /// "walk", "run" or "sprint"; empty for walking and running both.
    Movement,
    /// Takes the place of the metatype's rate.
    MovementRate,
    /// Only powers of critters of this category can be taken.
    /// Nothing raises the attribute named above its natural maximum.
    NoAugmentedMaximum,
    /// Essence is added to the test named.
    EssenceHeals,
    /// The group of a skill with a reflex recorder is tried untrained at no penalty.
    RecorderEasesGroup,
    /// Neither hand is the worse one.
    Ambidextrous,
    /// Spells of a category, or categories, are all that can be learned.
    OnlySpellCategory,
    /// Can be learned in any case.
    SpellCategoryAllowed,
    SpellRangeAllowed,
    SpellDescriptorBlocked,
    /// The metamagics a tradition teaches at the grade in `value`.
    OnlyMetamagic,
    /// A quality, by name or id in the game data, that costs nothing.
    FreeQuality,
    /// SR4: build points of qualities that aren't counted.
    FreePositiveQualities,
    FreeNegativeQualities,
    /// SR5: karma of mutations a changeling can have, each way.
    MetagenicLimit,
    /// SR5: how many special modifications weapons can have.
    SpecialModifications,
    CritterPowerCategory,
    CritterPowerPoints,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Effect {
    pub kind: EffectKind,
    /// What it applies to: an attribute code, skill, category or feature. Empty if implied.
    #[serde(default)]
    pub name: String,
    /// SR4 armor effects use this for ballistic and `aug` for impact.
    #[serde(default)]
    pub value: f64,
    #[serde(default)]
    pub min: f64,
    #[serde(default)]
    pub max: f64,
    #[serde(default)]
    pub aug: f64,
    /// Changes the natural value or learned rating instead of adding a bonus on top.
    #[serde(default)]
    pub to_base: bool,
    /// Only the best effect in a group counts. `precedence*` groups override others.
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub exclude: String,
    /// Situational; not part of the normal total.
    #[serde(default)]
    pub condition: String,
    /// The quality, item or other thing that gives it.
    #[serde(default)]
    pub source: String,
    /// What some kinds need besides `name`.
    #[serde(default)]
    pub detail: String,
}

impl Effect {
    pub fn new(kind: EffectKind, name: impl Into<String>, value: f64) -> Self {
        Self {
            kind,
            name: name.into(),
            value,
            min: 0.0,
            max: 0.0,
            aug: 0.0,
            to_base: false,
            group: None,
            exclude: String::new(),
            condition: String::new(),
            source: String::new(),
            detail: String::new(),
        }
    }

    fn with(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct Compiled {
    pub effects: Vec<Effect>,
    /// Tags needing a player choice that `Context::choice` didn't supply.
    pub choices_needed: Vec<String>,
    /// Tags or values that couldn't be used, worded for display.
    pub problems: Vec<Said>,
}

pub struct Context<'a, V: Variables + ?Sized> {
    pub edition: Edition,
    /// Supplies `Rating` and attribute values.
    pub vars: &'a V,
    /// The player's selection for this item, as stored with it.
    pub choice: Option<&'a str>,
}

/// How far a tag is supported. Drives the generated coverage report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Support {
    /// Changes a computed number.
    Applied,
    /// Understood and stored, but no computed value uses it yet.
    Recorded,
    Unsupported,
}

/// Tags whose whole payload is one number.
fn scalar_kind(tag: &str, edition: Edition) -> Option<(EffectKind, Support)> {
    use EffectKind::*;
    use Support::*;
    if super::pools::test_for(tag, edition).is_some() {
        return Some((Test, Applied));
    }
    Some(match tag {
        "skillwire" => (Skillwire, Applied),
        "skillsoftaccess" => (SkillsoftAccess, Applied),
        "initiative" => (Initiative, Applied),
        "initiativepass" | "initiativedice" => (InitiativeDice, Applied),
        "initiativepassadd" | "initiativediceadd" => (InitiativeDiceExtra, Applied),
        "armor" if edition != Edition::SR4 => (Armor, Applied),
        "physicallimit" => (PhysicalLimit, Applied),
        "mentallimit" => (MentalLimit, Applied),
        "sociallimit" => (SocialLimit, Applied),
        "damageresistance" => (DamageResistance, Applied),
        "armorencumbrancepenalty" => (ArmorEncumbrance, Applied),
        "dodge" => (Dodge, Applied),
        "reach" => (Reach, Applied),
        "unarmeddv" => (UnarmedDamage, Applied),
        "unarmedap" => (UnarmedPenetration, Applied),
        "unarmedreach" if edition != Edition::SR4 => (UnarmedReach, Applied),
        "smartlink" => (Smartlink, Applied),
        "throwstr" => (ThrowStrength, Applied),
        "throwrange" => (ThrowRange, Applied),
        "throwrangestr" if edition != Edition::SR4 => (ThrowRange, Applied),
        "concealability" => (Concealability, Applied),
        "firearmor" | "coldarmor" | "electricityarmor" | "acidarmor" => (SpecialArmor, Applied),
        "notoriety" => (Notoriety, Applied),
        "composure" => (Composure, Applied),
        "judgeintentions" => (JudgeIntentions, Applied),
        "memory" => (Memory, Applied),
        "lifestylecost" => (LifestyleCost, Applied),
        "basiclifestylecost" => (BasicLifestyleCost, Applied),
        "genetechcostmultiplier" => (GenetechCost, Applied),
        "transgenicsgenetechcost" => (TransgenicsCost, Applied),
        "nuyenamt" => (Nuyen, Applied),
        "nuyenmaxbp" => (NuyenMaximum, Applied),
        "trustfund" => (TrustFund, Applied),
        // Our own, for qualities that only say it in words.
        "income" => (Income, Applied),
        "wages" => (Wages, Applied),
        _ => return None,
    })
}

/// The kind of damage a tag gives armor against.
fn special_armor(tag: &str) -> Option<&'static str> {
    Some(match tag {
        "firearmor" => k("Fire"),
        "coldarmor" => k("Cold"),
        "electricityarmor" => k("Electricity"),
        // Our own, as "income" is.
        "acidarmor" => k("Acid"),
        _ => return None,
    })
}

pub fn support(tag: &str, edition: Edition) -> Support {
    if let Some((_, support)) = scalar_kind(tag, edition) {
        return support;
    }
    if let Some(support) = super::essence::support(tag, edition) {
        return support;
    }
    if let Some(support) = super::market::support(tag, edition) {
        return support;
    }
    if super::availability::effect(tag, edition, &|_| 0.0).is_some()
        || super::matrix::effect(tag, edition, 0.0).is_some()
        || super::drugs::effect(tag, edition, "", 0.0).is_some()
    {
        return Support::Applied;
    }
    if let Some(support) = skills::support(tag, edition).or_else(|| magic::support(tag, edition)) {
        return support;
    }
    if let Some(support) = resonance::support(tag, edition) {
        return support;
    }
    if let Some(support) = critter::support(tag, edition) {
        return support;
    }
    if let Some(support) = qualities::support(tag, edition) {
        return support;
    }
    if let Some(support) = small::support(tag, edition) {
        return support;
    }
    if let Some(support) = people::support(tag, edition) {
        return support;
    }
    if let Some(support) = movement::support(tag, edition) {
        return support;
    }
    match tag {
        "specificattribute"
        | "attribute"
        | "selectattribute"
        | "selectattributes"
        | "replaceattributes"
        | "conditionmonitor"
        | "cyberseeker"
        | "armor"
        | "specificskill"
        | "skillgroup"
        | "skillcategory"
        | "skillattribute"
        | "skilllinkedattribute"
        | "selectskill"
        | "skillarticulation"
        | "unarmeddvphysical"
        | "weaponcategorydv"
        | "lookup"
        | "rollwith"
        | "addqualities" => Support::Applied,
        "softweave" if edition == Edition::SR4 => Support::Applied,
        "addlimb" if edition != Edition::SR4 => Support::Applied,
        "weaponcategorydice"
        | "weaponskillaccuracy"
        | "weaponaccuracy"
        | "weaponspecificdice"
        | "naturalweapon"
        | "addweapon"
            if edition != Edition::SR4 =>
        {
            Support::Applied
        }
        "selectskillgroup" if edition == Edition::SR4 => Support::Applied,
        "limitmodifier"
        | "skilldisable"
        | "skillgroupdisable"
        | "blockskillcategorydefaulting"
        | "allowskilldefaulting"
        | "hardwires"
        | "activesoft"
            if edition != Edition::SR4 =>
        {
            Support::Applied
        }
        _ if super::vehicles::applies(tag, edition) => Support::Applied,
        _ if super::pools::immunity_for(tag).is_some() && edition != Edition::SR4 => {
            Support::Applied
        }
        "selectinherentaiprogram" if edition != Edition::SR4 => Support::Applied,
        "enableattribute" | "addattribute" | "enabletab" | "selecttext" | "selectweapon"
        | "selectside" | "selectcyberware" | "selectrestricted" => Support::Recorded,
        _ => Support::Unsupported,
    }
}

pub fn compile<V: Variables + ?Sized>(bonus: &Value, ctx: &Context<V>) -> Compiled {
    let mut c = Compiler {
        ctx,
        unique: attr(bonus, "unique"),
        out: Compiled::default(),
    };
    if let Value::Object(tags) = bonus {
        for (tag, payload) in tags {
            if tag.starts_with(['@', '$']) {
                continue;
            }
            for node in each(payload) {
                c.tag(tag, node);
            }
        }
    }
    c.out
}

struct Compiler<'a, V: Variables + ?Sized> {
    ctx: &'a Context<'a, V>,
    unique: Option<String>,
    out: Compiled,
}

impl<V: Variables + ?Sized> Compiler<'_, V> {
    fn tag(&mut self, tag: &str, node: &Value) {
        use EffectKind as K;
        if let Some((kind, _)) = scalar_kind(tag, self.ctx.edition) {
            let mut e = Effect::new(kind, "", self.number(tag, node, &["", "val", "value"]));
            e.group = match kind {
                // Several sources of these never add up, whatever the data says.
                K::InitiativeDice => self.precedence(node).or(Some(tag.to_string())),
                K::DamageResistance if self.ctx.edition == Edition::SR4 => Some(tag.to_string()),
                _ => attr(node, "group")
                    .map(|g| format!("group{g}"))
                    .or_else(|| self.group(node)),
            };
            e.condition = attr(node, "condition").unwrap_or_default();
            if let Some(against) = special_armor(tag) {
                e.name = against.to_string();
            }
            if kind == K::Income && attr(node, "job").is_some() {
                e.name = "job".to_string();
            }
            if kind == K::Reach {
                e.name = attr(node, "name").unwrap_or_default();
            }
            if kind == K::Smartlink {
                // SR4 doesn't say how many dice. Only the best one counts.
                e.group = Some(tag.to_string());
                if self.ctx.edition == Edition::SR4 {
                    e.value = 2.0;
                }
            }
            if kind == K::Test {
                e.name = super::pools::test_for(tag, self.ctx.edition)
                    .unwrap_or_default()
                    .to_string();
            }
            if let Some(lifestyle) = attr(node, "lifestyle") {
                e.name = lifestyle.to_string();
            }
            return self.out.effects.push(e);
        }
        if self.magic(tag, node)
            || self.resonance(tag, node)
            || self.movement(tag, node)
            || self.critter(tag, node)
            || self.qualities(tag, node)
            || self.small(tag, node)
            || self.people(tag, node)
        {
            return;
        }
        if super::essence::support(tag, self.ctx.edition).is_some() {
            let number = self.number(tag, node, &["", "val"]);
            return (self.out.effects).extend(super::essence::effect(
                tag,
                self.ctx.edition,
                number,
            ));
        }
        if super::availability::effect(tag, self.ctx.edition, &|_| 0.0).is_some() {
            let amounts = ["", "availability", "amount"].map(|f| (f, self.number(tag, node, &[f])));
            let amount = |field: &str| amounts.iter().find(|a| a.0 == field).map_or(0.0, |a| a.1);
            let mut effect = super::availability::effect(tag, self.ctx.edition, &amount);
            if let Some(e) = &mut effect {
                e.condition = attr(node, "condition").unwrap_or_default();
            }
            return self.out.effects.extend(effect);
        }
        if super::market::support(tag, self.ctx.edition).is_some() {
            let name = match super::market::asks(tag, self.ctx.edition) {
                true => self.choice(tag),
                false => Some(text(node, "")),
            };
            if let Some(odd) = name
                .as_deref()
                .filter(|n| tag == "contactdiscount" && !super::market::GOODS.contains(n))
            {
                return self.problem(say!("{tag}: there are no goods called '{odd}'", tag, odd));
            }
            let effect = |name: String| super::market::effect(tag, self.ctx.edition, &name);
            return self.out.effects.extend(name.and_then(effect));
        }
        if super::matrix::effect(tag, self.ctx.edition, 0.0).is_some() {
            let number = self.number(tag, node, &["", "val"]);
            let effect = super::matrix::effect(tag, self.ctx.edition, number);
            return self.out.effects.extend(effect);
        }
        if super::drugs::effect(tag, self.ctx.edition, "", 0.0).is_some() {
            let name = match tag {
                "limit" => text(node, "name"),
                "quality" => text(node, "$text"),
                _ => attr(node, "category").unwrap_or_default(),
            };
            let number = match tag {
                "quality" => 0.0, // it is a name
                _ => self.number(tag, node, &["", "value"]),
            };
            let effect = super::drugs::effect(tag, self.ctx.edition, &name, number);
            return self.out.effects.extend(effect);
        }
        match tag {
            "specificattribute" | "attribute" => {
                let name = text(node, "name");
                self.attribute(tag, node, &name);
            }
            "selectattribute" => {
                if let Some(choice) = self.choice(tag) {
                    self.attribute(tag, node, strip_amount(&choice));
                }
            }
            "selectattributes" => {
                if let Some(choice) = self.choice(tag) {
                    let picks = node.get("selectattribute").map(each).unwrap_or_default();
                    let names = expand_picks(&choice, picks.len());
                    if names.len() == picks.len() {
                        for (pick, name) in picks.into_iter().zip(names) {
                            self.attribute(tag, pick, name);
                        }
                    } else {
                        self.problem(say!(
                            "{tag}: can't match '{choice}' to its choices",
                            tag,
                            choice
                        ));
                    }
                }
            }
            "replaceattributes" => {
                for r in node.get("replaceattribute").map(each).unwrap_or_default() {
                    let mut e = Effect::new(K::ReplaceAttributeLimits, text(r, "name"), 0.0);
                    e.min = self.number(tag, r, &["min"]);
                    e.max = self.number(tag, r, &["max"]);
                    e.aug = self.number(tag, r, &["aug"]);
                    self.out.effects.push(e);
                }
            }
            "enableattribute" | "addattribute" => {
                let e = Effect::new(K::EnableAttribute, text(node, "name"), 0.0);
                self.out.effects.push(e);
            }
            "cyberseeker" => match super::limbs::seeker_name(node) {
                Some(name) => {
                    let e = Effect::new(K::LimbSynergy, name, 0.0);
                    self.out.effects.push(e);
                }
                None => self.problem(say!("{tag}: no attribute named", tag)),
            },
            "enabletab" => {
                for name in node.get("name").map(each).unwrap_or_default() {
                    let e = Effect::new(K::EnableFeature, text(name, ""), 0.0);
                    self.out.effects.push(e);
                }
            }
            // Those qualities are added to the character, with bonuses of their own.
            "addqualities" => {}
            "unarmeddvphysical" => {
                let e = Effect::new(K::UnarmedPhysical, "", 0.0);
                self.out.effects.push(e);
            }
            "softweave" if self.ctx.edition == Edition::SR4 => {
                self.out.effects.push(Effect::new(K::SoftWeave, "", 0.0));
            }
            "weaponcategorydv" => self.weapons(tag, node, K::WeaponDamage, "bonus"),
            "addlimb" if self.ctx.edition != Edition::SR4 => {
                let number = self.number(tag, node, &["val"]);
                let mut e = Effect::new(K::ExtraLimbs, text(node, "limbslot"), number);
                e.group = self.precedence(node);
                self.out.effects.push(e);
            }
            "selectinherentaiprogram" => {
                if let Some(choice) = self.choice(tag) {
                    self.out
                        .effects
                        .push(Effect::new(K::AiProgram, choice, 0.0));
                }
            }
            // Our own, for what the book leaves to words.
            "lookup" => {
                for line in each(node) {
                    let choice = self.ctx.choice.unwrap_or_default().trim();
                    let line = Effect::new(K::LookUp, text(line, ""), 1.0).with(choice);
                    self.out.effects.push(line);
                }
            }
            "rollwith" => {
                let mut e = Effect::new(K::RollWith, text(node, "skill"), 0.0)
                    .with(text(node, "attribute"));
                // Without what raises it.
                e.aug = f64::from(!text(node, "unaugmented").is_empty());
                self.out.effects.push(e);
            }
            "selecttext" | "selectweapon" | "selectside" | "selectcyberware"
            | "selectrestricted" => {
                if let Some(choice) = self.choice(tag) {
                    self.out.effects.push(Effect::new(K::Choice, choice, 0.0));
                }
            }
            "armor" => {
                let mut e = Effect::new(K::Armor, "", self.number(tag, node, &["b"]));
                e.aug = self.number(tag, node, &["i"]);
                e.group = self.group(node);
                self.out.effects.push(e);
            }
            "conditionmonitor" => {
                for (field, kind) in [
                    ("physical", K::PhysicalMonitor),
                    ("stun", K::StunMonitor),
                    ("overflow", K::MonitorOverflow),
                    ("threshold", K::WoundThreshold),
                    ("thresholdoffset", K::WoundOffset),
                    ("sharedthresholdoffset", K::WoundShared),
                ] {
                    if let Some(child) = node.get(field) {
                        let mut e = Effect::new(kind, "", self.number(tag, node, &[field]));
                        e.group = self.group(child);
                        self.out.effects.push(e);
                    }
                }
            }
            "specificskill" => self.skill(tag, node, K::Skill, "bonus", None),
            "skillgroup" => self.skill(tag, node, K::SkillGroup, "bonus", None),
            "skillcategory" => self.skill(tag, node, K::SkillCategory, "bonus", None),
            "skillattribute" | "skilllinkedattribute" => {
                self.skill(tag, node, K::SkillAttribute, "bonus", None);
            }
            "selectskill" => {
                if let Some(choice) = self.choice(tag) {
                    self.skill(tag, node, K::Skill, "val", Some(choice.clone()));
                    if node.get("disablespecializationeffects").is_some() {
                        let e = Effect::new(K::NoSpecializations, choice, 0.0);
                        self.out.effects.push(e);
                    }
                }
            }
            "selectskillgroup" if self.ctx.edition == Edition::SR4 => {
                if let Some(choice) = self.choice(tag) {
                    self.skill(tag, node, K::SkillGroup, "bonus", Some(choice));
                }
            }
            "skillarticulation" => {
                let bonus = self.number(tag, node, &["bonus"]);
                self.out
                    .effects
                    .push(Effect::new(K::PhysicalSkills, "", bonus));
            }
            _ if skills::support(tag, self.ctx.edition).is_some() => self.learning(tag, node),
            _ if self.ctx.edition == Edition::SR4 => self.unsupported(tag),
            "weaponcategorydice" => self.weapons(tag, node, K::WeaponDice, "bonus"),
            "weaponskillaccuracy" => self.weapons(tag, node, K::SkillAccuracy, "value"),
            "weaponaccuracy" => self.weapons(tag, node, K::WeaponAccuracy, "value"),
            "weaponspecificdice" => {
                if let Some(choice) = self.choice(tag) {
                    let dice = self.number(tag, node, &[""]);
                    let e = Effect::new(K::OwnWeaponDice, choice, dice);
                    self.out.effects.push(e);
                }
            }
            // Those weapons are added to the character; see [`super::arms`].
            "naturalweapon" | "addweapon" => {}
            "limitmodifier" => {
                let limit = text(node, "limit");
                let kind = match limit.as_str() {
                    "Physical" => K::PhysicalLimit,
                    "Mental" => K::MentalLimit,
                    "Social" => K::SocialLimit,
                    _ => {
                        return self.problem(say!(
                            "{tag}: there is no '{limit}' limit",
                            tag,
                            limit
                        ));
                    }
                };
                let mut e = Effect::new(kind, "", self.number(tag, node, &["value"]));
                // These are listed beside the limit, never added to it.
                e.condition = match text(node, "condition") {
                    c if c.is_empty() => "all tests".to_string(),
                    c => c,
                };
                self.out.effects.push(e);
            }
            "skilldisable" => self.named(K::SkillDisabled, node),
            "skillgroupdisable" => self.named(K::SkillGroupDisabled, node),
            "blockskillcategorydefaulting" => self.named(K::NoDefaulting, node),
            "allowskilldefaulting" => self.named(K::AllowDefaulting, node),
            "hardwires" | "activesoft" => {
                if let Some(choice) = self.choice(tag) {
                    let kind = match tag {
                        "hardwires" if attr(node, "knowledgeskill").is_some() => {
                            K::KnowledgeHardwire
                        }
                        "hardwires" => K::Hardwire,
                        _ => K::Activesoft,
                    };
                    let rating = self.number(tag, node, &["", "val"]);
                    self.out.effects.push(Effect::new(kind, choice, rating));
                }
            }
            _ => match super::pools::immunity_for(tag) {
                Some(test) => self.out.effects.push(Effect::new(K::Immunity, test, 0.0)),
                None => self.unsupported(tag),
            },
        }
    }

    /// A bonus to the weapons named, or to a kind of weapon the player picks.
    fn weapons(&mut self, tag: &str, node: &Value, kind: EffectKind, amount: &str) {
        if let Some(older) = node.get("category") {
            // Older character files list them this way.
            for category in each(older) {
                self.weapons(tag, category, kind, "value");
            }
            return;
        }
        let picks = ["selectskill", "selectcategory"];
        let name = if picks.iter().any(|p| node.get(p).is_some()) {
            self.choice(tag)
        } else {
            Some(text(node, "name"))
        };
        if let Some(name) = name {
            let value = self.number(tag, node, &[amount]);
            self.out.effects.push(Effect::new(kind, name, value));
        }
    }

    fn unsupported(&mut self, tag: &str) {
        self.problem(say!("'{tag}' is not supported yet", tag));
    }

    fn named(&mut self, kind: EffectKind, node: &Value) {
        self.out
            .effects
            .push(Effect::new(kind, text(node, ""), 0.0));
    }

    fn attribute(&mut self, tag: &str, node: &Value, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return self.problem(say!("{tag}: no attribute named", tag));
        }
        let mut e = Effect::new(EffectKind::Attribute, name, 0.0);
        e.value = self.number(tag, node, &["val", "value"]);
        e.min = self.number(tag, node, &["min"]);
        // "8-natural": 8, whatever the metatype says.
        let most = text(node, "max");
        e.max = match most.strip_suffix("-natural") {
            Some(whatever) => {
                let mut own = Effect::new(EffectKind::ReplaceAttributeLimits, name, 0.0);
                own.max = self.number(tag, &json!({"max": whatever}), &["max"]);
                own.aug = own.max;
                self.out.effects.push(own);
                0.0
            }
            None => self.number(tag, node, &["max"]),
        };
        e.aug = self.number(tag, node, &["aug"]);
        e.to_base = node.get("affectbase").is_some();
        e.condition = text(node, "condition");
        e.group = node
            .get("name")
            .and_then(|n| self.precedence(n))
            .or_else(|| self.group(node));
        self.out.effects.push(e);
    }

    fn skill(
        &mut self,
        tag: &str,
        node: &Value,
        kind: EffectKind,
        amount: &str,
        choice: Option<String>,
    ) {
        let name = choice.unwrap_or_else(|| text(node, "name"));
        let mut e = Effect::new(kind, name, self.number(tag, node, &[amount, "val"]));
        e.max = self.number(tag, node, &["max"]);
        e.to_base = is_yes(&text(node, "applytorating"));
        e.exclude = text(node, "exclude");
        e.condition = text(node, "condition");
        e.group = node
            .get("name")
            .and_then(|n| self.precedence(n))
            .or_else(|| self.group(node));
        self.out.effects.push(e);
    }

    /// First non-empty field, evaluated; 0 when absent. `""` means the node's own text.
    fn number(&mut self, tag: &str, node: &Value, fields: &[&str]) -> f64 {
        let Some(formula) = fields.iter().map(|f| text(node, f)).find(|t| !t.is_empty()) else {
            return 0.0;
        };
        match expr::evaluate(&formula, self.ctx.vars) {
            Ok(v) if self.ctx.edition == Edition::SR4 => v.floor(),
            Ok(v) => v,
            Err(e) => {
                self.problem(say!("{tag}: {problem}", tag, problem = e));
                0.0
            }
        }
    }

    fn choice(&mut self, tag: &str) -> Option<String> {
        match self.ctx.choice.map(str::trim) {
            Some(c) if !c.is_empty() => Some(c.to_string()),
            _ => {
                self.out.choices_needed.push(tag.to_string());
                None
            }
        }
    }

    fn precedence(&self, node: &Value) -> Option<String> {
        attr(node, "precedence").map(|p| format!("precedence{p}"))
    }

    fn group(&self, node: &Value) -> Option<String> {
        self.precedence(node).or_else(|| self.unique.clone())
    }

    fn problem(&mut self, message: Said) {
        self.out.problems.push(message);
    }
}

/// "BOD (2)" → "BOD"
fn strip_amount(choice: &str) -> &str {
    choice.split('(').next().unwrap_or(choice).trim()
}

/// "BOD (2), AGI" → BOD, BOD, AGI: identical picks are stored once with a count. Something else
/// that was picked along with them, such as a power, is left out.
/// Stops just past `expected`: choices come from character files, so counts can't be trusted.
fn expand_picks(choice: &str, expected: usize) -> Vec<&str> {
    choice
        .split(',')
        // Every attribute has a code of three letters.
        .filter(|part| strip_amount(part).len() == 3)
        .flat_map(|part| {
            let count: usize = part
                .split_once('(')
                .and_then(|(_, n)| n.trim_end_matches([')', ' ']).trim().parse().ok())
                .unwrap_or(1);
            std::iter::repeat_n(strip_amount(part), count.min(expected + 1))
        })
        .take(expected + 1)
        .collect()
}

fn is_yes(s: &str) -> bool {
    matches!(s.to_ascii_lowercase().as_str(), "yes" | "true" | "1")
}

/// Repeated elements arrive as arrays, single ones bare.
fn each(v: &Value) -> Vec<&Value> {
    match v {
        Value::Array(items) => items.iter().collect(),
        other => vec![other],
    }
}

fn attr(node: &Value, name: &str) -> Option<String> {
    node.get(format!("@{name}"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Text of a field, or of the node itself when `field` is empty.
fn text(node: &Value, field: &str) -> String {
    let target = if field.is_empty() {
        Some(node)
    } else {
        node.get(field)
    };
    match target {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(v @ Value::Object(_)) => v
            .get("$text")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string(),
        _ => String::new(),
    }
}

// -- Totals --

/// Stacking group of bonuses the player made up.
pub const CUSTOM: &str = "custom";

/// Add up values under the edition's stacking rules. Each entry is `(value, group)`.
pub fn stack<'a>(
    entries: impl IntoIterator<Item = (f64, Option<&'a str>)>,
    edition: Edition,
) -> f64 {
    let mut plain = 0.0;
    let mut sums: BTreeMap<&str, f64> = BTreeMap::new();
    let mut best: BTreeMap<&str, f64> = BTreeMap::new();
    let mut custom = 0.0;
    for (value, group) in entries {
        match group {
            // Bonuses the player made up add to whatever the rest comes to.
            Some(CUSTOM) => custom += value,
            None => plain += value,
            Some(g) => {
                *sums.entry(g).or_default() += value;
                best.entry(g)
                    .and_modify(|b| *b = b.max(value))
                    .or_insert(value);
            }
        }
    }
    let first = best.get("precedence0").copied();
    let second = sums.get("precedence1").copied();
    let always = sums.get("precedence-1").copied().unwrap_or(0.0);
    custom
        + match (edition, first, second) {
            (Edition::SR4, Some(p0), _) => p0,
            (Edition::SR4, None, Some(p1)) => p1,
            (_, Some(p0), _) => plain.max(p0 + always),
            (_, None, Some(p1)) => plain.max(p1 + always),
            (_, None, None) => plain + best.values().sum::<f64>(),
        }
}

/// Total of one kind of effect, leaving out situational ones.
pub fn total(effects: &[Effect], kind: EffectKind, edition: Edition) -> f64 {
    stack(
        effects
            .iter()
            .filter(|e| e.kind == kind && e.condition.is_empty())
            .map(|e| (e.value, e.group.as_deref())),
        edition,
    )
}

/// An attribute's metatype limits: minimum, maximum and augmented maximum.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Limits {
    pub min: f64,
    pub max: f64,
    pub aug: f64,
}

/// The metatype limits after effects that replace or shift them.
pub fn effective_limits(effects: &[Effect], code: &str, limits: Limits) -> Limits {
    let mine = |kind| {
        effects
            .iter()
            .filter(move |e| e.kind == kind && e.name.eq_ignore_ascii_case(code))
            .filter(|e| e.condition.is_empty())
    };
    let mut l = limits;
    for r in mine(EffectKind::ReplaceAttributeLimits) {
        for (slot, new) in [
            (&mut l.min, r.min),
            (&mut l.max, r.max),
            (&mut l.aug, r.aug),
        ] {
            if new != 0.0 {
                *slot = new;
            }
        }
    }
    for e in mine(EffectKind::Attribute) {
        l.min += e.min;
        l.max += e.max;
        l.aug += e.max + e.aug;
    }
    if mine(EffectKind::NoAugmentedMaximum).next().is_some() {
        l.aug = l.aug.min(l.max);
    }
    l
}

/// An attribute's augmented value, before cyberlimbs. `points` were bought above the minimum,
/// so raising the minimum raises the attribute too.
pub fn attribute_total<'a>(
    effects: &[Effect],
    code: &str,
    points: f64,
    limits: Limits,
    rules: impl Into<Rules<'a>>,
) -> i32 {
    let rules = rules.into();
    // Edge, Magic and Resonance can reach 0; the rest never fall below 1.
    let none = effective_limits(effects, code, limits).max <= 0.0;
    let floor = i32::from(!none && !matches!(code, "EDG" | "MAG" | "RES" | "DEP"));
    critter_attribute_total(effects, code, points, limits, rules).max(floor)
}

/// The same for a critter, which can have none of any attribute.
pub fn critter_attribute_total<'a>(
    effects: &[Effect],
    code: &str,
    points: f64,
    limits: Limits,
    rules: impl Into<Rules<'a>>,
) -> i32 {
    let rules = rules.into();
    let edition = rules.edition;
    let mine = |kind| {
        effects
            .iter()
            .filter(move |e| e.kind == kind && e.name.eq_ignore_ascii_case(code))
            .filter(|e| e.condition.is_empty())
    };
    let mut limits = effective_limits(effects, code, limits);
    limits.min = rules.least(limits.min);
    let bonus = |to_base: bool| {
        stack(
            mine(EffectKind::Attribute)
                .filter(|e| e.to_base == to_base)
                .map(|e| (e.value, e.group.as_deref())),
            edition,
        )
    };
    let natural = match edition {
        // Only what was bought is held to the maximum.
        Edition::SR4 => (limits.min + points).min(limits.max) + bonus(true),
        _ => (limits.min + points + bonus(true)).min(limits.max),
    };
    let value = (natural + bonus(false)).round();
    value.min(limits.aug).max(0.0) as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn run(edition: Edition, bonus: Value, rating: f64, choice: Option<&str>) -> Compiled {
        compile(
            &bonus,
            &Context {
                edition,
                vars: &[("Rating", rating), ("STR", 4.0)],
                choice,
            },
        )
    }

    const HUMAN: Limits = Limits {
        min: 1.0,
        max: 6.0,
        aug: 10.0,
    };

    #[test]
    fn counts_in_a_pick_cannot_run_on() {
        let huge = "Something (18446744073709551615)";
        assert!(expand_picks(huge, 2).is_empty());
        let mixed = format!("{huge}, BOD (2)");
        assert_eq!(expand_picks(&mixed, 2), ["BOD", "BOD"]);
        assert_eq!(expand_picks("BOD (18446744073709551615)", 2), ["BOD"; 3]);
    }

    #[test]
    fn wired_reflexes_scales_with_rating() {
        let c = run(
            Edition::SR5,
            json!({"specificattribute": {"name": "REA", "val": "Rating"}, "initiativepass": "Rating"}),
            2.0,
            None,
        );
        assert!(c.problems.is_empty());
        assert_eq!(
            attribute_total(&c.effects, "REA", 3.0, HUMAN, Edition::SR5),
            6
        );
        assert_eq!(
            attribute_total(&c.effects, "AGI", 3.0, HUMAN, Edition::SR5),
            4
        );
        assert_eq!(
            total(&c.effects, EffectKind::InitiativeDice, Edition::SR5),
            2.0
        );
    }

    #[test]
    fn initiative_passes_from_two_sources_do_not_add() {
        let mut effects = run(Edition::SR5, json!({"initiativepass": "1"}), 1.0, None).effects;
        effects.extend(run(Edition::SR5, json!({"initiativepass": "2"}), 1.0, None).effects);
        assert_eq!(
            total(&effects, EffectKind::InitiativeDice, Edition::SR5),
            2.0
        );
    }

    #[test]
    fn attribute_bonus_stops_at_the_augmented_maximum() {
        let c = run(
            Edition::SR5,
            json!({"specificattribute": {"name": "BOD", "val": "9"}}),
            1.0,
            None,
        );
        assert_eq!(
            attribute_total(&c.effects, "BOD", 4.0, HUMAN, Edition::SR5),
            10
        );
        // Exceptional Attribute raises both limits.
        let c = run(
            Edition::SR5,
            json!({"specificattribute": [{"name": "BOD", "val": "9"}, {"name": "BOD", "max": "1"}]}),
            1.0,
            None,
        );
        assert_eq!(
            attribute_total(&c.effects, "BOD", 4.0, HUMAN, Edition::SR5),
            11
        );
    }

    #[test]
    fn a_maximum_can_be_the_same_for_every_metatype() {
        let c = run(
            Edition::SR4,
            json!({"specificattribute": {"name": "EDG", "max": "8-natural"}}),
            1.0,
            None,
        );
        assert!(c.problems.is_empty());
        for max in [6.0, 7.0, 9.0] {
            let limits = Limits {
                min: 1.0,
                max,
                aug: max,
            };
            let found = effective_limits(&c.effects, "EDG", limits);
            assert_eq!((found.min, found.max, found.aug), (1.0, 8.0, 8.0));
        }
    }

    #[test]
    fn raising_the_minimum_lifts_bought_points() {
        let c = run(
            Edition::SR5,
            json!({"specificattribute": {"name": "AGI", "min": "1", "max": "1"}}),
            1.0,
            None,
        );
        assert_eq!(
            attribute_total(&c.effects, "AGI", 5.0, HUMAN, Edition::SR5),
            7
        );
    }

    #[test]
    fn stacking_rules_differ_by_edition() {
        let e = [
            (3.0, None),
            (1.0, Some("a")),
            (2.0, Some("a")),
            (1.0, Some("b")),
        ];
        assert_eq!(stack(e, Edition::SR4), 6.0);
        assert_eq!(stack(e, Edition::SR5), 6.0);

        let p0 = [(3.0, None), (2.0, Some("precedence0")), (9.0, Some("a"))];
        assert_eq!(stack(p0, Edition::SR4), 2.0);
        assert_eq!(stack(p0, Edition::SR5), 3.0);

        let p1 = [
            (1.0, None),
            (2.0, Some("precedence1")),
            (2.0, Some("precedence1")),
            (1.0, Some("precedence-1")),
        ];
        assert_eq!(stack(p1, Edition::SR4), 4.0);
        assert_eq!(stack(p1, Edition::SR5), 5.0);
    }

    #[test]
    fn choices_are_requested_then_used() {
        let bonus = json!({"selectattribute": {"val": "1"}});
        let asked = run(Edition::SR5, bonus.clone(), 1.0, None);
        assert_eq!(asked.choices_needed, ["selectattribute"]);
        assert!(asked.effects.is_empty());
        let chosen = run(Edition::SR5, bonus, 1.0, Some("LOG"));
        assert_eq!(
            attribute_total(&chosen.effects, "LOG", 2.0, HUMAN, Edition::SR5),
            4
        );
    }

    #[test]
    fn repeated_picks_are_expanded() {
        let bonus = json!({"selectattributes": {"selectattribute": [{"val": "1"}, {"val": "1"}, {"val": "1"}]}});
        let c = run(Edition::SR5, bonus.clone(), 1.0, Some("BOD (2), AGI"));
        assert!(c.problems.is_empty(), "{:?}", c.problems);
        assert_eq!(
            attribute_total(&c.effects, "BOD", 0.0, HUMAN, Edition::SR5),
            3
        );
        assert_eq!(
            attribute_total(&c.effects, "AGI", 0.0, HUMAN, Edition::SR5),
            2
        );
        for wrong in ["BOD", "BOD (18446744073709551615)"] {
            let c = run(Edition::SR5, bonus.clone(), 1.0, Some(wrong));
            assert_eq!(c.problems.len(), 1, "{wrong}");
        }
    }

    #[test]
    fn unknown_tags_and_bad_values_are_reported() {
        let c = run(
            Edition::SR5,
            json!({"@unique": "x", "somethingnew": "1", "reach": "Banana"}),
            1.0,
            None,
        );
        assert_eq!(c.problems.len(), 2, "{:?}", c.problems);
        assert!(c.problems.iter().any(|p| p.contains("somethingnew")));
        assert!(c.problems.iter().any(|p| p.contains("Banana")));
    }

    #[test]
    fn situational_bonuses_stay_out_of_totals() {
        let c = run(
            Edition::SR5,
            json!({"specificattribute": {"name": "BOD", "val": "1", "condition": "in water"}}),
            1.0,
            None,
        );
        assert_eq!(c.effects.len(), 1);
        assert_eq!(
            attribute_total(&c.effects, "BOD", 2.0, HUMAN, Edition::SR5),
            3
        );
    }

    #[test]
    fn sr4_armor_has_ballistic_and_impact() {
        let c = run(
            Edition::SR4,
            json!({"armor": {"b": "2", "i": "1"}}),
            1.0,
            None,
        );
        assert_eq!((c.effects[0].value, c.effects[0].aug), (2.0, 1.0));
    }

    #[test]
    fn every_supported_tag_really_compiles() {
        for edition in [Edition::SR4, Edition::SR5] {
            let c = run(edition, json!({"notatag": ""}), 1.0, None);
            assert!(c.problems[0].contains("not supported"));
            for tag in [
                "reach",
                "specificskill",
                "enabletab",
                "selecttext",
                "armor",
                "conditionmonitor",
            ] {
                assert_ne!(support(tag, edition), Support::Unsupported);
                let c = run(edition, json!({tag: {"name": "x"}}), 1.0, Some("x"));
                assert!(c.problems.is_empty(), "{tag}: {:?}", c.problems);
            }
        }
    }
}
