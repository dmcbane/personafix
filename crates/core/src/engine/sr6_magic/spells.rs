//! Spells and rituals: who learns them, how many a character starts with, and what they roll.
//! p. 65-66, 130-146, 158-159; for aspected enchanters, Companion p. 148.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{
    Points,
    data::rules,
    foci::{Awake, Use},
    tradition::Tradition,
};
use crate::engine::{pools::Pools, sr6_traits};
use crate::model::said::{self, Said};
use crate::model::{
    character::CharacterDraft,
    items::OwnedItem,
    magic::{MagicTradition, Spell},
};
use crate::rules::sr6_start::Start;
use crate::say;

/// Karma for a spell, a ritual or a formula in play (p. 68).
pub const LEARN: i32 = 5;
pub(super) const RITUALS: &str = "Rituals";
/// The radius of a spell that affects an area, in metres.
const RADIUS: i32 = 2;

pub fn casts(talent: Option<MagicTradition>) -> bool {
    use MagicTradition::*;
    matches!(
        talent,
        Some(Magician | MysticAdept | AlternateMystic | AspectedSorcery)
    )
}

pub fn enchants(talent: Option<MagicTradition>) -> bool {
    use MagicTradition::*;
    matches!(talent, Some(Magician | MysticAdept | AspectedEnchanting))
}

fn is_ritual(spell: &Spell) -> bool {
    field(spell, "category") == RITUALS
}

fn field<'a>(spell: &'a Spell, name: &str) -> &'a str {
    let data = spell.data.as_ref().and_then(|d| d[name].as_str());
    data.unwrap_or_default()
}

/// Why the character can't learn it.
pub fn blocked(talent: Option<MagicTradition>, spell: &Spell) -> Option<Said> {
    let name = &spell.name;
    match () {
        _ if casts(talent) => None,
        _ if !enchants(talent) => Some(say!(
            "{name}: this kind of character doesn't learn spells",
            name = said::name("spells/spells", name)
        )),
        // An enchanter needs a formula for preparations; those are made of spells.
        _ if is_ritual(spell) => Some(say!(
            "{name}: enchanters don't perform rituals",
            name = said::name("spells/spells", name)
        )),
        _ => None,
    }
}

/// What someone starts with before play.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MagicStart {
    /// Spells and rituals together, and how many there can be.
    pub spells: Points,
    /// How many of them cost no karma.
    #[serde(default)]
    pub free: i32,
    /// How many power points can be chosen. 0: they aren't, there are as many as Magic.
    pub most_for_powers: i32,
}

pub fn start(draft: &CharacterDraft) -> MagicStart {
    let start = Start::of(draft).unwrap_or_default();
    let learning = match casts(draft.magic_tradition) || enchants(draft.magic_tradition) {
        true => start.learning,
        false => Default::default(),
    };
    MagicStart {
        spells: Points {
            used: draft.spells.len().min(10_000) as i32,
            available: learning.most,
        },
        free: learning.free,
        most_for_powers: start.most_for_powers,
    }
}

/// What can't be: spells that someone can't learn or has twice.
pub fn problems(talent: Option<MagicTradition>, spells: &[Spell]) -> Vec<Said> {
    let mut out = vec![];
    for (i, spell) in spells.iter().enumerate() {
        out.extend(blocked(talent, spell));
        if spells[..i].iter().any(|s| s.name == spell.name) {
            out.push(say!(
                "{name} is there twice",
                name = said::name("spells/spells", &spell.name)
            ));
        }
        if let Err(e) = drain(spell) {
            out.push(e);
        }
    }
    out
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Spell {
    pub id: String,
    pub name: String,
    pub category: String,
    /// Such as "Indirect Combat, Area".
    pub keywords: String,
    pub range: String,
    pub duration: String,
    /// Of mana, or physical.
    pub mana: bool,
    /// Before any adjustment.
    pub drain: i32,
    /// None: the character can't cast it.
    pub pool: Option<i32>,
    /// Combat spells only.
    pub attack_rating: Option<i32>,
    /// From close to extreme range, for a spell that throws something. Empty: the same everywhere.
    pub attack_ratings: Vec<Option<i32>>,
    /// Damage before net hits, such as "3P". Empty: it does none.
    pub damage: String,
    /// More damage can be had for drain.
    pub amp_up: bool,
    /// It can cover more metres for drain.
    pub area: bool,
    /// How many metres around it covers without that.
    pub radius: i32,
    /// The area can be moved.
    pub shift: bool,
    /// Drain for each net hit used beyond the first.
    pub drain_per_hit: i32,
    /// When lifeless things resist it with their Object Resistance (p. 129).
    pub on_objects: OnObjects,
    /// What is rolled against it, or its threshold.
    pub against: Said,
    pub effect: Said,
}

/// What the text of a spell or ritual says beyond the numbers.
#[derive(Default)]
struct Told {
    /// What is rolled against it, or its threshold.
    against: Said,
    effect: Said,
}

/// `cast` in their data.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Cast {
    against: String,
    /// One line for each thing.
    effect: Vec<String>,
}

fn told(spell: &Spell) -> Result<Told, Said> {
    let keywords = keywords(spell);
    // p. 132
    let direct = keywords.contains(&"Direct Combat");
    let mut out = match () {
        _ if field(spell, "category") != "Combat" => Told::default(),
        _ if direct => Told {
            against: say!("Willpower + Intuition"),
            effect: say!("The damage isn't resisted"),
        },
        _ => Told {
            against: say!("Reaction + Willpower"),
            effect: say!("The target resists the damage with Body"),
        },
    };
    let Some(cast) = spell.data.as_ref().and_then(|d| d.get("cast")) else {
        return Ok(out);
    };
    let own = Cast::deserialize(cast).map_err(|e| {
        say!(
            "{name}: its rules can't be read: {problem}",
            name = said::name("spells/spells", &spell.name),
            problem = e.to_string()
        )
    })?;
    // From the game data, which has no translations.
    if !own.against.is_empty() {
        out.against = Said::untranslated(own.against);
    }
    if !own.effect.is_empty() {
        out.effect = Said::untranslated(own.effect.join("; "));
    }
    Ok(out)
}

/// What it does, for the editor of game data.
pub fn meaning(spell: &Spell) -> Result<Vec<Said>, Said> {
    let told = told(spell)?;
    let against =
        (told.against != Said::default()).then(|| say!("Against it: {test}", test = told.against));
    let effect = (told.effect != Said::default()).then_some(told.effect);
    Ok(against.into_iter().chain(effect).collect())
}

/// Those whose data doesn't say what they do, with where to read about it.
pub fn untold(spells: &[Spell]) -> Vec<Said> {
    let note = |spell: &Spell| {
        let usual = field(spell, "category") == "Combat"
            && spell.data.as_ref()?.get("damageSpecial").is_none();
        if let Err(problem) = told(spell) {
            return Some(problem);
        }
        if usual {
            return None;
        }
        let mut data = spell.data.clone()?;
        // The books only have it as text.
        data["effectInProse"] = Value::Bool(true);
        sr6_traits::note(&OwnedItem {
            kind: "spells/spells".to_string(),
            name: spell.name.clone(),
            data,
            ..Default::default()
        })
    };
    spells.iter().filter_map(note).collect()
}

/// `objectResistance` in the data of a spell.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
pub enum OnObjects {
    #[default]
    Never,
    /// If it is cast on one.
    Sometimes,
    Always,
}

fn on_objects(spell: &Spell) -> Result<OnObjects, Said> {
    let known = spell.data.as_ref().and_then(|d| d.get("objectResistance"));
    known.map_or(Ok(OnObjects::Never), |k| {
        let problem = |e: serde_json::Error| {
            say!(
                "{name}: objectResistance: {problem}",
                name = said::name("spells/spells", &spell.name),
                problem = e.to_string()
            )
        };
        OnObjects::deserialize(k).map_err(problem)
    })
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Ritual {
    pub id: String,
    pub name: String,
    pub keywords: String,
    pub threshold: i32,
    /// Reagents it takes at least.
    pub reagents: i32,
    /// None: the character can't lead it.
    pub pool: Option<i32>,
    /// Dice rolled against everyone who takes part. The hits are the drain, but at least 2.
    pub drain_dice: i32,
    pub against: Said,
    pub effect: Said,
}

fn whole(spell: &Spell, name: &str) -> Result<i32, Said> {
    let value = spell.data.as_ref().and_then(|d| d[name].as_i64());
    let value = value.filter(|v| (0..=1_000).contains(v));
    value.map(|v| v as i32).ok_or_else(|| {
        say!(
            "{name}: the data has no {field}",
            name = said::name("spells/spells", &spell.name),
            field = name
        )
    })
}

/// Its drain, or a ritual's threshold.
fn drain(spell: &Spell) -> Result<i32, Said> {
    match is_ritual(spell) {
        true => whole(spell, "threshold"),
        false => whole(spell, "drainValue"),
    }
}

fn keywords(spell: &Spell) -> Vec<&str> {
    let all = spell.data.as_ref().and_then(|d| d["keywords"].as_array());
    let all = all.into_iter().flatten();
    all.filter_map(Value::as_str).collect()
}

/// Dice for a skill with one of its specializations.
pub fn pool(pools: &Pools, skill: &str, specialization: &str) -> Option<i32> {
    let skill = pools.skills.iter().find(|s| s.name == skill)?;
    // Magical skills can't be tried without a rank, and `pool` says so.
    let own = skill.specializations.iter();
    let own = own.filter(|s| s.name == specialization);
    Some(skill.pool? + own.map(|s| i32::from(s.bonus)).max().unwrap_or(0))
}

/// Who casts.
pub struct Caster<'a> {
    pub talent: Option<MagicTradition>,
    pub magic: i32,
    pub tradition: Option<&'a Tradition>,
    pub pools: &'a Pools,
    pub foci: &'a Awake<'a>,
}

impl Caster<'_> {
    /// How many adjustments a spell can have (p. 131).
    pub fn adjustments(&self) -> i32 {
        let mut skills = self.pools.skills.iter();
        let sorcery = skills.find(|s| s.name == "Sorcery").map_or(0, |s| s.rating);
        self.magic.max(sorcery)
    }

    pub fn attack_rating(&self) -> Option<i32> {
        self.tradition.map(|t| self.magic + t.rating)
    }

    pub(super) fn spell(&self, spell: &Spell) -> Result<Sr6Spell, Said> {
        let magical = rules(spell.data.as_ref(), &spell.name)?;
        let keywords = keywords(spell);
        let category = field(spell, "category");
        let combat = category == "Combat";
        let kind = field(spell, "damageType");
        // p. 132
        let damage = match () {
            _ if !combat => String::new(),
            _ if keywords.contains(&"Direct Combat") => format!("0{kind}"),
            _ => format!("{}{kind}", (self.magic + 1) / 2),
        };
        let range = field(spell, "range");
        let told = told(spell)?;
        let covers = keywords.contains(&"Area") || range.ends_with("(A)") || magical.covers_area;
        Ok(Sr6Spell {
            id: spell.id.clone(),
            name: spell.name.clone(),
            category: category.to_string(),
            range: range.to_string(),
            duration: field(spell, "duration").to_string(),
            mana: field(spell, "type") == "M",
            drain: drain(spell)?,
            pool: match casts(self.talent) {
                true => pool(self.pools, "Sorcery", "Spellcasting")
                    .map(|p| p + self.foci.dice(Use::Spells, category)),
                false => None,
            },
            attack_rating: self.attack_rating().filter(|_| combat),
            attack_ratings: magical
                .attack_ratings
                .iter()
                .map(|r| r.map(|r| self.magic.saturating_add(r).max(0)))
                .collect(),
            damage,
            amp_up: combat,
            area: covers || magical.can_cover_area,
            radius: if covers { RADIUS } else { 0 },
            shift: magical.shift_area,
            drain_per_hit: magical.drain_per_hit,
            on_objects: on_objects(spell)?,
            against: told.against,
            effect: told.effect,
            keywords: keywords.join(", "),
        })
    }

    fn ritual(&self, spell: &Spell) -> Result<Sr6Ritual, Said> {
        let threshold = drain(spell)?;
        let of = rules(spell.data.as_ref(), &spell.name)?.ritual_of;
        let told = told(spell)?;
        let used = match keywords(spell).contains(&"Spell") {
            // Not known which: no focus for one category counts.
            true if of.is_empty() => RITUALS,
            true => &of,
            false => "",
        };
        Ok(Sr6Ritual {
            id: spell.id.clone(),
            name: spell.name.clone(),
            keywords: keywords(spell).join(", "),
            threshold,
            reagents: threshold,
            pool: match casts(self.talent) {
                true => pool(self.pools, "Sorcery", "Ritual Spellcasting")
                    .map(|p| p + self.foci.ritual(used)),
                false => None,
            },
            drain_dice: threshold * 2,
            against: told.against,
            effect: told.effect,
        })
    }

    /// Those that can't be read are among the [`problems`].
    pub fn all(&self, spells: &[Spell]) -> (Vec<Sr6Spell>, Vec<Sr6Ritual>) {
        let (rituals, spells): (Vec<_>, Vec<_>) = spells.iter().partition(|s| is_ritual(s));
        let spells = spells.into_iter().filter_map(|s| self.spell(s).ok());
        let rituals = rituals.into_iter().filter_map(|s| self.ritual(s).ok());
        (spells.collect(), rituals.collect())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::foci::tests::focus;
    use super::*;
    use crate::engine::pools::SkillPool;
    use crate::model::skills::Specialization;
    use crate::rules::sr6_creation::tests::blank;
    use MagicTradition::*;
    use serde_json::json;

    pub(crate) fn spell(name: &str, data: Value) -> Spell {
        Spell {
            id: name.to_string(),
            name: name.to_string(),
            data: Some(data),
            ..Default::default()
        }
    }

    pub(crate) fn hum(name: &str) -> Spell {
        spell(name, json!({"category": "Health", "drainValue": 3}))
    }

    pub(crate) fn dance() -> Spell {
        spell("Dance", json!({"category": RITUALS, "threshold": 4}))
    }

    pub(crate) fn skilled(skill: &str, rating: i32, pool: i32, special: &str) -> Pools {
        Pools {
            skills: vec![SkillPool {
                name: skill.to_string(),
                rating,
                pool: Some(pool),
                specializations: vec![Specialization {
                    name: special.to_string(),
                    bonus: 2,
                    karma: false,
                    free: false,
                }],
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn free_spells_come_from_the_priority_table() {
        let mut draft = blank();
        let level = draft.priority_selection.as_mut().unwrap();
        level.magic_or_resonance = crate::model::priority::PriorityLevel::A;
        let table = draft.build.as_mut().unwrap().sr6.as_mut().unwrap();
        let talents = table.talents.values_mut().next().unwrap();
        let mut more = talents[0];
        for tradition in [Adept, MysticAdept, AspectedConjuring, AspectedEnchanting] {
            more.tradition = tradition;
            talents.push(more);
        }
        // What it was raised to doesn't matter.
        draft.attributes.magic = Some(6);
        draft.spells = vec![hum("Hum")];
        let mut of = |talent, share, hole| {
            draft.magic_tradition = Some(talent);
            draft.purchases.power_points = share;
            draft.items = vec![crate::model::items::OwnedItem {
                kind: "cyberware/cyberwares".to_string(),
                data: json!({"ess": hole}),
                ..Default::default()
            }];
            start(&draft).spells.available
        };
        assert_eq!(of(Magician, None, 0.0), 6);
        assert_eq!(of(Magician, None, 1.2), 6);
        assert_eq!(of(AspectedEnchanting, None, 0.0), 6);
        assert_eq!(
            [of(Adept, None, 0.0), of(AspectedConjuring, None, 0.0)],
            [0, 0]
        );
        assert_eq!(of(MysticAdept, Some(1), 0.0), 4);
        // Essence takes the power point first.
        assert_eq!(of(MysticAdept, Some(1), 0.4), 4);
        assert_eq!(of(MysticAdept, Some(1), 1.2), 2);
        assert_eq!(of(MysticAdept, None, 5.0), 0);
        assert_eq!(start(&draft).most_for_powers, 3);
        assert_eq!(start(&draft).spells.used, 1);
    }

    #[test]
    fn who_can_learn_what() {
        let can = |talent, spell: &Spell| blocked(Some(talent), spell).is_none();
        for talent in [Magician, MysticAdept, AspectedSorcery] {
            assert!(can(talent, &hum("Hum")) && can(talent, &dance()));
        }
        assert!(can(AspectedEnchanting, &hum("Hum")) && !can(AspectedEnchanting, &dance()));
        assert!(!can(AspectedConjuring, &hum("Hum")) && !can(Adept, &hum("Hum")));
        let twice = [hum("Hum"), hum("Hum")];
        assert_eq!(problems(Some(Magician), &twice), ["Hum is there twice"]);
        assert_eq!(
            problems(Some(Magician), &[spell("Odd", json!({}))]).len(),
            1
        );
    }

    #[test]
    fn a_spell_says_what_to_roll() {
        let pools = skilled("Sorcery", 4, 9, "Spellcasting");
        let foci = [focus(2, "Noise: Illusion", json!({"Noise": "spells"}))];
        let tradition = Tradition {
            name: String::new(),
            attribute: "Intuition".to_string(),
            rating: 3,
            willpower: 4,
        };
        let caster = Caster {
            talent: Some(Magician),
            magic: 5,
            tradition: Some(&tradition),
            pools: &pools,
            foci: &Awake::of(&foci),
        };
        assert_eq!((caster.adjustments(), caster.attack_rating()), (5, Some(8)));
        let mut data = json!({"category": "Combat", "drainValue": 4, "damageType": "S",
            "keywords": ["Indirect Combat", "Area"], "range": "LOS (A)", "type": "P"});
        let boom = caster.spell(&spell("Boom", data.clone())).unwrap();
        assert_eq!((boom.pool, boom.drain, boom.radius), (Some(11), 4, 2));
        assert_eq!((boom.damage.as_str(), boom.attack_rating), ("3S", Some(8)));
        assert!(boom.amp_up && boom.area && !boom.mana);
        data["keywords"] = json!(["Direct Combat"]);
        assert_eq!(caster.spell(&spell("Ow", data)).unwrap().damage, "0S");

        let quiet = json!({"category": "Illusion", "drainValue": 2, "range": "LOS",
            "magic": {"canCoverArea": true, "shiftArea": true, "drainPerHit": 1,
                "attackRatings": [-2, null]}, "objectResistance": "always"});
        let mut odd = quiet.clone();
        odd["objectResistance"] = json!("on Mondays");
        assert!(caster.spell(&spell("Odd", odd)).is_err());
        let quiet = caster.spell(&spell("Quiet", quiet)).unwrap();
        assert!(quiet.area && quiet.shift && !quiet.amp_up);
        assert_eq!(quiet.pool, Some(13));
        assert_eq!(
            (boom.on_objects, quiet.on_objects),
            (OnObjects::Never, OnObjects::Always)
        );
        assert_eq!((quiet.radius, quiet.drain_per_hit), (0, 1));
        assert_eq!(quiet.attack_rating, None);
        assert_eq!(quiet.attack_ratings, [Some(3), None]);

        // What the rules for all combat spells say (p. 132).
        assert_eq!(boom.against, "Reaction + Willpower");
        assert!(boom.effect.contains("Body"));

        let (spells, rituals) = caster.all(&[dance(), hum("Hum")]);
        assert_eq!(spells.len(), 1);
        let dance = &rituals[0];
        assert_eq!(
            (dance.pool, dance.reagents, dance.drain_dice),
            (Some(9), 4, 8)
        );
        // Its spells are of one category, and so must be the focus.
        let foci = [
            focus(3, "Rite: Noise", json!({"Rite": "rituals"})),
            focus(2, "Rite: Light", json!({"Rite": "rituals"})),
        ];
        let foci = Awake::of(&foci);
        let caster = Caster {
            foci: &foci,
            ..caster
        };
        let rite = |keywords: Value, magic: Value| {
            let data = json!({"category": RITUALS, "threshold": 4, "keywords": keywords,
                "magic": magic});
            caster.ritual(&spell("Rite", data)).unwrap().pool
        };
        assert_eq!(rite(json!([]), json!({})), Some(12));
        let light = json!({"ritualOf": "Light"});
        assert_eq!(rite(json!(["Spell"]), light), Some(11));
        assert_eq!(rite(json!(["Spell"]), json!({})), Some(9));
        let enchanter = Caster {
            talent: Some(AspectedEnchanting),
            ..caster
        };
        assert_eq!(enchanter.spell(&hum("Hum")).unwrap().pool, None);
    }

    #[test]
    fn spells_say_what_they_do_or_where_to_read_it() {
        let pools = Pools::default();
        let foci = Awake::of(&[]);
        let caster = Caster {
            talent: Some(Magician),
            magic: 5,
            tradition: None,
            pools: &pools,
            foci: &foci,
        };
        let of = |category: &str, more: Value| {
            let mut data = json!({"category": category, "drainValue": 4, "threshold": 4,
                "damageType": "P", "keywords": ["Direct Combat"], "source": "XX", "page": "9"});
            let more = more.as_object().unwrap().clone();
            data.as_object_mut().unwrap().extend(more);
            spell("Glow", data)
        };
        let told = json!({"cast": {"against": "Charm + 2", "effect": ["Glows", "for hours"]}});
        let glow = caster.spell(&of("Illusion", told.clone())).unwrap();
        assert_eq!(glow.against, "Charm + 2");
        assert_eq!(glow.effect, "Glows; for hours");
        let rite = caster.ritual(&of(RITUALS, told)).unwrap();
        assert_eq!((rite.against, rite.effect), (glow.against, glow.effect));
        let direct = caster.spell(&of("Combat", json!({}))).unwrap();
        assert_eq!(direct.against, "Willpower + Intuition");

        let say_nothing = |category: &str, more: Value| {
            let notes = untold(&[of(category, more)]);
            notes.iter().map(Said::to_string).collect::<Vec<_>>()
        };
        let read = ["Glow: not applied, see XX p. 9"];
        assert_eq!(say_nothing("Illusion", json!({})), read);
        assert_eq!(say_nothing(RITUALS, json!({})), read);
        assert_eq!(say_nothing("Combat", json!({"damageSpecial": true})), read);
        assert!(say_nothing("Combat", json!({})).is_empty());
        let done = json!({"cast": {"effect": ["Glows"]}});
        assert!(say_nothing("Illusion", done).is_empty());
        let odd = say_nothing("Illusion", json!({"cast": {"sparkle": 1}}));
        assert!(odd[0].starts_with("Glow") && odd[0].contains("sparkle"));
    }
}
