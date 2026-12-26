//! Powers of critters in Chummer's files.

use personafix_core::engine::{ai, critter::POWER};
use personafix_core::model::{attributes::RacialLimits, items::OwnedItem, qualities::GRANTED};
use personafix_data::critters;
use serde_json::Value;
use sqlx::SqlitePool;

use crate::export::magic::{element, leaf, more};
use crate::export::people::uuid_of;
use crate::{error::ImportResult, items::text};

/// Marks the limits as a critter's. Returns what is wrong with it.
pub(crate) async fn settle_limits(
    pool: &SqlitePool,
    limits: &mut RacialLimits,
    magic: Option<(u8, (u8, u8))>,
    resonance: Option<(u8, (u8, u8))>,
    most_skill: u8,
) -> ImportResult<Option<String>> {
    let found = critters::from_file(pool, limits, magic, resonance, most_skill).await?;
    let Some((critter, bonus)) = found else {
        return Ok(Some(format!(
            "{}: the game data has no such critter",
            limits.metatype
        )));
    };
    (limits.critter, limits.bonus) = (Some(critter), bonus);
    Ok(None)
}

/// A program an A.I. knows. The file only says whether it is an advanced one.
pub(crate) fn program_xml(item: &OwnedItem) -> ImportResult<String> {
    let advanced = item.field("category") == ai::ADVANCED;
    let mut out = leaf("guid", &uuid_of(&item.id)) + &leaf("name", &item.name);
    out += &leaf("isadvancedprogram", if advanced { "True" } else { "False" });
    out += &leaf("extra", &item.choice);
    for field in ["source", "page"] {
        out += &leaf(field, item.field(field));
    }
    Ok(format!("<aiprogram>{out}</aiprogram>"))
}

/// The files keep a rating where others have what the power is for.
pub(crate) fn settle(items: &mut [OwnedItem]) {
    for item in items.iter_mut().filter(|i| i.kind == ai::PROGRAM) {
        if text(&item.data, "isadvancedprogram") == "True" {
            item.data["category"] = Value::from(ai::ADVANCED);
        }
    }
    for item in items.iter_mut().filter(|i| i.kind == POWER) {
        if let Ok(rating) = item.choice.parse() {
            item.rating = rating;
            item.choice.clear();
        }
        // SR4: one that was taken for a power point.
        let counts = text(&item.data, "counttowardslimit") == "True";
        let free = matches!(text(&item.data, "points"), "" | "0");
        if counts && free && text(&item.data, "category") != "Weakness" {
            item.data["points"] = Value::from("1");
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
        let points = match item.field("points") {
            "" => "0",
            points => points,
        };
        // Without the second field Chummer takes one that costs nothing for a power point.
        let counts = match item.field("counttowardslimit") {
            "" if points == "0" => "False",
            "" => "True",
            own => own,
        };
        out += &leaf("points", points);
        out += &leaf("counttowardslimit", counts);
    }
    more(&mut out, &item.data)?;
    out += &element("bonus", &item.data["bonus"])?;
    Ok(format!("<critterpower>{out}</critterpower>"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use personafix_data::catalog::xml_to_json;
    use serde_json::json;

    #[test]
    fn a_power_keeps_what_it_costs() {
        for points in ["0", "1", "3"] {
            let item = OwnedItem {
                kind: POWER.to_string(),
                name: "Hop".to_string(),
                data: json!({"points": points}),
                ..Default::default()
            };
            let mut again = item.clone();
            again.data = xml_to_json(&xml(&item, true).unwrap()).unwrap();
            settle(std::slice::from_mut(&mut again));
            assert_eq!(again.field("points"), points);
        }
    }
}
