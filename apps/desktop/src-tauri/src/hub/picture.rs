//! Portraits for others: a photo's file can say where and when it was taken, or have another
//! picture behind it. Only what is needed to draw it stays.

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
/// Pieces that say how it looks. A color profile can have the name of its maker or device in it, so
/// it goes, and the colors of a few pictures become a little different.
const DRAWN: [&[u8; 4]; 12] = [
    b"IHDR", b"PLTE", b"IDAT", b"IEND", b"tRNS", b"gAMA", b"cHRM", b"sRGB", b"cICP", b"sBIT",
    b"bKGD", b"pHYs",
];

/// None: it is damaged.
pub fn only_the_picture(data: &[u8]) -> Option<Vec<u8>> {
    match data.starts_with(PNG) {
        true => png(data),
        false => jpeg(data),
    }
}

fn png(data: &[u8]) -> Option<Vec<u8>> {
    let mut out = PNG.to_vec();
    let mut at = PNG.len();
    loop {
        let length = u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?);
        let kind = data.get(at + 4..at + 8)?;
        // Length, kind and checksum are around it.
        let end = at.checked_add(12)?.checked_add(length as usize)?;
        let piece = data.get(at..end)?;
        if DRAWN.iter().any(|k| *k == kind) {
            out.extend(piece);
        }
        if kind == b"IEND" {
            return Some(out);
        }
        at = end;
    }
}

fn jpeg(data: &[u8]) -> Option<Vec<u8>> {
    let mut out = data.get(..2)?.to_vec();
    let mut at = 2;
    loop {
        if *data.get(at)? != 0xFF {
            return None;
        }
        let marker = *data.get(at + 1)?;
        match marker {
            // Filling before a marker.
            0xFF => {
                at += 1;
                continue;
            }
            0xD9 => {
                out.extend([0xFF, 0xD9]);
                return Some(out);
            }
            _ => {}
        }
        let length = u16::from_be_bytes(data.get(at + 2..at + 4)?.try_into().ok()?);
        let end = at + 2 + usize::from(length.max(2));
        let inside = data.get(at + 4..end)?;
        let drawn = match marker {
            // Tables, frames and scans.
            0xC0..=0xCF | 0xDA | 0xDB | 0xDD => true,
            // The size of a dot, without a small picture of its own; how colors are mixed.
            0xE0 => inside.starts_with(b"JFIF\0") && inside.len() == 14,
            0xEE => inside.starts_with(b"Adobe") && inside.len() == 12,
            _ => false,
        };
        if drawn {
            out.extend(&data[at..end]);
        }
        at = end;
        if marker == 0xDA {
            let drawing = &data[at..];
            let ends = |w: &[u8]| w[0] == 0xFF && !matches!(w[1], 0x00 | 0xD0..=0xD7);
            let next = drawing.windows(2).position(ends)?;
            out.extend(&drawing[..next]);
            at += next;
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// One dot, with a text in it and one behind it.
    pub fn small_png(text: &str) -> Vec<u8> {
        let blank = include_bytes!("../pages/blank.png");
        let head = 8 + 25;
        let mut out = blank[..head].to_vec();
        let piece = [b"tEXt", text.as_bytes()].concat();
        out.extend((text.len() as u32).to_be_bytes());
        out.extend(&piece);
        out.extend(crc(&piece).to_be_bytes());
        out.extend(&blank[head..]);
        out.extend(text.as_bytes());
        out
    }

    fn crc(data: &[u8]) -> u32 {
        !data.iter().fold(!0u32, |crc, byte| {
            (0..8).fold(crc ^ u32::from(*byte), |c, _| match c & 1 {
                1 => 0xEDB8_8320 ^ (c >> 1),
                _ => c >> 1,
            })
        })
    }

    fn has(data: &[u8], text: &str) -> bool {
        data.windows(text.len()).any(|w| w == text.as_bytes())
    }

    #[test]
    fn a_png_loses_its_texts() {
        let full = small_png("HERE");
        let less = only_the_picture(&full).unwrap();
        assert!(has(&full, "HERE") && !has(&less, "HERE"));
        assert_eq!(less, include_bytes!("../pages/blank.png"));
        assert!(only_the_picture(&full[..60]).is_none());
    }

    #[test]
    fn a_jpeg_loses_place_and_time_and_what_is_behind_it() {
        let part = |marker: u8, inside: &[u8]| {
            let length = (inside.len() as u16 + 2).to_be_bytes();
            [&[0xFF, marker], &length[..], inside].concat()
        };
        let jfif = part(0xE0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
        let tables = part(0xDB, &[1; 65]);
        let frame = part(0xC2, &[8, 0, 10, 0, 10, 1, 1, 0x11, 0]);
        // With a dot of full brightness, and a place to start again.
        let head = part(0xDA, &[1, 1, 0, 0, 63, 0]);
        let scan = [&head[..], &[7, 0xFF, 0, 8, 0xFF, 0xD0, 9]].concat();
        let (start, end) = ([0xFF, 0xD8], [0xFF, 0xD9]);
        let clean = [
            &start[..],
            &jfif,
            &tables,
            &frame,
            &scan,
            &tables,
            &scan,
            &end,
        ]
        .concat();
        let full = [
            &start[..],
            &jfif,
            &part(0xE1, b"Exif\0\0HERE"),
            &part(0xFE, b"HERE"),
            &tables,
            &part(0xED, b"HERE"),
            &frame,
            &scan,
            &part(0xE1, b"HERE"),
            &tables,
            &scan,
            &end,
            b"HERE",
        ]
        .concat();
        assert_eq!(only_the_picture(&full).unwrap(), clean);
        assert_eq!(only_the_picture(&clean).unwrap(), clean);
        for cut in 0..clean.len() {
            assert!(only_the_picture(&clean[..cut]).is_none());
        }
    }

    /// Profiles can name a device or a person, and Adobe's part is always equally long.
    #[test]
    fn color_profiles_go() {
        let part = |marker: u8, inside: &[u8]| {
            let length = (inside.len() as u16 + 2).to_be_bytes();
            [&[0xFF, marker], &length[..], inside].concat()
        };
        let mixed = part(0xEE, b"Adobe\0\x64\0\0\0\0\x01");
        let picture = [&part(0xDA, &[1, 1, 0, 0, 63, 0]), &[7, 0xFF, 0xD9][..]].concat();
        let full = [
            &[0xFF, 0xD8][..],
            &part(0xE2, b"ICC_PROFILE\0\x01\x01HERE"),
            &part(0xEE, b"Adobe HERE and more"),
            &mixed,
            &picture,
        ]
        .concat();
        let less = only_the_picture(&full).unwrap();
        assert_eq!(less, [&[0xFF, 0xD8][..], &mixed, &picture].concat());

        let blank = include_bytes!("../pages/blank.png");
        let mut png = blank[..33].to_vec();
        let profile = b"iCCPHERE\0\0x";
        png.extend((profile.len() as u32 - 4).to_be_bytes());
        png.extend(profile);
        png.extend(crc(profile).to_be_bytes());
        png.extend(&blank[33..]);
        assert_eq!(only_the_picture(&png).unwrap(), blank);
    }
}
