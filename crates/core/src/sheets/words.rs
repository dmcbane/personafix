//! The words of the sheets. Everything a sheet says that isn't from the character or the game data
//! goes through `t`, and is listed in `words.json`.

/// The word in the player's language. There is only English so far.
pub fn t(english: &str) -> String {
    english.to_string()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    /// The functions that take English text, with the place of the text among their arguments.
    const CALLS: [(&str, usize); 6] = [
        ("t", 0),
        ("named", 0),
        ("wide", 1),
        ("number", 1),
        ("stat", 1),
        ("section", 1),
    ];

    /// Literals given to the functions above, which all have ids without quotes before the text.
    fn used(code: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for (call, at) in CALLS {
            for (start, found) in code.match_indices(&format!("{call}(")) {
                let before = code[..start].chars().next_back().unwrap_or(' ');
                if before.is_alphanumeric() || before == '_' || before == '.' {
                    continue;
                }
                let mut rest = code[start + found.len()..].trim_start();
                let mut literals = vec![];
                while let Some(inside) = rest.strip_prefix('"') {
                    let (literal, after) = inside.split_once('"').unwrap();
                    literals.push(literal);
                    rest = after.trim_start().trim_start_matches(',').trim_start();
                }
                if let Some(text) = literals.get(at) {
                    out.insert(text.to_string());
                }
            }
        }
        out
    }

    #[test]
    fn all_words_are_listed() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/sheets");
        let mut words = BTreeSet::new();
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap();
            if name.ends_with(".rs") && !["words.rs", "tests.rs", "template.rs"].contains(&name) {
                words.extend(used(&std::fs::read_to_string(&path).unwrap()));
            }
        }
        assert!(words.len() > 100, "{}", words.len());
        let list = folder.join("words.json");
        let now = serde_json::to_string_pretty(&words).unwrap() + "\n";
        if std::env::var("UPDATE_WORDS").is_ok() {
            std::fs::write(&list, &now).unwrap();
        }
        let listed = std::fs::read_to_string(&list).unwrap();
        assert!(listed == now, "run this test with UPDATE_WORDS=1");
    }
}
