use super::*;

const ID: &str = "01234567-89ab-cdef-0123-456789abcdef";
const OTHER: &str = "11111111-89ab-cdef-0123-456789abcdef";

fn about(name: &str) -> About {
    About {
        name: name.to_string(),
        version: "1.2".to_string(),
        description: "A <b> & c\nline".to_string(),
    }
}

fn entry(adds: bool, name: &str, cost: &str) -> Entry {
    Entry {
        file: String::new(),
        kind: "gear/gears".to_string(),
        adds,
        data: json!({"id": name, "name": name, "cost": cost}),
    }
}

fn place() -> (TempDir, Own) {
    let dir = tempfile::tempdir().unwrap();
    let own = Own::new(dir.path().join("own"));
    (dir, own)
}

fn names(own: &Own, id: &str) -> Vec<String> {
    let all = own.entries(id).unwrap().0.into_iter();
    all.map(|e| {
        format!(
            "{} {} {}",
            e.file,
            e.data["name"].as_str().unwrap(),
            e.data["cost"].as_str().unwrap()
        )
    })
    .collect()
}

#[test]
fn a_folder_is_made_renamed_and_deleted() {
    let (_dir, own) = place();
    own.tidy().unwrap();
    let path = own.make(ID, Edition::SR6, &about("Ours")).unwrap();
    let folder = read(&path).unwrap();
    assert_eq!((folder.id.as_str(), folder.name.as_str()), (ID, "Ours"));
    assert_eq!(folder.version, "1.2");
    assert_eq!(folder.description, "A <b> & c\nline");
    assert_eq!(folder.problems, Vec::<String>::new());
    assert_eq!(own.edition(ID).unwrap(), Edition::SR6);
    assert_eq!(own.all(Edition::SR6).unwrap(), [ID]);
    assert!(own.all(Edition::SR5).unwrap().is_empty());
    assert!(own.make(ID, Edition::SR6, &about("Again")).is_err());

    own.describe(ID, &about("Theirs & ours")).unwrap();
    assert_eq!(read(&path).unwrap().name, "Theirs & ours");
    assert_eq!(read(&path).unwrap().print, folder.print);
    for wrong in ["", "  ", "a\u{0}b", &"x".repeat(101)] {
        assert!(own.describe(ID, &about(wrong)).is_err(), "{wrong:?}");
    }
    own.delete(ID).unwrap();
    assert!(!path.exists() && !own.has(ID));
    assert_eq!(std::fs::read_dir(&own.root).unwrap().count(), 0);
}

#[test]
fn only_folders_with_the_mark_are_touched() {
    let (dir, own) = place();
    let theirs = own.root.join(ID);
    std::fs::create_dir_all(&theirs).unwrap();
    std::fs::write(theirs.join("custom_gear.json"), "{}").unwrap();
    let new = entry(true, "Rope", "1");
    assert!(own.delete(ID).is_err());
    assert!(own.describe(ID, &about("Mine now")).is_err());
    assert!(own.draft(ID, None, Some(&new)).is_err());
    assert!(own.settle(ID, Edition::SR5, vec![], true).is_err());
    assert_eq!(std::fs::read_dir(&theirs).unwrap().count(), 1);
    // Nor anything outside.
    std::fs::write(dir.path().join(MARK), r#"{"format":1,"edition":"SR5"}"#).unwrap();
    for id in ["..", "", ".", "/", "../own", "con"] {
        assert!(own.delete(id).is_err() && own.make(id, Edition::SR5, &about("x")).is_err());
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dir.path(), own.root.join(OTHER)).unwrap();
        assert!(own.delete(OTHER).is_err());
    }
}

#[test]
fn entries_are_added_changed_and_deleted() {
    let (_dir, own) = place();
    let path = own.make(ID, Edition::SR5, &about("Ours")).unwrap();
    let save = |was: Option<&Entry>, new: Option<&Entry>| -> DataResult<()> {
        own.draft(ID, was, new)?.keep()
    };
    let draft = own
        .draft(ID, None, Some(&entry(true, "Rope", "1")))
        .unwrap();
    assert_eq!(draft.folder.files.len(), 1);
    assert_eq!(names(&own, ID), Vec::<String>::new());
    draft.keep().unwrap();
    save(None, Some(&entry(true, "Net", "2"))).unwrap();
    save(None, Some(&entry(false, "Lamp", "3"))).unwrap();
    assert_eq!(
        names(&own, ID),
        [
            "override_gear.json Lamp 3",
            "custom_gear.json Rope 1",
            "custom_gear.json Net 2",
        ]
    );
    let rope = own.entries(ID).unwrap().0.remove(1);
    save(Some(&rope), Some(&entry(true, "Rope", "9"))).unwrap();
    // It isn't that one anymore.
    assert!(save(Some(&rope), None).is_err());
    let rope = own.entries(ID).unwrap().0.remove(1);
    save(Some(&rope), None).unwrap();
    assert_eq!(names(&own, ID).len(), 2);

    let nameless = Entry {
        data: json!({"cost": "1"}),
        ..entry(true, "", "")
    };
    let elsewhere = |kind: &str| Entry {
        kind: kind.to_string(),
        ..entry(true, "X", "1")
    };
    let of = |file: &str| Entry {
        file: file.to_string(),
        ..entry(true, "Net", "2")
    };
    assert!(save(None, Some(&nameless)).is_err());
    for kind in [
        "../../gear/gears",
        "gear",
        "gear\\x/y",
        "Gear/gears",
        "/gears",
    ] {
        assert!(save(None, Some(&elsewhere(kind))).is_err(), "{kind}");
    }
    for file in ["../custom_gear.json", "manifest.xml", MARK] {
        assert!(save(Some(&of(file)), None).is_err(), "{file}");
    }
    let left = std::fs::read_dir(&path).unwrap().count();
    assert_eq!(left, 4, "the manifest, the mark and two files");
}

#[test]
fn a_crash_leaves_no_half_folder() {
    let (_dir, own) = place();
    own.make(ID, Edition::SR5, &about("Ours")).unwrap();
    own.make(OTHER, Edition::SR5, &about("Others")).unwrap();
    let gone = |id: &str| own.root.join(format!("{GONE}{id}"));
    // While one was replaced, while one was made, and while one was deleted.
    std::fs::rename(own.root.join(ID), gone(ID)).unwrap();
    std::fs::create_dir(own.root.join(".new-abc")).unwrap();
    std::fs::write(own.root.join(OTHER).join(DELETED), "").unwrap();
    std::fs::rename(own.root.join(OTHER), gone(OTHER)).unwrap();
    own.tidy().unwrap();
    assert!(own.has(ID));
    assert_eq!(std::fs::read_dir(&own.root).unwrap().count(), 1);
}

#[test]
fn a_folder_of_others_is_copied_and_stays() {
    let (dir, own) = place();
    let theirs = dir.path().join("Theirs");
    std::fs::create_dir_all(theirs.join("more")).unwrap();
    let gear = |name: &str| {
        format!("<c><gears><gear><name>{name}</name><cost>1</cost></gear></gears></c>")
    };
    let rule = "<c><gears><gear><name>Lamp</name><cost>2</cost></gear></gears></c>";
    let marked =
        "<c><gears><gear><name isidnode=\"True\">Lamp</name><cost>4</cost></gear></gears></c>";
    for (name, content) in [
        ("custom_gear.xml", gear("Rope")),
        ("more/custom_a_gear.xml", gear("Net")),
        ("amend_gear.xml", rule.to_string()),
        ("override_gear.xml", marked.to_string()),
        ("notes.xml", "<c/>".to_string()),
        (
            "manifest.xml",
            "<manifest><guid>their-id</guid></manifest>".to_string(),
        ),
    ] {
        std::fs::write(theirs.join(name), content).unwrap();
    }
    let from = read(&theirs).unwrap();
    let (path, left) = own.copy(&from, ID, Edition::SR5, &about("Copy")).unwrap();
    assert_eq!(left.len(), 1, "{left:?}");
    let copy = read(&path).unwrap();
    assert_eq!(copy.problems, Vec::<String>::new());
    assert_eq!(copy.not_with[0].id, "their-id");
    let (entries, rules) = own.entries(ID).unwrap();
    assert_eq!(rules, ["amend_gear.xml"]);
    let files: Vec<&str> = entries.iter().map(|e| e.file.as_str()).collect();
    assert_eq!(
        files,
        [
            "override_gear.json",
            "custom_001_gear.json",
            "custom_002_gear.json"
        ]
    );
    assert_eq!(entries[1].data["name"], "Rope");
    assert_eq!(entries[0].data["name"]["@isidnode"], "True");
    assert_eq!(read(&theirs).unwrap().print, from.print);
    // SR6 has no XML.
    let (_, left) = own
        .copy(&from, OTHER, Edition::SR6, &about("Copy"))
        .unwrap();
    assert_eq!(left.len(), 5);
    assert!(own.entries(OTHER).unwrap().0.is_empty());
}

#[test]
fn one_file_carries_a_folder_to_others() {
    let (dir, own) = place();
    own.make(ID, Edition::SR5, &about("Ours")).unwrap();
    let new = entry(true, "Rope", "1");
    own.draft(ID, None, Some(&new)).unwrap().keep().unwrap();
    let rule = "<c><gears/></c>";
    std::fs::write(own.place(ID).unwrap().join("amend_gear.xml"), rule).unwrap();
    let file = dir.path().join("ours.json");
    own.export_to(ID, &file).unwrap();
    own.export_to(ID, &file).unwrap();
    let letter = dir.path().join("letter.txt");
    std::fs::write(&letter, "Dear").unwrap();
    assert!(own.export_to(ID, &letter).is_err());
    assert_eq!(std::fs::read_to_string(&letter).unwrap(), "Dear");

    let there = Own::new(dir.path().join("there"));
    let mut bundle = Bundle::read(&file).unwrap();
    let path = there.import(&bundle, false).unwrap();
    assert_eq!(read(&path).unwrap().name, "Ours");
    let print = |own: &Own| read(&own.place(ID).unwrap()).unwrap().print;
    assert_eq!(print(&there), print(&own));
    // The same id is only replaced when asked for.
    bundle.about.name = "Newer".to_string();
    bundle.files.clear();
    assert!(there.import(&bundle, false).is_err());
    assert_eq!(names(&there, ID).len(), 1);
    there.import(&bundle, true).unwrap();
    assert_eq!(names(&there, ID).len(), 0);
    assert_eq!(std::fs::read_dir(&there.root).unwrap().count(), 1);
}

#[test]
fn what_others_send_is_not_trusted() {
    let good = json!({
        "personafix": "custom data", "format": 1, "edition": "SR5", "id": ID, "name": "Ours",
        "files": {"custom_gear.json": {"gears": []}},
    });
    let parse = |value: &Value| Bundle::parse(value.to_string().as_bytes());
    assert!(parse(&good).is_ok());
    for (field, wrong) in [
        ("personafix", json!("something else")),
        ("format", json!(2)),
        ("edition", json!("SR9")),
        ("id", json!("../../here")),
        ("id", json!("CON")),
        ("name", json!("")),
        ("name", json!("a\u{7}")),
        ("extra", json!(1)),
        ("files", json!({"../custom_gear.json": {}})),
        ("files", json!({"/etc/custom_gear.json": {}})),
        ("files", json!({"C:\\custom_gear.json": {}})),
        ("files", json!({"custom_gear.json:x": {}})),
        ("files", json!({"CUSTOM_gear.json": {}})),
        ("files", json!({"manifest.xml": "<manifest/>"})),
        ("files", json!({"personafix.own": "{}"})),
        ("files", json!({"custom_gear.xml": "<c/>"})),
        ("files", json!({"amend_gear.xml": "<c>"})),
        ("files", json!({"custom_gear.json": [1]})),
    ] {
        let mut bundle = good.clone();
        bundle[field] = wrong.clone();
        assert!(parse(&bundle).is_err(), "{field}: {wrong}");
    }
    let many: Map<String, Value> = (0..301)
        .map(|i| (format!("custom_{i}_gear.json"), json!({})))
        .collect();
    let mut bundle = good.clone();
    bundle["files"] = many.into();
    assert!(parse(&bundle).is_err());
}
