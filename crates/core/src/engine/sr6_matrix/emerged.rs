//! Technomancers: the living persona, complex forms, sprites and submersion. p. 188-195.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{
    Facts,
    data::{ATTRIBUTES, DATA_PROCESSING, MatrixEffect, effect},
    devices::{Setup, persona},
};
use crate::engine::{pools::SkillFacts, sr6_gear::data::text, sr6_magic};
use crate::model::said::{self, Said, k};
use crate::model::{
    character::ComputedCharacter,
    condition::Sr6Sustained,
    items::OwnedItem,
    magic::{ComplexForm, MagicTradition},
    skills::Specialization,
};
use crate::say;

pub const SPRITE: &str = "streams/spirits";
pub const ECHO: &str = "echoes/echoes";
/// Karma for a complex form in play (p. 69).
pub const FORM: i32 = 5;
/// A form learned for an autosoft has this before its name: programs have the same names.
pub const AUTOSOFT: &str = "Autosoft: ";
/// Dice that sustaining a form takes (p. 189).
const SUSTAINING: i32 = 2;
/// Nothing in the rules is near this level or number of hits.
const MOST: i32 = 100;

/// A complex form's `form`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct FormFacts {
    /// Rolled with Resonance. "": no test.
    pub skill: String,
    /// What the target rolls.
    pub against: String,
    pub threshold: Option<i32>,
    /// While it lasts, each hit adds 1 to the attribute it was learned for.
    pub raises: bool,
    /// While it lasts, each hit takes away a point of noise.
    pub noise: bool,
    /// While it lasts, the program it was learned for runs.
    pub program: bool,
    pub summary: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Resonance {
    /// Now, with what lost Essence took.
    pub resonance: i32,
    pub grade: i32,
    /// The living persona is what goes into the Matrix now.
    pub in_use: bool,
    /// To spread over the four attributes.
    pub points: i32,
    pub attributes: Vec<Sr6LivingAttribute>,
    /// Of attacks with complex forms.
    pub attack_rating: i32,
    /// Dice against the fading of forms, and of sprites.
    pub form_fading: i32,
    pub sprite_fading: i32,
    /// None: the character can't try it.
    pub tasking: Option<i32>,
    pub specializations: Vec<Specialization>,
    pub forms: Vec<Sr6Form>,
    pub sprites: Vec<Sr6Sprite>,
    /// Autosofts that a form runs, and their rating (p. 190).
    pub autosofts: Vec<String>,
    pub autosoft_rating: i32,
    /// Dice that sustaining takes from every other test.
    pub sustaining: i32,
    /// Karma for the next grade.
    pub next_grade: i32,
    /// Why it can't be had now.
    pub blocked: Said,
    /// Echoes that its grades still give.
    pub echoes_left: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6LivingAttribute {
    pub name: String,
    /// The mental attribute it comes from.
    pub from: String,
    pub base: i32,
    /// Points on it, and the most there can be.
    pub bonus: i32,
    pub most: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Form {
    pub id: String,
    pub name: String,
    pub page: String,
    /// I, S or P.
    pub duration: String,
    /// None: the book gives none.
    pub fade: Option<i32>,
    /// What is rolled. "": no test.
    pub test: String,
    /// None: the character can't try it, or there is no test.
    pub pool: Option<i32>,
    pub specializations: Vec<Specialization>,
    pub against: String,
    pub threshold: Option<i32>,
    /// The hits of the test change the persona.
    pub counts_hits: bool,
    pub summary: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Sprite {
    pub id: String,
    pub name: String,
    pub page: String,
    pub level: i32,
    pub tasks: i32,
    pub registered: bool,
    /// Attack, Sleaze, Data Processing and Firewall.
    pub attributes: Vec<i32>,
    pub initiative: i32,
    pub initiative_dice: i32,
    pub condition_monitor: i32,
    /// All of its skills and mental attributes are its level.
    pub skills: Vec<String>,
    pub pool: i32,
    pub powers: Vec<Sr6SpritePower>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default, deny_unknown_fields)]
pub struct Sr6SpritePower {
    pub name: String,
    pub test: String,
    pub against: String,
    pub summary: String,
}

pub fn is_technomancer(c: &ComputedCharacter) -> bool {
    c.base.magic_tradition == Some(MagicTradition::Technomancer)
}

/// Grades that count: they can't be above Resonance (p. 195).
pub fn grade(c: &ComputedCharacter) -> i32 {
    let now = c.computed_attributes.resonance.unwrap_or(0);
    i32::from(c.submersion_grade.min(now))
}

/// How much higher Resonance can get.
pub fn raised_limit(c: &ComputedCharacter) -> i32 {
    match is_technomancer(c) {
        true => grade(c),
        false => 0,
    }
}

pub fn echoes(c: &ComputedCharacter) -> impl Iterator<Item = &OwnedItem> {
    c.base.items.iter().filter(|i| i.kind == ECHO)
}

/// A sprite's number, such as "L + 7" or "(L x 2) +5 + 3D6", and its dice.
pub fn formula(text: &str, level: i32) -> Result<(i32, i32), Said> {
    let plain: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let (mut value, mut dice) = (0i32, 0i32);
    for term in plain.replace('-', "+-").split('+') {
        let number = |text: &str| {
            let number = text
                .parse::<i32>()
                .ok()
                .filter(|n| (-MOST..=MOST).contains(n));
            number.ok_or_else(|| say!("'{text}' in '{plain}' isn't a number", text, plain))
        };
        match term {
            "L" => value += level,
            "(Lx2)" => value += level * 2,
            _ => match term.strip_suffix("D6") {
                Some(count) => dice += number(count)?,
                None => value += number(term)?,
            },
        }
    }
    Ok((value, dice))
}

/// Boxes of a sprite (p. 191). The book doesn't say how to round; characters round up.
pub fn sprite_monitor(level: i32) -> i32 {
    8 + (level + 1) / 2
}

/// The persona of a sprite that is a character of its own.
pub fn sprite_persona(c: &ComputedCharacter) -> Option<Setup> {
    let critter = c.base.racial_limits.as_ref()?.critter.as_ref()?;
    let own = &critter.sr6.as_ref()?.matrix;
    if own.is_empty() {
        return None;
    }
    let name = c.base.metatype.name().to_string();
    Some(Setup {
        persona: Some(persona(name, vec![], own, &[])),
        // p. 192
        device_rating: critter.force.into(),
        gives: ["Resonance".to_string()].into(),
        ..Default::default()
    })
}

fn sprite(item: &OwnedItem) -> Result<Sr6Sprite, Said> {
    let level = item.rating.clamp(1, MOST);
    let wrong = |e: Said| {
        say!(
            "{name}: {problem}",
            name = said::name(&item.kind, &item.name),
            problem = e
        )
    };
    let get = |field: &str| formula(text(item, field), level).map_err(wrong);
    let mut attributes = vec![];
    for (field, _) in ATTRIBUTES {
        attributes.push(get(field)?.0.max(0));
    }
    let (initiative, initiative_dice) = get("initiative")?;
    let names = item.data["skillList"].as_array().into_iter().flatten();
    let powers = match item.data.get("powers") {
        Some(powers) => {
            Vec::deserialize(powers).map_err(|e| wrong(Said::untranslated(e.to_string())))?
        }
        None => return Err(wrong(say!("the game data doesn't say what its powers do"))),
    };
    Ok(Sr6Sprite {
        id: item.id.clone(),
        name: item.name.clone(),
        page: text(item, "page").to_string(),
        level,
        tasks: item.quantity.clamp(0.0, 1e3) as i32,
        registered: item.bonded,
        attributes,
        initiative,
        initiative_dice,
        condition_monitor: sprite_monitor(level),
        skills: names.filter_map(Value::as_str).map(String::from).collect(),
        pool: level * 2,
        powers,
    })
}

/// What the book says of a form. None: the character has it from older game data.
pub fn form_facts(form: &ComplexForm) -> Result<FormFacts, Said> {
    let facts = form.data.as_ref().and_then(|d| d.get("form"));
    let facts = facts.ok_or_else(|| {
        say!(
            "{name}: the game data doesn't say what it does. Build the data again",
            name = said::name("complexforms/complexforms", &form.name)
        )
    })?;
    FormFacts::deserialize(facts).map_err(|e| {
        say!(
            "{name}: what it does: {problem}",
            name = said::name("complexforms/complexforms", &form.name),
            problem = e.to_string()
        )
    })
}

fn field_of(name: &str) -> Option<&'static str> {
    ATTRIBUTES.iter().find(|a| a.1 == name).map(|a| a.0)
}

/// What a form does to the persona while it lasts.
fn sustained(
    form: &ComplexForm,
    hits: i32,
    base: &[i32],
    known: &Facts,
) -> Result<Option<(String, MatrixEffect)>, Said> {
    let facts = form_facts(form)?;
    let mut out = MatrixEffect::default();
    if facts.raises {
        let at = ATTRIBUTES.iter().position(|a| a.1 == form.choice);
        let at = at.ok_or_else(|| {
            say!(
                "{name}: no attribute '{choice}'",
                name = said::name("complexforms/complexforms", &form.name),
                choice = &form.choice
            )
        })?;
        // Up to twice what it was.
        let more = hits.min(base[at]);
        out.attributes = [(ATTRIBUTES[at].0.to_string(), more)].into();
    }
    if facts.noise {
        out.noise = hits;
    }
    if facts.program {
        if let Some(soft) = form.choice.strip_prefix(AUTOSOFT) {
            let name = soft.split(':').next().unwrap_or(soft);
            return match known.autosofts.iter().any(|(n, _)| n == name) {
                // It does something for drones, and nothing for the persona.
                true => Ok(None),
                false => Err(say!(
                    "{name}: no autosoft '{autosoft}'",
                    name = said::name("complexforms/complexforms", &form.name),
                    autosoft = name
                )),
            };
        }
        let known = known.programs.iter().find(|(name, _)| *name == form.choice);
        return match known {
            Some((_, effect)) => Ok(Some((form.choice.clone(), effect.clone()))),
            None => Err(say!(
                "{name} ({choice}): what this program does isn't applied",
                name = said::name("complexforms/complexforms", &form.name),
                choice = &form.choice
            )),
        };
    }
    Ok((facts.raises || facts.noise).then(|| (form.name.clone(), out)))
}

/// The points on each attribute: no more of them than there can be.
fn spread(bonus: &[u8], base: &[i32], points: i32, notes: &mut Vec<Said>) -> Vec<i32> {
    let mut left = points;
    let mut out = vec![];
    for (at, base) in base.iter().enumerate() {
        let wanted = i32::from(bonus.get(at).copied().unwrap_or(0));
        let now = wanted.min(most_bonus(*base)).min(left);
        if now < wanted {
            let name = ATTRIBUTES[at].1;
            notes.push(say!(
                "Living persona: only {now} of the {wanted} points on {name} count",
                now,
                wanted,
                name
            ));
        }
        left -= now;
        out.push(now);
    }
    out
}

/// Half of it, and no more than 4 (p. 189).
fn most_bonus(base: i32) -> i32 {
    ((base + 1) / 2).clamp(0, 4)
}

/// The living persona, and everything else that Resonance gives.
pub fn of(
    c: &ComputedCharacter,
    skills: &[SkillFacts],
    in_use: bool,
    facts: &Facts,
    notes: &mut Vec<Said>,
) -> Option<(Sr6Resonance, Setup)> {
    let resonance = i32::from(c.computed_attributes.resonance?);
    if !is_technomancer(c) {
        return None;
    }
    let a = &c.computed_attributes;
    let state = &c.condition.sr6_matrix;
    let from = [
        ("Charisma", a.charisma),
        ("Intuition", a.intuition),
        ("Logic", a.logic),
        ("Willpower", a.willpower),
    ];
    let base: Vec<i32> = from.iter().map(|(_, v)| i32::from(*v)).collect();
    let bonus = spread(&state.bonus, &base, resonance, notes);
    let own: Vec<i32> = base.iter().zip(&bonus).map(|(a, b)| a + b).collect();

    let mut setup = Setup::default();
    // Each came with a grade, and the last ones go with it.
    let grades = grade(c).max(0) as usize;
    for (i, echo) in echoes(c).enumerate().skip(grades) {
        let needed = i + 1;
        notes.push(say!(
            "{name}: not there until grade {needed} of submersion is bought again",
            name = said::name(&echo.kind, &echo.name),
            needed
        ));
    }
    for echo in echoes(c).take(grades) {
        match effect(&echo.data, &echo.name) {
            Ok(Some(mut e)) => {
                if e.chosen_attribute != 0 {
                    match field_of(&echo.choice) {
                        Some(field) => drop(e.attributes.insert(field.into(), e.chosen_attribute)),
                        None => notes.push(say!(
                            "{name}: choose an attribute",
                            name = said::name(&echo.kind, &echo.name)
                        )),
                    }
                }
                setup.gives.extend(e.gives.iter().cloned());
                setup.effects.push((echo.name.clone(), e));
            }
            Ok(None) => {}
            Err(e) => notes.push(e),
        }
    }
    let forms = &c.base.complex_forms;
    let lasting = |s: &&Sr6Sustained| forms.iter().any(|f| f.id == s.form);
    let lasting: Vec<_> = state.sustained.iter().filter(lasting).collect();
    for one in &lasting {
        let hits = one.hits.min(MOST as u32) as i32;
        for form in forms.iter().filter(|f| f.id == one.form) {
            match sustained(form, hits, &own, facts) {
                Ok(effect) => {
                    if let Some((name, _)) = effect.as_ref().filter(|(_, e)| e.partly) {
                        notes.push(say!(
                            "{name}: only partly applied, see the program",
                            name = said::name("programs/programs", name)
                        ));
                    }
                    setup.effects.extend(effect);
                }
                Err(e) => notes.push(e),
            }
        }
    }
    let gives = ["hot sim", "neural interface", "quick perception"];
    let gives = gives.iter().chain(&["Matrix Edge", "Resonance"]);
    setup.gives.extend(gives.map(|g| g.to_string()));
    let name = k("Living persona").to_string();
    let living = persona(name, vec![], &own, &setup.effects);
    let running = forms
        .iter()
        .filter(|f| lasting.iter().any(|s| s.form == f.id));
    let autosofts = running.filter_map(|f| f.choice.strip_prefix(AUTOSOFT));
    let autosofts = autosofts.map(str::to_string).collect();
    let autosoft_rating = living.attributes[DATA_PROCESSING].value;
    setup.persona = Some(living);
    setup.device_rating = resonance;

    let mut sprites = vec![];
    for item in c.base.items.iter().filter(|i| i.kind == SPRITE) {
        match sprite(item) {
            Ok(s) => sprites.push(s),
            Err(e) => notes.push(e),
        }
    }
    let mut all = vec![];
    for form in forms {
        match form_line(c, skills, form) {
            Ok(f) => all.push(f),
            Err(e) => notes.push(e),
        }
    }
    let skill = |name: &str| c.pools.skills.iter().find(|s| s.name == name);
    let rank = |name: &str| skill(name).map_or(0, |s| s.rating + s.bonus);
    let grades = i32::from(c.submersion_grade);
    if grades > resonance {
        notes.push(say!(
            "Submersion grade {grades}: only {resonance} count, because Resonance is lower",
            grades,
            resonance
        ));
    }
    // p. 71: the limit is that of spells, with fading in place of drain.
    let (free, most) = sr6_magic::sustains(&c.base);
    let mine = lasting.iter().filter(|s| !s.by_sprite);
    let light = mine.clone().filter(|s| {
        let form = all.iter().find(|f| f.id == s.form);
        form.is_some_and(|f| f.fade.unwrap_or(0) <= most)
    });
    let free = free.min(count(light.count()));
    let mine = count(mine.count());
    let tasking = skill("Tasking");
    Some((
        Sr6Resonance {
            resonance,
            grade: grade(c),
            in_use,
            points: resonance,
            attributes: from
                .iter()
                .zip(ATTRIBUTES)
                .zip(base.iter().zip(&bonus))
                .map(
                    |(((from, _), (_, name)), (base, bonus))| Sr6LivingAttribute {
                        name: name.to_string(),
                        from: from.to_string(),
                        base: *base,
                        bonus: *bonus,
                        most: most_bonus(*base),
                    },
                )
                .collect(),
            attack_rating: rank("Electronics") + resonance,
            form_fading: i32::from(a.willpower) + i32::from(a.logic),
            sprite_fading: i32::from(a.willpower) + i32::from(a.charisma),
            tasking: tasking
                .filter(|s| s.rating > 0)
                .map(|s| s.rating + s.bonus + resonance),
            specializations: tasking
                .map(|s| s.specializations.clone())
                .unwrap_or_default(),
            forms: all,
            sprites,
            autosofts,
            autosoft_rating,
            sustaining: (mine - free).max(0) * SUSTAINING,
            next_grade: 10 + grades + 1,
            blocked: match grades < resonance {
                true => Said::default(),
                false => say!("Grade {grade} needs Resonance {grade}", grade = grades + 1),
            },
            echoes_left: (grade(c) - count(echoes(c).count())).max(0),
        },
        setup,
    ))
}

fn count(n: usize) -> i32 {
    n.min(MOST as usize) as i32
}

fn form_line(
    c: &ComputedCharacter,
    skills: &[SkillFacts],
    form: &ComplexForm,
) -> Result<Sr6Form, Said> {
    let resonance = i32::from(c.computed_attributes.resonance.unwrap_or(0));
    let facts = form_facts(form)?;
    let skill = c.pools.skills.iter().find(|s| s.name == facts.skill);
    if skill.is_none() && !facts.skill.is_empty() && !c.pools.skills.is_empty() {
        return Err(say!(
            "{name}: no skill '{skill}'",
            name = said::name("complexforms/complexforms", &form.name),
            skill = said::skill_name(&facts.skill)
        ));
    }
    let data = form.data.as_ref().unwrap_or(&Value::Null);
    let fade = match data.get("fadeValue") {
        None => None,
        Some(fade) => {
            let fade = fade.as_i64().filter(|f| (0..=i64::from(MOST)).contains(f));
            Some(fade.ok_or_else(|| {
                say!(
                    "{name}: its fade value isn't a number",
                    name = said::name("complexforms/complexforms", &form.name)
                )
            })? as i32)
        }
    };
    let untrained = skills.iter().any(|f| f.name == facts.skill && f.defaults);
    let pool = skill.and_then(|s| match s.rating > 0 {
        true => Some(s.rating + s.bonus + resonance),
        // p. 92
        false => untrained.then_some(resonance - 1),
    });
    Ok(Sr6Form {
        id: form.id.clone(),
        name: match form.choice.as_str() {
            "" => form.name.clone(),
            choice => format!("{}: {choice}", short(&form.name)),
        },
        page: form.page.clone(),
        duration: form.duration.clone(),
        fade,
        test: match facts.skill.as_str() {
            "" => String::new(),
            skill => format!("{skill} + Resonance"),
        },
        pool: pool.filter(|p| *p > 0),
        specializations: skill.map(|s| s.specializations.clone()).unwrap_or_default(),
        against: facts.against,
        threshold: facts.threshold,
        counts_hits: facts.raises || facts.noise,
        summary: facts.summary,
    })
}

/// Without what the choice stands for.
fn short(name: &str) -> &str {
    name.split(" (").next().unwrap_or(name)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::engine::{sheet::tests::base, sr6, sr6_learning, sr6_matrix};
    use crate::ledger::events::{ItemChange, LedgerEvent};
    use crate::model::{condition::Sr6MatrixState, edition::Edition, qualities::Quality};
    use crate::rules::{sr6::SR6Rules, traits::CharacterRules};
    use serde_json::json;
    use sr6_matrix::Facts;

    fn skills() -> Vec<SkillFacts> {
        let fact = |name: &str, attribute: &str, defaults| SkillFacts {
            name: name.to_string(),
            attribute: attribute.to_string(),
            defaults,
            ..Default::default()
        };
        vec![
            fact("Tasking", "RES", false),
            fact("Electronics", "LOG", true),
            fact("Cracking", "LOG", false),
        ]
    }

    fn facts() -> Facts {
        let quiet = MatrixEffect {
            noise: 2,
            ..Default::default()
        };
        Facts {
            programs: vec![("Hush".to_string(), quiet)],
            autosofts: vec![("Hush".to_string(), Default::default())],
            ..Default::default()
        }
    }

    fn form(id: &str, choice: &str, data: Value) -> ComplexForm {
        let data = json!({"name": format!("{id} (Thing)"), "fadeValue": 3, "form": data});
        ComplexForm {
            choice: choice.to_string(),
            ..ComplexForm::sr6(id.to_string(), data).unwrap()
        }
    }

    fn echo(id: &str, choice: &str, matrix: Value) -> OwnedItem {
        OwnedItem {
            id: id.to_string(),
            name: "Ringing".to_string(),
            kind: ECHO.to_string(),
            choice: choice.to_string(),
            data: json!({"most": 1, "matrix": matrix}),
            ..Default::default()
        }
    }

    fn gnat(id: &str, registered: bool) -> OwnedItem {
        OwnedItem {
            id: id.to_string(),
            name: "Gnat".to_string(),
            kind: SPRITE.to_string(),
            rating: 3,
            quantity: 2.0,
            bonded: registered,
            data: json!({
                "attack": "L - 5", "sleaze": "L + 7", "dataProcessing": "L", "firewall": "L+1",
                "initiative": "(L x 2) +5 + 3D6", "skillList": ["Buzzing"], "powers": [],
            }),
            ..Default::default()
        }
    }

    fn shown(change: impl Fn(&mut ComputedCharacter)) -> ComputedCharacter {
        let mut base = base(Edition::SR6);
        base.magic_tradition = Some(MagicTradition::Technomancer);
        let a = &mut base.attributes;
        (a.charisma, a.intuition, a.logic, a.willpower) = (2, 3, 5, 4);
        a.resonance = Some(4);
        base.skills = serde_json::from_value(json!([
            {"id": "a", "name": "Tasking", "linked_attribute": "RES", "rating": 2,
             "specializations": []},
        ]))
        .unwrap();
        let mut c = SR6Rules.apply_improvements(&base, &[]);
        change(&mut c);
        let condition = c.condition.clone();
        let mut c = SR6Rules.apply_improvements(&c.base, &[]);
        c.condition = condition;
        c.total_karma_earned = 100;
        c.pools = sr6::pools(&c, &skills());
        sr6_matrix::connect(&mut c, &skills(), &facts());
        c
    }

    fn matrix(c: &ComputedCharacter) -> &sr6_matrix::Sr6Matrix {
        &c.sr6.as_ref().unwrap().matrix
    }

    fn values(c: &ComputedCharacter) -> Vec<i32> {
        let persona = matrix(c).persona.as_ref().unwrap();
        persona.attributes.iter().map(|a| a.value).collect()
    }

    fn state(state: Value) -> impl Fn(&mut ComputedCharacter) {
        let state: Sr6MatrixState = serde_json::from_value(state).unwrap();
        move |c| c.condition.sr6_matrix = state.clone()
    }

    #[test]
    fn a_living_persona_comes_from_the_mind() {
        let c = shown(|_| {});
        assert_eq!(values(&c), [2, 3, 5, 4]);
        let modes = &matrix(&c).modes;
        let modes: Vec<_> = modes
            .iter()
            .map(|m| (m.name.as_str(), m.initiative, m.dice, m.needs.len()))
            .collect();
        assert_eq!(modes[1..], [("Hot-sim VR", 8, 3, 0)]);
        let r = matrix(&c).resonance.as_ref().unwrap();
        assert_eq!((r.form_fading, r.sprite_fading), (9, 6));
        assert_eq!((r.tasking, r.attack_rating), (Some(6), 4));

        // Points are limited by half the attribute, rounded up, and by Resonance.
        let c = shown(state(json!({"bonus": [2, 0, 3, 1]})));
        assert_eq!(values(&c), [3, 3, 8, 4]);
        assert_eq!(c.unapplied.len(), 2, "{:?}", c.unapplied);
    }

    #[test]
    fn a_device_is_used_if_the_player_chose_it() {
        let link = |active| OwnedItem {
            id: "link".to_string(),
            name: "Tin Can".to_string(),
            kind: "gear/gears".to_string(),
            active,
            data: json!({"deviceRating": 1, "dataProcessing": 1, "firewall": 0}),
            ..Default::default()
        };
        let c = shown(|c| c.base.items = vec![link(false)]);
        assert!(!matrix(&c).devices[0].used);
        assert!(matrix(&c).resonance.as_ref().unwrap().in_use);
        let c = shown(|c| c.base.items = vec![link(true)]);
        assert_eq!(values(&c), [0, 0, 1, 0]);
        assert!(!matrix(&c).resonance.as_ref().unwrap().in_use);
    }

    #[test]
    fn an_echo_goes_with_its_grade() {
        let c = shown(|c| {
            c.base.purchases.submersions = vec![Default::default()];
            c.base.items = vec![
                echo("a", "Sleaze", json!({"chosenAttribute": 1})),
                echo("b", "Attack", json!({"chosenAttribute": 1})),
            ];
        });
        let mut wanted = values(&shown(|_| {}));
        wanted[1] += 1;
        assert_eq!(values(&c), wanted);
        assert!(c.unapplied.iter().any(|n| n.contains("grade 2")));
    }

    #[test]
    fn echoes_and_forms_that_last_change_it() {
        let c = shown(|c| {
            c.base.purchases.submersions = vec![Default::default(); 3];
            c.base.items = vec![
                echo("a", "Sleaze", json!({"chosenAttribute": 1})),
                echo("b", "", json!({"hotSimDice": 1, "biofeedback": 2})),
            ];
            c.base.complex_forms = vec![
                form(
                    "up",
                    "Attack",
                    json!({"skill": "Electronics", "raises": true}),
                ),
                form("hush", "Hush", json!({"program": true})),
                form("odd", "Unheard", json!({"program": true})),
                form("calm", "", json!({"skill": "Cracking", "noise": true})),
            ];
            state(json!({"sustained": [
                {"form": "up", "hits": 9}, {"form": "hush"}, {"form": "calm", "hits": 1},
                {"form": "odd", "by_sprite": true}, {"form": "gone"},
            ]}))(c);
        });
        assert_eq!(values(&c), [4, 4, 5, 4]);
        let m = matrix(&c);
        assert_eq!(m.persona.as_ref().unwrap().noise_reduction, 3);
        assert_eq!((m.modes[1].dice, m.modes[1].minor_actions), (4, 5));
        assert_eq!(m.defenses.last().unwrap().value, 6);
        let r = m.resonance.as_ref().unwrap();
        assert_eq!((r.sustaining, r.echoes_left, r.next_grade), (6, 1, 14));
        let pools: Vec<_> = r.forms.iter().map(|f| (f.name.as_str(), f.pool)).collect();
        // Cracking can't be tried without a rank.
        let wanted = [("up: Attack", Some(3)), ("hush: Hush", None)];
        assert_eq!(pools[..2], wanted);
        assert_eq!(pools[3].1, None);
        assert_eq!(c.unapplied.len(), 1, "{:?}", c.unapplied);
    }

    #[test]
    fn sprites_go_by_their_level() {
        let c = shown(|c| c.base.items = vec![gnat("g", true)]);
        let s = &matrix(&c).resonance.as_ref().unwrap().sprites[0];
        assert_eq!(s.attributes, [0, 10, 3, 4]);
        assert_eq!((s.initiative, s.initiative_dice), (11, 3));
        assert_eq!((s.condition_monitor, s.pool, s.tasks), (10, 6, 2));
        assert!(formula("L + x", 1).is_err());
        assert!(formula("", 1).is_err());
    }

    fn check(c: &ComputedCharacter, event: &LedgerEvent) -> Result<(), Said> {
        let mut c = c.clone();
        c.learning = sr6_learning::of(&c, &skills(), false);
        sr6_learning::check(&c, event)
    }

    #[test]
    fn submersion_has_a_price_and_a_limit() {
        let grade = |new_grade, karma_cost| LedgerEvent::Submerged {
            new_grade,
            karma_cost,
            step: Default::default(),
            nuyen: 0,
        };
        let c = shown(|_| {});
        assert_eq!(check(&c, &grade(1, 11)), Ok(()));
        assert!(check(&c, &grade(1, 10)).is_err());
        assert!(check(&c, &grade(2, 12)).is_err());
        let most = |grades| {
            let c = shown(|c| {
                c.base.purchases.submersions = vec![Default::default(); grades];
                c.base.racial_limits = Some(limits());
            });
            assert!(
                check(&c, &grade(grades as u8 + 1, 11 + grades as i32)).is_ok() == (grades < 4)
            );
            let all = sr6_learning::of(&c, &skills(), false).attributes;
            all.into_iter()
                .find(|r| r.name == "resonance")
                .unwrap()
                .most
        };
        assert_eq!([0, 2, 4, 5].map(most), [6, 8, 10, 10]);
        let mundane = shown(|c| c.base.magic_tradition = None);
        assert!(check(&mundane, &grade(1, 11)).is_err());
        assert!(matrix(&mundane).resonance.is_none());
    }

    fn limits() -> crate::model::attributes::RacialLimits {
        serde_json::from_value(json!({
            "metatype": "Mole", "edition": "SR6", "body": [1, 6], "agility": [1, 6],
            "reaction": [1, 6], "strength": [1, 6], "willpower": [1, 6], "logic": [1, 6],
            "intuition": [1, 6], "charisma": [1, 6], "edge": [1, 6], "priority": [],
        }))
        .unwrap()
    }

    #[test]
    fn forms_echoes_and_sprites_have_limits() {
        let hum = |id: &str, choice: &str| {
            let mut form = form(id, choice, json!({}));
            form.name = "Hum".to_string();
            form.data.as_mut().unwrap()["rules"] = json!({"pick": {"open": true}});
            LedgerEvent::FormChanged {
                form: Box::new(form),
                karma_cost: 5,
            }
        };
        let c = shown(|c| {
            let LedgerEvent::FormChanged { form, .. } = hum("one", "Low") else {
                unreachable!()
            };
            c.base.complex_forms = vec![*form];
        });
        assert_eq!(check(&c, &hum("two", "High")), Ok(()));
        for (id, choice) in [("two", "Low"), ("one", "High"), ("two", "")] {
            assert!(check(&c, &hum(id, choice)).is_err(), "{id} {choice}");
        }

        let get = |item: OwnedItem| LedgerEvent::ItemAcquired {
            item: Box::new(item),
            parent_id: None,
            nuyen: 0,
            karma: 0,
        };
        assert!(check(&c, &get(echo("a", "", json!({})))).is_err());
        let deep = shown(|c| {
            c.base.purchases.submersions = vec![Default::default(); 2];
            c.base.items = vec![echo("a", "", json!({}))];
        });
        assert!(check(&deep, &get(echo("b", "", json!({})))).is_err());
        assert_eq!(check(&deep, &get(echo("b", "Loud", json!({})))), Ok(()));
        let lost = LedgerEvent::ItemRemoved {
            item_id: "a".to_string(),
            item_name: String::new(),
            nuyen: 0,
            reason: String::new(),
        };
        assert!(check(&deep, &lost).is_err());

        let crowd = shown(|c| {
            c.base.items = (0..4).map(|i| gnat(&format!("r{i}"), true)).collect();
            c.base.items.push(gnat("new", false));
        });
        assert!(check(&crowd, &get(gnat("x", false))).is_err());
        assert_eq!(check(&c, &get(gnat("x", false))), Ok(()));
        let register = LedgerEvent::ItemChanged {
            item_id: "new".to_string(),
            item_name: String::new(),
            change: Box::new(ItemChange {
                bonded: Some(true),
                ..Default::default()
            }),
            nuyen: 0,
            karma: 0,
        };
        assert!(check(&crowd, &register).is_err());
    }

    #[test]
    fn what_isnt_applied_is_said() {
        let mut half = facts();
        half.programs[0].1.partly = true;
        let mut c = shown(|c| {
            c.base.complex_forms = vec![form("copy", "Hush", json!({"program": true}))];
            state(json!({"sustained": [{"form": "copy", "hits": 1}]}))(c);
        });
        c.unapplied.clear();
        sr6_matrix::connect(&mut c, &skills(), &half);
        let notes = c.unapplied.join("; ");
        assert!(notes.contains("Hush: only partly applied"), "{notes}");
    }

    #[test]
    fn a_quality_helps_to_sustain_forms_too() {
        let c = shown(|c| {
            c.base.complex_forms = ["a", "b", "c"]
                .map(|id| form(id, "", json!({"noise": true})))
                .to_vec();
            c.base.qualities = vec![Quality {
                level: 2,
                data: Some(json!({"magic": {"sustains": 1, "sustainsDrain": 4}})),
                ..Default::default()
            }];
            state(json!({"sustained": [{"form": "a"}, {"form": "b"}, {"form": "c"}]}))(c);
        });
        assert_eq!(matrix(&c).resonance.as_ref().unwrap().sustaining, 2);
        // A form that is harder than the quality allows costs dice whatever else is free.
        let c = shown(|c| {
            let mut hard = form("a", "", json!({"noise": true}));
            hard.data.as_mut().unwrap()["fadeValue"] = json!(5);
            c.base.complex_forms = vec![hard, form("b", "", json!({"noise": true}))];
            c.base.qualities = vec![Quality {
                level: 2,
                data: Some(json!({"magic": {"sustains": 1, "sustainsDrain": 4}})),
                ..Default::default()
            }];
            state(json!({"sustained": [{"form": "a"}, {"form": "b"}]}))(c);
        });
        assert_eq!(matrix(&c).resonance.as_ref().unwrap().sustaining, 2);
    }

    #[test]
    fn a_form_can_run_an_autosoft() {
        let c = shown(|c| {
            c.base.complex_forms = vec![
                form("one", "Autosoft: Hush: teapot", json!({"program": true})),
                form("two", "Autosoft: Unheard", json!({"program": true})),
                form("idle", "Autosoft: Hush", json!({"program": true})),
            ];
            state(json!({"sustained": [{"form": "one"}, {"form": "two"}]}))(c);
        });
        let m = matrix(&c);
        // The program of that name isn't running.
        assert_eq!(m.persona.as_ref().unwrap().noise_reduction, 0);
        let r = m.resonance.as_ref().unwrap();
        assert_eq!(r.autosofts, ["Hush: teapot", "Unheard"]);
        assert_eq!(r.autosoft_rating, 5);
        assert_eq!(c.unapplied.len(), 1, "{:?}", c.unapplied);
        assert!(c.unapplied[0].contains("no autosoft 'Unheard'"));
    }
}
