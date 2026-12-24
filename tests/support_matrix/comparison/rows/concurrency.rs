use super::{Cell, Row, no, row, yes};
use crate::comparison::{mongodb, sqlite};
use embedded_mongodb::bson::doc;

pub const ROWS: &[Row] = &[
    row(
        "Concurrency",
        r#"Reads while a write is in progress"#,
        yes(r#"WiredTiger"#, mongodb::read_during_writes),
        yes(r#"WAL mode"#, sqlite::read_during_write),
    ),
    row(
        "Concurrency",
        r#"Two write transactions open at once"#,
        Cell::Absent,
        no(r#"the second gets `SQLITE_BUSY`"#, sqlite::two_writers),
    ),
    row(
        "Concurrency",
        r#"Consistent snapshot across several queries"#,
        no(
            r#"a transaction with read concern `snapshot` is rejected"#,
            |d| {
                mongodb::accepts(
                    d,
                    doc! { "find": "items", "readConcern": { "level": "snapshot" }, "lsid": { "id": embedded_mongodb::bson::Uuid::new() }, "txnNumber": 1_i64, "startTransaction": true, "autocommit": false },
                )
            },
        ),
        yes(r#"read transaction in WAL mode"#, sqlite::snapshot),
    ),
    row(
        "Concurrency",
        r#"Time limit on a query"#,
        yes(r#"`maxTimeMS`"#, mongodb::time_limit),
        yes(r#"progress handler"#, sqlite::interrupt),
    ),
];
