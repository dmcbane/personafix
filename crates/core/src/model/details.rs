//! What a character is like beside its numbers, and pictures of it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{magic::AdeptPower, qualities::Quality};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Details {
    pub alias: String,
    pub player: String,
    pub sex: String,
    pub age: String,
    pub height: String,
    pub weight: String,
    pub eyes: String,
    pub hair: String,
    pub skin: String,
    pub concept: String,
    pub description: String,
    pub background: String,
    /// About the game rather than the character.
    pub game_notes: String,
    /// The magical group or network it belongs to.
    pub group_name: String,
    pub group_notes: String,
    /// What the player wrote about qualities, spells, powers and complex forms, by their ids.
    /// An empty one was cleared.
    pub thing_notes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Portrait {
    pub id: String,
    /// "": of the character itself.
    pub contact_id: String,
    pub media: Media,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Media {
    Png,
    Jpeg,
}

impl Media {
    pub fn name(self) -> &'static str {
        match self {
            Media::Png => "image/png",
            Media::Jpeg => "image/jpeg",
        }
    }
}

/// Everything about a character that no rule asks for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Extras {
    pub details: Details,
    /// The first one of each person is the main one.
    pub portraits: Vec<Portrait>,
    /// Parts of an imported Chummer file that only Chummer needs.
    pub chummer: Option<serde_json::Value>,
}

impl Extras {
    /// What the player wrote about a thing. `imported`: its id in the Chummer file it is from.
    pub fn note(&self, id: &str, imported: &str) -> &str {
        if let Some(own) = self.details.thing_notes.get(id) {
            return own;
        }
        let kept = self.chummer.as_ref();
        kept.and_then(|c| c["notes"][imported].as_str())
            .unwrap_or("")
    }

    pub fn quality_note(&self, q: &Quality) -> &str {
        self.note(&q.id, imported(&q.data, &q.id))
    }

    pub fn power_note(&self, p: &AdeptPower) -> &str {
        self.note(&p.id, imported(&p.data, &p.id))
    }
}

/// The id a thing had in a Chummer file, which its data keeps.
fn imported<'a>(data: &'a Option<serde_json::Value>, id: &'a str) -> &'a str {
    let own = data.as_ref().and_then(|d| d["guid"].as_str());
    own.filter(|g| !g.is_empty()).unwrap_or(id)
}

pub const MOST_BYTES: usize = 8 * 1024 * 1024;
pub const MOST_PIXELS: u64 = 16_000_000;
pub const MOST_PORTRAITS: usize = 30;

/// The kind of a picture that is safe to show. Reads its header only.
pub fn check_picture(data: &[u8]) -> Result<Media, String> {
    if data.len() > MOST_BYTES {
        let most = MOST_BYTES / 1024 / 1024;
        return Err(format!("the picture is larger than {most} MB"));
    }
    let (media, size) = if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        (Media::Png, png_size(data))
    } else if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        (Media::Jpeg, jpeg_size(data))
    } else {
        return Err("the picture is neither PNG nor JPEG".to_string());
    };
    let (width, height) = size.ok_or("the picture is damaged")?;
    if width == 0 || height == 0 {
        return Err("the picture is damaged".to_string());
    }
    if u64::from(width) * u64::from(height) > MOST_PIXELS {
        let most = MOST_PIXELS / 1_000_000;
        return Err(format!(
            "the picture has {width} × {height} pixels; {most} million is the most"
        ));
    }
    Ok(media)
}

fn png_size(data: &[u8]) -> Option<(u32, u32)> {
    let number = |at: usize| {
        let bytes = data.get(at..at + 4)?.try_into().ok()?;
        Some(u32::from_be_bytes(bytes))
    };
    // It has to be the first chunk, and is always this long.
    (data.get(8..16)? == b"\0\0\0\x0DIHDR").then_some(())?;
    Some((number(16)?, number(20)?))
}

/// From the only frame header there may be before the picture's data. Whatever decoders could read
/// in another way than this is refused.
fn jpeg_size(data: &[u8]) -> Option<(u32, u32)> {
    let number = |at: usize| {
        let bytes = data.get(at..at + 2)?.try_into().ok()?;
        Some(u16::from_be_bytes(bytes))
    };
    let mut at = 2;
    let mut size = None;
    loop {
        if *data.get(at)? != 0xFF {
            return None;
        }
        match *data.get(at + 1)? {
            // Filling before a marker.
            0xFF => {
                at += 1;
                continue;
            }
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => {
                if size.is_some() {
                    return None;
                }
                size = Some((number(at + 7)?.into(), number(at + 5)?.into()));
            }
            0xDA => return size,
            // These have no length, so what follows isn't one. None belongs here.
            0x00 | 0x01 | 0xD0..=0xD9 => return None,
            _ => {}
        }
        let length = usize::from(number(at + 2)?);
        if length < 2 {
            return None;
        }
        at += 2 + length;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut out = b"\x89PNG\r\n\x1a\n\0\0\0\x0DIHDR".to_vec();
        out.extend(width.to_be_bytes());
        out.extend(height.to_be_bytes());
        out
    }

    const START: [u8; 2] = [0xFF, 0xD8];
    const SCAN: [u8; 4] = [0xFF, 0xDA, 0, 2];

    /// A frame header with one color.
    fn frame(height: u16, width: u16) -> Vec<u8> {
        let mut out = vec![0xFF, 0xC2, 0, 11, 8];
        out.extend(height.to_be_bytes());
        out.extend(width.to_be_bytes());
        out.extend([1, 1, 0x11, 0]);
        out
    }

    /// Decoders skip the two bytes of these markers and find the frame behind them. Taking the
    /// next two bytes for a length leads past it, to a small one.
    #[test]
    fn a_second_size_does_not_hide_the_first() {
        let huge = frame(60_000, 60_000);
        let decoy = [&frame(10, 10)[..], &SCAN].concat();
        // Where a walk ends up that takes the frame's marker for a length.
        let gap = vec![0; 0xFFC2 - huge.len()];
        for marker in [0x00, 0x01, 0xD0, 0xD7, 0xD8, 0xD9] {
            let alone = [0xFF, marker];
            let file = [&START[..], &alone, &huge, &gap, &decoy].concat();
            assert!(check_picture(&file).is_err(), "{marker:x}");
        }
        for length in [0, 1] {
            let short = [0xFF, 0xFE, 0, length];
            let file = [&START[..], &short, &decoy].concat();
            assert!(check_picture(&file).is_err(), "length {length}");
        }
        for (first, second) in [(frame(10, 10), huge.clone()), (huge, frame(10, 10))] {
            let file = [&START[..], &first, &second, &SCAN].concat();
            assert!(check_picture(&file).is_err());
        }
    }

    #[test]
    fn a_png_starts_with_its_size() {
        let mut other = png(5, 5);
        other[11] = 14;
        assert!(check_picture(&other).is_err());
        let text = b"\x89PNG\r\n\x1a\n\0\0\0\x04tEXtIHDR";
        let late = [&text[..], &png(5, 5)[8..]].concat();
        assert!(check_picture(&late).is_err());
    }

    #[test]
    fn pictures_are_known_by_their_content() {
        assert_eq!(check_picture(&png(200, 310)), Ok(Media::Png));
        let comment = [0xFF, 0xD8, 0xFF, 0xFE, 0, 4, 1, 2];
        let jpeg = [&comment[..], &[0xFF], &frame(20, 10), &SCAN].concat();
        assert_eq!(jpeg_size(&jpeg), Some((10, 20)));
        assert_eq!(check_picture(&jpeg), Ok(Media::Jpeg));
    }

    #[test]
    fn unsafe_and_broken_pictures_are_refused() {
        for (data, why) in [
            (b"<svg onload='x()'/>".to_vec(), "neither"),
            (b"".to_vec(), "neither"),
            (png(60_000, 60_000), "60000"),
            (png(0, 5), "damaged"),
            (png(5, 5)[..18].to_vec(), "damaged"),
            (vec![0xFF, 0xD8, 0xFF, 0xFE, 0xFF, 0xFF], "damaged"),
            (vec![0xFF, 0xD8, 0xFF, 0xDA, 0, 2], "damaged"),
            (vec![0; MOST_BYTES + 1], "larger"),
        ] {
            let refused = check_picture(&data).unwrap_err();
            assert!(refused.contains(why), "{refused}");
        }
    }
}
