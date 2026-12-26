//! What came from a hub is read by a second process of the real app.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use personafix_desktop::hub_viewer::{ARGUMENT, Wanted, pages, use_program};

const APP: &str = env!("CARGO_BIN_EXE_personafix-desktop");

fn wanted(blocks: &str) -> Wanted {
    let section = format!(r#"{{"id":"other","title":[],"blocks":[{blocks}]}}"#);
    let document = format!(r#"{{"title":[],"subtitle":[],"sections":[{section}]}}"#);
    Wanted {
        content: format!(r#"{{"format":1,"edition":"SR5","document":{document},"portrait":null}}"#),
        language: "de".to_string(),
        names: Default::default(),
        paper: Default::default(),
    }
}

#[tokio::test]
async fn the_app_itself_lays_out_the_pages() {
    use_program(Path::new(APP).to_path_buf());
    let fine = wanted(r#"{"kind":"text","title":[],"text":[{"text":"Hello"}]}"#);
    let made = serde_json::json!(pages(&fine).await.unwrap());
    assert_eq!(made["count"], 1);
    assert!(made["pages"][0].as_str().unwrap().contains("<svg"));
    // What is wrong comes through with its words.
    let odd = pages(&wanted("7")).await.unwrap_err();
    assert_eq!(odd.kind, "hub_odd");
    assert!(odd.said.is_some());
}

/// A list that belongs nowhere is still read as a whole. This one is longer than a hub takes.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn it_ends_when_it_takes_too_much_memory() {
    use_program(Path::new(APP).to_path_buf());
    let junk = "0,".repeat(35_000_000);
    let block = format!(r#"{{"kind":"text","title":[],"text":[],"x":[{junk}0]}}"#);
    let error = pages(&wanted(&block)).await.err().unwrap();
    assert_eq!(error.kind, "hub_too_much", "{}", error.message);
}

#[test]
fn it_says_when_it_did_not_work() {
    let mut child = Command::new(APP)
        .arg(ARGUMENT)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"{").unwrap();
    let done = child.wait_with_output().unwrap();
    assert!(!done.status.success() && done.stdout.is_empty());
}
