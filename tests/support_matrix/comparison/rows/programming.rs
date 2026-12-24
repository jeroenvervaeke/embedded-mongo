use super::{Cell, Row, no, row, yes};
use crate::comparison::{mongodb, sqlite};
use crate::probes;

pub const ROWS: &[Row] = &[
    row(
        "Programming",
        "Writes from several threads",
        yes("a shared `Client`", probes::threads),
        yes(
            "a connection per thread, one writer at a time",
            sqlite::threads,
        ),
    ),
    row(
        "Programming",
        "Async API",
        yes("`Client`", probes::async_api),
        Cell::Absent,
    ),
    row(
        "Programming",
        r#"Commit and rollback hooks"#,
        Cell::Absent,
        yes(r#"commit hooks"#, sqlite::commit_hook),
    ),
    row(
        "Programming",
        r#"Custom aggregate functions"#,
        no(
            r#"`$accumulator` (JavaScript) is rejected"#,
            probes::aggregation_js,
        ),
        yes(r#"aggregates registered from Rust"#, sqlite::user_aggregate),
    ),
    row(
        "Programming",
        r#"Custom collations"#,
        Cell::Absent,
        yes(
            r#"collations registered from Rust"#,
            sqlite::custom_collation,
        ),
    ),
    row(
        "Programming",
        r#"Typed records"#,
        yes(r#"Serde collections"#, mongodb::typed_records),
        Cell::Absent,
    ),
];
