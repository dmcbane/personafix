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
};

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
);

macro_rules! rules {
    ($($group:literal { $($rule:ident $label:literal $kind:ident $sr4:expr, $sr5:expr, $min:literal..$max:literal;)* })*) => {
        /// Something a table can decide for itself.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
        #[ts(export)]
        #[serde(rename_all = "snake_case")]
        pub enum Rule { $($($rule,)*)* }

        /// In the order of [`Rule`].
        const ROWS: &[Row] = &[$($((Rule::$rule, $group, $label, $kind, $sr4, $sr5, $min, $max),)*)*];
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
        GradeKarma "Grade of initiation or submersion" Number Is(10), Is(10), 0..1000;
        GradeStepKarma "And more for each grade" Number Is(3), Is(3), 0..100;
        MetamagicKarma "Metamagic or echo beyond one a grade" Number Is(15), Is(15), 0..100;
        EnhancementKarma "Adept enhancement" Number No, Is(2), 0..100;
        PowerPointKarma "Power point of a mystic adept" Number No, Is(5), 0..100;
        SpiritKarma "Service of a spirit or task of a sprite" Number Is(2), Is(1), 0..100;
        FetteringKarma "Keeping a spirit, for each Force" Number No, Is(3), 0..100;
        QualityKarma "Quality, for each point" Number Is(2), Is(1), 0..100;
        DoubleQualities "Qualities cost double in play" Switch No, Is(1), 0..1;
        ContactKarma "Contact, for each point" Number Is(2), Is(1), 0..100;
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
        SkillAtCreation "Highest active skill" Number Is(6), Is(6), 1..99;
        KnowledgeAtCreation "Highest knowledge skill" Number Is(6), Is(6), 1..99;
        GroupAtCreation "Highest skill group" Number Is(4), Is(6), 1..99;
        ArtsAtCreation "Martial arts" Number No, Is(1), 0..99;
        TechniquesAtCreation "Martial arts techniques" Number No, Is(5), 0..99;
        Availability "Highest availability" Number Build, Build, 0..1_000;
        BetaAtCreation "Betaware can be bought" Switch No, Is(0), 0..1;
        DeltaAtCreation "Deltaware can be bought" Switch No, Is(0), 0..1;
        GammaAtCreation "Gammaware can be bought" Switch No, Is(0), 0..1;
        MostForNuyen "Most points or karma turned into nuyen" Number Build, Build, 0..100_000;
        FreeContacts "Free contact points for each Charisma" Number Build, Build, 0..100;
        FreeContactPoints "Free contact points besides" Number Is(0), Is(0), 0..1_000;
        FreeKnowledge "Free knowledge points for each Intuition and Logic" Number Is(3), Is(2), 0..100;
        KnowledgeWithKarma "Free knowledge points when building with karma" Switch Is(0), No, 0..1;
        MetatypePrice "Price of a metatype when building with karma" Percent Is(0), Is(100), 0..1_000;
        KarmaKept "Most karma kept for play" Number Is(5), Is(7), 0..100_000;
        NuyenKept "Most nuyen kept for play" Nuyen No, Is(5_000), 0..100_000_000;
    }
    "In play" {
        SkillInPlay "Highest skill" Number Is(6), Is(12), 1..99;
        RestrictedPrice "Price of restricted items" Percent Is(100), Is(100), 0..10_000;
        ForbiddenPrice "Price of forbidden items" Percent Is(100), Is(100), 0..10_000;
        SpiritPointsByMagic "Free spirits have a power point for each Magic, not Edge" Switch Is(0), No, 0..1;
        EnforceCapacity "Parts have to fit in what they are put in" Switch Is(1), Is(1), 0..1;
    }
    "Body and augmentations" {
        LossLowersMaximum "Lost Essence lowers only the most Magic or Resonance can be" Switch Is(0), Is(0), 0..1;
        IgnoreLimbs "Cyberlimbs don't change the character's attributes" Switch Is(0), Is(0), 0..1;
        LimbCount "Limbs that attributes are averaged over" Number Build, Build, 1..99;
        SkullCounts "A cyberskull counts as a limb" Switch Is(1), Is(1), 0..1;
        TorsoCounts "A cybertorso counts as a limb" Switch Is(1), Is(1), 0..1;
        SkullForSeekers "A cyberskull counts for qualities that reward many cyberlimbs" Switch No, Is(0), 0..1;
        TorsoForSeekers "A cybertorso counts for qualities that reward many cyberlimbs" Switch No, Is(0), 0..1;
        LimbBonus "Most a limb's attribute can be enhanced by" Number No, Is(4), 0..99;
        MoveWithLegs "Two cyberlegs decide how fast the character walks" Switch No, Is(0), 0..1;
    }
    "Combat" {
        Encumbrance "Heavy armor slows the wearer down" Switch Is(1), Is(1), 0..1;
        SingleEncumbrance "Even when it is a single piece" Switch Is(1), No, 0..1;
        StrengthCarriesArmor "Strength helps to carry armor" Switch Is(0), No, 0..1;
        StrengthRecoil "Strength of 6 or more helps against recoil" Switch Is(0), No, 0..1;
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
            Edition::SR6 => No,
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
pub fn problems(values: &BTreeMap<Rule, i32>, edition: Edition) -> Vec<String> {
    let mut out = vec![];
    for (rule, value) in values {
        let (label, min, max) = (rule.label(), rule.row().6, rule.row().7);
        if matches!(rule.usual(edition), Usual::No) {
            out.push(format!("{label}: {edition} has no such rule"));
        } else if rule.within(*value) != *value {
            out.push(format!("{label}: {value} isn't between {min} and {max}"));
        }
    }
    out
}

/// The rules a character is played by.
#[derive(Debug, Clone, Copy)]
pub struct Rules<'a> {
    pub edition: Edition,
    build: Option<&'a BuildSettings>,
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
    pub fn problems(&self, edition: Edition) -> Vec<String> {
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
            for usual in [row.4, row.5] {
                if let Usual::Is(value) = usual {
                    assert_eq!(row.0.within(value), value, "{}", row.2);
                }
            }
            assert!(row.3 != Switch || (row.6, row.7) == (0, 1), "{}", row.2);
        }
        assert!(list(Edition::SR6).is_empty());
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
        assert_eq!(build.house.problems(Edition::SR5).len(), 3);
    }
}
