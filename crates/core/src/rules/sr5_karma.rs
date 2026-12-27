//! What an SR5 character in creation costs, in points and in karma.
//!
//! Ratings in a draft are final values. The levels bought with karma are recorded beside them; the
//! rest, less anything free, was bought with priority points. A karma build has no points, so there
//! everything that isn't free is karma.

use crate::model::said::k;
use crate::model::{
    attributes::{Attributes, RacialLimits},
    build::{BuildMethod, BuildSettings},
    character::{CharacterBase, CharacterDraft},
    life_modules::{LifeModule, ModuleGrant},
    magic::MagicTradition,
    qualities::{Quality, QualityType},
    rule_table::Rule,
    skills::{Skill, SkillGroup, Specialization},
};

use super::{martial_arts, sr5::SR5Rules, sr5_priority, traits::CharacterRules};
use crate::engine::{
    ai, critter,
    effects::{Effect, EffectKind, total},
    learning::{self, Trait, exact_cost, round_up},
    magic, natural_magic,
    people::contacts,
    qualities::{is_free, metagenic_limit},
    resonance::{self, SpecialLoss},
    two_forms,
};

/// `value` percent, rounded up.
fn percent(value: i32, percent: i32) -> i32 {
    round_up(f64::from(value * percent) / 100.0)
}

/// How a rating was paid for, apart from what came free.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Levels {
    points: i32,
    karma: i32,
}

/// The accounts of a draft. Points are what was used, not what is left.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Accounts {
    pub attribute_points: i32,
    pub special_points: i32,
    pub skill_points: i32,
    pub group_points: i32,
    pub knowledge_points: i32,
    pub knowledge_pool: i32,
    pub contact_points: i32,
    pub contact_pool: i32,
    /// Qualities that count to the limit.
    pub positive_qualities: i32,
    pub negative_qualities: i32,
    /// A changeling's mutations, which are balanced against each other.
    pub metagenic_positive: i32,
    pub metagenic_negative: i32,
    /// Nuyen from priority and karma together.
    pub nuyen: i64,
    /// Karma by what it was spent on: key, label and amount. Negative: gained.
    pub karma: Vec<(&'static str, &'static str, i32)>,
}

impl Accounts {
    pub fn karma_spent(&self) -> i32 {
        self.karma.iter().map(|(_, _, karma)| karma).sum()
    }

    pub fn karma_on(&self, key: &str) -> i32 {
        let lines = self.karma.iter().filter(|(k, _, _)| *k == key);
        lines.map(|(_, _, karma)| karma).sum()
    }
}

/// True for builds without priorities, where everything is bought with karma.
pub fn is_point_buy(build: &BuildSettings) -> bool {
    matches!(build.method, BuildMethod::Karma | BuildMethod::LifeModules)
}

/// Magic or Resonance before points and karma. None: the character has neither.
pub fn special_start(base: &CharacterBase, build: &BuildSettings) -> Option<u8> {
    let Some(tradition) = base.magic_tradition else {
        // One recorded is what a talent's priority gave on top of it.
        let recorded = base.purchases.special_start;
        return recorded.or_else(|| Some(natural_magic::of(base)?.start));
    };
    let priority = base.priority_selection.as_ref();
    base.purchases.special_start.or_else(|| {
        if is_point_buy(build) {
            return Some(1);
        }
        sr5_priority::starting_magic(priority?.magic_or_resonance, tradition)
    })
}

/// Magic or Resonance once Essence is lost. The loss comes off the starting value, which can't go
/// below 0, so levels bought on top of it are kept.
pub fn special_after_loss(value: u8, start: u8, loss: u8) -> u8 {
    let start = start.min(value);
    start.saturating_sub(loss) + (value - start)
}

pub fn accounts(
    draft: &CharacterDraft,
    limits: &RacialLimits,
    build: &BuildSettings,
    losses: SpecialLoss,
    metatype_karma: i32,
) -> Accounts {
    // A shapeshifter is made as the animal (Run Faster p. 102): that is what attributes cost, and
    // how many contacts and how much knowledge come free.
    let animal = two_forms::made_as_animal(draft);
    let draft = animal.as_ref().unwrap_or(draft);
    let own = animal.as_ref().and_then(|a| a.racial_limits.as_ref());
    let limits = own.unwrap_or(limits);
    let calc = Calculator {
        draft,
        limits,
        point_buy: is_point_buy(build),
        build,
        losses,
        effects: learning::effects_of(draft),
    };
    let mut out = Accounts::default();
    out.karma.push(("metatype", k("Metatype"), metatype_karma));
    if build.method == BuildMethod::LifeModules {
        let modules = calc.modules().map(|m| m.karma).sum();
        out.karma.push(("life_modules", k("Life modules"), modules));
    }
    calc.attributes(&mut out);
    calc.skills(&mut out);
    calc.knowledge(&mut out);
    calc.qualities_and_magic(&mut out);
    calc.contacts(&mut out);
    calc.nuyen(&mut out);
    let arts = martial_arts::cost(&draft.items, &calc.effects, draft.rules(), true);
    out.karma.push(("martial_arts", k("Martial arts"), arts));
    // Older imported characters have what an art cost here as well.
    let listed = |name: &str| {
        draft
            .items
            .iter()
            .any(|i| i.kind == martial_arts::ART && i.name == name)
    };
    let other = draft.purchases.other.iter();
    let other = other.filter(|o| !(o.kind == "Martial art" && listed(&o.name)));
    let other = other.map(|o| o.karma).sum();
    out.karma.push(("other", k("Other"), other));
    out
}

/// The key the second Magic of a mystic adept is recorded by.
const ADEPT_MAGIC: &str = "adept_magic";

struct Calculator<'a> {
    draft: &'a CharacterDraft,
    limits: &'a RacialLimits,
    build: &'a BuildSettings,
    point_buy: bool,
    /// Magic or Resonance lost with Essence.
    losses: SpecialLoss,
    effects: Vec<Effect>,
}

impl Calculator<'_> {
    /// None in builds without them.
    fn modules(&self) -> impl Iterator<Item = &LifeModule> {
        let used = self.build.method == BuildMethod::LifeModules;
        let all = self.draft.purchases.life_modules.iter();
        all.filter(move |_| used)
    }

    fn has_quality(&self, name: &str) -> bool {
        self.draft.qualities.iter().any(|q| q.name == name)
    }

    /// Splits levels that weren't free into points and karma.
    fn split(&self, bought: i32, karma: u8) -> Levels {
        let bought = bought.max(0);
        let karma = if self.point_buy {
            bought
        } else {
            i32::from(karma).min(bought)
        };
        Levels {
            points: bought - karma,
            karma,
        }
    }

    fn attributes(&self, out: &mut Accounts) {
        let (a, l) = (&self.draft.attributes, self.limits);
        let mut karma = 0;
        for (name, value, limit) in [
            ("body", a.body, l.body),
            ("agility", a.agility, l.agility),
            ("reaction", a.reaction, l.reaction),
            ("strength", a.strength, l.strength),
            ("willpower", a.willpower, l.willpower),
            ("logic", a.logic, l.logic),
            ("intuition", a.intuition, l.intuition),
            ("charisma", a.charisma, l.charisma),
        ] {
            let (levels, cost) = self.attribute(name, value, limit, 0);
            out.attribute_points += levels.points;
            karma += cost;
        }
        let (levels, cost) = self.attribute("edge", a.edge, l.edge, 0);
        out.special_points += levels.points;
        karma += cost;
        let start = special_start(&self.draft.as_base(), self.build);
        for (name, value, loss) in [
            ("magic", a.magic, self.losses.magic),
            ("resonance", a.resonance, self.losses.resonance),
        ] {
            if let (Some(start), Some(value)) = (start, value) {
                let range = (start, start.max(6));
                let (levels, cost) = self.attribute(name, value, range, loss.into());
                out.special_points += levels.points;
                karma += cost;
            }
        }
        if let (Some(start), Some(value)) = (start, self.adept_magic()) {
            let range = (start, start.max(6));
            let loss = self.losses.magic.into();
            let (levels, cost) = self.attribute(ADEPT_MAGIC, value.max(start), range, loss);
            out.special_points += levels.points;
            karma += cost;
        }
        if let (Some(value), Some((min, max))) = (a.depth, l.depth) {
            let priority = self.draft.priority_selection.as_ref();
            let given = priority.filter(|_| !self.point_buy);
            let start = given.map_or(min, |p| sr5_priority::starting_depth(p.magic_or_resonance));
            let (levels, cost) = self.attribute("depth", value, (start, max.max(start)), 0);
            out.special_points += levels.points;
            karma += cost;
        }
        out.karma.push(("attributes", k("Attributes"), karma));
    }

    /// The second Magic of a mystic adept, if the table has it.
    fn adept_magic(&self) -> Option<u8> {
        let mystic = self.draft.magic_tradition == Some(MagicTradition::MysticAdept);
        let has = mystic && self.rule(Rule::SecondMagic) != 0;
        has.then(|| {
            let now = SR5Rules.apply_improvements(&self.draft.as_base(), &[]);
            magic::adept_points(&now) as u8
        })
    }

    /// Each level costs 5 karma times its value. Karma goes on top of points and free levels.
    fn attribute(&self, name: &str, value: u8, (min, max): (u8, u8), loss: i32) -> (Levels, i32) {
        let recorded =
            |map: &std::collections::BTreeMap<String, u8>| map.get(name).copied().unwrap_or(0);
        let free = recorded(&self.draft.purchases.attribute_free).min(max.saturating_sub(min));
        let bought = i32::from(value) - i32::from(min) - i32::from(free);
        let levels = self.split(bought, recorded(&self.draft.purchases.attribute_karma));
        let special = matches!(name, "edge" | "magic" | ADEPT_MAGIC | "resonance");
        let from_one = !special && self.rule(Rule::AttributesFromOne) != 0;
        let start = if from_one { min.min(1) } else { min };
        let below = match self.rule(Rule::PointsOnTop) {
            0 => levels.points,
            _ => 0,
        };
        let base = (i32::from(start) - loss).max(0) + i32::from(free) + below;
        let code = match name {
            "body" => "BOD",
            "agility" => "AGI",
            "reaction" => "REA",
            "strength" => "STR",
            "willpower" => "WIL",
            "logic" => "LOG",
            "intuition" => "INT",
            "charisma" => "CHA",
            "edge" => "EDG",
            "magic" | ADEPT_MAGIC => "MAG",
            "depth" => "DEP",
            _ => "RES",
        };
        let cost = self.karma(Trait::Attribute(code), base, base + levels.karma);
        (levels, round_up(cost).max(0))
    }

    fn rule(&self, rule: Rule) -> i32 {
        self.draft.rules().get(rule)
    }

    /// Karma for these levels, before rounding.
    fn karma(&self, what: Trait, from: i32, to: i32) -> f64 {
        exact_cost(what, from, to, &self.effects, self.draft.rules(), false)
    }

    /// What bonuses make of a category's price, in percent.
    fn percent(&self, kind: EffectKind, category: &str) -> i32 {
        learning::percent(kind, category, &self.effects, false)
    }

    /// Karma for this many specializations, before rounding.
    fn specialization_karma(&self, each: Rule, category: &str, count: i32) -> f64 {
        let percent = self.percent(EffectKind::SpecializationKarmaPercent, category);
        f64::from(count * self.rule(each) * percent) / 100.0
    }

    fn group_of(&self, skill: &str) -> Option<&SkillGroup> {
        let mut groups = self.draft.skill_groups.iter();
        groups.find(|g| g.skills.iter().any(|s| s == skill))
    }

    /// How many were bought with points and with karma.
    fn specializations(&self, all: &[Specialization], with_karma: bool) -> Levels {
        let mut out = Levels::default();
        for spec in all.iter().filter(|s| !s.free) {
            if spec.karma || with_karma || self.point_buy {
                out.karma += 1;
            } else {
                out.points += 1;
            }
        }
        out
    }

    fn skills(&self, out: &mut Accounts) {
        let mut karma = 0;
        for skill in &self.draft.skills {
            let (points, cost) = self.skill(skill);
            let price = self.percent(EffectKind::CategoryPointPercent, &skill.category);
            out.skill_points += percent(points, price);
            karma += round_up(cost).max(0);
        }
        karma += self.raised_together();
        out.karma.push(("skills", k("Skills"), karma));

        let mut karma = 0;
        for group in &self.draft.skill_groups {
            let bought = i32::from(group.rating) - i32::from(group.free);
            let levels = self.split(bought, group.karma);
            out.group_points += levels.points;
            // Karma levels are priced at the top of the lowest member.
            let member = |name: &String| {
                let own = self.draft.skills.iter().find(|s| s.name == *name);
                own.map_or(group.rating, |s| s.rating.max(group.rating))
            };
            let lowest = group.skills.iter().map(member).min();
            let top = i32::from(lowest.unwrap_or(group.rating));
            let what = Trait::Group(&group.categories);
            karma += round_up(self.karma(what, top - levels.karma, top));
        }
        out.karma.push(("skill_groups", k("Skill groups"), karma));
    }

    /// The difference when levels that all skills of a group were raised to with karma cost what
    /// the group would.
    fn raised_together(&self) -> i32 {
        if self.rule(Rule::EqualSkillsAsGroup) == 0 {
            return 0;
        }
        let mut out = 0;
        for (name, size) in &self.draft.purchases.group_sizes {
            let all = self.draft.skills.iter();
            let members: Vec<&Skill> = all
                .filter(|s| !s.exotic && s.group.as_ref() == Some(name))
                .collect();
            if members.len() < 2 || members.len() != usize::from(*size) {
                continue;
            }
            let before_karma = |s: &&Skill| i32::from(s.rating) - self.levels(s).karma;
            let from = members.iter().map(before_karma).max();
            let to = members.iter().map(|s| i32::from(s.rating)).min();
            let (from, to) = (from.unwrap_or(0), to.unwrap_or(0));
            out += (from + 1..=to)
                .map(|level| learning::less_as_group(level, *size, self.draft.rules()))
                .sum::<i32>();
        }
        out
    }

    /// How the levels of its own were bought. Those above a group cost karma, unless points can
    /// pay for them as well.
    fn levels(&self, skill: &Skill) -> Levels {
        let group = self.group_of(&skill.name).map_or(0, |g| g.rating);
        let free = i32::from(skill.free) + i32::from(skill.free_karma);
        let only_karma = group > 0 && self.rule(Rule::PointsAboveGroup) == 0;
        let karma = if only_karma { u8::MAX } else { skill.karma };
        self.split(i32::from(skill.rating) - i32::from(group) - free, karma)
    }

    /// Points, and karma before rounding.
    fn skill(&self, skill: &Skill) -> (i32, f64) {
        let group = self.group_of(&skill.name).map_or(0, |g| g.rating);
        let rating = i32::from(skill.rating);
        let levels = self.levels(skill);
        let learned_with_karma = levels.karma > 0
            && levels.points + i32::from(skill.free) == 0
            && self.rule(Rule::PointsForSpecialization) == 0;
        let breaks_group = group > 0 && self.rule(Rule::SpecializationBreaksGroup) != 0;
        let specs = if skill.exotic {
            Levels::default()
        } else {
            self.specializations(&skill.specializations, learned_with_karma || breaks_group)
        };
        let what = Trait::Active(&skill.category);
        let karma = self.karma(what, rating - levels.karma, rating)
            + self.specialization_karma(Rule::SpecializationKarma, &skill.category, specs.karma);
        (levels.points + specs.points, karma)
    }

    /// Knowledge has its own free points in every kind of build, so karma is always chosen.
    fn knowledge(&self, out: &mut Accounts) {
        let mut karma = 0;
        for skill in self.draft.knowledge_skills.iter().filter(|s| !s.native) {
            let rating = i32::from(skill.rating);
            let paid = (rating - i32::from(skill.free)).max(0);
            let bought = i32::from(skill.karma).min(paid);
            let specs = skill.specializations.iter().filter(|s| !s.free);
            let (by_karma, by_points): (Vec<_>, Vec<_>) = specs.partition(|s| s.karma);
            let points = self.percent(EffectKind::CategoryPointPercent, &skill.category);
            let used = paid - bought + by_points.len() as i32;
            out.knowledge_points += percent(used, points);
            let what = Trait::Knowledge(&skill.category);
            let cost = self.karma(what, rating - bought, rating)
                + self.specialization_karma(
                    Rule::KnowledgeSpecializationKarma,
                    &skill.category,
                    by_karma.len() as i32,
                );
            karma += round_up(cost).max(0);
        }
        let a = &self.draft.attributes;
        let grants = self.modules().flat_map(|m| &m.grants);
        let extra = grants.map(|g| match g {
            ModuleGrant::KnowledgePoints { points } => *points,
            _ => 0,
        });
        let more = total(
            &self.effects,
            EffectKind::KnowledgePoints,
            self.draft.edition,
        ) as i32;
        let minds = match self.rule(Rule::KnowledgeWithBonuses) {
            0 => i32::from(a.intuition) + i32::from(a.logic),
            _ => {
                let a = self.augmented();
                i32::from(a.intuition) + i32::from(a.logic)
            }
        };
        let own = self.rule(Rule::FreeKnowledge) * minds;
        out.knowledge_pool = own + extra.sum::<i32>() + more;
        out.karma.push(("knowledge", k("Knowledge"), karma));
    }

    fn qualities_and_magic(&self, out: &mut Accounts) {
        let changeling = metagenic_limit(&self.draft.qualities, &self.effects).is_some();
        let paid = |kind: QualityType| {
            let all = self.draft.qualities.iter();
            all.filter(move |q| {
                q.quality_type == kind && !is_free(q, &self.effects) && !(changeling && q.metagenic)
            })
        };
        let sum = |all: &mut dyn Iterator<Item = &Quality>| all.map(|q| q.cost.abs()).sum::<i32>();
        let groups = self.draft.contacts.iter().filter(|c| c.group);
        let groups: i32 = groups.map(|c| contacts::points(c, &self.effects)).sum();

        out.positive_qualities =
            sum(&mut paid(QualityType::Positive).filter(|q| !q.outside_limit)) + groups;
        out.negative_qualities = sum(&mut paid(QualityType::Negative).filter(|q| !q.outside_limit));
        if changeling {
            let mutations = |kind: QualityType| {
                let all = self.draft.qualities.iter();
                all.filter(move |q| q.quality_type == kind && !q.free && q.metagenic)
            };
            out.metagenic_positive = sum(&mut mutations(QualityType::Positive));
            out.metagenic_negative = sum(&mut mutations(QualityType::Negative));
        }
        if self.rule(Rule::EnemiesInLimit) != 0 {
            out.negative_qualities +=
                contacts::enemy_karma(&self.draft.contacts, self.draft.rules());
        }
        let mut positive = sum(&mut paid(QualityType::Positive)) + groups;
        let mut negative = sum(&mut paid(QualityType::Negative));
        let limit = self.rule(Rule::QualityLimit);
        if self.rule(Rule::DoubleBeyondLimit) != 0 {
            positive += (out.positive_qualities - limit).max(0);
        }
        if self.rule(Rule::NothingBeyondLimit) != 0 {
            negative -= (out.negative_qualities - limit).max(0);
        }
        let each = self.rule(Rule::QualityKarma);
        (positive, negative) = (positive * each, negative * each);
        out.karma
            .push(("qualities.positive", k("Positive qualities"), positive));
        out.karma
            .push(("qualities.negative", k("Negative qualities"), -negative));

        let draft = self.draft;
        let level = draft.priority_selection.as_ref();
        let level = level.filter(|_| !self.point_buy);
        let granted = level.zip(draft.magic_tradition).map_or(0, |(p, t)| {
            sr5_priority::free_spells_or_forms(p.magic_or_resonance, t)
        });
        let technomancer = draft.magic_tradition == Some(MagicTradition::Technomancer);
        let (spells, forms) = if technomancer {
            (0, granted)
        } else {
            (granted, 0)
        };
        let mut spells = draft.purchases.free_spells.unwrap_or(spells);
        let forms = draft.purchases.free_forms.unwrap_or(forms);

        // Free spells can pay for mastery qualities instead.
        let mastery = sum(&mut paid(QualityType::Positive).filter(|q| q.spell_points));
        let swapped = spells.min(mastery / 5).max(0);
        spells -= swapped;
        out.karma.push(("mastery", k("Mastery"), -5 * swapped));
        let now = SR5Rules.apply_improvements(&draft.as_base(), &[]);
        let karma = magic::spell_karma(&now, spells, self.rule(Rule::SpellKarma));
        out.karma.push(("spells", k("Spells"), karma));
        let paid = draft.complex_forms.iter().filter(|f| !f.free);
        let extra = (paid.count() as i32 - forms).max(0);
        out.karma.push((
            "complex_forms",
            k("Complex forms"),
            self.rule(Rule::NewFormKarma) * extra,
        ));
        if draft.magic_tradition == Some(MagicTradition::MysticAdept)
            && self.adept_magic().is_none()
        {
            let chosen = draft.purchases.power_points;
            let points = i32::from(chosen.unwrap_or_else(|| magic::points_needed(&now)));
            let karma = self.rule(Rule::PowerPointKarma) * points;
            out.karma.push(("power_points", k("Power points"), karma));
        }
        let (services, fettered) = magic::services(&now.base);
        let (tasks, kept) = resonance::services(&now.base);
        let steps = &draft.purchases.initiations;
        let service = self.rule(Rule::SpiritKarma);
        let fettering = self.rule(Rule::FetteringKarma);
        for (key, label, karma) in [
            ("foci", k("Bonded foci"), magic::bonding_karma(&now)),
            (
                "spirits",
                k("Spirits"),
                service * services + fettering * fettered,
            ),
            (
                "initiation",
                k("Initiation"),
                magic::grades_karma(draft.rules(), steps) + magic::learned_karma(&now.base),
            ),
            (
                "critter_powers",
                k("Critter powers"),
                critter::karma_spent(&now.base),
            ),
            (
                "ai_programs",
                k("A.I. programs"),
                ai::karma_spent(&now.base),
            ),
            // Keeping a sprite costs less than keeping a spirit.
            ("sprites", k("Sprites"), service * tasks + kept),
            (
                "submersion",
                k("Submersion"),
                resonance::submersion_karma(&now.base),
            ),
        ] {
            out.karma.push((key, label, karma));
        }
    }

    fn augmented(&self) -> Attributes {
        let now = SR5Rules.apply_improvements(&self.draft.as_base(), &[]);
        now.computed_attributes
    }

    fn contacts(&self, out: &mut Accounts) {
        let charisma = i32::from(self.draft.attributes.charisma);
        let friends = self.has_quality(contacts::HIGH_PLACES);
        let (mut ordinary, mut high) = (0, 0);
        for contact in self.draft.contacts.iter().filter(|c| !c.group) {
            if friends && contact.connection >= contacts::HIGH_CONNECTION {
                high += contacts::points(contact, &self.effects);
            } else {
                ordinary += contacts::points(contact, &self.effects);
            }
        }
        out.contact_points = ordinary;
        let counted = match self.rule(Rule::ContactsWithBonuses) {
            0 => charisma,
            _ => self.augmented().charisma.into(),
        };
        out.contact_pool =
            counted * self.rule(Rule::FreeContacts) + self.rule(Rule::FreeContactPoints);
        let beyond = (ordinary - out.contact_pool).max(0) + (high - charisma * 4).max(0);
        let karma = self.rule(Rule::ContactKarma) * beyond;
        out.karma.push(("contacts", k("Contacts"), karma));
        let enemies = contacts::enemy_karma(&self.draft.contacts, self.draft.rules());
        out.karma.push(("enemies", k("Enemies"), -enemies));
    }

    fn nuyen(&self, out: &mut Accounts) {
        let priority = self.draft.priority_selection.as_ref();
        let priority = priority.filter(|_| !self.point_buy);
        let granted = priority.and_then(|p| self.build.resources.get(&p.resources));
        let gear = self.draft.gear_account();
        let modules = self.modules().flat_map(|m| &m.grants).map(|g| match g {
            ModuleGrant::Nuyen { amount } => *amount,
            _ => 0,
        });
        let granted = granted.copied().unwrap_or(0) + gear.extra_nuyen + modules.sum::<i64>();
        let each = i64::from(self.rule(Rule::NuyenPerKarma));
        let karma = self.draft.purchases.nuyen_points.unwrap_or_else(|| {
            let missing = (gear.cost - granted).max(0);
            let needed = (missing + each - 1) / each;
            i32::try_from(needed).unwrap_or(i32::MAX).min(
                self.rule(Rule::MostForNuyen)
                    .saturating_add(gear.nuyen_maximum)
                    .max(0),
            )
        });
        out.nuyen = granted + i64::from(karma) * each;
        out.karma.push(("nuyen", k("Nuyen"), karma));
    }
}
