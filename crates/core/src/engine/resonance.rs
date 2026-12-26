//! What a technomancer can do: fading, complex forms, sprites, submersion and the living persona.
//! Rules are in section 2 of `docs/parity/creation-sr4.md` and `creation-sr5.md`, and section 3 of
//! `effects-sr4.md` and `effects-sr5.md`.

use crate::model::said::{Arg, Said, k, name};
use crate::say;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{
    effects::{EffectKind, total},
    magic::{self, FETTER, all_of, by_strength, list, resisting_attributes},
    pools::attribute,
    sr4_forms,
};
use crate::ledger::events::LedgerEvent;
use crate::model::rule_table::{Rule, Rules};
use crate::model::{
    character::{CharacterBase, ComputedCharacter},
    edition::Edition,
    magic::{ComplexForm, GradeStep, MagicTradition},
    qualities::GRANTED,
};

pub const STREAM: &str = "streams/traditions";
pub const PARAGON: &str = "paragons/mentors";
pub const SPRITE: &str = "streams/spirits";
pub const ECHO: &str = "echoes/echoes";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Resonance {
    /// The attributes that resist fading. Empty: not a technomancer.
    pub fading_attributes: Vec<String>,
    /// Sprites it can compile.
    pub sprites: Vec<String>,
    pub can_fetter: bool,
    /// Dice to thread a complex form: SR4 raises its rating for a while, SR5 uses it.
    pub threading: Option<i32>,
    /// In the order of the character's complex forms.
    pub forms: Vec<FormDice>,
    pub form_limit: i32,
    /// Karma for another complex form in play.
    pub new_form: i32,
    /// SR4: the same for a skillsoft.
    #[serde(default)]
    pub new_skillsoft: i32,
    /// Echoes or complex forms still to be learned for the grades of submersion.
    pub free_lessons: i32,
    /// Complex forms sustained without a penalty.
    pub free_sustained: i32,
    /// None: not a technomancer.
    pub persona: Option<Persona>,
    /// Karma for the next grade of submersion. The place is 1 for a group, 2 for a task and 4 for
    /// schooling, added up.
    pub next_grade: Vec<i32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FormDice {
    pub id: String,
    /// Empty: no one skill is used with it.
    pub skill: String,
    pub pool: Option<i32>,
    /// SR5: fading with everything that changes it, such as "L-1".
    pub fading: String,
    /// SR5: fading at level 1, 2 and so on, to twice Resonance. Empty: it doesn't go by level.
    pub fading_by_level: Vec<i32>,
    /// SR4: the highest rating it can have.
    pub highest: i32,
    /// SR4: karma for the next rating in play.
    pub next_karma: i32,
    /// SR4: karma for another option, or another rating of one.
    pub option_karma: i32,
    /// SR4: how many options fit in.
    pub option_room: i32,
    /// SR4: attributes and the dice with each, if the table rolls forms with them.
    #[serde(default)]
    pub by_attribute: Vec<(String, i32)>,
}

/// What a technomancer has in place of a commlink or deck.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Persona {
    pub attributes: Vec<PersonaAttribute>,
    /// In VR; in the physical world its own initiative counts.
    pub initiatives: Vec<PersonaInitiative>,
    /// Boxes for Matrix damage, which a technomancer takes as Stun.
    pub monitor: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PersonaAttribute {
    pub name: String,
    pub value: i32,
    /// How much of `value` is from bonuses.
    pub bonus: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PersonaInitiative {
    pub name: String,
    pub score: i32,
    /// SR5: dice. SR4: passes.
    pub dice: i32,
}

pub fn of(c: &ComputedCharacter) -> Resonance {
    if c.computed_attributes.resonance.is_none() {
        return Resonance::default();
    }
    let sum = |kind| total(&c.effects, kind, c.base.edition) as i32;
    let new_form = |category: &str| match c.base.edition {
        Edition::SR4 => sr4_forms::first(category, c.base.rules()),
        _ => c.base.rules().get(Rule::NewFormKarma),
    };
    Resonance {
        fading_attributes: fading_attributes(&c.base),
        sprites: sprites(c),
        can_fetter: can_fetter(c),
        threading: threading(c, "", "Software"),
        forms: c.base.complex_forms.iter().map(|f| form(c, f)).collect(),
        form_limit: form_limit(c),
        new_form: new_form(""),
        new_skillsoft: new_form("Skillsofts"),
        free_lessons: (c.base.purchases.submersions.len() as i32 - lessons(&c.base)).max(0),
        free_sustained: sum(EffectKind::FreeSustain),
        persona: Some(persona(c)),
        next_grade: next_grade(&c.base),
    }
}

// -- Game data --

/// The name a part of the persona is shown with.
pub(super) fn persona_part(tag: &str) -> Option<&'static str> {
    Some(match tag {
        "response" => k("Response"),
        "signal" => k("Signal"),
        "firewall" => k("Firewall"),
        "system" => k("System"),
        "biofeedback" => k("Biofeedback filter"),
        "devicerating" => k("Device Rating"),
        "attack" => k("Attack"),
        "sleaze" => k("Sleaze"),
        "dataprocessing" => k("Data Processing"),
        _ => return None,
    })
}

/// The skill an SR5 Matrix action is rolled with. "Brute Force (2 Marks)" is Brute Force.
pub fn action_skill(action: &str) -> Option<&'static str> {
    let action = action.split(" (").next().unwrap_or(action);
    Some(match action {
        "Brute Force" | "Crash Program" | "Data Spike" | "Denial of Service" | "Haywire" => {
            "Cybercombat"
        }
        "Detect Target Lock"
        | "Edit File"
        | "Erase Mark"
        | "Erase Matrix Signature"
        | "Format Device"
        | "I Am the Firewall"
        | "Intervene"
        | "Matrix Perception"
        | "Matrix Search"
        | "Reboot Device"
        | "Tag"
        | "Terminate Data Transfer"
        | "Trace Icon"
        | "Trackback"
        | "Transfer Data" => "Computer",
        "Break Target Lock"
        | "Calibration"
        | "Check Overwatch Score"
        | "Confuse Pilot"
        | "Hide"
        | "Jam Signals"
        | "Jump into Rigged Device"
        | "Snoop"
        | "Squelch"
        | "Subvert Infrastructure"
        | "Suppress Noise"
        | "Target Device"
        | "Watchdog" => "Electronic Warfare",
        "Crack File" | "Hack on the Fly" | "Masquerade" | "Spoof Command" => "Hacking",
        "Jack Out" => "Hardware",
        "Disarm Data Bomb" | "Garbage In/Garbage Out" | "Set Data Bomb" | "Threading" => "Software",
        _ => return None,
    })
}

// -- Stream --

/// The attributes added up against fading. Characters without a stream use the usual ones.
pub fn fading_attributes(base: &CharacterBase) -> Vec<String> {
    let of_stream = resisting_attributes(base, STREAM);
    match of_stream.is_empty() {
        true => ["WIL", "RES"].map(str::to_string).to_vec(),
        false => of_stream,
    }
}

fn sprites(c: &ComputedCharacter) -> Vec<String> {
    let of_streams = all_of(&c.base, STREAM).flat_map(|s| list(s.data["spirits"].get("spirit")));
    let of_streams = of_streams.filter_map(Value::as_str);
    let more = c
        .effects
        .iter()
        .filter(|e| e.kind == EffectKind::SpriteType);
    let mut out: Vec<String> = vec![];
    for name in of_streams.chain(more.map(|e| e.name.as_str())) {
        if !out.iter().any(|n| n == name) {
            out.push(name.to_string());
        }
    }
    out
}

fn can_fetter(c: &ComputedCharacter) -> bool {
    let mut all = c.effects.iter();
    all.any(|e| e.kind == EffectKind::SpriteFettering)
}

// -- Complex forms --

/// Dice of a skill with Resonance in place of its own attribute. A specialization in the form
/// helps.
fn threading(c: &ComputedCharacter, form: &str, skill: &str) -> Option<i32> {
    let skill = c.pools.skills.iter().find(|s| s.name == skill)?;
    let special = skill.specializations.iter().filter(|x| x.name == form);
    let special = special.map(|x| i32::from(x.bonus)).max().unwrap_or(0);
    let action = c.effects.iter().filter(|e| {
        e.kind == EffectKind::Skill && e.name == skill.name && e.condition == "Threading"
    });
    let action = action.map(|e| e.value as i32).sum::<i32>();
    let own = attribute(c, &skill.attribute);
    let pool = skill.pool? - own + attribute(c, "RES") + special + action;
    Some(pool.max(0))
}

/// The highest rating an SR4 form can have.
fn highest(c: &ComputedCharacter, form: &ComplexForm) -> i32 {
    let resonance = attribute(c, "RES");
    match form.field("maxrating").parse() {
        Ok(own) if own > 0 => resonance.min(own),
        _ => resonance,
    }
}

fn form(c: &ComputedCharacter, form: &ComplexForm) -> FormDice {
    let id = form.id.clone();
    if c.base.edition == Edition::SR4 {
        let skill = match form.field("skill") {
            "None" | "Varies" => "",
            named => named,
        };
        let known = c.pools.skills.iter().find(|s| s.name == skill);
        // The form's rating stands in for the attribute.
        let pool = known.and_then(|s| Some(s.pool? - attribute(c, &s.attribute)));
        let attributes = ["BOD", "AGI", "REA", "STR", "CHA", "INT", "LOG", "WIL"].into_iter();
        let attributes = attributes.filter(|_| c.base.rules().on(Rule::FormsWithAttribute));
        let with = |code: &str| Some((code.to_string(), (pool? + attribute(c, code)).max(0)));
        let by_attribute = attributes.filter_map(with).collect();
        return FormDice {
            id,
            skill: skill.to_string(),
            pool: pool.map(|p| (p + i32::from(form.rating)).max(0)),
            highest: highest(c, form),
            next_karma: sr4_forms::next(form, c.base.rules()),
            option_karma: sr4_forms::option(form, c.base.rules()),
            option_room: sr4_forms::room(form) as i32,
            by_attribute,
            ..Default::default()
        };
    }
    let skill = match form.field("useskill") {
        "" => "Software",
        named => named,
    };
    let change = c.effects.iter().filter(|e| {
        e.kind == EffectKind::FadingValue && (e.name.is_empty() || e.name == form.name)
    });
    let change = change.map(|e| e.value).sum();
    let levels = 2 * attribute(c, "RES");
    let (fading, fading_by_level) = by_strength(&form.fading, 'L', change, 2.0, levels);
    FormDice {
        id,
        skill: skill.to_string(),
        pool: threading(c, &form.name, skill),
        fading,
        fading_by_level,
        ..Default::default()
    }
}

/// Complex forms the character can know.
fn form_limit(c: &ComputedCharacter) -> i32 {
    2 * match c.base.edition {
        Edition::SR4 => i32::from(c.base.attributes.logic),
        _ => attribute(c, "RES"),
    }
}

// -- Living persona --

fn persona(c: &ComputedCharacter) -> Persona {
    let sr4 = c.base.edition == Edition::SR4;
    let a = |code| attribute(c, code);
    let bonus = |name: &str| {
        let all = c.effects.iter();
        let mine = all.filter(|e| e.kind == EffectKind::LivingPersona && e.name == name);
        mine.map(|e| e.value as i32).sum::<i32>()
    };
    let of = |name: &str, base: i32| PersonaAttribute {
        name: name.to_string(),
        value: (base + bonus(name)).max(0),
        bonus: bonus(name),
    };
    let sum = |kind| total(&c.effects, kind, c.base.edition) as i32;
    let more_dice =
        sum(EffectKind::MatrixInitiativeDice) + sum(EffectKind::MatrixInitiativeDiceExtra);
    let monitor = c.stun_condition_monitor;
    if sr4 {
        let resonance = a("RES");
        let capped = [
            ("Firewall", a("WIL")),
            ("Response", a("INT")),
            ("Signal", (resonance + 1) / 2),
            ("System", a("LOG")),
        ];
        let mut attributes: Vec<_> = capped
            .map(|(name, base)| {
                let mut found = of(name, base);
                found.value = found.value.min(resonance);
                found
            })
            .into();
        attributes.push(of("Biofeedback filter", a("CHA")));
        let critter = c.base.racial_limits.as_ref();
        let critter = critter.and_then(|l| l.critter.as_ref());
        // A sprite has the one its entry says.
        let own = critter.and_then(|critter| critter.initiative);
        let score = 2 * a("INT") + 1 + bonus("Response");
        return Persona {
            attributes,
            initiatives: vec![PersonaInitiative {
                name: k("Hot sim").to_string(),
                score: own.map_or(score, i32::from),
                dice: 3 + more_dice,
            }],
            monitor,
        };
    }
    let attributes = vec![
        of("Attack", a("CHA")),
        of("Sleaze", a("INT")),
        of("Data Processing", a("LOG")),
        of("Firewall", a("WIL")),
        of("Device Rating", a("RES")),
    ];
    let score = a("INT") + attributes[2].value + sum(EffectKind::MatrixInitiative);
    let rules = c.base.rules();
    let initiatives = [
        (k("Cold sim"), rules.cold_sim(more_dice)),
        (k("Hot sim"), rules.hot_sim(more_dice)),
    ];
    let initiatives = initiatives.map(|(name, dice)| PersonaInitiative {
        name: name.to_string(),
        score,
        dice,
    });
    Persona {
        attributes,
        initiatives: initiatives.into(),
        monitor,
    }
}

// -- Essence --

/// Points of each lost with Essence.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SpecialLoss {
    pub magic: u8,
    pub resonance: u8,
}

// -- Sprites --

/// Services owed by all the character's sprites, and the levels of those fettered.
pub fn services(base: &CharacterBase) -> (i32, i32) {
    let services = all_of(base, SPRITE).map(|s| s.quantity as i32).sum();
    let fettered = all_of(base, SPRITE).filter(|s| s.children.iter().any(|x| x.kind == FETTER));
    (services, fettered.map(|s| s.rating).sum())
}

// -- Submersion --

/// Karma for a grade of submersion, rounded up.
pub fn grade_karma<'a>(rules: impl Into<Rules<'a>>, grade: u8, step: GradeStep) -> i32 {
    let rules = rules.into();
    let (group, task, schooling) = match rules.edition {
        Edition::SR4 => (2, 2, 0),
        _ => (1, 2, i32::from(rules.on(Rule::TechnomancerSchooling))),
    };
    let less = [
        (step.group, group),
        (step.ordeal, task),
        (step.schooling, schooling),
    ];
    let less: i32 = less.into_iter().filter(|l| l.0).map(|l| l.1).sum();
    (rules.grade(grade) * (10 - less) + 9) / 10
}

fn next_grade(base: &CharacterBase) -> Vec<i32> {
    let grade = base.purchases.submersions.len() as u8 + 1;
    let steps = (0..8).map(|n| GradeStep {
        group: n & 1 > 0,
        ordeal: n & 2 > 0,
        schooling: n & 4 > 0,
    });
    steps.map(|s| grade_karma(base.rules(), grade, s)).collect()
}

/// Karma for the grades a character starts play with, and the echoes beyond one a grade.
pub fn submersion_karma(base: &CharacterBase) -> i32 {
    let steps = &base.purchases.submersions;
    let grades = steps.iter().zip(1..);
    let grades: i32 = grades.map(|(s, g)| grade_karma(base.rules(), g, *s)).sum();
    grades + base.rules().get(Rule::MetamagicKarma) * (lessons(base) - steps.len() as i32).max(0)
}

/// Echoes and complex forms learned with grades of submersion.
fn lessons(base: &CharacterBase) -> i32 {
    let echoes = all_of(base, ECHO).filter(|i| !i.id.starts_with(GRANTED));
    let forms = base.complex_forms.iter().filter(|f| f.free);
    (echoes.count() + forms.count()) as i32
}

// -- In play --

/// The price of submersion or a complex form, if the rules allow it as the event says. None: the
/// event is about something else. `c.resonance` must be filled in.
pub(super) fn check(c: &ComputedCharacter, event: &LedgerEvent) -> Result<Option<i32>, Said> {
    let r = &c.resonance;
    let priced = |name: Arg, right: i32, says: i32| match says == right {
        true => Ok(Some(right)),
        false => Err(say!("{name} costs {karma} karma", name, karma = right)),
    };
    match event {
        LedgerEvent::Submerged { .. } | LedgerEvent::FormChanged { .. } if r.persona.is_none() => {
            Err(say!("Only a technomancer can do that"))
        }
        LedgerEvent::Submerged {
            new_grade,
            karma_cost,
            step,
            ..
        } => {
            let taken = c.base.purchases.submersions.len();
            magic::next_grade_allowed(
                *new_grade,
                taken,
                k("Resonance"),
                c.computed_attributes.resonance,
            )?;
            let right = grade_karma(c.base.rules(), *new_grade, *step);
            match *karma_cost == right {
                true => Ok(Some(right)),
                false => Err(say!(
                    "Grade {grade} costs {karma} karma",
                    grade = new_grade,
                    karma = right
                )),
            }
        }
        LedgerEvent::ItemAcquired { item, karma, .. } if item.kind == ECHO => {
            let right = match r.free_lessons > 0 {
                true => 0,
                false => c.base.rules().get(Rule::MetamagicKarma),
            };
            priced(name(ECHO, &item.name), right, *karma)
        }
        LedgerEvent::FormChanged { form, karma_cost } => {
            let name = name("programs/programs", &form.name);
            let Some(old) = c.base.complex_forms.iter().find(|f| f.id == form.id) else {
                let any = c.base.rules().on(Rule::FormsLikeSpells);
                if form.rating > 1 && !any || !form.options.is_empty() {
                    return Err(say!("{name} starts at rating 1", name));
                }
                let right = match form.free {
                    true if r.free_lessons == 0 => {
                        return Err(say!(
                            "{name}: every grade has taught something already",
                            name
                        ));
                    }
                    true => 0,
                    false if c.base.edition == Edition::SR4 => {
                        sr4_forms::first(&form.category, c.base.rules())
                    }
                    false => r.new_form,
                };
                return priced(name, right, *karma_cost);
            };
            let dice = r.forms.iter().find(|d| d.id == form.id);
            let highest = dice.map_or(0, |d| d.highest);
            let right = sr4_forms::step(old, form, highest, c.base.rules())?;
            priced(name, right, *karma_cost)
        }
        _ => Ok(None),
    }
}

// -- Checks --

/// What the character has that the rules on Resonance don't allow. Some are for new characters
/// only.
pub fn problems(c: &ComputedCharacter, new: bool) -> Vec<(&'static str, Said)> {
    let mut out = vec![];
    let base = &c.base;
    let sr4 = base.edition == Edition::SR4;
    let resonance = attribute(c, "RES");
    let known = base.complex_forms.len() as i32;
    let limit = form_limit(c);
    if known > limit {
        let by = match sr4 {
            true => say!("Logic {logic}", logic = &base.attributes.logic),
            false => say!("Resonance {resonance}", resonance),
        };
        let message = say!(
            "{known} complex forms known; {by} allows {limit}",
            known,
            by,
            limit
        );
        out.push(("complex_forms", message));
    }
    for form in base.complex_forms.iter().filter(|_| sr4) {
        let (rating, most) = (i32::from(form.rating), highest(c, form));
        if rating > most {
            let name = name("programs/programs", &form.name);
            let message = match most < resonance {
                true => say!(
                    "Complex form {name} can't be above rating {most}",
                    name,
                    most
                ),
                false => say!(
                    "Complex form {name} rating {rating} exceeds Resonance {most}",
                    name,
                    rating,
                    most
                ),
            };
            out.push(("complex_forms", message));
        }
        if form.category == "Autosoft" && !base.rules().on(Rule::AutosoftForms) {
            let message = say!(
                "Technomancers can't learn autosofts such as {name}",
                name = name("programs/programs", &form.name)
            );
            out.push(("complex_forms", message));
        }
        let options = sr4_forms::problems(form).into_iter();
        out.extend(options.map(|message| ("complex_forms", message)));
    }
    let grade = base.purchases.submersions.len() as i32;
    if c.computed_attributes.resonance.is_some() && grade > resonance {
        let message = say!(
            "Grade {grade} of submersion needs Resonance of at least {grade}",
            grade
        );
        out.push(("submersions", message));
    }
    let highest_level = if new { resonance } else { 2 * resonance };
    let mut fettered = 0;
    for sprite in all_of(base, SPRITE) {
        fettered += i32::from(sprite.children.iter().any(|x| x.kind == FETTER));
        if sprite.rating > highest_level {
            let (name, level) = (name(&sprite.kind, &sprite.name), sprite.rating);
            let message = say!(
                "{name} has level {level}; Resonance allows {highest_level}",
                name,
                level,
                highest_level
            );
            out.push(("sprites", message));
        }
    }
    // One that owes nothing more is free to go, and one that is fettered doesn't count.
    let registered = all_of(base, SPRITE)
        .filter(|s| s.bonded && s.quantity > 0.0 && !s.children.iter().any(|x| x.kind == FETTER));
    let registered = registered.count() as i32;
    let counts = match base.rules().on(Rule::SpritesByLogic) {
        true => "LOG",
        false => "CHA",
    };
    let most = attribute(c, counts) * base.rules().get(Rule::RegisteredSprites);
    if registered > most {
        let message = say!(
            "{registered} sprites are registered; {most} is the most",
            registered,
            most
        );
        out.push(("sprites", message));
    }
    if fettered > 0 && !can_fetter(c) {
        out.push((
            "sprites",
            say!("Only a technoshaman can have a fettered sprite"),
        ));
    }
    if fettered > 1 {
        out.push(("sprites", say!("Only one sprite can be fettered")));
    }
    let grade = base.purchases.submersions.len() as i32;
    if base.attributes.resonance.is_some() && grade > resonance {
        let message = say!(
            "Submersion grade {grade} is above Resonance {resonance}",
            grade,
            resonance
        );
        out.push(("submersion", message));
    }
    if base.magic_tradition == Some(MagicTradition::Technomancer) && base.attributes.magic.is_some()
    {
        out.push(("resonance", say!("A technomancer can't have Magic")));
    }
    let follows = base.qualities.iter().find(|q| q.name == "Paragon");
    match (follows, all_of(base, PARAGON).next()) {
        // Without its game data the quality is from before paragons could be chosen.
        (Some(quality), None) if quality.data.is_some() => {
            out.push(("paragon", say!("Which paragon isn't chosen")));
        }
        (None, Some(paragon)) => out.push((
            "paragon",
            say!(
                "{name} needs the quality Paragon",
                name = name(&paragon.kind, &paragon.name)
            ),
        )),
        _ => {}
    }
    out
}
