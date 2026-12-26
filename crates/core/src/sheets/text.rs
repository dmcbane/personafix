//! Sheets as plain text, with columns under each other.

use super::{Block, Document, Stat, Table};

/// Cells wider than this are cut off from the others by a line of their own.
const WIDEST: usize = 40;

fn width(text: &str) -> usize {
    text.chars().count()
}

fn padded(text: &str, to: usize, right: bool) -> String {
    let space = " ".repeat(to.saturating_sub(width(text)));
    if right {
        format!("{space}{text}")
    } else {
        format!("{text}{space}")
    }
}

/// Text of several lines, each with `indent` before it.
fn lines(text: &str, indent: usize, out: &mut String) {
    for line in text.lines() {
        out.push_str(&" ".repeat(indent));
        out.push_str(line.trim_end());
        out.push('\n');
    }
}

fn stats(all: &[Stat], indent: usize, out: &mut String) {
    let widest = all.iter().map(|s| width(&s.label)).max().unwrap_or(0);
    for s in all {
        let note = if s.note.is_empty() {
            String::new()
        } else {
            format!(" ({})", s.note)
        };
        let line = format!("{}  {}{note}", padded(&s.label, widest, false), s.value);
        lines(&line, indent, out);
    }
}

fn table(table: &Table, indent: usize, out: &mut String) {
    let widths: Vec<usize> = table
        .columns
        .iter()
        .enumerate()
        .map(|(i, column)| {
            let cells = table.rows.iter().map(|r| {
                let inside = if i == 0 { 2 * r.depth } else { 0 };
                width(&r.cells[i]) + inside
            });
            let widest = cells.filter(|w| *w <= WIDEST).max().unwrap_or(0);
            widest.max(width(&column.label).min(WIDEST))
        })
        .collect();
    let line = |cells: Vec<String>, out: &mut String| {
        let cells = cells.iter().zip(&table.columns).zip(&widths);
        let cells = cells.map(|((cell, column), to)| {
            let cell = cell.replace('\n', " ");
            padded(&cell, *to, column.number)
        });
        lines(&cells.collect::<Vec<_>>().join("  "), indent, out);
    };
    lines(&table.title, indent, out);
    line(table.columns.iter().map(|c| c.label.clone()).collect(), out);
    let rule = widths.iter().map(|w| "-".repeat(*w));
    lines(&rule.collect::<Vec<_>>().join("  "), indent, out);
    for row in &table.rows {
        let mut cells = row.cells.clone();
        cells[0] = format!("{}{}", "  ".repeat(row.depth), cells[0]);
        line(cells, out);
        for detail in &row.details {
            lines(detail, indent + 4 + 2 * row.depth, out);
        }
    }
}

fn blocks(all: &[Block], indent: usize, out: &mut String) {
    for block in all {
        let before = out.len();
        match block {
            Block::Stats { stats: all } => stats(all, indent, out),
            Block::Table(one) => table(one, indent, out),
            Block::Text { title, text } => {
                lines(title, indent, out);
                lines(text, indent + if title.is_empty() { 0 } else { 2 }, out);
            }
            Block::Monitor(m) => {
                let boxes = (1..=m.boxes).map(|n| {
                    let mark = if n <= m.filled { "[x]" } else { "[ ]" };
                    let end = n % m.line.max(1) == 0 && n < m.boxes;
                    if end {
                        format!("{mark} ")
                    } else {
                        mark.to_string()
                    }
                });
                lines(
                    &format!("{}: {}", m.label, boxes.collect::<String>()),
                    indent,
                    out,
                );
            }
            Block::Picture { .. } => {}
            Block::Group { title, blocks: all } => {
                lines(title, indent, out);
                blocks(all, indent + 2, out);
            }
        }
        // Monitors stand together.
        if out.len() > before && !matches!(block, Block::Monitor(_)) {
            out.push('\n');
        }
    }
}

pub fn render(documents: &[Document]) -> String {
    let mut out = String::new();
    for document in documents {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        let line = "=".repeat(width(&document.title).max(width(&document.subtitle)));
        lines(&document.title, 0, &mut out);
        lines(&document.subtitle, 0, &mut out);
        out.push_str(&format!("{line}\n\n"));
        for section in &document.sections {
            lines(&section.title.to_uppercase(), 0, &mut out);
            blocks(&section.blocks, 0, &mut out);
            if !out.ends_with("\n\n") {
                out.push('\n');
            }
        }
    }
    out.trim_end().to_string() + "\n"
}
