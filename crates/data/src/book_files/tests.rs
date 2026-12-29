use super::*;

fn books(all: &[(Edition, &str)]) -> Vec<Title> {
    let title = |(edition, name): &(Edition, &str)| Title {
        edition: *edition,
        code: name.to_string(),
        name: name.to_string(),
    };
    all.iter().map(title).collect()
}

fn found(all: &[(Edition, &str)], files: &[&str]) -> Vec<Found> {
    let files: Vec<_> = files.iter().map(|f| f.to_string()).collect();
    find(&books(all), &files)
}

fn one(path: &str) -> Found {
    Found::One(path.to_string())
}

const CORE: [(Edition, &str); 3] = [
    (Edition::SR4, "Shadowrun 4th Edition"),
    (Edition::SR5, "Shadowrun 5th Edition"),
    (Edition::SR6, "Shadowrun 6th Edition"),
];

#[test]
fn a_book_is_found_however_the_file_writes_it() {
    for file in [
        "Shadowrun_Run_&_Honk.pdf",
        "CAT27999S_Run_and_Honk.PDF",
        "SR5 - Run & Honk (Core Goose Rulebook).pdf",
        "books/5e/run and honk.pdf",
    ] {
        let of = [
            (Edition::SR5, "Run & Honk"),
            (Edition::SR5, "Goose’s Guide"),
        ];
        assert_eq!(found(&of, &[file]), [one(file), Found::None], "{file}");
    }
    let of = [
        (Edition::SR4, "HonkSpecTech"),
        (Edition::SR4, "HonkSpecTech 2"),
    ];
    let files = ["Honk Spec Tech 2.pdf", "Honk Spec Tech.pdf"];
    assert_eq!(found(&of, &files), [one(files[1]), one(files[0])]);
}

#[test]
fn core_rulebooks_of_all_editions_are_told_apart() {
    let files = [
        "Shadowrun 4E - 20th Anniversary Core Rulebook.pdf",
        "Shadowrun_Fifth_Edition_Core_Rulebook.pdf",
        "Shadowrun_Sixth_World_Core_Rulebook.pdf",
        "The Anniversary.pdf",
    ];
    assert_eq!(
        found(&CORE, &files),
        files[..3].iter().map(|f| one(f)).collect::<Vec<_>>()
    );
    // Only the folder says it.
    let files = ["a/SR6/Shadowrun Core.pdf", "a/SR4/Shadowrun Core.pdf"];
    assert_eq!(
        found(&CORE, &files),
        [one(files[1]), Found::None, one(files[0])]
    );
    // Nothing says it.
    let file = "Shadowrun Core Rulebook.pdf";
    let unclear = Found::Unclear(vec![file.to_string()]);
    assert_eq!(found(&CORE, &[file]), vec![unclear; 3]);
}

#[test]
fn a_title_that_two_editions_have_is_not_guessed() {
    let of = [(Edition::SR4, "Honk Heaven"), (Edition::SR5, "Honk Heaven")];
    let plain = "Honk Heaven.pdf";
    let unclear = Found::Unclear(vec![plain.to_string()]);
    assert_eq!(found(&of, &[plain]), [unclear.clone(), unclear.clone()]);
    let fifth = "SR5 Honk Heaven.pdf";
    assert_eq!(found(&of, &[plain, fifth]), [unclear, one(fifth)]);
}

#[test]
fn the_last_printing_counts_and_a_city_has_the_core_rules() {
    let of = [(Edition::SR4, "Honk")];
    let files = [
        "Honk (Second Printing).pdf",
        "Honk (Third Printing).pdf",
        "Honk.pdf",
    ];
    assert_eq!(found(&of, &files), [one(files[1])]);
    // The number is that of the printing, not of the edition.
    let of = [(Edition::SR5, "Honk & Run")];
    let files = [
        "Honk & Run - 4th Printing.pdf",
        "Honk & Run (2nd Printing).pdf",
    ];
    assert_eq!(found(&of, &files), [one(files[0])]);
    let files = ["SR4 Corebook.pdf", "Shadowrun 4th - Anniversary.pdf"];
    assert_eq!(found(&CORE[..1], &files), [one(files[1])]);
    let of = [CORE[2], (Edition::SR6, "City Edition: Pond")];
    let file = "Shadowrun_Sixth_World_Core_Rulebook_City_Edition_Pond.pdf";
    assert_eq!(found(&of, &[file]), [one(file), one(file)]);
}

/// Against the program that reads the texts, which is told the edition of each folder.
#[test]
#[ignore = "needs vendor/ and game_data.db"]
fn the_same_files_are_found_as_for_the_texts() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ask = "import sys, json, pathlib; sys.path.insert(0, 'tools/book_text')\n\
        from extract import rows_of, pdf_for\n\
        titles, _ = rows_of('game_data.db'); out = []; files = []\n\
        folder = {'SR4': '4e-books', 'SR5': '5e-books', 'SR6': '6e-books'}\n\
        all = {e: sorted(pathlib.Path('vendor', f).glob('*.pdf')) for e, f in folder.items()}\n\
        [files.append(str(p)) for f in all.values() for p in f]\n\
        [out.append([e, c, t, str(pdf_for(t, all[e]) or '')]) for (e, c), t in sorted(titles.items())]\n\
        print(json.dumps([files, out]))";
    let told = std::process::Command::new("python3")
        .args(["-c", ask])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        told.status.success(),
        "{}",
        String::from_utf8_lossy(&told.stderr)
    );
    type Told = (Vec<String>, Vec<(Edition, String, String, String)>);
    let (files, wanted): Told = serde_json::from_slice(&told.stdout).unwrap();
    let title = |(edition, code, name, _): &(Edition, String, String, String)| Title {
        edition: *edition,
        code: code.clone(),
        name: name.clone(),
    };
    let books: Vec<_> = wanted.iter().map(title).collect();
    let (mut same, mut other) = (0, vec![]);
    for (found, (edition, code, _, file)) in find(&books, &files).iter().zip(&wanted) {
        let of = match found {
            Found::One(f) => f.clone(),
            Found::None => String::new(),
            Found::Unclear(all) => format!("? {all:?}"),
        };
        match of == *file {
            true => same += usize::from(!file.is_empty()),
            false => other.push(format!("{edition} {code}: {of}, not {file}")),
        }
    }
    println!("{same} the same");
    assert_eq!(other, Vec::<String>::new());
    assert!(same > 40);
}
