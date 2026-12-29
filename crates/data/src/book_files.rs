//! Which of the user's own PDFs is which book, by nothing but the names of files and folders.

use personafix_core::model::edition::Edition;

/// A book of the game data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Title {
    pub edition: Edition,
    pub code: String,
    pub name: String,
}

/// In its name or that of a folder, for each edition. The numbers are those of the publisher.
const HINTS: [(Edition, &[&str], &str); 3] = [
    (Edition::SR4, &["4e", "4th", "sr4", "sr4a", "20th"], "cat26"),
    (Edition::SR5, &["5e", "5th", "fifth", "sr5"], "cat27"),
    (Edition::SR6, &["6e", "6th", "sixth", "sr6"], "cat28"),
];

/// What the names of many files and books have.
const COMMON: [&str; 15] = [
    "shadowrun",
    "4e",
    "5e",
    "6e",
    "4th",
    "5th",
    "6th",
    "20th",
    "fifth",
    "anniversary",
    "core",
    "edition",
    "rulebook",
    "the",
    "corebook",
];

/// Later ones are better.
const PRINTINGS: [[&str; 2]; 5] = [
    ["second", "2nd"],
    ["third", "3rd"],
    ["fourth", "4th"],
    ["fifth", "5th"],
    ["corrected", "revised"],
];

fn words(name: &str) -> Vec<String> {
    let name = name.to_lowercase().replace(['\'', '’'], "");
    let name = name.replace('&', " and ");
    let parts = name.split(|c: char| !c.is_alphanumeric());
    parts
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

fn numbered(word: &str, start: &str) -> bool {
    let rest = word.strip_prefix(start);
    rest.is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()))
}

/// "4th printing" says nothing about the edition, and isn't a part of the title.
fn of_printing(words: &[String], i: usize) -> bool {
    words[i] == "printing" || words.get(i + 1).is_some_and(|w| w == "printing")
}

/// What is left of a title without that. Nothing: a core rulebook.
fn key(name: &str) -> String {
    let mut plain = String::new();
    let mut depth = 0;
    for c in name.chars() {
        match c {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            _ if depth == 0 => plain.push(c),
            _ => (),
        }
    }
    let words = words(&plain);
    let common = |i: usize| {
        let word = &*words[i];
        of_printing(&words, i)
            || COMMON.contains(&word)
            || numbered(word, "cat")
            || (numbered(word, "sr") && word.len() <= 4)
            || (word == "sixth" && words.get(i + 1).is_some_and(|w| w == "world"))
            || (word == "world" && i > 0 && words[i - 1] == "sixth")
    };
    let left = (0..words.len()).filter(|i| !common(*i));
    left.map(|i| &*words[i]).collect()
}

/// The edition that a name tells of, if it is only one.
fn hint(name: &str) -> Option<Edition> {
    let words = words(name);
    let words: Vec<&str> = (0..words.len())
        .filter(|i| !of_printing(&words, *i))
        .map(|i| &*words[i])
        .collect();
    let tells = |(_, all, number): &&(Edition, &[&str], &str)| {
        let says = |w: &&str| all.contains(w) || w.starts_with(number);
        words.iter().any(says)
    };
    let mut told = HINTS.iter().filter(tells).map(|(edition, ..)| *edition);
    told.next().filter(|_| told.next().is_none())
}

fn printing(name: &str) -> usize {
    let words = words(name);
    // The game data has the page numbers of that one.
    if words.iter().any(|w| w == "anniversary") {
        return PRINTINGS.len() + 1;
    }
    let Some(end) = words.iter().position(|w| w == "printing") else {
        return 0;
    };
    let named = |all: &[&str; 2]| words[..end].iter().any(|w| all.contains(&&**w));
    PRINTINGS.iter().rposition(named).map_or(0, |i| i + 1)
}

struct Named<'a> {
    path: &'a str,
    name: &'a str,
    key: String,
    /// By its own name, or else by the nearest folder that says one.
    edition: Option<Edition>,
}

impl<'a> Named<'a> {
    fn new(path: &'a str) -> Self {
        let mut parts = path.rsplit('/');
        let name = parts.next().unwrap_or(path);
        let name = name.rsplit_once('.').map_or(name, |(name, _)| name);
        Named {
            path,
            name,
            key: key(name),
            edition: hint(name).or_else(|| parts.find_map(hint)),
        }
    }
}

/// What was found for a book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    One(String),
    /// These could be it, but their names don't say of which edition they are.
    Unclear(Vec<String>),
    None,
}

/// The file of each book, in the order of the books. `files`: below the folder, with "/" between.
pub fn find(books: &[Title], files: &[String]) -> Vec<Found> {
    let mut files: Vec<Named> = files.iter().map(|f| Named::new(f)).collect();
    files.sort_by_key(|f| f.path);
    let keys: Vec<String> = books.iter().map(|b| key(&b.name)).collect();
    let find = |(book, wanted): (&Title, &String)| {
        let of = |f: &&Named| f.edition.is_none_or(|e| e == book.edition);
        let mut fits: Vec<&Named> = files.iter().filter(of).collect();
        let core = wanted.is_empty();
        fits.retain(|f| match core {
            // Or any PDF called "the" would be one.
            true => f.key.is_empty() && words(f.name).iter().any(|w| w == "shadowrun"),
            false => f.key == *wanted,
        });
        // Each city's edition of the sixth core rulebook has all of it.
        if fits.is_empty() && core && book.edition == Edition::SR6 {
            let city = |f: &&Named| f.edition == Some(Edition::SR6) && f.key.starts_with("city");
            fits = files.iter().filter(city).collect();
        }
        if fits.iter().any(|f| f.edition.is_some()) {
            fits.retain(|f| f.edition.is_some());
        } else {
            let mut same = books.iter().zip(&keys).filter(|(_, k)| *k == wanted);
            if !fits.is_empty() && same.any(|(b, _)| b.edition != book.edition) {
                return Found::Unclear(fits.iter().map(|f| f.path.to_string()).collect());
            }
        }
        // The last printing; of several of them, the first by name.
        let last = fits.iter().map(|f| printing(f.name)).max();
        let one = fits.iter().find(|f| Some(printing(f.name)) == last);
        one.map_or(Found::None, |f| Found::One(f.path.to_string()))
    };
    books.iter().zip(&keys).map(find).collect()
}

#[cfg(test)]
mod tests;
