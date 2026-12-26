use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

/// The frontend's files per language, one list for each, for the sheets.
fn languages() {
    let folder = Path::new("../src/lang");
    println!("cargo:rerun-if-changed={}", folder.display());
    let mut code = String::from("pub const WORDS: &[(&str, &str)] = &[\n");
    let mut found: Vec<_> = std::fs::read_dir(folder).unwrap().flatten().collect();
    found.retain(|f| f.path().is_dir());
    found.sort_by_key(|f| f.file_name());
    for language in found {
        let mut words = BTreeMap::new();
        for file in std::fs::read_dir(language.path()).unwrap().flatten() {
            let text = std::fs::read_to_string(file.path()).unwrap();
            let all: BTreeMap<String, serde_json::Value> = serde_json::from_str(&text)
                .unwrap_or_else(|e| panic!("{}: {e}", file.path().display()));
            words.extend(all);
        }
        let name = language.file_name().into_string().unwrap();
        let words = serde_json::to_string(&words).unwrap();
        writeln!(code, "    ({name:?}, {words:?}),").unwrap();
    }
    code.push_str("];\n");
    let out = std::env::var_os("OUT_DIR").unwrap();
    std::fs::write(Path::new(&out).join("words.rs"), code).unwrap();
}

fn main() {
    languages();
    tauri_build::build()
}
