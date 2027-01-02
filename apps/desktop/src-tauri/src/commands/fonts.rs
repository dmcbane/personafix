use std::collections::BTreeSet;

/// The names of the fonts on this computer, for the themes that players make.
#[tauri::command(async)]
pub fn list_fonts() -> Vec<String> {
    let mut all = fontdb::Database::new();
    all.load_system_fonts();
    // By the English name, which comes first and which style sheets know on every system.
    let names = all
        .faces()
        .filter_map(|face| Some(&face.families.first()?.0));
    shown(names.map(String::as_str))
}

/// Each once, in the order of the alphabet.
fn shown<'a>(names: impl Iterator<Item = &'a str>) -> Vec<String> {
    // macOS hides those with a dot.
    let wanted = names.filter(|name| !name.trim().is_empty() && !name.starts_with('.'));
    let once: BTreeSet<&str> = wanted.collect();
    let mut names: Vec<String> = once.into_iter().map(str::to_owned).collect();
    names.sort_by_key(|name| name.to_lowercase());
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonts_are_listed_once_and_in_order() {
        let found = ["Noto Sans", "comic", "Noto Sans", ".Hidden", " ", "Arial"];
        assert_eq!(shown(found.into_iter()), ["Arial", "comic", "Noto Sans"]);
    }

    #[test]
    fn those_of_this_computer_can_be_listed() {
        let names = list_fonts();
        assert_eq!(names, shown(names.iter().map(String::as_str)));
    }
}
