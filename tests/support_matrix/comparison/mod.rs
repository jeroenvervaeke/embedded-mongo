//! The features of embedded-mongodb next to those of SQLite, rendered as
//! `docs/SQLITE_COMPARISON.md`.

mod mongodb;
mod report;
mod rows;
mod sqlite;

use crate::{
    probes::{Engine, Probe, Status},
    runner::Outcome,
};
use anyhow::Result;

pub struct Row {
    area: &'static str,
    feature: &'static str,
    mongodb: Cell,
    sqlite: Cell,
}

enum Cell {
    /// `how` names what provides the feature, or what was tried if it is not there.
    Probed {
        how: &'static str,
        expected: Status,
        check: fn(&std::path::Path) -> Result<()>,
    },
    /// The engine has no command or syntax that a probe could try.
    Absent,
}

/// One probe per probed cell, in table order.
pub fn probes() -> impl Iterator<Item = Probe> {
    rows::AREAS.iter().copied().flatten().flat_map(|row| {
        [
            (Engine::MongoDb, &row.mongodb),
            (Engine::Sqlite, &row.sqlite),
        ]
        .into_iter()
        .filter_map(|(engine, cell)| match *cell {
            Cell::Probed {
                expected, check, ..
            } => Some(Probe {
                engine,
                area: row.area,
                feature: row.feature,
                expected,
                check,
            }),
            Cell::Absent => None,
        })
    })
}

/// `outcomes` are those of [`probes`], in the same order.
pub fn render(outcomes: &[Outcome]) -> Result<String> {
    report::render(rows::AREAS.iter().copied().flatten(), outcomes)
}
