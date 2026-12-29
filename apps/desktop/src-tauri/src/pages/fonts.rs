//! The fonts of the sheets: one that comes with the app, and for letters it doesn't have, those
//! of the computer.

use std::path::PathBuf;
use std::sync::{Arc, LazyLock, OnceLock};

use typst::foundations::Bytes;
use typst::text::{Font, FontBook, FontInfo};
use typst::utils::LazyHash;

pub const FAMILY: &str = "Noto Sans";

/// Fonts for languages with more letters than ours has, the best first. They differ even where the
/// letters are the same.
const OTHERS: [(&str, &[&str]); 2] = [
    (
        "ja",
        &[
            "Noto Sans CJK JP",
            "Noto Sans JP",
            "Source Han Sans",
            "Source Han Sans JP",
            "Hiragino Sans",
            "Hiragino Kaku Gothic ProN",
            "Yu Gothic",
            "Meiryo",
            "MS Gothic",
            "IPAexGothic",
            "IPAGothic",
        ],
    ),
    (
        "zh-CN",
        &[
            "Noto Sans CJK SC",
            "Noto Sans SC",
            "Source Han Sans SC",
            "PingFang SC",
            "Microsoft YaHei",
            "WenQuanYi Micro Hei",
            "WenQuanYi Zen Hei",
            "SimHei",
            "SimSun",
        ],
    ),
];

fn others(language: &str) -> &'static [&'static str] {
    let found = OTHERS.iter().find(|(code, _)| *code == language);
    found.map_or(&[], |(_, fonts)| fonts)
}

/// Ours first, then those for the language.
pub fn families(language: &str) -> Vec<&'static str> {
    [&[FAMILY], others(language)].concat()
}

/// The font to install, if most of the language's own letters can't be shown. Single letters that
/// are missing are only told.
pub fn needed(language: &str, text: &str, missing: &[char]) -> Option<&'static str> {
    let first = others(language).first()?;
    let of_theirs = |c: &char| *c >= '\u{2e80}';
    let mut used: Vec<char> = text.chars().filter(of_theirs).collect();
    used.sort_unstable();
    used.dedup();
    let missing = missing.iter().filter(|c| of_theirs(c)).count();
    (missing * 2 > used.len()).then_some(*first)
}

static OWN: LazyLock<Vec<Font>> = LazyLock::new(|| {
    let files: [&'static [u8]; 3] = [
        include_bytes!("../../fonts/NotoSans-Regular.ttf"),
        include_bytes!("../../fonts/NotoSans-Bold.ttf"),
        include_bytes!("../../fonts/NotoSans-Italic.ttf"),
    ];
    let fonts = files.into_iter().flat_map(|f| Font::iter(Bytes::new(f)));
    fonts.collect()
});

pub struct Fonts {
    pub book: LazyHash<FontBook>,
    faces: Vec<Face>,
}

enum Face {
    Own(Font),
    /// Read when it is needed.
    File {
        path: PathBuf,
        index: u32,
        font: OnceLock<Option<Font>>,
    },
}

impl Fonts {
    pub(super) fn own() -> Self {
        Fonts {
            book: LazyHash::new(FontBook::from_fonts(OWN.iter())),
            faces: OWN.iter().cloned().map(Face::Own).collect(),
        }
    }

    /// With one that says it has a letter, and can't be read.
    #[cfg(test)]
    pub(super) fn with_a_useless_one(letter: char) -> Self {
        let mut fonts = Fonts::own();
        let mut book = FontBook::from_fonts(OWN.iter());
        let mut info = OWN[0].info().clone();
        info.family = "Useless".into();
        info.coverage = typst::text::Coverage::from_vec(vec![u32::from(letter)]);
        book.push(info);
        fonts.faces.push(Face::File {
            path: PathBuf::from("/nowhere"),
            index: 0,
            font: OnceLock::new(),
        });
        fonts.book = LazyHash::new(book);
        fonts
    }

    fn with_those_of_the_computer() -> Self {
        let mut fonts = Fonts::own();
        let mut book = FontBook::from_fonts(OWN.iter());
        let mut found = fontdb::Database::new();
        found.load_system_fonts();
        for face in found.faces() {
            let path = match &face.source {
                fontdb::Source::File(path) | fontdb::Source::SharedFile(path, _) => path.clone(),
                fontdb::Source::Binary(_) => continue,
            };
            let info = found.with_face_data(face.id, FontInfo::new);
            if let Some(info) = info.flatten()
                && !only_boxes(&face.post_script_name, &info)
            {
                book.push(info);
                fonts.faces.push(Face::File {
                    path,
                    index: face.index,
                    font: OnceLock::new(),
                });
            }
        }
        fonts.book = LazyHash::new(book);
        fonts
    }

    /// Those that `text` needs. Looking through the computer's takes a moment.
    pub fn of(text: &str) -> Arc<Fonts> {
        static OURS: LazyLock<Arc<Fonts>> = LazyLock::new(|| Arc::new(Fonts::own()));
        static ALL: LazyLock<Arc<Fonts>> =
            LazyLock::new(|| Arc::new(Fonts::with_those_of_the_computer()));
        let known = |c: char| c.is_control() || has(&OWN[0], c);
        match text.chars().all(known) {
            true => OURS.clone(),
            false => ALL.clone(),
        }
    }

    pub fn get(&self, index: usize) -> Option<Font> {
        match self.faces.get(index)? {
            Face::Own(font) => Some(font.clone()),
            Face::File { path, index, font } => {
                let read = || Font::new(Bytes::new(std::fs::read(path).ok()?), *index);
                font.get_or_init(read).clone()
            }
        }
    }

    /// The fonts that say they have a letter.
    #[cfg(test)]
    pub(super) fn who_has(&self, letter: char) -> Vec<&str> {
        let all = (0..self.faces.len()).filter_map(|i| self.book.info(i));
        let those = all.filter(|info| info.coverage.contains(u32::from(letter)));
        those.map(|info| info.family.as_str()).collect()
    }

    /// Letters that no font here has.
    pub fn missing(&self, text: &str) -> Vec<char> {
        let mut odd: Vec<char> = text.chars().filter(|c| !c.is_control()).collect();
        odd.sort_unstable();
        odd.dedup();
        odd.retain(|c| {
            let mut all = (0..self.faces.len()).filter_map(|i| self.book.info(i));
            !all.any(|info| info.coverage.contains(u32::from(*c)))
        });
        odd
    }
}

/// A font for when there is no other: it has a box for every letter, so none would seem to be
/// missing. macOS comes with one.
pub(super) fn only_boxes(name: &str, info: &FontInfo) -> bool {
    /// Never a letter, so no other font has it.
    const NONE: u32 = 0x1fffe;
    name.trim_start_matches('.').starts_with("LastResort") || info.coverage.contains(NONE)
}

fn has(font: &Font, c: char) -> bool {
    font.info().coverage.contains(u32::from(c))
}
