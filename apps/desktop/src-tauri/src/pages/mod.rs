//! Sheets as pages, for the preview and as PDF. The pages are laid out by Typst from our own
//! template. It can read nothing but the data and pictures that are given to it here.

mod fonts;
pub mod html;
mod layout;

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use personafix_core::model::details::Portrait;
use personafix_core::model::said::Said;
use personafix_core::say;
use personafix_core::sheets::Document;
use serde::{Deserialize, Serialize};
use serde_json::json;
use typst::diag::{FileError, FileResult, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::layout::{Frame, FrameItem};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;

use crate::error::AppError;
use fonts::Fonts;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Paper {
    #[default]
    A4,
    Letter,
}

impl Paper {
    /// Its name in Typst, and the points between its margins.
    fn facts(self) -> (&'static str, f64) {
        match self {
            Paper::A4 => ("a4", 516.0),
            Paper::Letter => ("us-letter", 532.0),
        }
    }
}

/// Characters and their pictures.
pub type Sheets<'a> = [(Document, &'a [Portrait])];

fn id(path: &str) -> FileId {
    let path = VirtualPath::new(path).expect("our own paths are fine");
    RootedPath::new(VirtualRoot::Project, path).intern()
}

struct Desk {
    source: Source,
    files: HashMap<FileId, Bytes>,
    fonts: Arc<Fonts>,
}

impl World for Desk {
    fn library(&self) -> &LazyHash<Library> {
        static LIBRARY: LazyLock<LazyHash<Library>> =
            LazyLock::new(|| LazyHash::new(Library::default()));
        &LIBRARY
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.fonts.book
    }

    fn main(&self) -> FileId {
        self.source.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        match id == self.source.id() {
            true => Ok(self.source.clone()),
            false => Err(FileError::AccessDenied),
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.files.get(&id).cloned().ok_or(FileError::AccessDenied)
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index)
    }

    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        None
    }
}

/// Pages, and what is wrong with them.
pub struct Pages {
    document: PagedDocument,
    pub problems: Vec<Said>,
}

impl Pages {
    pub fn pdf(&self) -> Result<Vec<u8>, AppError> {
        typst_pdf::pdf(&self.document, &Default::default()).map_err(|e| failed(&e))
    }

    pub fn count(&self) -> usize {
        self.document.pages().len()
    }

    /// The first `most` pages as pictures. Ends before that with the one that goes over
    /// `most_bytes`.
    pub fn svg(&self, most: usize, most_bytes: usize) -> Vec<String> {
        let mut out = vec![];
        let mut bytes = 0;
        for page in self.document.pages().iter().take(most) {
            if bytes > most_bytes {
                break;
            }
            let page = typst_svg::svg(page, &Default::default());
            bytes += page.len();
            out.push(page);
        }
        out
    }
}

fn failed(errors: &[SourceDiagnostic]) -> AppError {
    let all: Vec<_> = errors.iter().map(|e| e.message.to_string()).collect();
    AppError {
        said: None,
        kind: "sheet".to_string(),
        message: format!("The sheet couldn't be laid out: {}", all.join("; ")),
    }
}

/// About how many lines the pages of a document have in all.
pub fn height(document: &Document, paper: Paper) -> usize {
    layout::height(document, paper.facts().1)
}

/// Slow for a large character. To be run where it doesn't hold up others.
pub fn lay_out(sheets: &Sheets, paper: Paper, language: &str) -> Result<Pages, AppError> {
    lay_out_with(sheets, paper, language, Fonts::of)
}

fn lay_out_with(
    sheets: &Sheets,
    paper: Paper,
    language: &str,
    fonts: impl Fn(&str) -> Arc<Fonts>,
) -> Result<Pages, AppError> {
    let (name, width) = paper.facts();
    let mut files = HashMap::new();
    let mut documents = vec![];
    let mut problems = vec![];
    for (document, portraits) in sheets {
        let mut arranged = layout::arranged(document, width);
        // Each picture is a file of its own, by its place among all of them.
        let first = files.len();
        for (i, portrait) in portraits.iter().enumerate() {
            let path = format!("pictures/{}", first + i);
            files.insert(id(&path), Bytes::new(portrait.data.clone()));
        }
        renumber(&mut arranged, first);
        documents.push(arranged);
    }
    let data = json!({"paper": name, "fonts": fonts::families(language), "language": language, "documents": documents});
    let text = data.to_string();
    let fonts = fonts(&text);
    let mut missing = fonts.missing(&text.replace('\u{200b}', ""));
    if let Some(needed) = fonts::needed(language, &text, &missing) {
        // A page of boxes helps nobody.
        return Err(AppError::validation(say!(
            "No font on this computer has the letters of this language. Install one, such as {needed}",
            needed
        )));
    }
    files.insert(id("data.json"), Bytes::from_string(text));
    let template = include_str!("sheet.typ").to_string();
    let mut desk = Desk {
        source: Source::new(id("sheet.typ"), template),
        files,
        fonts,
    };
    let mut made = typst::compile::<PagedDocument>(&desk).output;
    if made.is_err() {
        // A picture whose inside is broken shouldn't cost the player the sheet.
        let blank = include_bytes!("blank.png");
        let mut broken = false;
        for (file, bytes) in &mut desk.files {
            if *file != id("data.json") {
                *bytes = Bytes::new(blank.as_slice());
                broken = true;
            }
        }
        if broken {
            made = typst::compile::<PagedDocument>(&desk).output;
            problems.push(say!("A picture can't be shown, so the sheet has none"));
        }
    }
    let document = made.map_err(|e| failed(&e))?;
    // A font can say that it has a letter, and be of no use.
    for page in document.pages() {
        boxes(&page.frame, &mut missing);
    }
    missing.sort_unstable();
    missing.dedup();
    if !missing.is_empty() {
        let shown: String = missing.iter().take(20).collect();
        problems.push(say!(
            "No font on this computer has these letters: {shown}",
            shown
        ));
    }
    Ok(Pages { document, problems })
}

/// The letters that came out as a box.
fn boxes(frame: &Frame, out: &mut Vec<char>) {
    for (_, item) in frame.items() {
        match item {
            FrameItem::Group(group) => boxes(&group.frame, out),
            FrameItem::Text(text) => {
                let odd = text.glyphs.iter().filter(|g| g.id == 0);
                out.extend(odd.flat_map(|g| text.text[g.range()].chars()));
            }
            _ => {}
        }
    }
}

fn renumber(node: &mut serde_json::Value, first: usize) {
    match node {
        serde_json::Value::Array(all) => all.iter_mut().for_each(|n| renumber(n, first)),
        serde_json::Value::Object(fields) => {
            if let Some(portrait) = fields.get_mut("portrait") {
                let own = portrait.as_u64().unwrap_or(0) as usize;
                *portrait = json!(first + own);
            }
            fields.values_mut().for_each(|n| renumber(n, first));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests;
