//! Stacked foci. Chummer has a thing of its own for each stack, and the foci in another list; here
//! the others are in the first of them.

use personafix_core::engine::magic::is_focus;
use personafix_core::model::{
    character::CharacterBase,
    items::{Grades, OwnedItem},
};
use serde_json::{Value, json};

use crate::error::ImportResult;
use crate::export::{magic::element, people::uuid_of, sr5::flag};
use crate::items::{self, each, text};

/// Puts the foci in place of the things that stand for their stacks.
pub(crate) fn read(
    root: &Value,
    grades: &Grades,
    items: &mut [OwnedItem],
    notes: &mut Vec<String>,
) {
    for stack in each(root, "stackedfoci", "stackedfocus") {
        let id = text(stack, "gearid");
        let mut foci = items::read(stack, grades, notes).into_iter();
        let place = items.iter_mut().find(|i| i.id == id);
        let (Some(place), Some(first)) = (place, foci.next()) else {
            notes.push("a stack of foci that isn't among the gear".to_string());
            continue;
        };
        let bonded = text(stack, "bonded").eq_ignore_ascii_case("true");
        *place = OwnedItem {
            id: id.to_string(),
            bonded,
            ..first
        };
        place.children.extend(foci);
    }
}

/// The other way: the belongings with a thing for each stack, and the list of stacks. `gears`
/// writes the entries of foci.
pub(crate) fn split(
    base: &CharacterBase,
    gears: impl Fn(&[OwnedItem]) -> ImportResult<Value>,
) -> ImportResult<(Vec<OwnedItem>, String)> {
    let costs = base.as_draft().item_costs();
    let mut items = base.items.clone();
    let mut stacks = String::new();
    for item in items.iter_mut().filter(|i| is_focus(i)) {
        let (others, own) = item.children.drain(..).partition(is_focus);
        item.children = own;
        if others.is_empty() {
            continue;
        }
        let id = item.id.clone();
        let mut foci = vec![OwnedItem {
            id: format!("first:{id}"),
            ..item.clone()
        }];
        foci.extend(others);
        let bonded = flag(item.bonded);
        foci.iter_mut().for_each(|f| f.bonded = item.bonded);
        let names: Vec<_> = foci.iter().map(|f| f.name.as_str()).collect();
        let name = format!("Stacked Focus: {}", names.join(", "));
        let cost = costs.get(&id).copied().unwrap_or_default().to_string();
        let data = json!({"name": name, "category": "Stacked Focus", "cost": cost, "avail": "0"});
        let stack = json!({
            "guid": uuid_of(&format!("stack:{id}")), "gearid": uuid_of(&id), "bonded": bonded,
            "gears": gears(&foci)?,
        });
        stacks += &format!("    {}\n", element("stackedfocus", &stack)?);
        *item = OwnedItem {
            id,
            kind: item.kind.clone(),
            name,
            data,
            ..Default::default()
        };
    }
    Ok((
        items,
        format!("  <stackedfoci>\n{stacks}  </stackedfoci>\n"),
    ))
}
