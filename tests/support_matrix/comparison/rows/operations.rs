use super::{Cell, Row, no, row, yes};
use crate::comparison::{mongodb, sqlite};
use embedded_mongodb::bson::doc;

pub const ROWS: &[Row] = &[
    row(
        "Observability",
        r#"Engine logs"#,
        yes(r#"`tracing` events"#, mongodb::logs),
        yes(r#"`sqlite3_log` callback"#, sqlite::logs),
    ),
    row(
        "Observability",
        r#"Trace every statement"#,
        no(r#"`profile` is rejected"#, |d| {
            mongodb::accepts(d, doc! { "profile": 2 })
        }),
        yes(r#"trace hooks"#, sqlite::trace),
    ),
    row(
        "Observability",
        r#"Runtime metrics"#,
        yes(r#"`serverStatus`"#, |d| {
            mongodb::accepts(d, doc! { "serverStatus": 1 })
        }),
        yes(r#"`sqlite3_db_status`"#, sqlite::status),
    ),
    row(
        "Observability",
        r#"List running operations"#,
        yes(r#"`currentOp`"#, mongodb::current_op),
        Cell::Absent,
    ),
];
