//! What A.I.s have instead of a body.

use super::{Block, Row, Section, Stat, Subject, Table};

pub(super) fn section_of(s: &Subject) -> Section {
    let ai = s.character.ai.iter();
    let blocks = ai.flat_map(|ai| {
        let mut stats: Vec<Stat> = ai
            .attributes
            .iter()
            .map(|a| Stat {
                id: a.name.to_lowercase().replace(' ', "_"),
                label: s.t(&a.name),
                value: a.value.to_string(),
                note: String::new(),
            })
            .collect();
        let home = ai.homes.iter().find(|h| h.chosen);
        stats.extend(
            home.map(|h| s.stat("home", "Home node", s.name(&["", "gear/gears"], &h.name))),
        );
        let stats = (!stats.is_empty()).then_some(Block::Stats { stats });
        let rows = ai.programs.iter().map(|p| Row {
            cells: vec![
                s.name(&["programs/programs", "gear/gears"], &p.name),
                match p.advanced {
                    true => s.t("Advanced"),
                    false => String::new(),
                },
            ],
            depth: 0,
            ..Default::default()
        });
        let columns = vec![s.wide("name", "Program"), s.wide("kind", "Kind")];
        let programs = Table::block(&s.t("Programs"), columns, rows.collect());
        stats.into_iter().chain(programs).collect::<Vec<_>>()
    });
    s.section("ai", "A.I.", blocks.collect::<Vec<_>>())
}
