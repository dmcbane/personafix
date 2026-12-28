//! What a new SR6 character starts with. Every way to make one fills in the same numbers, and the
//! rules read nothing else. Page numbers are those of the core rulebook.

use crate::engine::{sr6::attribute, sr6_arts::infected, sr6_magic::mentors::is_mystic};
use crate::model::said::{Said, name};
use crate::model::{
    attributes::PriorityGrant,
    build::BuildSettings,
    character::{CharacterBase, CharacterDraft},
    edition::Edition,
    magic::MagicTradition,
    priority::{PriorityLevel, PrioritySelection},
    rule_table::{Rule, Rules},
    sr6::Sr6Priorities,
    sr6_methods::{Sr6Method, Sr6Pool},
};
use crate::say;

use super::{
    sr5_priority::validate_priority_selection,
    sr6_life_path::{self, Given},
    sr6_point_buy,
};

/// Spells, rituals or complex forms for each point of Magic or Resonance (p. 65-66).
pub const LEARNED_PER_POINT: i32 = 2;

/// Spells and rituals, or complex forms.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Learning {
    /// How many cost no karma.
    pub free: i32,
    /// How many there can be. Those that aren't free cost karma.
    pub most: i32,
}

/// Character points, and those spent on what isn't a pool of its own.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CharacterPoints {
    pub total: i32,
    pub spent: i32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Start {
    pub attributes: Sr6Pool,
    pub adjustment: Sr6Pool,
    pub skills: Sr6Pool,
    /// None: the method has none.
    pub character_points: Option<CharacterPoints>,
    pub nuyen: i64,
    /// What the metatype costs.
    pub metatype_karma: i32,
    /// Magic or Resonance before anything raises it. None: this talent isn't to be had.
    pub talent: Option<i32>,
    pub learning: Learning,
    /// How many power points can be chosen. 0: they aren't, there are as many as Magic.
    pub most_for_powers: i32,
    /// Where something about the method is wrong, and what.
    pub problems: Vec<(&'static str, Said)>,
    /// What a life path gave.
    pub life: Option<Given>,
}

impl Start {
    /// None: the character was made without the books' numbers.
    pub fn of(draft: &CharacterDraft) -> Option<Self> {
        let build = draft.build.as_ref()?;
        match &build.sr6_method {
            Some(Sr6Method::PointBuy(rules)) => Some(sr6_point_buy::start(draft, rules)),
            Some(Sr6Method::LifePath(rules)) => sr6_life_path::start(draft, rules),
            None => Some(by_priority(draft, build, build.sr6.as_ref()?)),
        }
    }
}

/// Who learns spells, rituals, formulas or complex forms.
pub fn learns(talent: Option<MagicTradition>) -> bool {
    use MagicTradition::*;
    matches!(
        talent,
        Some(
            Magician
                | MysticAdept
                | AlternateMystic
                | AspectedSorcery
                | AspectedEnchanting
                | Technomancer
        )
    )
}

/// What the character was before an infection, which can awaken someone. The way it is made pays
/// for this only.
pub fn first_talent(draft: &CharacterDraft) -> Option<MagicTradition> {
    infected::first_talent(&draft.qualities, draft.magic_tradition)
}

/// Magic or Resonance with everything that raised it before play, and what Essence takes of it.
pub fn raised(draft: &CharacterDraft) -> (i32, i32) {
    let essence = draft.essence();
    let (field, lost) = match draft.magic_tradition {
        Some(MagicTradition::Technomancer) => ("resonance", essence.resonance_loss),
        _ => ("magic", essence.magic_loss),
    };
    let value = attribute(&draft.attributes, field).unwrap_or(0);
    (value.into(), lost.into())
}

/// It counts from the rating in the priority table, whatever was added to it (p. 65-66).
fn by_priority(draft: &CharacterDraft, build: &BuildSettings, table: &Sr6Priorities) -> Start {
    use MagicTradition::*;
    let Some(chosen) = &draft.priority_selection else {
        return Start {
            problems: vec![("priority", say!("Choose the priorities"))],
            ..Default::default()
        };
    };
    let rows = rows(build, chosen);
    let grant = grant(draft, &rows);
    let level = rows.magic_or_resonance;
    let talent = first_talent(draft).and_then(|t| starting(build, level, t));
    let talent = talent.map(i32::from);
    let start = talent.unwrap_or(0);
    let mystic = is_mystic(draft.magic_tradition);
    let left = match draft.magic_tradition {
        Some(Magician | AspectedSorcery | AspectedEnchanting | Technomancer) => start,
        // Only here does the book take off what Essence costs; a power point goes first (p. 158).
        Some(MysticAdept | AlternateMystic) => {
            let lost = i32::from(draft.essence().magic_loss);
            let share: i32 = draft.purchases.power_points.unwrap_or(0).into();
            start - share.max(lost)
        }
        _ => 0,
    };
    let learned = LEARNED_PER_POINT * left.max(0);
    let points = |points: Option<&i32>| Sr6Pool::free(points.copied().unwrap_or(0));
    Start {
        attributes: points(table.attribute_points.get(&rows.attributes)),
        adjustment: Sr6Pool::free(grant.map_or(0, |g| g.special_points)),
        skills: points(table.skill_points.get(&rows.skills)),
        character_points: None,
        nuyen: build.resources.get(&rows.resources).copied().unwrap_or(0),
        metatype_karma: grant.map_or(0, |g| g.karma),
        talent,
        // They can't be bought before play, not even with karma (p. 68).
        learning: Learning {
            free: learned,
            most: learned,
        },
        most_for_powers: if mystic { start } else { 0 },
        problems: priority_problems(draft, build, table, chosen),
        life: None,
    }
}

/// Magic or Resonance that a talent starts with. None: not to be had.
fn starting(build: &BuildSettings, level: PriorityLevel, talent: MagicTradition) -> Option<u8> {
    let table = build.sr6.as_ref()?;
    match talent {
        // The table doesn't name them; they start like the usual ones (Companion p. 148).
        MagicTradition::AlternateMystic => {
            let wanted = Rules::new(Edition::SR6, Some(build)).on(Rule::AlternateMystics);
            let usual = table.talent(level, MagicTradition::MysticAdept);
            usual.filter(|_| wanted)
        }
        _ => table.talent(level, talent),
    }
}

/// By how much Magic was raised, before play and in it, from what the priority gave.
pub fn magic_gained(base: &CharacterBase) -> i32 {
    if base.purchases.sr6.awakened {
        return base.attributes.magic.map_or(0, i32::from);
    }
    let start = || {
        let build = base.build.as_ref()?;
        let level = rows(build, base.priority_selection.as_ref()?).magic_or_resonance;
        let table = build.sr6.as_ref()?;
        table.talent(level, MagicTradition::MysticAdept)
    };
    let now = base.attributes.magic.map_or(0, i32::from);
    start().map_or(0, |start| (now - i32::from(start)).max(0))
}

/// The rows of the table that the letters stand for.
fn rows(build: &BuildSettings, chosen: &PrioritySelection) -> PrioritySelection {
    let row = |letter| build.sr6_level.as_ref().map_or(letter, |l| l.row(letter));
    PrioritySelection {
        metatype: row(chosen.metatype),
        attributes: row(chosen.attributes),
        magic_or_resonance: row(chosen.magic_or_resonance),
        skills: row(chosen.skills),
        resources: row(chosen.resources),
    }
}

fn grant(draft: &CharacterDraft, chosen: &PrioritySelection) -> Option<PriorityGrant> {
    let mut all = draft.racial_limits.as_ref()?.priority.iter();
    all.find(|g| g.level == chosen.metatype).copied()
}

fn priority_problems(
    draft: &CharacterDraft,
    build: &BuildSettings,
    table: &Sr6Priorities,
    chosen: &PrioritySelection,
) -> Vec<(&'static str, Said)> {
    let wrong = validate_priority_selection(chosen, build).into_iter();
    let mut out: Vec<(&str, Said)> = wrong.map(|p| ("priority", p)).collect();
    let rules = build.sr6_level.clone().unwrap_or_default();
    if let Some(highest) = rules.highest
        && chosen.levels().iter().any(|l| *l < highest)
    {
        let problem = say!(
            "The highest priority at this level of play is {highest}",
            highest = format!("{highest:?}")
        );
        out.push(("priority", problem));
    }
    let rows = rows(build, chosen);
    if grant(draft, &rows).is_none() {
        let limits = draft.racial_limits.as_ref();
        let variant = limits.and_then(|l| l.metavariant.as_deref());
        let name = name(
            "metatypes/metatypes",
            variant.unwrap_or(draft.metatype.name()),
        );
        let level = chosen.metatype;
        out.push((
            "priority.metatype",
            say!(
                "{name} isn't available at metatype priority {level}",
                name,
                level = format!("{level:?}")
            ),
        ));
    }
    let level = chosen.magic_or_resonance;
    let row = rows.magic_or_resonance;
    let mundane =
        table.talents.get(&row).is_none_or(|t| t.is_empty()) || rules.mundane_at == Some(level);
    let problem = match first_talent(draft) {
        None if !mundane => {
            say!(
                "Magic or Resonance priority {level} isn't for the mundane: choose a talent",
                level = format!("{level:?}")
            )
        }
        Some(t) if starting(build, row, t).is_none() => {
            say!(
                "This talent isn't available at Magic or Resonance priority {level}",
                level = format!("{level:?}")
            )
        }
        _ => return out,
    };
    out.push(("magic_tradition", problem));
    out
}
