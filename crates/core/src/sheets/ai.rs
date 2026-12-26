//! What A.I.s have instead of a body.

use super::common::section;
use super::words::t;
use super::{Block, Row, Section, Stat, Subject, Table, stat, wide};

pub(super) fn section_of(s: &Subject) -> Section {
    let ai = s.character.ai.iter();
    let blocks = ai.flat_map(|ai| {
        let mut stats: Vec<Stat> = ai
            .attributes
            .iter()
            .map(|a| Stat {
                id: a.name.to_lowercase().replace(' ', "_"),
                label: a.name.clone(),
                value: a.value.to_string(),
                note: String::new(),
            })
            .collect();
        let home = ai.homes.iter().find(|h| h.chosen);
        stats.extend(home.map(|h| stat("home", "Home node", &h.name)));
        let stats = (!stats.is_empty()).then_some(Block::Stats { stats });
        let rows = ai.programs.iter().map(|p| Row {
            cells: vec![
                p.name.clone(),
                match p.advanced {
                    true => t("Advanced"),
                    false => String::new(),
                },
            ],
            depth: 0,
            ..Default::default()
        });
        let columns = vec![wide("name", "Program"), wide("kind", "Kind")];
        let programs = Table::block("Programs", columns, rows.collect());
        stats.into_iter().chain(programs).collect::<Vec<_>>()
    });
    section("ai", "A.I.", blocks.collect::<Vec<_>>())
}
