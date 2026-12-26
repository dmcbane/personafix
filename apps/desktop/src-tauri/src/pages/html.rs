//! Sheets as one page for a browser, with everything it needs inside.

use base64::Engine as _;
use personafix_core::model::details::Portrait;
use personafix_core::sheets::{Block, Document, Table};

use super::Sheets;

const STYLE: &str = include_str!("sheet.css");

fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// An element; "" if there is nothing in it.
fn element(name: &str, text: &str) -> String {
    match text {
        "" => String::new(),
        text => format!("<{name}>{}</{name}>", escaped(text)),
    }
}

fn table(t: &Table) -> String {
    let class = |i: usize| {
        if t.columns[i].number {
            " class=\"number\""
        } else {
            ""
        }
    };
    let head = t.columns.iter().enumerate();
    let head = head.map(|(i, c)| format!("<th{}>{}</th>", class(i), escaped(&c.label)));
    let rows = t.rows.iter().map(|r| {
        let cells = r.cells.iter().enumerate().map(|(i, cell)| {
            let inside = match (i, r.depth) {
                (0, depth) if depth > 0 => format!(" style=\"padding-left: {depth}.2em\""),
                _ => String::new(),
            };
            format!("<td{}{inside}>{}</td>", class(i), escaped(cell))
        });
        let details = match r.details.is_empty() {
            true => String::new(),
            false => format!(
                "<tr class=\"details\"><td colspan=\"{}\">{}</td></tr>",
                t.columns.len(),
                escaped(&r.details.join("\n"))
            ),
        };
        // A body of its own, so that a printed page doesn't end between them.
        format!(
            "<tbody><tr>{}</tr>{details}</tbody>\n",
            cells.collect::<String>()
        )
    });
    format!(
        "{}<table><thead><tr>{}</tr></thead>\n{}</table>\n",
        element("h4", &t.title),
        head.collect::<String>(),
        rows.collect::<String>()
    )
}

fn block(b: &Block, portraits: &[Portrait]) -> String {
    match b {
        Block::Stats { stats } => {
            let stats = stats.iter().map(|s| {
                let (label, value) = (element("dt", &s.label), element("b", &s.value));
                format!(
                    "<div>{label}<dd>{value} {}</dd></div>",
                    element("small", &s.note)
                )
            });
            format!("<dl>{}</dl>\n", stats.collect::<String>())
        }
        Block::Table(t) => table(t),
        Block::Text { title, text } => {
            format!("{}{}\n", element("h4", title), element("p", text))
        }
        Block::Monitor(m) => {
            let boxes = (1..=m.boxes).map(|n| {
                let filled = if n <= m.filled {
                    " class=\"filled\""
                } else {
                    ""
                };
                let gap = if n % m.line.max(1) == 0 { " " } else { "" };
                format!("<i{filled}></i>{gap}")
            });
            format!(
                "<div class=\"monitor\">{} {}<br>{}</div>\n",
                element("b", &m.label),
                element("small", &m.note),
                boxes.collect::<String>()
            )
        }
        Block::Picture { portrait, caption } => match portraits.get(*portrait) {
            Some(p) => format!(
                "<figure><img alt=\"\" src=\"data:{};base64,{}\">{}</figure>\n",
                p.media.name(),
                base64::engine::general_purpose::STANDARD.encode(&p.data),
                element("figcaption", caption)
            ),
            None => String::new(),
        },
        Block::Group { title, blocks } => {
            let inside = blocks.iter().map(|b| block(b, portraits));
            format!(
                "<div class=\"group\">{}{}</div>\n",
                element("h3", title),
                inside.collect::<String>()
            )
        }
    }
}

fn article((document, portraits): &(Document, &[Portrait])) -> String {
    let sections = document.sections.iter().map(|s| {
        let blocks = s.blocks.iter().map(|b| block(b, portraits));
        let title = if s.id == "portrait" { "" } else { &s.title };
        format!(
            "<section class=\"{}\">{}\n{}</section>\n",
            escaped(&s.id),
            element("h2", title),
            blocks.collect::<String>()
        )
    });
    format!(
        "<article><header>{}{}</header>\n{}</article>\n",
        element("h1", &document.title),
        element("p", &document.subtitle),
        sections.collect::<String>()
    )
}

pub fn render(sheets: &Sheets, language: &str) -> String {
    let title = sheets.first().map_or("", |(d, _)| &d.title);
    // Nothing in it may run or be fetched, whatever a name or note says.
    let policy = "default-src 'none'; img-src data:; style-src 'unsafe-inline'";
    format!(
        "<!DOCTYPE html>\n<html lang=\"{language}\"><head><meta charset=\"utf-8\">\n\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{policy}\">\n\
         <meta name=\"viewport\" content=\"width=device-width\">\n{}<style>\n{STYLE}</style>\
         </head><body>\n{}</body></html>\n",
        element("title", title),
        sheets.iter().map(article).collect::<String>()
    )
}
