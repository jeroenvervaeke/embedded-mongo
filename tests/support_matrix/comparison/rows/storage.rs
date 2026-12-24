use super::{Cell, Row, no, row, yes};
use crate::comparison::{mongodb, sqlite};
use crate::probes;
use embedded_mongodb::bson::doc;

pub const ROWS: &[Row] = &[
    row(
        "Storage",
        "Size-bounded tables or collections",
        yes("capped collections", probes::capped),
        Cell::Absent,
    ),
    row(
        "Storage",
        "Time series storage",
        yes("time series collections", probes::time_series),
        Cell::Absent,
    ),
    row(
        "Storage",
        "Integrity check",
        yes("`validate`", mongodb::validate),
        yes("`PRAGMA integrity_check`", sqlite::integrity_check),
    ),
    row(
        "Storage",
        "Tune cache and journal size",
        yes("`OpenOptions`", probes::open_options),
        yes("`PRAGMA`", sqlite::tuning),
    ),
    row(
        "Storage",
        "Online backup",
        no("`$backupCursor` is rejected", probes::backup),
        yes("`VACUUM INTO`", sqlite::vacuum_into),
    ),
    row(
        "Storage",
        "Encryption at rest",
        no("`encryptedFields` is rejected", probes::encryption),
        no(
            "`PRAGMA key` is accepted, data stays in plain text",
            sqlite::encryption,
        ),
    ),
    row(
        "Storage",
        r#"Reclaim free space"#,
        no(r#"`compact` is rejected"#, |d| {
            mongodb::accepts(d, doc! { "compact": "items", "force": true })
        }),
        yes(r#"`VACUUM`"#, |d| {
            sqlite::answers(
                d,
                r#"CREATE TABLE t AS SELECT zeroblob(100000) AS b; DROP TABLE t; VACUUM"#,
                r#"PRAGMA freelist_count"#,
                0_i64,
            )
        }),
    ),
    row(
        "Storage",
        r#"Data compression"#,
        yes(r#"`zstd` block compression"#, |d| {
            mongodb::accepts(
                d,
                doc! { "create": "z", "storageEngine": { "wiredTiger": { "configString": "block_compressor=zstd" } } },
            )
        }),
        Cell::Absent,
    ),
    row(
        "Storage",
        r#"Size statistics"#,
        yes(r#"`dbStats`"#, |d| {
            mongodb::accepts(d, doc! { "dbStats": 1 })
        }),
        yes(r#"`dbstat`"#, |d| {
            sqlite::answers(d, r#""#, r#"SELECT count(*) > 0 FROM dbstat"#, 1_i64)
        }),
    ),
    row(
        "Storage",
        r#"Flush to disk on demand"#,
        yes(r#"`fsync`"#, mongodb::fsync),
        yes(r#"`wal_checkpoint`"#, |d| {
            sqlite::answers(
                d,
                r#"PRAGMA journal_mode = WAL"#,
                r#"PRAGMA wal_checkpoint"#,
                0_i64,
            )
        }),
    ),
];
