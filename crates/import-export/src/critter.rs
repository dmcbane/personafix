//! Powers of critters in Chummer's files.

use personafix_core::engine::critter::POWER;
use personafix_core::model::{items::OwnedItem, qualities::GRANTED};

use crate::export::magic::{element, leaf, more};
use crate::export::people::uuid_of;
use crate::{error::ImportResult, items::text};

/// The files keep a rating where others have what the power is for.
pub(crate) fn settle(items: &mut [OwnedItem]) {
    for item in items.iter_mut().filter(|i| i.kind == POWER) {
        if let Ok(rating) = item.choice.parse() {
            item.rating = rating;
            item.choice.clear();
        }
        if text(&item.data, "grade") == "-1" {
            // It came with something, though the file doesn't say what.
            item.id = format!("{GRANTED}import:{}", item.id);
        }
    }
}

pub(crate) fn xml(item: &OwnedItem, sr4: bool) -> ImportResult<String> {
    let extra = match item.rating {
        0 => item.choice.clone(),
        rating => rating.to_string(),
    };
    let grade = match item.id.starts_with(GRANTED) {
        true => "-1",
        false => "0",
    };
    let mut out =
        leaf("guid", &uuid_of(&item.id)) + &leaf("name", &item.name) + &leaf("extra", &extra);
    for field in [
        "category", "type", "action", "range", "duration", "source", "page", "karma",
    ] {
        out += &leaf(field, item.field(field));
    }
    out += &leaf("grade", grade);
    if sr4 {
        for (field, plain) in [("points", "0"), ("counttowardslimit", "True")] {
            let own = item.field(field);
            out += &leaf(field, if own.is_empty() { plain } else { own });
        }
    }
    more(&mut out, &item.data)?;
    out += &element("bonus", &item.data["bonus"])?;
    Ok(format!("<critterpower>{out}</critterpower>"))
}
