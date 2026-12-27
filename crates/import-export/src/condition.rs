//! How a character of a Chummer file is right now: damage, and what it keeps up.

use personafix_core::model::{
    character::CharacterBase,
    condition::{Condition, Sustained},
    items::OwnedItem,
};
use serde_json::{Value, json};

use crate::error::{ImportError, ImportResult};
use crate::export::people::uuid_of;
use crate::items::{each, text};
use crate::with_left_out;

/// What keeps up a spell when it is neither the caster nor a focus that is known.
pub const OTHER: &str = "other";

const SPELL: &str = "Spell";
const FORM: &str = "ComplexForm";

fn number(node: &Value, field: &str, of: &str) -> ImportResult<u32> {
    match text(node, field) {
        "" => Ok(0),
        value => value
            .parse()
            .map_err(|_| ImportError::Invalid(format!("the file's {field} of {of} is '{value}'"))),
    }
}

fn matrix(items: &[OwnedItem], out: &mut Condition) -> ImportResult<()> {
    for item in items {
        let boxes = number(&item.data, "matrixcmfilled", &item.name)?;
        if boxes > 0 {
            out.matrix.insert(item.id.clone(), boxes);
        }
        matrix(&item.children, out)?;
    }
    Ok(())
}

/// `base`: the character as it was imported. Its notes get what can't be brought over.
pub fn read(root: &Value, base: &mut CharacterBase) -> ImportResult<Condition> {
    let mut out = Condition {
        physical: number(root, "physicalcmfilled", "the character")?,
        stun: number(root, "stuncmfilled", "the character")?,
        ..Default::default()
    };
    matrix(&base.items, &mut out)?;
    let mut left_out = vec![];
    for one in each(root, "sustainedobjects", "sustainedobject") {
        let (id, kind) = (text(one, "linkedobject"), text(one, "linkedobjecttype"));
        let found = match kind {
            SPELL => {
                let spell = base.spells.iter().find(|s| uuid_of(&s.id) == id);
                spell.map(|s| (&s.id, s.name.clone(), s.category.name().to_string()))
            }
            FORM => {
                let form = base.complex_forms.iter().find(|f| uuid_of(&f.id) == id);
                form.map(|f| (&f.id, called(&f.name, &f.choice), String::new()))
            }
            _ => None,
        };
        let Some((of, name, category)) = found else {
            left_out.push(format!("something it keeps up: {kind} {id}"));
            continue;
        };
        let small = |field: &str| -> ImportResult<i32> {
            let value = number(one, field, &name)?;
            i32::try_from(value).map_err(|e| ImportError::Invalid(format!("{field}: {e}")))
        };
        out.sustained.push(Sustained {
            drain: 0,
            focus: match text(one, "self") {
                "False" => OTHER.to_string(),
                _ => String::new(),
            },
            force: small("force")?,
            hits: small("nethits")?,
            of: of.clone(),
            name,
            category,
        });
    }
    base.notes = with_left_out(&base.notes, &left_out);
    Ok(out)
}

/// As the app shows a form with what was picked for it.
fn called(name: &str, choice: &str) -> String {
    match choice {
        "" => name.to_string(),
        choice => format!("{name} ({choice})"),
    }
}

/// What is kept up, for the file. `notes` gets what isn't in it.
pub(crate) fn sustained(
    base: &CharacterBase,
    condition: &Condition,
    notes: &mut Vec<String>,
) -> Vec<Value> {
    let mut out = vec![];
    for s in &condition.sustained {
        // Those from before the id was kept are known by name.
        let is = |id: &str, name: &str, choice: &str| match s.of.as_str() {
            "" => s.name == name || s.name == called(name, choice),
            of => of == id,
        };
        let mut spells = base.spells.iter().filter(|_| !s.category.is_empty());
        let mut forms = base.complex_forms.iter().filter(|_| s.category.is_empty());
        let spell = spells.find(|o| is(&o.id, &o.name, &o.choice));
        let form = forms.find(|o| is(&o.id, &o.name, &o.choice));
        let found = spell.map(|o| (&o.id, SPELL));
        let Some((id, kind)) = found.or(form.map(|o| (&o.id, FORM))) else {
            notes.push(format!("{} is kept up, but isn't in the file", s.name));
            continue;
        };
        out.push(json!({
            "linkedobject": uuid_of(id), "linkedobjecttype": kind,
            "force": s.force.to_string(), "nethits": s.hits.to_string(),
            "self": if s.focus.is_empty() { "True" } else { "False" },
        }));
    }
    out
}
