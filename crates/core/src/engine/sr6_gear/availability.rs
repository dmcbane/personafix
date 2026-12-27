//! How hard SR6 gear is to get, and whether that is legal. p. 66 and 244.

use super::data::{number, rules, text};
use crate::engine::expr::{Availability, Legality};
use crate::model::items::{Grade, OwnedItem};
use crate::model::said::{self, Said};
use crate::say;

/// An item with its grade, and with the parts that change it.
pub fn total(item: &OwnedItem, holder: Option<&OwnedItem>) -> Result<Availability, Said> {
    if item.data["availabilityFromParent"] == true {
        let holder = holder.ok_or_else(|| {
            say!(
                "{name}: it isn't in anything",
                name = said::name(&item.kind, &item.name)
            )
        })?;
        return total_of(holder, item, holder.grade.as_ref());
    }
    // Implants in an implant are of its grade (p. 282).
    let holder = holder.filter(|h| h.is_ware() && item.is_ware());
    let grade = item
        .grade
        .as_ref()
        .or(holder.and_then(|h| h.grade.as_ref()));
    total_of(item, item, grade)
}

fn total_of(
    rated: &OwnedItem,
    item: &OwnedItem,
    grade: Option<&Grade>,
) -> Result<Availability, Said> {
    let (value, is_modifier) = match number(rated, "availability")? {
        Some(value) => (value, false),
        None => match number(rated, "availabilityModifier")? {
            Some(value) => (value, true),
            // The table has a dash, or it is only a price.
            None => (0.0, false),
        },
    };
    let grade = grade.map_or(0, |g| g.avail);
    let mut out = Availability {
        // A share of a rating can't be less than the whole number above it.
        value: value.clamp(-1e6, 1e6).ceil() as i64 + i64::from(grade),
        legality: match text(item, "legality") {
            "" => Legality::Legal,
            "licence" => Legality::Restricted,
            "illegal" => Legality::Forbidden,
            other => {
                return Err(say!(
                    "{name}: legality '{other}'",
                    name = said::name(&item.kind, &item.name),
                    other
                ));
            }
        },
        is_modifier,
    };
    for part in &rated.children {
        if let Some(more) = number(part, "availabilityModifier")? {
            out.value += more.clamp(-1e6, 1e6) as i64;
        }
        if let Some(made) = rules(part)?.holder_availability {
            out.value = made.into();
        }
    }
    if !out.is_modifier {
        out.value = out.value.max(0);
    }
    Ok(out)
}

/// "4L" needs a licence, "4I" is illegal.
pub fn shown(a: Availability) -> String {
    let sign = if a.is_modifier && a.value >= 0 {
        "+"
    } else {
        ""
    };
    let letter = match a.legality {
        Legality::Legal => "",
        Legality::Restricted => "L",
        Legality::Forbidden => "I",
    };
    format!("{sign}{}{letter}", a.value)
}

/// What a new character has that is too hard to get.
pub fn problems(items: &[OwnedItem], limit: i64) -> Vec<Said> {
    fn gather(item: &OwnedItem, holder: Option<&OwnedItem>, limit: i64, out: &mut Vec<Said>) {
        if !item.included {
            match total(item, holder) {
                Ok(a) if a.is_modifier || a.value <= limit => {}
                Ok(a) => out.push(say!(
                    "{name} has availability {value}; a new character can have up to {limit}",
                    name = item.said(),
                    value = a.value,
                    limit
                )),
                Err(e) => out.push(say!("Availability of {problem}", problem = e)),
            }
        }
        for part in &item.children {
            gather(part, Some(item), limit, out);
        }
    }
    let mut out = vec![];
    for item in items {
        gather(item, None, limit, &mut out);
    }
    out
}

/// What is illegal, for characters who can only have what isn't. Some categories are allowed all the
/// same (Companion p. 15).
pub fn illegal(items: &[OwnedItem], allowed: &[String]) -> Vec<Said> {
    fn gather(
        item: &OwnedItem,
        holder: Option<&OwnedItem>,
        allowed: &[String],
        out: &mut Vec<Said>,
    ) {
        let category = text(item, "category");
        // What can't be read is among the problems with availability.
        let letter = total(item, holder).map(|a| a.legality);
        let exempt = item.included || allowed.iter().any(|a| a == category);
        if letter == Ok(Legality::Forbidden) && !exempt {
            let name = item.said();
            out.push(say!(
                "{name} is illegal, which this level of play rules out",
                name
            ));
        }
        for part in &item.children {
            gather(part, Some(item), allowed, out);
        }
    }
    let mut out = vec![];
    for item in items {
        gather(item, None, allowed, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn item(rating: i32, data: Value) -> OwnedItem {
        OwnedItem {
            name: "Gadget".to_string(),
            rating,
            data,
            ..Default::default()
        }
    }

    fn all(item: &OwnedItem) -> String {
        shown(total(item, None).unwrap())
    }

    #[test]
    fn a_part_can_say_how_the_whole_was_made() {
        let mut it = item(0, json!({"availability": 6, "legality": "licence"}));
        it.children = vec![item(0, json!({"rules": {"holderAvailability": 2}}))];
        assert_eq!(all(&it), "2L");
    }

    #[test]
    fn availability_counts_rating_grade_and_parts() {
        assert_eq!(all(&item(0, json!({}))), "0");
        let mut it = item(
            5,
            json!({"availability": "Rating / 2", "legality": "licence"}),
        );
        assert_eq!(all(&it), "3L");
        it.grade = Some(Grade {
            avail: 4,
            ..Default::default()
        });
        it.children = vec![item(0, json!({"availabilityModifier": 2}))];
        assert_eq!(all(&it), "9L");
        assert_eq!(
            all(&item(
                0,
                json!({"availabilityModifier": 1, "legality": "illegal"})
            )),
            "+1I"
        );
        assert!(total(&item(0, json!({"legality": "odd"})), None).is_err());
    }

    #[test]
    fn some_parts_are_as_hard_to_get_as_what_they_are_in() {
        let part = item(
            0,
            json!({"availabilityFromParent": true, "legality": "licence"}),
        );
        let holder = item(0, json!({"availability": 4}));
        assert_eq!(shown(total(&part, Some(&holder)).unwrap()), "4L");
        assert!(total(&part, None).is_err());
    }

    #[test]
    fn new_characters_can_not_have_everything() {
        let mut box_ = item(0, json!({"availability": 2}));
        box_.children = vec![item(0, json!({"availability": 9}))];
        let problems = problems(&[box_.clone()], 6);
        assert_eq!(problems.len(), 1);
        assert_eq!(
            problems[0],
            "Gadget has availability 9; a new character can have up to 6"
        );
        assert_eq!(
            problems[0].template(),
            "{name} has availability {value}; a new character can have up to {limit}"
        );
        box_.children[0].included = true;
        assert!(super::problems(&[box_], 6).is_empty());
    }

    #[test]
    fn some_levels_of_play_have_nothing_illegal() {
        let saw = item(0, json!({"category": "Saws", "legality": "illegal"}));
        let mut drill = item(0, json!({"category": "Drills", "legality": "licence"}));
        drill.children = vec![item(0, json!({"category": "Bits", "legality": "illegal"}))];
        let all = [saw, drill];
        assert_eq!(illegal(&all, &[]).len(), 2);
        assert_eq!(illegal(&all, &["Saws".to_string()]).len(), 1);
        // Or only from some rating on.
        let ranges = json!({"byRating": [
            {"minRating": 1, "maxRating": 3, "legality": "licence"},
            {"minRating": 4, "maxRating": 6, "legality": "illegal"}]});
        let found = [2, 5].map(|rating| illegal(&[item(rating, ranges.clone())], &[]).len());
        assert_eq!(found, [0, 1]);
    }
}
