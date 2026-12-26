//! A document with what the page needs to know beside it: how wide columns are, and what may be
//! cut by the end of a page.

use personafix_core::sheets::{Block, Document, Monitor, Row, Section, Stat, Table};
use serde_json::{Value, json};

/// Points that a letter takes in a table, about.
const LETTER: f64 = 4.5;
const WIDE_LETTER: f64 = 8.5;
/// Between the columns.
const GAP: f64 = 8.0;
const WIDEST_NUMBER: f64 = 88.0;
/// Rows with more lines than this can be cut by the end of a page, which has about 60.
const LONG: usize = 20;
/// Numbers beside each other.
const STATS: usize = 6;
/// Longer words don't fit in the width of one of them, beside a portrait.
const LONGEST_WORD: usize = 10;
/// Names in places that can't be cut are shortened to this.
const LONGEST_NAME: usize = 200;
/// Rows of a narrow table that stand beside others.
const HALF: usize = 20;
/// Longer words get places to break.
const LONG_WORD: usize = 24;

fn width(text: &str) -> f64 {
    let one = |c: char| if c >= '\u{1100}' { WIDE_LETTER } else { LETTER };
    text.chars().map(one).sum()
}

/// Words that no line has room for can break anywhere.
fn breakable(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut length = 0;
    for c in text.chars() {
        length = if c.is_whitespace() { 0 } else { length + 1 };
        out.push(c);
        if length > LONG_WORD && length % 6 == 0 {
            out.push('\u{200b}');
        }
    }
    out
}

fn short(name: &str) -> String {
    match name.char_indices().nth(LONGEST_NAME) {
        Some((end, _)) => breakable(&format!("{}…", &name[..end])),
        None => breakable(name),
    }
}

/// How many lines the text takes in a column so wide.
fn lines(text: &str, room: f64) -> usize {
    let of = |line: &str| (width(line) / room.max(LETTER)).ceil().max(1.0) as usize;
    text.lines().map(of).sum()
}

/// How wide each column is, and what the table needs in all.
fn columns(table: &Table) -> (Vec<Value>, f64) {
    let longest = |i: usize| {
        let cells = table.rows.iter().map(|r| {
            let lines = r.cells[i].lines().map(width);
            lines.fold(0.0, f64::max) + if i == 0 { r.depth as f64 * 8.0 } else { 0.0 }
        });
        cells.fold(0.0, f64::max)
    };
    let mut needed = 0.0;
    let all = table.columns.iter().enumerate().map(|(i, c)| {
        let words = c.label.split_whitespace().map(width);
        let head = words.fold(0.0, f64::max) * 1.08;
        let own = longest(i).max(head) + GAP;
        needed += own;
        match c.number {
            true => json!({"points": own.min(WIDEST_NUMBER)}),
            // Twice as long isn't twice as important.
            false => json!({"share": own.max(30.0).sqrt()}),
        }
    });
    (all.collect(), needed)
}

/// How many lines a row takes. `page`: how wide the table is.
fn row_height(r: &Row, widths: &[Value], page: f64) -> usize {
    let sum = |kind: &str| widths.iter().filter_map(|w| w[kind].as_f64()).sum::<f64>();
    let a_share = (page - sum("points")) / sum("share").max(1.0);
    let rooms = widths.iter().map(|w| {
        let points = w["points"].as_f64();
        points
            .or_else(|| Some(w["share"].as_f64()? * a_share))
            .unwrap_or(page)
            - 6.0
    });
    let highest = r.cells.iter().zip(rooms);
    let highest = highest.map(|(cell, room)| lines(cell, room)).max();
    let below = r.details.iter().map(|d| lines(d, page - 10.0));
    highest.unwrap_or(0) + below.sum::<usize>()
}

fn row(r: &Row, widths: &[Value], page: f64) -> Value {
    let cells: Vec<String> = r.cells.iter().map(|c| breakable(c)).collect();
    let details: Vec<String> = r.details.iter().map(|d| breakable(d)).collect();
    let long = row_height(r, widths, page) > LONG;
    json!({"cells": cells, "details": details, "depth": r.depth, "long": long})
}

/// The table, or pieces of it with halves side by side if it is narrow.
fn table(t: &Table, page: f64) -> Value {
    let (widths, needed) = columns(t);
    let part = |rows: &[Row], page: f64| -> Value {
        json!({
            "kind": "table",
            "columns": t.columns.iter().zip(&widths).map(|(c, width)| json!({
                "label": c.label, "number": c.number, "width": width,
            })).collect::<Vec<_>>(),
            "rows": rows.iter().map(|r| row(r, &widths, page)).collect::<Vec<_>>(),
        })
    };
    let details = t.rows.iter().flat_map(|r| &r.details);
    let longest = details.map(|d| width(d)).fold(0.0, f64::max);
    if needed.max(longest / 3.0) > page / 2.0 - 10.0 || t.rows.len() < 4 {
        let mut out = part(&t.rows, page);
        out["title"] = json!(short(&t.title));
        return out;
    }
    let pieces = t.rows.chunks(2 * HALF).map(|rows| {
        let (left, right) = rows.split_at(rows.len().div_ceil(2));
        json!([part(left, page / 2.0 - 6.0), part(right, page / 2.0 - 6.0)])
    });
    json!({"kind": "halves", "title": short(&t.title), "pieces": pieces.collect::<Vec<_>>()})
}

fn monitor(m: &Monitor) -> Value {
    json!({"label": short(&m.label), "boxes": m.boxes, "filled": m.filled, "line": m.line.max(1), "note": short(&m.note)})
}

fn blocks(all: &[Block], page: f64) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    // Monitors stand side by side, and so do pictures.
    let mut add = |kind: &str, one: Value| match out.last_mut() {
        Some(last) if last["kind"] == kind && one["kind"].is_null() => {
            if let Value::Array(all) = &mut last["all"] {
                all.push(one);
            }
        }
        _ if one["kind"].is_null() => out.push(json!({"kind": kind, "all": [one]})),
        _ => out.push(one),
    };
    for block in all {
        match block {
            Block::Monitor(m) => add("monitors", monitor(m)),
            Block::Picture { portrait, caption } => {
                add(
                    "pictures",
                    json!({"portrait": portrait, "caption": short(caption)}),
                );
            }
            Block::Table(t) => add("table", table(t, page)),
            Block::Stats { stats } => {
                let (mut x, mut y) = (0, 0);
                let stats = stats.iter().map(|s| {
                    let (letters, label) = (s.value.chars().count(), s.label.chars().count());
                    let word = s.value.split_whitespace().map(|w| w.chars().count()).max();
                    let wide = letters > 16 || label > 24 || word > Some(LONGEST_WORD);
                    let columns = if wide { 2 } else { 1 };
                    if x + columns > STATS {
                        (x, y) = (0, y + 1);
                    }
                    x += columns;
                    json!({"label": s.label, "value": breakable(&s.value), "note": s.note,
                           "long": letters > 300, "x": x - columns, "y": y, "columns": columns})
                });
                add(
                    "stats",
                    json!({"kind": "stats", "columns": STATS, "stats": stats.collect::<Vec<_>>()}),
                );
            }
            Block::Text { title, text } => {
                add(
                    "text",
                    json!({"kind": "text", "title": title, "text": breakable(text)}),
                );
            }
            Block::Group {
                title,
                blocks: inside,
            } => add(
                "group",
                json!({"kind": "group", "title": short(title), "blocks": blocks(inside, page - 12.0)}),
            ),
        }
    }
    out
}

fn blocks_height(all: &[Block], page: f64) -> usize {
    let one = |block: &Block| match block {
        Block::Stats { stats } => {
            let room = page / STATS as f64;
            let one = |s: &Stat| 1 + lines(&s.value, room) + lines(&s.label, room);
            stats.iter().map(one).sum::<usize>() / STATS + 1
        }
        Block::Table(t) => {
            let widths = columns(t).0;
            let rows = t.rows.iter().map(|r| row_height(r, &widths, page).max(1));
            2 + rows.sum::<usize>()
        }
        Block::Text { text, .. } => 1 + lines(text, page),
        Block::Monitor(m) => 2 + m.boxes as usize / 10,
        Block::Picture { .. } => 15,
        Block::Group { blocks, .. } => 2 + blocks_height(blocks, page - 12.0),
    };
    all.iter().map(one).sum()
}

/// About how many lines the pages have in all.
pub fn height(document: &Document, page: f64) -> usize {
    let sections = document.sections.iter();
    sections.map(|s| 2 + blocks_height(&s.blocks, page)).sum()
}

/// `page`: how many points are between the margins.
pub fn arranged(document: &Document, page: f64) -> Value {
    let section = |s: &Section| json!({"id": s.id, "title": short(&s.title), "blocks": blocks(&s.blocks, page)});
    json!({
        "title": breakable(&document.title),
        "short": short(&document.title),
        "subtitle": document.subtitle,
        "sections": document.sections.iter().map(section).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_words_can_break_and_others_stay() {
        assert_eq!(breakable("short words only"), "short words only");
        let broken = breakable(&"x".repeat(60));
        assert!(broken.split('\u{200b}').all(|part| part.len() <= 30));
        assert_eq!(broken.replace('\u{200b}', ""), "x".repeat(60));
    }

    #[test]
    fn a_number_with_a_long_word_gets_more_room() {
        let stats = ["Metahumans", "Metamenschen", "of three words"].map(|value| Stat {
            value: value.to_string(),
            ..Default::default()
        });
        let stats = stats.to_vec();
        let made = blocks(&[Block::Stats { stats }], 500.0);
        let columns = [0, 1, 2].map(|i| made[0]["stats"][i]["columns"].as_i64().unwrap());
        assert_eq!(columns, [1, 2, 1]);
    }

    #[test]
    fn narrow_tables_are_set_in_halves() {
        let column = |number| personafix_core::sheets::Column {
            label: "Name".to_string(),
            number,
            ..Default::default()
        };
        let row = |text: &str| Row {
            cells: vec![text.to_string(), "3".to_string()],
            ..Default::default()
        };
        let made = |text: &str, rows: usize| Table {
            columns: vec![column(false), column(true)],
            rows: vec![row(text); rows],
            ..Default::default()
        };
        let halves = table(&made("Pistols", 45), 500.0);
        let sizes: Vec<_> = halves["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| [&p[0], &p[1]].map(|half| half["rows"].as_array().unwrap().len()))
            .collect();
        assert_eq!(sizes, [[20, 20], [3, 2]]);
        assert_eq!(
            table(&made(&"long ".repeat(30), 45), 500.0)["kind"],
            "table"
        );
    }
}
