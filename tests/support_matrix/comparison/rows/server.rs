use super::{Cell, Row, no, row, yes};
use crate::comparison::sqlite;
use crate::probes;

pub const ROWS: &[Row] = &[
    row(
        "Server features",
        "Users and authentication",
        no("`createUser` is rejected", probes::authentication),
        Cell::Absent,
    ),
    row(
        "Server features",
        "Replication",
        no("`replSetGetStatus` is rejected", probes::replication),
        Cell::Absent,
    ),
    row(
        "Server features",
        "Sharding",
        no("`enableSharding` is rejected", probes::sharding),
        Cell::Absent,
    ),
    row(
        "Server features",
        r#"Restrict what a statement may do"#,
        Cell::Absent,
        yes(r#"authorizer callback"#, sqlite::authorizer),
    ),
];
