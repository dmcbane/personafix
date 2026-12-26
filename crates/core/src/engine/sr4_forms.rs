//! What the complex forms of SR4 and the options built into them cost.

use crate::model::said::{Said, name};
use crate::model::{
    magic::{ComplexForm, FormOption},
    rule_table::{Rule, Rules},
};
use crate::say;

const SKILLSOFTS: &str = "Skillsofts";

fn skillsoft(form: &ComplexForm) -> bool {
    form.category == SKILLSOFTS
}

/// Karma for a form of a category at rating 1.
pub fn first(category: &str, rules: Rules) -> i32 {
    rules.get(match rules.on(Rule::FormsLikeSpells) {
        true => Rule::SpellKarma,
        false if category == SKILLSOFTS => Rule::SkillsoftFormKarma,
        false => Rule::NewFormKarma,
    })
}

/// Karma for the next rating.
pub fn next(form: &ComplexForm, rules: Rules) -> i32 {
    match skillsoft(form) {
        _ if rules.on(Rule::FormsLikeSpells) => 0,
        true => rules.get(Rule::SkillsoftFormKarma),
        false => rules.get(Rule::FormKarma) * (i32::from(form.rating) + 1),
    }
}

/// Karma for a new option, or for its next rating.
pub fn option(form: &ComplexForm, rules: Rules) -> i32 {
    rules.get(match skillsoft(form) {
        true => Rule::SkillsoftFormKarma,
        false => Rule::FormOptionKarma,
    })
}

fn option_levels(form: &ComplexForm) -> i32 {
    let levels = form.options.iter().map(|o| i32::from(o.rating.max(1)));
    levels.sum()
}

/// Points or karma for a form of a new character, with its options.
pub fn at_creation(form: &ComplexForm, rules: Rules, karma: bool) -> i32 {
    // Forms from before ratings were recorded count as rating 1.
    let rating = i32::from(form.rating.max(1));
    if !karma {
        let own = match rules.on(Rule::FormsLikeSpells) {
            true => rules.get(Rule::SpellPoints),
            false => rules.get(Rule::FormPoints) * rating,
        };
        return own + rules.get(Rule::FormOptionPoints) * option_levels(form);
    }
    let raised = (1..form.rating.max(1)).map(|rating| {
        let below = ComplexForm {
            rating,
            category: form.category.clone(),
            ..Default::default()
        };
        next(&below, rules)
    });
    first(&form.category, rules) + raised.sum::<i32>() + option(form, rules) * option_levels(form)
}

/// How many options fit in.
pub fn room(form: &ComplexForm) -> usize {
    usize::from(form.rating.div_ceil(2))
}

/// What is wrong with the options.
pub fn problems(form: &ComplexForm) -> Vec<Said> {
    let (name, count, room) = (&form.name, form.options.len(), room(form));
    let mut out = vec![];
    if count > room {
        out.push(say!(
            "Complex form {name} has {count} options; its rating allows {room}",
            name,
            count,
            room
        ));
    }
    let above = |o: &&FormOption| o.rating > o.most;
    for o in form.options.iter().filter(above) {
        let (option, most) = (&o.name, o.most);
        out.push(say!(
            "{name}: {option} can't be above rating {most}",
            name,
            option,
            most
        ));
    }
    out
}

/// The price of one more step in play: a rating, a new option or an option's next rating.
pub fn step(old: &ComplexForm, new: &ComplexForm, highest: i32, rules: Rules) -> Result<i32, Said> {
    let name = name("programs/programs", &new.name);
    let rating = old.rating.saturating_add(1);
    if new.options == old.options {
        if rules.on(Rule::FormsLikeSpells) {
            return match (1..=highest).contains(&i32::from(new.rating)) {
                true => Ok(0),
                false => Err(say!("{name} can't have that rating", name)),
            };
        }
        if i32::from(rating) > highest {
            return Err(say!("{name} can't be raised", name));
        }
        return match new.rating == rating {
            true => Ok(next(old, rules)),
            false => Err(say!(
                "{name} goes from {old} to {rating}",
                name,
                old = old.rating,
                rating
            )),
        };
    }
    let before = |o: &FormOption| old.options.iter().find(|b| b.name == o.name);
    let changed = new.options.iter().filter(|o| before(o) != Some(o));
    let changed: Vec<_> = changed.collect();
    let more = new.options.len() as i32 - old.options.len() as i32;
    let one_step = match changed[..] {
        [one] => match before(one) {
            Some(was) => more == 0 && one.rating == was.rating.saturating_add(1),
            None => more == 1 && one.rating <= 1,
        },
        _ => false,
    };
    if !one_step || new.rating != old.rating {
        return Err(say!("{name}: one change at a time", name));
    }
    match problems(new).into_iter().next() {
        Some(problem) => Err(problem),
        None => Ok(option(new, rules)),
    }
}
