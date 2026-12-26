//! What Chummer files say about a character beside its numbers, and the pictures in them.

use base64::{Engine, engine::general_purpose::STANDARD};
use personafix_core::model::details::{
    Details, Extras, MOST_BYTES, MOST_PORTRAITS, Portrait, check_picture,
};
use serde_json::{Map, Value, json};

use crate::items::{LISTS, each, text};
use crate::with_left_out;

/// Fields that both editions name alike.
type Field = (&'static str, fn(&mut Details) -> &mut String);

pub(crate) const FIELDS: [Field; 15] = [
    ("alias", |d| &mut d.alias),
    ("playername", |d| &mut d.player),
    ("sex", |d| &mut d.sex),
    ("age", |d| &mut d.age),
    ("height", |d| &mut d.height),
    ("weight", |d| &mut d.weight),
    ("eyes", |d| &mut d.eyes),
    ("hair", |d| &mut d.hair),
    ("skin", |d| &mut d.skin),
    ("concept", |d| &mut d.concept),
    ("description", |d| &mut d.description),
    ("background", |d| &mut d.background),
    ("gamenotes", |d| &mut d.game_notes),
    ("groupname", |d| &mut d.group_name),
    ("groupnotes", |d| &mut d.group_notes),
];

/// Newer files have several pictures and say which is the main one.
fn pictures(node: &Value) -> Vec<&str> {
    let single = Some(text(node, "mugshot")).filter(|p| !p.is_empty());
    let mut all: Vec<&str> = each(node, "mugshots", "mugshot")
        .into_iter()
        .map(|p| p.as_str().unwrap_or("").trim())
        .collect();
    if let Ok(main) = text(node, "mainmugshotindex").parse::<usize>()
        && main < all.len()
    {
        all[..=main].rotate_right(1);
    }
    let all = single.into_iter().chain(all);
    all.filter(|p| !p.is_empty()).collect()
}

fn picture(encoded: &str) -> Result<Portrait, String> {
    // Four characters hold three bytes. Lines may be broken.
    if encoded.len() > MOST_BYTES / 3 * 4 + MOST_BYTES / 16 {
        return Err(format!("it is larger than {} MB", MOST_BYTES / 1024 / 1024));
    }
    let encoded: String = encoded.split_whitespace().collect();
    let data = STANDARD.decode(encoded);
    let data = data.map_err(|_| "its text can't be read".to_string())?;
    Ok(Portrait {
        id: uuid::Uuid::new_v4().to_string(),
        contact_id: String::new(),
        media: check_picture(&data)?,
        data,
    })
}

/// Lists that are read in full, and written anew.
const READ: [&str; 31] = [
    "arts",
    "armors",
    "calendar",
    "complexforms",
    "contacts",
    "critterpowers",
    "cyberwares",
    "drugs",
    "enhancements",
    "expenses",
    "gears",
    "initiationgrades",
    "lifestyles",
    "mainmugshotindex",
    "martialartmaneuvers",
    "martialarts",
    "mentorspirits",
    "metamagics",
    "mugshot",
    "mugshots",
    "notes",
    "powers",
    "qualities",
    "skills",
    "spells",
    "spirits",
    "techprograms",
    "tradition",
    "vehicles",
    "weapons",
    // Belongs to versions of Chummer that aren't written.
    "appversion",
];

/// The player's notes on things, by their ids.
fn own_notes(node: &Value, out: &mut Map<String, Value>) {
    match node {
        Value::Array(all) => all.iter().for_each(|one| own_notes(one, out)),
        Value::Object(fields) => {
            let (id, notes) = (text(node, "guid"), text(node, "notes"));
            if !id.is_empty() && !notes.is_empty() {
                out.insert(id.to_string(), json!(notes));
            }
            let kept_with_it =
                |tag: &str| tag != "lifestyle" && LISTS.iter().any(|(_, one, _)| *one == tag);
            for (tag, inside) in fields {
                let mut inner = Map::new();
                own_notes(inside, &mut inner);
                if kept_with_it(tag) {
                    let own = match inside {
                        Value::Array(all) => all.iter().collect(),
                        one => vec![one],
                    };
                    own.iter()
                        .for_each(|one| drop(inner.remove(text(one, "guid"))));
                }
                out.extend(inner);
            }
        }
        _ => {}
    }
}

/// The rest of the file, for when the character is exported again.
fn rest(root: &Value) -> Value {
    let mut fields = root.as_object().cloned().unwrap_or_default();
    fields.retain(|name, _| {
        let detail = FIELDS.iter().any(|(field, _)| field == name);
        !detail && !READ.contains(&name.as_str())
    });
    if let Some(Value::Object(skills)) = fields.get_mut("newskills") {
        skills.retain(|_, inside| inside.is_string());
    }
    let mut notes = Map::new();
    own_notes(root, &mut notes);
    json!({"fields": fields, "notes": notes})
}

/// Adds what can't be brought over to `notes`, the notes of the imported character.
pub fn read(root: &Value, notes: &mut String) -> Extras {
    let mut details = Details::default();
    for (field, of) in FIELDS {
        *of(&mut details) = text(root, field).to_string();
    }
    let mut portraits = vec![];
    let mut left_out = vec![];
    let mut add = |node: &Value, contact_id: Option<&str>, who: &str| {
        for encoded in pictures(node) {
            let found = if portraits.len() >= MOST_PORTRAITS {
                Err(format!("there are more than {MOST_PORTRAITS}"))
            } else if contact_id.is_none() {
                Err("the file doesn't say whose it is".to_string())
            } else {
                picture(encoded)
            };
            match found {
                Ok(portrait) => portraits.push(Portrait {
                    contact_id: contact_id.unwrap_or("").to_string(),
                    ..portrait
                }),
                Err(why) => left_out.push(format!("a picture of {who}: {why}")),
            }
        }
    };
    add(root, Some(""), "the character");
    for contact in each(root, "contacts", "contact") {
        let guid = Some(text(contact, "guid")).filter(|g| !g.is_empty());
        add(contact, guid, text(contact, "name"));
    }
    *notes = with_left_out(notes, &left_out);
    Extras {
        details,
        portraits,
        chummer: Some(rest(root)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u8) -> String {
        let mut out = b"\x89PNG\r\n\x1a\n\0\0\0\x0DIHDR\0\0\0".to_vec();
        out.extend([width, 0, 0, 0, 1]);
        STANDARD.encode(out)
    }

    #[test]
    fn pictures_and_details_are_read_with_the_main_picture_first() {
        let broken = format!("{}\n{}", &png(1)[..10], &png(1)[10..]);
        let file = json!({
            "alias": "Ada", "height": "1.73 m", "mainmugshotindex": "2",
            "mugshots": {"mugshot": [broken, png(2), png(3)]},
            "contacts": {"contact": {"guid": "c", "name": "Bo", "mugshots": {"mugshot": png(4)}}},
        });
        let mut notes = String::new();
        let extras = read(&file, &mut notes);
        assert_eq!((extras.details.alias.as_str(), notes.as_str()), ("Ada", ""));
        assert_eq!(extras.details.height, "1.73 m");
        let found = extras
            .portraits
            .iter()
            .map(|p| (p.data[19], &*p.contact_id));
        let expected = [(3, ""), (1, ""), (2, ""), (4, "c")];
        assert_eq!(found.collect::<Vec<_>>(), expected);
        let one = read(&json!({"mugshot": png(9)}), &mut notes);
        assert_eq!(one.portraits.len(), 1);
    }

    #[test]
    fn pictures_that_arent_are_reported() {
        let svg = STANDARD.encode("<svg/>");
        let mut notes = "Mine".to_string();
        let file = json!({"mugshots": {"mugshot": [svg, "?"]}});
        assert!(read(&file, &mut notes).portraits.is_empty());
        assert!(notes.starts_with("Mine\n\nNot imported"), "{notes}");
        assert!(notes.contains("neither PNG nor JPEG") && notes.contains("can't be read"));
    }
}
