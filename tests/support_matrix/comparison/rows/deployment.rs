use super::{Cell, Row, no, row, yes};
use crate::comparison::{mongodb, sqlite};
use crate::probes;
use embedded_mongodb::bson::doc;

pub const ROWS: &[Row] = &[
    row(
        "Deployment",
        "Runs in the application process, data in local files",
        yes("a directory", probes::survives_reopen),
        yes("a file", sqlite::survives_reopen),
    ),
    row(
        "Deployment",
        "In-memory database",
        Cell::Absent,
        yes("`:memory:`", sqlite::in_memory),
    ),
    row(
        "Deployment",
        "Open the same database twice",
        no(
            "a second `Client` on the same directory is rejected",
            probes::same_directory_twice,
        ),
        yes("a second connection", sqlite::same_file_twice),
    ),
    row(
        "Deployment",
        "Open two databases at once",
        no(
            "a `Client` on a second directory is rejected",
            probes::two_directories,
        ),
        yes("a second connection", sqlite::two_files),
    ),
    row(
        "Deployment",
        r#"Read-only open"#,
        Cell::Absent,
        yes(r#"`SQLITE_OPEN_READ_ONLY`"#, sqlite::read_only),
    ),
    row(
        "Deployment",
        r#"Query several databases in one statement"#,
        no("`$lookup` from another database is rejected", |d| {
            mongodb::accepts(
                d,
                doc! { "aggregate": "items", "cursor": {}, "pipeline": [{ "$lookup": { "from": { "db": "other", "coll": "items" }, "localField": "_id", "foreignField": "_id", "as": "o" } }] },
            )
        }),
        yes(r#"`ATTACH`"#, |d| {
            sqlite::answers(
                d,
                r#"ATTACH ':memory:' AS other; CREATE TABLE other.t (a)"#,
                r#"SELECT count(*) FROM other.t"#,
                0_i64,
            )
        }),
    ),
];
