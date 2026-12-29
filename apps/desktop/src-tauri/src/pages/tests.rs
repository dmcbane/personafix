use super::*;
use crate::commands::sheets::tests::{game, saves};
use personafix_core::model::details::Media;
use personafix_core::sheets::{self, Block, Column, Monitor, Options, Row, Section, Stat, Table};
use typst::layout::{Abs, Point, Size, Transform};
use typst::text::{Coverage, FontInfo};

const PNG: &[u8] = include_bytes!("blank.png");

fn picture(data: &[u8]) -> Portrait {
    Portrait {
        id: String::new(),
        contact_id: String::new(),
        media: Media::Png,
        data: data.to_vec(),
    }
}

fn with(blocks: Vec<Block>) -> Document {
    Document {
        title: "Testa".to_string(),
        subtitle: "Nobody".to_string(),
        sections: vec![Section {
            id: "gear".to_string(),
            title: "Things".to_string(),
            blocks,
        }],
    }
}

fn table(rows: Vec<Row>) -> Block {
    let column = |number| Column {
        label: "Name".to_string(),
        number,
        ..Default::default()
    };
    Block::Table(Table {
        columns: vec![column(false), column(true)],
        rows,
        ..Default::default()
    })
}

fn row(name: &str, details: &[&str]) -> Row {
    Row {
        cells: vec![name.to_string(), "7".to_string()],
        details: details.iter().map(|d| d.to_string()).collect(),
        depth: 0,
    }
}

/// Texts that aren't wholly on their page.
fn outside(pages: &Pages) -> Vec<String> {
    fn walk(frame: &Frame, at: Transform, size: Size, out: &mut Vec<String>) {
        for (pos, item) in frame.items() {
            let here = at.pre_concat(Transform::translate(pos.x, pos.y));
            match item {
                FrameItem::Group(group) => {
                    walk(&group.frame, here.pre_concat(group.transform), size, out);
                }
                FrameItem::Text(text) => {
                    let ends = [Point::zero(), Point::with_x(text.width())];
                    let fits = ends.map(|p| p.transform(here)).iter().all(|p| {
                        let zero = Abs::zero();
                        p.x >= zero && p.y >= zero && p.x <= size.x && p.y <= size.y
                    });
                    if !fits {
                        out.push(text.text.to_string());
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = vec![];
    for page in pages.document.pages() {
        walk(
            &page.frame,
            Transform::identity(),
            page.frame.size(),
            &mut out,
        );
    }
    out
}

/// What is written on a page, and whether a letter had no font.
fn written(frame: &Frame, out: &mut String, unknown: &mut bool) {
    for (_, item) in frame.items() {
        match item {
            FrameItem::Group(group) => written(&group.frame, out, unknown),
            FrameItem::Text(text) => {
                out.push_str(&text.text);
                *unknown |= text.glyphs.iter().any(|g| g.id == 0);
            }
            _ => {}
        }
    }
}

fn read(pages: &Pages) -> (Vec<String>, bool) {
    let mut unknown = false;
    let all = pages.document.pages().iter().map(|page| {
        let mut out = String::new();
        written(&page.frame, &mut out, &mut unknown);
        out.replace('\u{200b}', "")
    });
    (all.collect(), unknown)
}

#[test]
fn no_page_ends_inside_a_row() {
    for paper in [Paper::A4, Paper::Letter] {
        let long = "word ".repeat(120);
        let rows = (0..150).map(|i| row(&format!("[{i}]"), &[&long, &format!("({i})")]));
        let made = lay_out(&[(with(vec![table(rows.collect())]), &[])], paper, "en").unwrap();
        let (pages, _) = read(&made);
        assert!(pages.len() > 5);
        for i in 0..150 {
            let page = pages
                .iter()
                .find(|p| p.contains(&format!("[{i}]")))
                .unwrap();
            assert!(page.contains(&format!("({i})")), "{i}");
        }
        assert!(
            pages.iter().all(|p| p.contains("Name")),
            "the head is on each page"
        );
    }
}

#[test]
fn a_text_longer_than_a_page_goes_on_and_nothing_is_lost() {
    let long = (0..6000)
        .map(|i| format!("w{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    let blocks = vec![table(vec![row("Book", &[&long]), row("After", &[])])];
    let (pages, _) = read(&lay_out(&[(with(blocks), &[])], Paper::A4, "en").unwrap());
    assert!(pages.len() > 2);
    let all = pages.concat();
    assert!(all.contains("w0") && all.contains("w5999") && all.contains("After"));
}

#[test]
fn nothing_is_too_high_or_wide_for_the_page() {
    let many = "line\n".repeat(150);
    let wide = "WWWW ".repeat(400);
    let name = "Name ".repeat(3000);
    let stat = |value: &str| Stat {
        label: "Eyes".to_string(),
        value: value.to_string(),
        ..Default::default()
    };
    let monitor = Monitor {
        label: name.clone(),
        boxes: 100,
        line: 3,
        note: name.clone(),
        ..Default::default()
    };
    let titled = |title: &str| match table(vec![row("a", &[]), row(&wide, &[])]) {
        Block::Table(t) => Block::Table(Table {
            title: title.to_string(),
            ..t
        }),
        other => other,
    };
    let blocks = vec![
        table(vec![row("Notes", &[&many])]),
        table(vec![
            row(&many, &[]),
            row("a", &[]),
            row("b", &[&wide]),
            row("c", &[]),
        ]),
        titled(&name),
        Block::Stats {
            stats: vec![stat("blue"), stat(&many), stat(&name)],
        },
        Block::Monitor(monitor),
        Block::Group {
            title: name.clone(),
            blocks: vec![table(vec![row("In it", &[&many, &wide])])],
        },
    ];
    let mut document = with(blocks);
    document.title = name.clone();
    document.sections[0].title = name.clone();
    for paper in [Paper::A4, Paper::Letter] {
        let made = lay_out(&[(document.clone(), &[])], paper, "en").unwrap();
        assert_eq!(outside(&made), Vec::<String>::new());
    }
}

#[test]
fn a_wide_number_fits_after_any_others() {
    for before in 0..=12 {
        let stat = |label: String| Stat {
            label,
            ..Default::default()
        };
        let mut stats: Vec<Stat> = (0..before).map(|i| stat(format!("n{i}"))).collect();
        stats.push(stat("w".repeat(30)));
        stats.push(stat("last".to_string()));
        let made = lay_out(
            &[(with(vec![Block::Stats { stats }]), &[])],
            Paper::A4,
            "en",
        );
        let (pages, _) = read(&made.unwrap_or_else(|e| panic!("{before}: {e}")));
        assert!(pages[0].contains("last"));
    }
}

#[test]
fn text_is_never_read_as_markup() {
    let nasty = "#read(\"/etc/passwd\") $x$ *b* <script>alert(1)</script> \"&amp;";
    let document = with(vec![table(vec![row(nasty, &[nasty])])]);
    let sheets = [(document, [].as_slice())];
    let (pages, _) = read(&lay_out(&sheets, Paper::A4, "en").unwrap());
    let squeezed = |text: &str| text.replace(char::is_whitespace, "");
    assert!(
        squeezed(&pages.concat()).contains(&squeezed(nasty)),
        "{pages:?}"
    );
    let page = html::render(&sheets, "en");
    assert!(!page.contains("<script") && page.contains("&lt;script&gt;"));
}

#[test]
fn names_in_other_scripts_and_long_words_have_room() {
    let word = "x".repeat(400);
    let names = ["Дмитрий Žižka", "山田太郎", "محمد علي", "Ωmega", &word];
    let rows = names.iter().map(|n| row(n, &[])).collect();
    let made = lay_out(&[(with(vec![table(rows)]), &[])], Paper::A4, "en").unwrap();
    let (pages, unknown) = read(&made);
    if let Ok(folder) = std::env::var("SHEETS_TO") {
        std::fs::write(format!("{folder}/names.pdf"), made.pdf().unwrap()).unwrap();
    }
    assert!(pages.concat().contains("Дмитрий"));
    // A computer without such fonts says so.
    assert_eq!(unknown, !made.problems.is_empty(), "{:?}", made.problems);
    let odd = lay_out(
        &[(with(vec![table(vec![row("\u{10FFFD}", &[])])]), &[])],
        Paper::A4,
        "en",
    );
    let odd = odd.unwrap().problems;
    let fonts = Fonts::of("\u{10FFFD}");
    let who = fonts.who_has('\u{10FFFD}');
    assert!(odd.iter().any(|p| p.contains("No font")), "{odd:?} {who:?}");
}

/// macOS has one that shows a box for each letter there can be.
#[test]
fn a_font_that_claims_everything_is_left_out() {
    let mut info = FontInfo::new(include_bytes!("../../fonts/NotoSans-Regular.ttf"), 0).unwrap();
    assert!(!fonts::only_boxes("NotoSans-Regular", &info));
    for name in ["LastResort", ".LastResort", "LastResortHE-Regular"] {
        assert!(fonts::only_boxes(name, &info), "{name}");
    }
    info.coverage = Coverage::from_vec((0..=0x10ffff).collect());
    assert!(fonts::only_boxes("Another", &info));
}

#[test]
fn a_letter_whose_font_is_of_no_use_is_told_too() {
    let useless = |_: &str| Arc::new(Fonts::with_a_useless_one('山'));
    let document = with(vec![table(vec![row("山 a\u{200b}b", &[])])]);
    let made = lay_out_with(&[(document, &[])], Paper::A4, "en", useless).unwrap();
    assert!(read(&made).1);
    assert_eq!(made.problems.len(), 1, "{:?}", made.problems);
    assert!(made.problems[0].ends_with(": 山"), "{:?}", made.problems);
}

const JAPANESE: &str = "技能と能力の一覧";

#[test]
fn a_language_without_a_font_says_so_instead_of_making_a_page_of_boxes() {
    let own = |_: &str| Arc::new(Fonts::own());
    let made = |text: &str, language| {
        let document = with(vec![table(vec![row(text, &[])])]);
        lay_out_with(&[(document, &[])], Paper::A4, language, own)
    };
    let error = made(JAPANESE, "ja").err().unwrap();
    assert!(error.message.contains("Noto Sans CJK JP"), "{error}");
    // Notes in another script don't cost the sheet, and neither does German.
    assert!(made(JAPANESE, "en").unwrap().problems[0].contains("No font"));
    assert!(
        made("Fähigkeiten: Größe", "de")
            .unwrap()
            .problems
            .is_empty()
    );
}

#[test]
#[ignore = "needs a Japanese font"]
fn japanese_has_all_its_letters() {
    let blocks = vec![table(vec![row(JAPANESE, &["装備 ナイフ"])])];
    let made = lay_out(&[(with(blocks), &[])], Paper::A4, "ja").unwrap();
    let (pages, unknown) = read(&made);
    assert!(!unknown && pages[0].contains(JAPANESE), "{pages:?}");
    assert!(made.problems.is_empty() && made.pdf().unwrap().starts_with(b"%PDF"));
}

#[test]
fn a_broken_picture_does_not_cost_the_sheet() {
    let document = || {
        with(vec![Block::Picture {
            portrait: 0,
            caption: "Me".to_string(),
        }])
    };
    let fine = [picture(PNG)];
    let broken = [picture(&PNG[..30])];
    let sheets = [(document(), fine.as_slice()), (document(), fine.as_slice())];
    assert!(
        lay_out(&sheets, Paper::A4, "en")
            .unwrap()
            .problems
            .is_empty()
    );
    let made = lay_out(&[(document(), &broken)], Paper::A4, "en").unwrap();
    assert!(made.problems[0].contains("picture"));
    assert!(made.pdf().unwrap().starts_with(b"%PDF"));
    assert!(html::render(&sheets, "en").contains("data:image/png;base64,"));
}

#[test]
fn a_file_for_browsers_can_fetch_nothing() {
    let monitor = Monitor {
        label: "Stun".to_string(),
        boxes: 4,
        filled: 1,
        line: 3,
        note: String::new(),
    };
    let page = html::render(&[(with(vec![Block::Monitor(monitor)]), &[])], "en");
    assert!(page.contains("default-src 'none'"));
    assert_eq!(page.matches("<i").count(), 4);
    assert_eq!(page.matches("class=\"filled\"").count(), 1);
}

/// Every tenth character, and all that $SHEETS names. With SHEETS=all: all of them.
#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn real_sheets_stay_on_their_pages() {
    let game = game().await;
    let named = std::env::var("SHEETS").unwrap_or_default();
    let (mut sheets, mut most) = (0, 0);
    for edition in ["SR4", "SR5"] {
        for (i, (name, loaded)) in saves(edition, &game).await.into_iter().enumerate() {
            if i % 10 != 0 && named != "all" && !named.split(',').any(|n| n == name) {
                continue;
            }
            for paper in [Paper::A4, Paper::Letter] {
                let made = sheets::document(&loaded.subject(), &Options::default());
                let pages = lay_out(&[(made, &loaded.extras.portraits)], paper, "en").unwrap();
                assert!(pages.problems.is_empty(), "{name}: {:?}", pages.problems);
                assert_eq!(outside(&pages), Vec::<String>::new(), "{name} on {paper:?}");
                most = most.max(pages.count());
                sheets += 1;
            }
            comemo::evict(0);
        }
    }
    println!("{sheets} sheets, of {most} pages at most");
    assert!(sheets >= 80 && most > 5);
}
