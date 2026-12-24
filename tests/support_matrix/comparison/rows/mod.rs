//! The rows of the comparison, one module per area, in the order of the report.

mod aggregation;
mod concurrency;
mod data;
mod deployment;
mod geospatial;
mod indexes;
mod operations;
mod programming;
mod queries;
mod search;
mod server;
mod storage;
mod writes;

use super::{Cell, Row};
use crate::probes::Status;
use anyhow::Result;
use std::path::Path;

pub const AREAS: &[&[Row]] = &[
    deployment::ROWS,
    data::ROWS,
    queries::ROWS,
    aggregation::ROWS,
    search::ROWS,
    writes::ROWS,
    indexes::ROWS,
    geospatial::ROWS,
    concurrency::ROWS,
    storage::ROWS,
    operations::ROWS,
    programming::ROWS,
    server::ROWS,
];

type Check = fn(&Path) -> Result<()>;

const fn yes(how: &'static str, check: Check) -> Cell {
    Cell::Probed {
        how,
        expected: Status::Supported,
        check,
    }
}

const fn no(how: &'static str, check: Check) -> Cell {
    Cell::Probed {
        how,
        expected: Status::Unsupported,
        check,
    }
}

const fn row(area: &'static str, feature: &'static str, mongodb: Cell, sqlite: Cell) -> Row {
    Row {
        area,
        feature,
        mongodb,
        sqlite,
    }
}
