//! The numbers and yes-or-no rules a table can set for itself, with what the rulebook says. The
//! same list drives the rules engine and the screen where they are edited. Which options of
//! Chummer they stand for is in `docs/parity/house-rules.md`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    build::{BuildMethod, BuildSettings},
    character::{CharacterBase, CharacterDraft},
    edition::Edition,
    house_rules::HouseRules,
    said::{Said, word},
};
use crate::say;

/// How a rule's number is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum RuleKind {
    Number,
    Percent,
    Nuyen,
    /// 0 or 1.
    Switch,
}

/// A rule as the editor shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RuleFact {
    pub rule: Rule,
    pub group: String,
    pub label: String,
    pub kind: RuleKind,
    /// What the rulebook says. None: it depends on how the character is made.
    pub usual: Option<i32>,
    pub min: i32,
    pub max: i32,
}

/// What the rulebook says in an edition.
#[derive(Clone, Copy)]
enum Usual {
    /// The edition doesn't have the rule.
    No,
    Is(i32),
    /// The way of making a character decides.
    Build,
}

use RuleKind::{Number, Nuyen, Percent, Switch};
use Usual::{Build, Is, No};

type Row = (
    Rule,
    &'static str,
    &'static str,
    RuleKind,
    Usual,
    Usual,
    i32,
    i32,
    Usual,
);

/// SR6 comes last and may be left out.
const fn last(all: &[Usual]) -> Usual {
    all[all.len() - 1]
}

macro_rules! rules {
    ($($group:literal { $($rule:ident $label:literal $kind:ident $sr4:expr, $sr5:expr, $min:literal..$max:literal $(, $sr6:expr)?;)* })*) => {
        /// Something a table can decide for itself.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
        #[ts(export)]
        #[serde(rename_all = "snake_case")]
        pub enum Rule { $($($rule,)*)* }

        /// In the order of [`Rule`].
        const ROWS: &[Row] = &[$($((Rule::$rule, $group, $label, $kind, $sr4, $sr5, $min, $max, last(&[No $(, $sr6)?])),)*)*];
    };
}

rules! {
    "Karma prices" {
        AttributeKarma "Attribute, times the new rating" Number Is(5), Is(5), 0..100;
        AttributesFromOne "Price attributes as if every metatype started at 1" Switch Is(0), Is(0), 0..1;
        NewSkillKarma "New active skill" Number Is(4), Is(2), 0..100;
        SkillKarma "Active skill, times the new rating" Number Is(2), Is(2), 0..100;
        NewGroupKarma "New skill group" Number Is(10), Is(5), 0..100;
        GroupKarma "Skill group, times the new rating" Number Is(5), Is(5), 0..100;
        NewKnowledgeKarma "New knowledge skill" Number Is(2), Is(1), 0..100;
        KnowledgeKarma "Knowledge skill, times the new rating" Number Is(1), Is(1), 0..100;
        SpecializationKarma "Specialization" Number Is(2), Is(7), 0..100;
        KnowledgeSpecializationKarma "Specialization of a knowledge skill" Number Is(2), Is(7), 0..100;
        SpellKarma "Spell, ritual or preparation" Number Is(5), Is(5), 0..100;
        NewFormKarma "New complex form" Number Is(2), Is(4), 0..100;
        FormKarma "Complex form, times the new rating" Number Is(1), No, 0..100;
        SkillsoftFormKarma "Skillsoft form, for each rating" Number Is(1), No, 0..100;
        FormOptionKarma "Option of a complex form, for each rating" Number Is(2), No, 0..100;
        FormsLikeSpells "Complex forms cost what a spell does, whatever their rating" Switch Is(0), No, 0..1;
        SpecialAfterLoss "Raise Magic and Resonance from what lost Essence left of them" Switch Is(0), No, 0..1;
        GradeKarma "Grade of initiation or submersion" Number Is(10), Is(10), 0..1000;
        GradeStepKarma "And more for each grade" Number Is(3), Is(3), 0..100;
        MetamagicKarma "Metamagic or echo beyond one a grade" Number Is(15), Is(15), 0..100;
        JoinGroupKarma "Joining a magical group" Number Is(5), No, 0..100;
        LeaveGroupKarma "Leaving a magical group" Number Is(1), No, 0..100;
        EnhancementKarma "Adept enhancement" Number No, Is(2), 0..100;
        PowerPointKarma "Power point of a mystic adept" Number No, Is(5), 0..100;
        SpiritKarma "Service of a spirit or task of a sprite" Number Is(2), Is(1), 0..100;
        FetteringKarma "Keeping a spirit, for each Force" Number No, Is(3), 0..100;
        QualityKarma "Quality, for each point" Number Is(2), Is(1), 0..100;
        DoubleQualities "Qualities cost double in play" Switch No, Is(1), 0..1;
        DoubleBuyOff "Buying off a drawback costs double" Switch No, Is(1), 0..1;
        ContactKarma "Contact, for each point" Number Is(2), Is(1), 0..100;
        EnemyKarma "Enemy, for each point" Number No, Is(1), 0..100;
        ArtKarma "Martial art" Number Is(10), Is(7), 0..100;
        TechniqueKarma "Martial arts technique" Number No, Is(5), 0..100;
        ManeuverKarma "Martial arts maneuver" Number Is(4), No, 0..100;
        ProgramKarma "Program of an A.I." Number No, Is(5), 0..100;
        AdvancedProgramKarma "Advanced program of an A.I." Number No, Is(8), 0..100;
        NuyenPerKarma "Nuyen for a point of karma" Nuyen Is(2_500), Is(2_000), 1..1_000_000;
    }
    "Bonding a focus, for each Force" {
        PowerFocus "Power" Number Is(8), Is(6), 0..100;
        WeaponFocus "Weapon" Number Is(3), Is(3), 0..100;
        CenteringFocus "Centering" Number Is(6), Is(3), 0..100;
        MaskingFocus "Masking" Number Is(6), Is(3), 0..100;
        SpellcastingFocus "Spellcasting" Number Is(4), Is(2), 0..100;
        RitualFocus "Ritual spellcasting" Number No, Is(2), 0..100;
        CounterspellingFocus "Counterspelling" Number Is(3), Is(2), 0..100;
        SustainingFocus "Sustaining" Number Is(2), Is(2), 0..100;
        SummoningFocus "Summoning" Number Is(4), Is(2), 0..100;
        BanishingFocus "Banishing" Number Is(3), Is(2), 0..100;
        BindingFocus "Binding" Number Is(3), Is(2), 0..100;
        AnchoringFocus "Anchoring" Number Is(6), No, 0..100;
        ShieldingFocus "Shielding" Number Is(6), No, 0..100;
        DiviningFocus "Divining" Number Is(6), No, 0..100;
        DowsingFocus "Dowsing" Number Is(6), No, 0..100;
        InfusionFocus "Infusion" Number Is(3), No, 0..100;
        SymbolicLinkFocus "Symbolic link" Number Is(1), No, 0..100;
        AlchemicalFocus "Alchemical" Number No, Is(3), 0..100;
        DisenchantingFocus "Disenchanting" Number No, Is(3), 0..100;
        SignatureFocus "Flexible signature" Number No, Is(3), 0..100;
        ShapingFocus "Spell shaping" Number No, Is(3), 0..100;
        QiFocus "Qi" Number No, Is(2), 0..100;
    }
    "Build point prices" {
        AttributePoints "Level of an attribute" Number Is(10), No, 0..100;
        MaximumPoints "More for the last level of an attribute" Number Is(15), No, 0..100;
        SkillPoints "Level of an active skill" Number Is(4), No, 0..100;
        SpecializationPoints "Specialization" Number Is(2), No, 0..100;
        GroupPoints "Level of a skill group" Number Is(10), No, 0..100;
        KnowledgePoints "Level of a knowledge skill beyond the free ones" Number Is(2), No, 0..100;
        SpellPoints "Spell" Number Is(3), No, 0..100;
        FormPoints "Level of a complex form" Number Is(1), No, 0..100;
        FormOptionPoints "Option of a complex form, for each rating" Number Is(1), No, 0..100;
        FocusPoints "Bonding a focus, for each Force" Number Is(1), No, 0..100;
        SpiritPoints "Service of a spirit or task of a sprite" Number Is(1), No, 0..100;
        ContactPoints "Contact, for each point" Number Is(1), No, 0..100;
        ArtPoints "Level of a martial art" Number Is(5), No, 0..100;
        ManeuverPoints "Martial arts maneuver" Number Is(2), No, 0..100;
        NuyenPerPoint "Nuyen for a build point" Nuyen Is(5_000), No, 1..1_000_000;
    }
    "New characters" {
        QualityLimit "Most points of positive, and of negative, qualities" Number Build, Build, 0..10_000;
        UnlimitedPositive "No limit on positive qualities" Switch Is(0), Is(0), 0..1;
        DoubleBeyondLimit "Positive qualities beyond the limit cost double" Switch No, Is(0), 0..1;
        UnlimitedNegative "No limit on negative qualities" Switch Is(0), Is(0), 0..1;
        NothingBeyondLimit "Negative qualities beyond the limit give nothing" Switch Is(0), Is(0), 0..1;
        AttributesAtMaximum "Attributes that can start at their maximum" Number Is(1), Is(1), 0..10;
        HalfOnAttributes "At most half of the points go to attributes" Switch Is(1), No, 0..1;
        SpecialInHalf "With karma, Edge, Magic and Resonance count for that half" Switch Is(1), No, 0..1;
        SkillAtCreation "Highest active skill" Number Is(6), Is(6), 1..99;
        KnowledgeAtCreation "Highest knowledge skill" Number Is(6), Is(6), 1..99;
        GroupAtCreation "Highest skill group" Number Is(4), Is(6), 1..99;
        ArtsAtCreation "Martial arts" Number No, Is(1), 0..99;
        TechniquesAtCreation "Martial arts techniques" Number No, Is(5), 0..99;
        Availability "Highest availability" Number Build, Build, 0..1_000;
        BetaAtCreation "Betaware can be bought" Switch No, Is(0), 0..1;
        DeltaAtCreation "Deltaware can be bought" Switch No, Is(0), 0..1;
        GammaAtCreation "Gammaware can be bought" Switch No, Is(0), 0..1;
        GreyAtCreation "Greyware can be bought" Switch No, Is(1), 0..1;
        OmegaAtCreation "Omegaware can be bought" Switch No, Is(1), 0..1;
        PointsOnTop "Points pay the last levels of an attribute, and karma the ones below" Switch No, Is(0), 0..1;
        MinimumBelowNothing "Attributes can start below nothing" Switch No, Is(0), 0..1;
        SecondMagic "Mystic adepts have a second Magic for their powers" Switch No, Is(0), 0..1;
        Enemies "Enemies give karma" Switch No, Is(0), 0..1;
        EnemiesInLimit "Enemies count to the most negative qualities" Switch No, Is(1), 0..1;
        MostForNuyen "Most points or karma turned into nuyen" Number Build, Build, 0..100_000;
        FreeContacts "Free contact points for each Charisma" Number Build, Build, 0..100;
        FreeContactPoints "Free contact points besides" Number Is(0), Is(0), 0..1_000;
        ContactsWithBonuses "Bonuses to Charisma count for free contact points" Switch No, Is(0), 0..1;
        KnowledgeWithBonuses "Bonuses to Intuition and Logic count for free knowledge points" Switch No, Is(0), 0..1;
        FreeKnowledge "Free knowledge points for each Intuition and Logic" Number Is(3), Is(2), 0..100;
        KnowledgeWithKarma "Free knowledge points when building with karma" Switch Is(0), No, 0..1;
        MetatypePrice "Price of a metatype when building with karma" Percent Is(0), Is(100), 0..1_000;
        SkillsAboveGroup "Skills can be raised above their group" Switch Is(0), Is(1), 0..1;
        PointsAboveGroup "Skill points can raise them there" Switch No, Is(0), 0..1;
        PointsForSpecialization "Skill points buy specializations of skills learned with karma" Switch No, Is(0), 0..1;
        KarmaKept "Most karma kept for play" Number Is(5), Is(7), 0..100_000;
        NuyenKept "Most nuyen kept for play" Nuyen No, Is(5_000), 0..100_000_000;
    }
    "In play" {
        SkillInPlay "Highest skill" Number Is(6), Is(12), 1..99, Is(9);
        SpecializationBreaksGroup "A specialization breaks a skill group" Switch Is(1), Is(1), 0..1;
        Regroup "Skills that are equal again count as a group again" Switch Is(0), Is(1), 0..1;
        PowerPointsInPlay "Mystic adepts can buy power points in play" Switch No, Is(0), 0..1;
        EqualSkillsAsGroup "Skills of a group that are raised together cost what the group would" Switch No, Is(0), 0..1;
        ArtSpecializations "Martial arts give the specializations they allow for nothing" Switch No, Is(0), 0..1;
        FreeSpecializations "A skill can have any number of specializations, without an expertise first" Switch No, No, 0..1, Is(0);
        AlternateMystics "There is another kind of mystic adept, who only has Sorcery but gains power points with Magic" Switch No, No, 0..1, Is(0);
        Transhumanism "The mundane can train to bear more augmentations, in grades" Switch No, No, 0..1, Is(0);
        LateAwakening "The mundane can awaken or emerge in play" Switch No, No, 0..1, Is(0);
        BurningOut "Who loses the last of Magic or Resonance is mundane for good" Switch No, No, 0..1, Is(0);
        StrengthForAgility "Close Combat can be rolled with Strength instead of Agility" Switch No, No, 0..1, Is(0);
        StrongDamage "Strength 7 adds 1 to melee damage, Strength 10 adds 2" Switch No, No, 0..1, Is(0);
        StrongRecoil "Strength 7 takes 1 off the recoil of firing modes, Strength 10 takes 2" Switch No, No, 0..1, Is(0);
        SixMinorActions "A turn can start with 6 Minor Actions instead of 5" Switch No, No, 0..1, Is(0);
        StackingGland "A gland that raises several attributes adds to every other augmentation" Switch No, No, 0..1, Is(0);
        TwitchyReflexes "Bonus dice for initiative are taken from social and careful tests" Switch No, No, 0..1, Is(0);
        ArmorStuns "Armor turns part of the Physical damage into Stun" Switch No, No, 0..1, Is(0);
        LifestyleHealing "The lifestyle changes natural healing" Switch No, No, 0..1, Is(0);
        HealingPorts "Skill with implants makes treating the augmented easier" Switch No, No, 0..1, Is(0);
        BiowareHeals "Bioware doesn't make healing harder" Switch No, No, 0..1, Is(0);
        EdgeByScene "Edge is back at the attribute with every scene, not every session" Switch No, No, 0..1, Is(0);
        EdgePerTest "Up to 3 Edge can be gained for each test, instead of 2 in a round" Switch No, No, 0..1, Is(0);
        EdgeBank "Edge above what someone can gain goes into a bank for the whole team until the round ends" Switch No, No, 0..1, Is(0);
        EdgeAsDice "Edge can be taken as a die more, and Edge actions paid with dice" Switch No, No, 0..1, Is(0);
        CheapEdge "Qualities for less than 8 karma only give Edge for skill tests, where it is used or lost" Switch No, No, 0..1, Is(0);
        EdgeActions "There are more Edge actions, and a quality for debates" Switch No, No, 0..1, Is(0);
        Bleeding "Who takes more Physical damage at once than their Body bleeds" Switch No, No, 0..1, Is(0);
        DeathsDoor "Overflow damage kills after as many rounds as Body, unless someone helps" Switch No, No, 0..1, Is(0);
        BetterAspected "Aspected magicians can do more: a reagent against drain, or preparations in batches" Switch No, No, 0..1, Is(0);
        AddictionTests "Drugs taken again within two weeks ask for a test against addiction" Switch No, No, 0..1, Is(0);
        SinKinds "SINs are national, corporate or criminal, each a quality of its own" Switch No, No, 0..1, Is(0);
        WorkForKarma "Karma can be turned into nuyen in play, and nuyen into karma" Switch No, No, 0..1, Is(0);
        KarmaToNuyen "Nuyen for a point of karma when working for the Man" Nuyen No, Is(2_000), 1..1_000_000, Is(2_000);
        NuyenToKarma "Nuyen for a point of karma when working for the people" Nuyen No, Is(2_000), 1..1_000_000, Is(2_000);
        AwarenessFromName "Street cred and notoriety add to public awareness" Switch Is(1), Is(0), 0..1;
        FreeGrids "Lifestyles come with grids even without the book that has them" Switch No, Is(0), 0..1;
        LicenseForThings "Licences are for one thing the character has" Switch No, Is(0), 0..1;
        BonusCap "Bonuses raise a skill by at most half of it" Switch Is(1), No, 0..1;
        PoolCap "Skill dice stop at 20, or twice attribute and skill if that is more" Switch Is(0), No, 0..1;
        UntrainedBonuses "Bonuses count for untrained tests" Switch Is(0), No, 0..1;
        RestrictedPrice "Price of restricted items" Percent Is(100), Is(100), 0..10_000;
        ForbiddenPrice "Price of forbidden items" Percent Is(100), Is(100), 0..10_000;
        SpiritPointsByMagic "Free spirits have a power point for each Magic, not Edge" Switch Is(0), No, 0..1;
        SustainDice "Dice lost for each spell or complex form that is kept up" Number Is(2), Is(2), 0..20;
        HigherStacks "Stacked foci can have more than Force 6 together" Switch Is(0), Is(0), 0..1;
        SpiritForceWithBonuses "Bonuses to Magic count for the Force of spirits" Switch No, Is(0), 0..1;
        InitiationAtCreation "New characters can initiate or submerge" Switch No, Is(0), 0..1;
        TechnomancerSchooling "Schooling makes submersion cheaper too" Switch No, Is(0), 0..1;
        SpiritForceByTotal "Mystic adepts can call spirits by all of their Magic, not only what isn't in powers" Switch Is(0), No, 0..1;
        BoundSpirits "Bound spirits for each Charisma" Number Is(1), Is(1), 0..100;
        RegisteredSprites "Registered sprites for each Charisma" Number Is(1), Is(1), 0..100;
        SpritesByLogic "Logic, not Charisma, counts for sprites" Switch Is(0), Is(0), 0..1;
        IgnoreRequirements "Anything can be taken, whatever it needs, rules out or how often" Switch Is(0), Is(0), 0..1;
        IgnoreArts "Arts aren't needed for what builds on them" Switch No, Is(0), 0..1;
        MoreImprovedAbility "Improved Ability goes to one and a half times the skill, not half" Switch No, Is(0), 0..1;
        ExtendAnyDetection "Any detection spell can be extended" Switch Is(0), No, 0..1;
        AutosoftForms "Technomancers can learn autosofts" Switch Is(0), No, 0..1;
        FormsWithAttribute "Complex forms are rolled with an attribute, not their rating" Switch Is(0), No, 0..1;
        EnforceCapacity "Parts have to fit in what they are put in" Switch Is(1), Is(1), 0..1;
        Overmodify "Weapons and vehicles take more mods than they have slots, at twice the price" Switch Is(0), No, 0..1;
    }
    "Body and augmentations" {
        CyberadeptRecovers "Cyberadepts win back Resonance lost to cyberware" Switch No, Is(1), 0..1;
        LossLowersMaximum "Lost Essence lowers only the most Magic or Resonance can be" Switch Is(0), Is(0), 0..1;
        IgnoreLimbs "Cyberlimbs don't change the character's attributes" Switch Is(0), Is(0), 0..1;
        LimbCount "Limbs that attributes are averaged over" Number Build, Build, 1..99;
        SkullCounts "A cyberskull counts as a limb" Switch Is(1), Is(1), 0..1;
        TorsoCounts "A cybertorso counts as a limb" Switch Is(1), Is(1), 0..1;
        SkullForSeekers "A cyberskull counts for qualities that reward many cyberlimbs" Switch No, Is(0), 0..1;
        TorsoForSeekers "A cybertorso counts for qualities that reward many cyberlimbs" Switch No, Is(0), 0..1;
        LimbBonus "Most a limb's attribute can be enhanced by" Number No, Is(4), 0..99;
        EssenceDecimals "Decimals that the Essence of each augmentation is rounded to" Number Is(2), Is(2), 0..6;
        EssenceDiscount "Augmentations can be bought with less Essence" Switch Is(0), No, 0..1;
        CustomTransgenics "Bioware can be bought as transgenics" Switch Is(0), No, 0..1;
        BiowareSuites "Suites of bioware can be bought" Switch Is(0), Is(0), 0..1;
        MoveWithLegs "Two cyberlegs decide how fast the character walks" Switch No, Is(0), 0..1;
    }
    "Carrying" {
        CarryPerStrength "Kilograms that can be carried for each Strength" Number No, Is(10), 0..1_000;
        LiftPerStrength "Kilograms that can be lifted for each Strength" Number No, Is(15), 0..1_000;
        LoadStep "Kilograms beyond that for each step of what follows" Number No, Is(15), 1..1_000;
        LoadLimit "Taken from the Physical limit" Number No, Is(1), 0..100;
        LoadSpeed "Taken from speed" Percent No, Is(0), 0..100;
        LoadAgility "Taken from Agility" Number No, Is(0), 0..100;
        LoadReaction "Taken from Reaction" Number No, Is(0), 0..100;
        LoadDice "Dice taken from every test" Number No, Is(0), 0..100;
    }
    "Vehicles and the Matrix" {
        DroneArmor "Most armor of a drone, as a share of its Body and Armor; 0 for no limit" Percent No, Is(100), 0..10_000;
        DronePilot "A drone's Pilot stops at twice what it was sold with" Switch No, Is(0), 0..1;
        AverageSensor "A vehicle's Sensor is the average of the functions in it" Switch Is(0), No, 0..1;
        Modernize "Obsolescent vehicles can be modernized, not only obsolete ones" Switch Is(0), No, 0..1;
        CrowdedCommlink "Running programs lower Response" Switch Is(1), No, 0..1;
        ErgonomicPrograms "Ergonomic programs don't count for that" Switch Is(1), No, 0..1;
        CopyProtection "Programs are bought with copy protection" Switch Is(1), No, 0..1;
        Registration "Programs are bought registered" Switch Is(1), No, 0..1;
    }
    "Combat" {
        Encumbrance "Heavy armor slows the wearer down" Switch Is(1), Is(1), 0..1;
        SingleEncumbrance "Even when it is a single piece" Switch Is(1), No, 0..1;
        StrengthCarriesArmor "Strength helps to carry armor" Switch Is(0), No, 0..1;
        StrengthRecoil "Strength of 6 or more helps against recoil" Switch Is(0), No, 0..1;
        RecoilGroups "Of the recoil parts of one kind only the best counts" Switch Is(1), Is(1), 0..1;
        MoreDamage "More damage from every weapon" Number Is(0), Is(0), 0..20;
        UnarmedForWeapons "Bonuses to unarmed damage count for weapons of that skill" Switch No, Is(0), 0..1;
        ArmorWears "Armor can be damaged" Switch Is(0), Is(0), 0..1;
        AddedPastStrength "Armor worn over other armor counts beyond Strength" Switch No, Is(0), 0..1;
        ArmorRoom "Armor without a capacity takes only so much" Switch Is(0), No, 0..1;
        SuitRoom "Armor with a capacity takes only that" Switch Is(0), No, 0..1;
        AstralDice "Dice of astral initiative" Number No, Is(3), 1..99;
        AstralDiceMost "Most dice of astral initiative" Number No, Is(5), 1..99;
        InitiativeDiceLeast "Fewest initiative dice" Number Is(1), Is(1), 1..99;
        InitiativeDiceMost "Most initiative dice" Number Is(5), Is(5), 1..99;
        ColdSimDice "Initiative dice in cold sim" Number No, Is(3), 1..99;
        ColdSimDiceMost "Most initiative dice in cold sim" Number No, Is(5), 1..99;
        HotSimDice "Initiative dice in hot sim" Number No, Is(4), 1..99;
        HotSimDiceMost "Most initiative dice in hot sim" Number No, Is(5), 1..99;
    }
}

impl Rule {
    fn row(self) -> &'static Row {
        &ROWS[self as usize]
    }

    fn usual(self, edition: Edition) -> Usual {
        match edition {
            Edition::SR4 => self.row().4,
            Edition::SR5 => self.row().5,
            Edition::SR6 => self.row().8,
        }
    }

    pub fn label(self) -> &'static str {
        self.row().2
    }

    /// Nothing outside of this counts, whatever a file says.
    fn within(self, value: i32) -> i32 {
        value.clamp(self.row().6, self.row().7)
    }
}

/// The rules an edition has, in groups that follow each other.
pub fn list(edition: Edition) -> Vec<RuleFact> {
    let rows = ROWS
        .iter()
        .filter(|r| !matches!(r.0.usual(edition), Usual::No));
    let facts = rows.map(|r| RuleFact {
        rule: r.0,
        group: r.1.to_string(),
        label: r.2.to_string(),
        kind: r.3,
        usual: match r.0.usual(edition) {
            Usual::Is(value) => Some(value),
            _ => None,
        },
        min: r.6,
        max: r.7,
    });
    facts.collect()
}

/// What is wrong with a set of values, worded for display.
pub fn problems(values: &BTreeMap<Rule, i32>, edition: Edition) -> Vec<Said> {
    let mut out = vec![];
    for (rule, value) in values {
        let (label, min, max) = (word(rule.label()), rule.row().6, rule.row().7);
        if matches!(rule.usual(edition), Usual::No) {
            out.push(say!(
                "{label}: {edition} has no such rule",
                label,
                edition = edition.to_string()
            ));
        } else if rule.within(*value) != *value {
            out.push(say!(
                "{label}: {value} isn't between {min} and {max}",
                label,
                value,
                min,
                max
            ));
        }
    }
    out
}

/// The rules a character is played by.
#[derive(Debug, Clone, Copy)]
pub struct Rules<'a> {
    pub edition: Edition,
    pub(crate) build: Option<&'a BuildSettings>,
}

/// The rulebook's.
impl From<Edition> for Rules<'_> {
    fn from(edition: Edition) -> Self {
        Rules {
            edition,
            build: None,
        }
    }
}

impl<'a> Rules<'a> {
    pub fn new(edition: Edition, build: Option<&'a BuildSettings>) -> Self {
        Rules { edition, build }
    }

    /// What the table, or else the way the character is made, says instead of the rulebook.
    fn changed(self, rule: Rule) -> Option<i32> {
        let build = self.build?;
        let own = build.house.rules.get(&rule);
        own.or_else(|| build.rules.get(&rule))
            .map(|v| rule.within(*v))
    }

    pub fn get(self, rule: Rule) -> i32 {
        match rule.usual(self.edition) {
            // Another edition's rule means nothing here.
            Usual::No => 0,
            Usual::Is(value) => self.changed(rule).unwrap_or(value),
            Usual::Build => self.changed(rule).unwrap_or_else(|| self.as_built(rule)),
        }
    }

    /// Whether the edition has the rule.
    pub fn has(self, rule: Rule) -> bool {
        !matches!(rule.usual(self.edition), Usual::No)
    }

    /// What holds for each rule the edition has.
    pub fn all(self) -> BTreeMap<Rule, i32> {
        let mine = ROWS.iter().map(|r| r.0).filter(|r| self.has(*r));
        mine.map(|rule| (rule, self.get(rule))).collect()
    }

    /// What an attribute starts at when its metatype and qualities say `minimum`.
    pub(crate) fn least(self, minimum: f64) -> f64 {
        match self.edition == Edition::SR5 && !self.on(Rule::MinimumBelowNothing) {
            true => minimum.max(0.0),
            false => minimum,
        }
    }

    pub(crate) fn exchange(self) -> Option<[i32; 2]> {
        // SR6 has it only as an option (Companion p. 153).
        let has = match self.edition {
            Edition::SR6 => self.on(Rule::WorkForKarma),
            _ => self.has(Rule::KarmaToNuyen),
        };
        has.then(|| [Rule::KarmaToNuyen, Rule::NuyenToKarma].map(|r| self.get(r)))
    }

    pub fn on(self, rule: Rule) -> bool {
        self.get(rule) != 0
    }

    /// Dice for the initiative of the body, held within what the table allows.
    pub fn initiative_dice(self, dice: i32) -> u8 {
        let most = self.get(Rule::InitiativeDiceMost);
        dice.min(most).max(self.get(Rule::InitiativeDiceLeast)) as u8
    }

    /// SR5: dice for cold sim, with `more` from elsewhere.
    pub fn cold_sim(self, more: i32) -> i32 {
        let dice = self.get(Rule::ColdSimDice) + more;
        dice.min(self.get(Rule::ColdSimDiceMost))
    }

    pub fn astral_dice(self) -> i32 {
        self.get(Rule::AstralDice)
            .min(self.get(Rule::AstralDiceMost))
    }

    pub fn hot_sim(self, more: i32) -> i32 {
        let dice = self.get(Rule::HotSimDice) + more;
        dice.min(self.get(Rule::HotSimDiceMost))
    }

    /// Karma for a grade of initiation or submersion, before anything makes it cheaper.
    pub fn grade(self, grade: u8) -> i32 {
        self.get(Rule::GradeKarma) + self.get(Rule::GradeStepKarma) * i32::from(grade)
    }

    /// Magic or Resonance once Essence is lost. `usual` is what the rulebook makes of it.
    pub fn after_loss(self, value: u8, grades: usize, loss: u8, usual: impl Fn() -> u8) -> u8 {
        if !self.on(Rule::LossLowersMaximum) {
            return usual();
        }
        let most = 6 + u8::try_from(grades).unwrap_or(u8::MAX - 6).min(u8::MAX - 6);
        value.min(most.saturating_sub(loss))
    }

    /// Karma for each point of a quality taken in play. `single`: one that never costs double.
    pub fn quality_in_play(self, single: bool) -> i32 {
        let each = self.get(Rule::QualityKarma);
        match self.edition {
            // The price in karma is twice the one in build points already.
            Edition::SR4 if single => (each + 1) / 2,
            Edition::SR4 => each,
            _ if single || !self.on(Rule::DoubleQualities) => each,
            _ => 2 * each,
        }
    }

    /// Karma for each point of a drawback bought off in play.
    pub fn buying_off(self) -> i32 {
        let double = self.edition == Edition::SR5 && self.on(Rule::DoubleBuyOff);
        self.get(Rule::QualityKarma) * if double { 2 } else { 1 }
    }

    fn as_built(self, rule: Rule) -> i32 {
        let standard;
        let build = match self.build {
            Some(build) => build,
            None => {
                standard = BuildSettings::standard(self.edition);
                &standard
            }
        };
        match rule {
            Rule::QualityLimit => build.quality_limit,
            Rule::Availability => build.max_availability,
            Rule::FreeContacts => build.contact_multiplier,
            Rule::LimbCount => i32::try_from(build.limb_count).unwrap_or(i32::MAX),
            Rule::MostForNuyen => match (self.edition, build.method) {
                (Edition::SR4, BuildMethod::Karma) => 100,
                (Edition::SR4, _) => 50,
                _ => build.max_nuyen_karma,
            },
            _ => 0,
        }
    }
}

impl CharacterBase {
    pub fn rules(&self) -> Rules<'_> {
        Rules::new(self.edition, self.build.as_ref())
    }
}

impl CharacterDraft {
    pub fn rules(&self) -> Rules<'_> {
        Rules::new(self.edition, self.build.as_ref())
    }
}

impl HouseRules {
    /// What can't be used of it, worded for display.
    pub fn problems(&self, edition: Edition) -> Vec<Said> {
        problems(&self.rules, edition)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_is_in_its_place_and_its_usual_value_is_allowed() {
        for (at, row) in ROWS.iter().enumerate() {
            assert_eq!(row.0 as usize, at, "{}", row.2);
            for usual in [row.4, row.5, row.8] {
                if let Usual::Is(value) = usual {
                    assert_eq!(row.0.within(value), value, "{}", row.2);
                }
            }
            assert!(row.3 != Switch || (row.6, row.7) == (0, 1), "{}", row.2);
        }
        // SR6's switches are all optional rules, which a table has to ask for.
        let sixth = list(Edition::SR6);
        assert!(!sixth.is_empty());
        let switches = sixth.iter().filter(|f| f.kind == Switch);
        assert!(switches.map(|f| f.usual).all(|usual| usual == Some(0)));
    }

    #[test]
    fn what_the_table_says_goes_before_what_the_build_says() {
        let mut build = BuildSettings::standard(Edition::SR5);
        let get = |build: &BuildSettings, rule| Rules::new(Edition::SR5, Some(build)).get(rule);
        assert_eq!(get(&build, Rule::QualityLimit), 25);
        assert_eq!(get(&build, Rule::KnowledgeSpecializationKarma), 7);
        build.rules = [(Rule::KnowledgeSpecializationKarma, 3)].into();
        assert_eq!(get(&build, Rule::KnowledgeSpecializationKarma), 3);
        build.house.rules = [
            (Rule::KnowledgeSpecializationKarma, 4),
            (Rule::QualityLimit, 9),
        ]
        .into();
        assert_eq!(get(&build, Rule::KnowledgeSpecializationKarma), 4);
        assert_eq!(get(&build, Rule::QualityLimit), 9);
    }

    #[test]
    fn values_a_file_cannot_have_are_held_back_and_named() {
        let mut build = BuildSettings::standard(Edition::SR5);
        build.house.rules = [
            (Rule::NuyenPerKarma, 0),
            (Rule::SkillInPlay, i32::MAX),
            (Rule::FocusPoints, 2),
        ]
        .into();
        let rules = Rules::new(Edition::SR5, Some(&build));
        assert_eq!(rules.get(Rule::NuyenPerKarma), 1);
        assert_eq!(rules.get(Rule::SkillInPlay), 99);
        assert_eq!(rules.get(Rule::FocusPoints), 0);
        let problems = build.house.problems(Edition::SR5);
        assert_eq!(problems.len(), 3);
        let label = word(Rule::NuyenPerKarma.label());
        assert!(
            problems
                .iter()
                .any(|p| p.args().get("label") == Some(&label))
        );
    }
}
