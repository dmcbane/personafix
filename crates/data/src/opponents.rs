//! Opponents of the game-data catalogue. What the books print is read here, for every edition:
//! "3(4)" is an attribute with its augmented value, "Etiquette (Street) 3 (+2)" a skill.

use personafix_core::model::{
    edition::Edition,
    opponent::{Line, Opponent, OpponentSkill, Rated},
};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{
    DataResult,
    catalog::{self, CatalogItem},
    metatypes::{field, many},
};

const KIND: &str = "opponents/opponents";
const CODES: [&str; 10] = [
    "BOD", "AGI", "REA", "STR", "WIL", "LOG", "INT", "CHA", "MAG", "RES",
];

/// A number and what it is with augmentations: "3", "3(4)", "4[5]" or "5(+2)".
fn rated(text: &str) -> Option<(u32, u32)> {
    let text = text.trim();
    let Some((first, more)) = text.split_once(['(', '[']) else {
        return text.parse().ok().map(|n| (n, n));
    };
    let natural = first.trim().parse().ok()?;
    let more = more.trim_end_matches([')', ']']).trim();
    match more.strip_prefix('+') {
        Some(by) => Some((natural, natural + by.parse::<u32>().ok()?)),
        None => Some((natural, more.parse().ok()?)),
    }
}

/// The parts between commas that aren't in brackets.
pub(crate) fn pieces(text: &str) -> Vec<&str> {
    let (mut depth, mut from, mut all) = (0, 0, Vec::new());
    for (at, c) in text.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                all.push(&text[from..at]);
                from = at + 1;
            }
            _ => {}
        }
    }
    all.push(&text[from..]);
    let all = all.into_iter().map(str::trim);
    all.filter(|p| !p.is_empty()).collect()
}

/// The words outside of brackets, and what is in each pair of them.
fn brackets(text: &str) -> (String, Vec<&str>) {
    let (mut plain, mut inside, mut rest) = (String::new(), Vec::new(), text);
    while let Some((before, after)) = rest.split_once('(') {
        plain.push_str(before);
        let (within, after) = after.split_once(')').unwrap_or((after, ""));
        inside.push(within.trim());
        rest = after;
    }
    plain.push_str(rest);
    let plain: Vec<_> = plain.split_whitespace().collect();
    (plain.join(" "), inside)
}

/// None if there is no rating.
fn skill(text: &str) -> Option<OpponentSkill> {
    let (plain, inside) = brackets(text);
    let (name, rating) = plain.rsplit_once(' ').unwrap_or(("", &plain));
    let mut rating: u32 = rating.parse().ok()?;
    let mut natural = 0;
    let mut notes: Vec<String> = Vec::new();
    for part in inside {
        // A number can begin with a plus, too.
        match (part.starts_with('+'), notes.last_mut(), part.parse()) {
            (true, Some(last), _) => *last = format!("{last} {part}"),
            (false, _, Ok(augmented)) => (natural, rating) = (rating, augmented),
            _ => notes.push(part.to_string()),
        }
    }
    let mut name = name.to_string();
    if name.is_empty() {
        name = notes.pop()?;
    }
    let mut group = false;
    if let Some(short) = name.strip_suffix(" group") {
        // "Skill" is misprinted once.
        let short = short.rsplit_once(' ').map_or(short, |(first, last)| {
            match last.to_lowercase().starts_with("skil") {
                true => first,
                false => short,
            }
        });
        (group, name) = (true, short.to_string());
    }
    Some(OpponentSkill {
        name,
        group,
        rating,
        natural,
        note: notes.join(", "),
        attribute: String::new(),
    })
}

/// Skills that stat blocks call something else.
const SPELLED: [(&str, &str); 1] = [("Thrown Weapons", "Throwing Weapons")];

/// The attribute of a skill, or of all skills in a group. "Honking or Hissing" are two skills.
fn attribute_of(one: &OpponentSkill, skills: &[CatalogItem]) -> String {
    let names: Vec<_> = one.name.split(" or ").collect();
    let same = |name: &str| {
        let other = SPELLED.iter().find(|(from, _)| names.contains(from));
        names.contains(&name) || other.is_some_and(|(_, to)| *to == name)
    };
    let of = |s: &&CatalogItem| match one.group {
        true => field(&s.data, "skillgroup") == Some(&one.name),
        false => same(&s.name),
    };
    let mut found = skills
        .iter()
        .filter(of)
        .map(|s| field(&s.data, "attribute").unwrap_or_default());
    match found.next() {
        Some(first) if CODES.contains(&first) && found.all(|a| a == first) => first.to_string(),
        _ => String::new(),
    }
}

/// What can't be read is an error: a stat block with a hole would be fought with.
fn read(item: &CatalogItem, skills: &[CatalogItem]) -> Result<Opponent, String> {
    let text = |key: &str| field(&item.data, key).unwrap_or_default();
    let odd = |key: &str| format!("{} ({}): {key} is {:?}", item.name, item.id, text(key));
    let number = |key: &str| rated(text(key)).ok_or_else(|| odd(key));
    let printed = &item.data["attributes"];
    let mut attributes = Vec::new();
    for code in CODES {
        let value = field(printed, &code.to_lowercase()).unwrap_or_default();
        if value.is_empty() && ["MAG", "RES"].contains(&code) {
            continue;
        }
        let (natural, value) = rated(value)
            .ok_or_else(|| format!("{} ({}): {code} is {value:?}", item.name, item.id))?;
        attributes.push(Rated {
            code: code.to_string(),
            natural,
            value,
        });
    }
    let value = |code: &str| {
        let found = attributes.iter().find(|a| a.code == code);
        found.map_or(0, |a| a.value)
    };
    // SR4A p. 280, SR5 p. 379, SR6 core p. 203. One block leaves it out.
    let boxes = match text("conditionMonitor") {
        "" => 8 + value("BOD").max(value("WIL")).div_ceil(2),
        _ => number("conditionMonitor")?.1,
    };
    let mut known = Vec::new();
    for part in pieces(text("skills")) {
        let mut one = skill(part).ok_or_else(|| format!("{}: skill {part:?}", item.name))?;
        one.attribute = attribute_of(&one, skills);
        known.push(one);
    }
    let lines = many(item.data.get("lines")).into_iter().map(|line| Line {
        label: field(line, "label").unwrap_or_default().to_string(),
        texts: many(line.get("texts"))
            .into_iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
    });
    let armor = ["armor", "defenseRating"]
        .into_iter()
        .find(|key| !text(key).is_empty());
    Ok(Opponent {
        id: item.id.clone(),
        name: item.name.clone(),
        category: item.category.clone(),
        source: item.source.clone(),
        page: item.page.clone(),
        rating: number("professionalRating")?.1,
        lieutenant: text("lieutenant") == "True",
        essence: field(printed, "ess").unwrap_or_default().to_string(),
        initiative: number("initiative")?.1 as i32,
        dice: number("initiativeDice")?.1,
        boxes,
        armor: armor.map(|key| number(key).map(|n| n.1)).transpose()?,
        limits: text("limits").to_string(),
        movement: text("movement").to_string(),
        lines: lines.collect(),
        skills: known,
        attributes,
    })
}

/// Those of the books in the game data, by rating.
pub async fn list(pool: &SqlitePool, edition: Edition) -> DataResult<Vec<Opponent>> {
    let skills = catalog::everything(pool, edition, "skills/skills").await?;
    let items = catalog::listed(pool, edition, KIND).await?;
    let read = |item| read(item, &skills).map_err(crate::DataError::Invalid);
    let mut all: Vec<Opponent> = items.iter().map(read).collect::<Result<_, _>>()?;
    all.sort_by_key(|o| (o.rating, o.category.clone(), o.lieutenant));
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(kind: &str, name: &str, data: Value) -> CatalogItem {
        CatalogItem {
            kind: kind.to_string(),
            id: name.to_lowercase(),
            name: name.to_string(),
            category: "Pond".to_string(),
            source: "XX".to_string(),
            page: "7".to_string(),
            data,
        }
    }

    fn skills() -> Vec<CatalogItem> {
        let of = |name, attribute, group| {
            item(
                "skills/skills",
                name,
                json!({"attribute": attribute, "skillgroup": group}),
            )
        };
        vec![
            of("Honking", "CHA", "Noise"),
            of("Hissing", "CHA", "Noise"),
            of("Biting", "AGI", "Beak Work"),
            of("Pecking", "STR", "Beak Work"),
        ]
    }

    fn goose() -> Value {
        json!({
            "professionalRating": "2", "initiative": "7 (9)", "initiativeDice": "2",
            "attributes": {
                "bod": "3", "agi": "4[5]", "rea": "3(+2)", "str": "2 (4)", "wil": "5",
                "log": "1", "int": "4", "cha": "2", "ess": "5.8",
            },
            "skills": "Honking (Loud) 3 (+2), Biting 2 (Toes +2, Fingers +3), Noise Skill group 4 (6), \
                       Beak Work group 1, (Local Ponds) 2, Honking or Hissing 5",
            "lines": [{"label": "Gear", "texts": ["Beak [Blade, 1P]", "Feathers"]}],
        })
    }

    #[test]
    fn a_stat_block_is_read_as_the_books_print_it() {
        let goose = read(&item(KIND, "Goose", goose()), &skills()).unwrap();
        let values: Vec<_> = goose
            .attributes
            .iter()
            .map(|a| (a.code.as_str(), a.natural, a.value))
            .collect();
        assert_eq!(
            values[..4],
            [("BOD", 3, 3), ("AGI", 4, 5), ("REA", 3, 5), ("STR", 2, 4)]
        );
        assert_eq!(values.len(), 8);
        // 8 and half of Willpower, as none is printed.
        assert_eq!((goose.initiative, goose.dice, goose.boxes), (9, 2, 11));
        assert_eq!((goose.rating, goose.armor), (2, None));
        let known: Vec<_> = goose
            .skills
            .iter()
            .map(|s| {
                (
                    s.name.as_str(),
                    s.group,
                    s.rating,
                    s.note.as_str(),
                    s.attribute.as_str(),
                )
            })
            .collect();
        assert_eq!(
            known,
            [
                ("Honking", false, 3, "Loud +2", "CHA"),
                ("Biting", false, 2, "Toes +2, Fingers +3", "AGI"),
                ("Noise", true, 6, "", "CHA"),
                ("Beak Work", true, 1, "", ""),
                ("Local Ponds", false, 2, "", ""),
                ("Honking or Hissing", false, 5, "", "CHA"),
            ]
        );
        assert_eq!(goose.lines[0].texts, ["Beak [Blade, 1P]", "Feathers"]);
    }

    #[test]
    fn what_cannot_be_read_is_an_error() {
        for (field, value) in [
            ("initiative", "fast"),
            ("skills", "Honking"),
            ("professionalRating", ""),
            ("conditionMonitor", "many"),
        ] {
            let mut data = goose();
            data[field] = value.into();
            assert!(
                read(&item(KIND, "Goose", data), &skills()).is_err(),
                "{field}"
            );
        }
        let mut data = goose();
        data["attributes"]["wil"] = "".into();
        assert!(read(&item(KIND, "Goose", data), &skills()).is_err());
    }
}
