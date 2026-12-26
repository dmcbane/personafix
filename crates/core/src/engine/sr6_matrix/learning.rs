//! What a technomancer can learn in play, and at which price. p. 69, 189-195.

use super::{
    data::effect,
    emerged::{ECHO, FORM, SPRITE, echoes, grade, is_technomancer},
};
use crate::ledger::events::ItemChange;
use crate::model::said::{self, Said};
use crate::model::{
    character::ComputedCharacter,
    items::OwnedItem,
    magic::{ComplexForm, GradeStep},
};
use crate::say;

type Allowed = Result<(), Said>;

fn technomancer(c: &ComputedCharacter) -> Allowed {
    match is_technomancer(c) {
        true => Ok(()),
        false => Err(say!("Only technomancers have Resonance")),
    }
}

fn resonance(c: &ComputedCharacter) -> usize {
    c.computed_attributes.resonance.unwrap_or(0).into()
}

/// Karma for another grade.
pub fn submersion(
    c: &ComputedCharacter,
    new_grade: u8,
    step: &GradeStep,
    nuyen: i64,
) -> Result<i32, Said> {
    technomancer(c)?;
    let next = usize::from(c.submersion_grade) + 1;
    if usize::from(new_grade) != next {
        return Err(say!(
            "The next grade is {next}, not {new_grade}",
            next,
            new_grade
        ));
    }
    if next > resonance(c) {
        return Err(say!("Grade {next} needs Resonance {next}", next));
    }
    if *step != GradeStep::default() || nuyen != 0 {
        return Err(say!("SR6 submersion has only one price"));
    }
    Ok(10 + next as i32)
}

/// Karma for a new complex form.
pub fn form(c: &ComputedCharacter, form: &ComplexForm) -> Result<i32, Said> {
    technomancer(c)?;
    if c.base.complex_forms.iter().any(|f| f.id == form.id) {
        return Err(say!(
            "{name} can't be changed",
            name = said::name("complexforms/complexforms", &form.name)
        ));
    }
    check_form(form, &c.base.complex_forms)?;
    Ok(FORM)
}

/// The same form can be learned again with another choice.
pub fn check_form(form: &ComplexForm, known: &[ComplexForm]) -> Allowed {
    let name = said::name("complexforms/complexforms", &form.name);
    if form.rating != 0 {
        return Err(say!("{name}: SR6 forms have no rating", name));
    }
    if form.free {
        return Err(say!("{name}: submersion teaches echoes, not forms", name));
    }
    let pick = form.data.as_ref().and_then(|d| d.pointer("/rules/pick"));
    if pick.is_some() && form.choice.trim().is_empty() {
        return Err(say!("{name}: choose what it is for", name));
    }
    let same = |f: &&ComplexForm| f.name == form.name && f.choice == form.choice;
    match known.iter().any(|f| same(&f)) {
        true => Err(say!("{name} is known already", name)),
        false => Ok(()),
    }
}

fn echo(c: &ComputedCharacter, item: &OwnedItem) -> Allowed {
    technomancer(c)?;
    let name = said::name(&item.kind, &item.name);
    if echoes(c).count() >= grade(c).max(0) as usize {
        return Err(say!(
            "{name}: each grade of submersion gives one echo",
            name
        ));
    }
    // Checks that it can be read before it is paid for.
    effect(&item.data, &item.name)?;
    if item.data.pointer("/rules/pick").is_some() && item.choice.trim().is_empty() {
        return Err(say!("{name}: choose what it is for", name));
    }
    let most = item.data["most"].as_u64();
    let most = most.ok_or_else(|| say!("{name} isn't an echo that can be chosen", name))?;
    let same = echoes(c).filter(|e| e.name == item.name && e.choice == item.choice);
    match (same.count() as u64) < most {
        true => Ok(()),
        false => Err(say!("{name} can't be had again", name)),
    }
}

fn sprites(c: &ComputedCharacter, registered: bool) -> usize {
    let all = c.base.items.iter().filter(|i| i.kind == SPRITE);
    all.filter(|i| i.bonded == registered).count()
}

/// One that isn't registered, and as many as Resonance that are (p. 191).
fn room(c: &ComputedCharacter, registered: bool) -> Allowed {
    let most = if registered { resonance(c) } else { 1 };
    if sprites(c, registered) < most {
        return Ok(());
    }
    Err(match registered {
        true => say!(
            "Only {most} sprites can be registered: as many as Resonance",
            most
        ),
        false => say!("Only one sprite can be there without being registered"),
    })
}

/// Whether an item that isn't gear can be had.
pub fn gain(c: &ComputedCharacter, item: &OwnedItem) -> Allowed {
    match item.kind.as_str() {
        ECHO => echo(c, item),
        SPRITE => {
            technomancer(c)?;
            if item.rating < 1 {
                return Err(say!(
                    "{name}: choose a level",
                    name = said::name(&item.kind, &item.name)
                ));
            }
            room(c, item.bonded)
        }
        _ => Ok(()),
    }
}

pub fn is_sprite(c: &ComputedCharacter, id: &str) -> bool {
    let mut own = c.base.items.iter();
    own.any(|i| i.id == id && i.kind == SPRITE)
}

pub fn change(c: &ComputedCharacter, id: &str, change: &ItemChange) -> Allowed {
    let Some(item) = c.base.items.iter().find(|i| i.id == id) else {
        return Ok(());
    };
    match item.kind.as_str() {
        ECHO => Err(say!(
            "{name} stays as it is",
            name = said::name(&item.kind, &item.name)
        )),
        SPRITE if change.rating.is_some() => Err(say!(
            "{name} keeps its level",
            name = said::name(&item.kind, &item.name)
        )),
        SPRITE if change.bonded == Some(true) && !item.bonded => room(c, true),
        _ => Ok(()),
    }
}

pub fn lose(c: &ComputedCharacter, id: &str) -> Allowed {
    let echo = echoes(c).find(|e| e.id == id);
    match echo {
        Some(echo) => Err(say!(
            "{name} can't be given back",
            name = said::name(&echo.kind, &echo.name)
        )),
        None => Ok(()),
    }
}
