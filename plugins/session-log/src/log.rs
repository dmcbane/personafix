//! The log: runs with what they brought, as JSON in and JSON out.

use serde_json::{Value, json};

/// Older ones are left out, as the app only keeps so much.
const MOST_RUNS: usize = 100;

fn runs(data: &Value) -> Vec<Value> {
    data["runs"].as_array().cloned().unwrap_or_default()
}

fn field<'a>(question: &'a Value, id: &str) -> &'a str {
    question["event"]["fields"][id]
        .as_str()
        .unwrap_or("")
        .trim()
}

/// A field with a number that is 0 when empty.
fn number(question: &Value, id: &str) -> Result<i64, String> {
    match field(question, id) {
        "" => Ok(0),
        text => match text.parse() {
            Ok(n) if n >= 0 => Ok(n),
            _ => Err(format!("\"{text}\" isn't a number")),
        },
    }
}

/// The run in the fields, and the changes it brings.
fn new_run(question: &Value) -> Result<(Value, Vec<Value>), String> {
    let name = field(question, "name");
    if name.is_empty() {
        return Err("Give the run a name".to_string());
    }
    let (karma, nuyen) = (number(question, "karma")?, number(question, "nuyen")?);
    let date = field(question, "date");
    let mut changes = vec![json!({
        "kind": "run", "name": name, "date": date, "notes": field(question, "notes"),
    })];
    for (kind, amount) in [("karma", karma), ("nuyen", nuyen)] {
        if amount > 0 {
            changes.push(json!({"kind": kind, "amount": amount, "reason": name}));
        }
    }
    let run = json!({"name": name, "date": date, "karma": karma, "nuyen": nuyen});
    Ok((run, changes))
}

pub fn answer(question: &Value) -> Value {
    let mut runs = runs(&question["data"]);
    let button = question["event"]["button"].as_str().unwrap_or("");
    let mut out = json!({});
    let mut problem = None;
    match button {
        "add" => match new_run(question) {
            Ok((run, changes)) => {
                runs.push(run);
                let old = runs.len().saturating_sub(MOST_RUNS);
                runs.drain(..old);
                out["changes"] = json!(changes);
                out["data"] = json!({"runs": runs});
                // It isn't in the log before the player says yes.
                runs.pop();
            }
            Err(e) => problem = Some(e),
        },
        "forget" => {
            runs.pop();
            out["data"] = json!({"runs": runs});
        }
        _ => {}
    }
    out["panel"] = json!(panel(&runs, problem));
    out
}

fn panel(runs: &[Value], problem: Option<String>) -> Vec<Value> {
    let sum = |what: &str| -> i64 { runs.iter().filter_map(|r| r[what].as_i64()).sum() };
    let mut panel = vec![json!({"kind": "numbers", "numbers": [
        {"label": "Runs", "value": runs.len().to_string()},
        {"label": "Karma", "value": sum("karma").to_string()},
        {"label": "Nuyen", "value": sum("nuyen").to_string()},
    ]})];
    if !runs.is_empty() {
        let text = |v: &Value| match v {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        let row = |r: &Value| ["date", "name", "karma", "nuyen"].map(|f| text(&r[f]));
        panel.push(json!({
            "kind": "table",
            "columns": ["Date", "Run", "Karma", "Nuyen"],
            "rows": runs.iter().rev().map(row).collect::<Vec<_>>(),
        }));
        panel.push(json!({
            "kind": "button", "id": "forget", "label": "Take the last one out of the table",
        }));
    }
    panel.push(json!({"kind": "heading", "text": "A new run"}));
    for (id, label, input) in [
        ("name", "Name of the run", "line"),
        ("date", "Date", "line"),
        ("karma", "Karma earned", "number"),
        ("nuyen", "Nuyen earned", "number"),
        ("notes", "What happened", "text"),
    ] {
        panel.push(json!({"kind": "field", "id": id, "label": label, "input": input}));
    }
    if let Some(problem) = problem {
        panel.push(json!({"kind": "text", "text": problem}));
    }
    panel.push(json!({"kind": "button", "id": "add", "label": "Write it down"}));
    panel
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(button: &str, fields: Value, data: Value) -> Value {
        let event = json!({"kind": "press", "button": button, "fields": fields});
        answer(&json!({"interface": 1, "event": event, "edition": "SR5", "data": data}))
    }

    #[test]
    fn a_run_is_proposed_with_its_rewards() {
        let fields = json!({"name": "Milk run", "date": "2080-01-05", "karma": "4", "nuyen": ""});
        let out = press("add", fields, Value::Null);
        assert_eq!(out["changes"].as_array().unwrap().len(), 2);
        assert_eq!(
            out["changes"][1],
            json!({"kind": "karma", "amount": 4, "reason": "Milk run"})
        );
        assert_eq!(out["data"]["runs"][0]["name"], "Milk run");
        assert_eq!(out["panel"][0]["numbers"][0]["value"], "0");
        // And taken out of the table again.
        let after = press("forget", json!({}), out["data"].clone());
        assert_eq!(
            (&after["data"], &after["changes"]),
            (&json!({"runs": []}), &Value::Null)
        );
    }

    #[test]
    fn what_was_typed_wrong_is_told_and_changes_nothing() {
        for (fields, why) in [
            (json!({}), "name"),
            (json!({"name": "A", "karma": "many"}), "number"),
            (json!({"name": "A", "nuyen": "-5"}), "number"),
        ] {
            let out = press("add", fields, Value::Null);
            assert!(out["panel"].to_string().contains(why));
            assert!(out["changes"].is_null() && out["data"].is_null());
        }
    }

    #[test]
    fn opening_only_shows_the_log() {
        let run = json!({"name": "A", "date": "", "karma": 1, "nuyen": 2});
        let data = json!({"runs": vec![run; MOST_RUNS]});
        let out = answer(&json!({"event": {"kind": "open"}, "data": data}));
        assert_eq!(out.as_object().unwrap().len(), 1);
        let out = press("add", json!({"name": "New"}), data);
        let runs = out["data"]["runs"].as_array().unwrap();
        assert_eq!((runs.len(), &runs[99]["name"]), (MOST_RUNS, &json!("New")));
    }
}
