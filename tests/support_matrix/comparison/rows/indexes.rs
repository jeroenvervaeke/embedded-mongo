use super::{Cell, Row, no, row, yes};
use crate::comparison::{mongodb, sqlite};
use crate::probes;
use embedded_mongodb::bson::doc;

pub const ROWS: &[Row] = &[
    row(
        "Indexes",
        "Secondary and compound indexes",
        yes("indexes", probes::index_used),
        yes("`CREATE INDEX`", sqlite::index_used),
    ),
    row(
        "Indexes",
        "Index on a nested field",
        yes("dotted field path", mongodb::nested_index),
        yes(
            "expression index on `json_extract`",
            sqlite::expression_index,
        ),
    ),
    row(
        "Indexes",
        "Index on every element of an array",
        yes("multikey indexes", probes::index_used),
        Cell::Absent,
    ),
    row(
        "Indexes",
        "Unique indexes",
        yes("`unique`", probes::unique_index),
        yes("`UNIQUE`", sqlite::unique_index),
    ),
    row(
        "Indexes",
        "Partial indexes",
        yes("`partialFilterExpression`", probes::partial_index),
        yes("`WHERE` on the index", sqlite::partial_index),
    ),
    row(
        "Indexes",
        "Full-text search",
        yes("text indexes", probes::text_index),
        yes("FTS5", sqlite::full_text),
    ),
    row(
        "Indexes",
        "Index on fields that are not known in advance",
        yes("wildcard index", mongodb::wildcard_index),
        Cell::Absent,
    ),
    row(
        "Indexes",
        "Vector search",
        no("`$vectorSearch` is rejected", mongodb::vector_search),
        Cell::Absent,
    ),
    row(
        "Indexes",
        "Automatic expiry",
        no(
            "a TTL index is accepted, nothing expires",
            probes::ttl_expires,
        ),
        Cell::Absent,
    ),
    row(
        "Indexes",
        r#"Covering index"#,
        yes(r#"index-only plans"#, mongodb::covered),
        yes(
            r#"the query plan reports a covering index"#,
            sqlite::covering_index,
        ),
    ),
    row(
        "Indexes",
        r#"Index used for sorting"#,
        yes(r#"indexed sort"#, mongodb::indexed_sort),
        yes(r#"indexed `ORDER BY`"#, sqlite::indexed_sort),
    ),
    row(
        "Indexes",
        r#"Case-insensitive index"#,
        yes(r#"index `collation`"#, |d| {
            mongodb::accepts(
                d,
                doc! { "createIndexes": "items", "indexes": [{ "key": { "name": 1 }, "name": "ci", "collation": { "locale": "en", "strength": 2 } }] },
            )
        }),
        yes(r#"`COLLATE NOCASE`, ASCII only"#, |d| {
            sqlite::answers(
                d,
                r#"CREATE INDEX ci ON items (name COLLATE NOCASE)"#,
                r#"SELECT count(*) FROM items INDEXED BY ci WHERE name = 'ADA' COLLATE NOCASE"#,
                1_i64,
            )
        }),
    ),
    row(
        "Indexes",
        r#"Hashed index"#,
        yes(r#"`hashed`"#, |d| {
            mongodb::accepts(
                d,
                doc! { "createIndexes": "items", "indexes": [{ "key": { "name": "hashed" }, "name": "h" }] },
            )
        }),
        Cell::Absent,
    ),
    row(
        "Indexes",
        r#"List and drop indexes"#,
        yes(r#"`listIndexes`, `dropIndexes`"#, mongodb::drop_index),
        yes(r#"`PRAGMA index_list`, `DROP INDEX`"#, |d| {
            sqlite::answers(
                d,
                r#"CREATE INDEX q ON items (qty); DROP INDEX q"#,
                r#"SELECT count(*) FROM pragma_index_list('items')"#,
                0_i64,
            )
        }),
    ),
    row(
        "Indexes",
        r#"Hide an index from the planner"#,
        no(r#"`collMod` is rejected"#, mongodb::hidden_index),
        Cell::Absent,
    ),
    row(
        "Indexes",
        r#"Planner statistics"#,
        Cell::Absent,
        yes(r#"`ANALYZE`"#, |d| {
            sqlite::answers(
                d,
                r#"CREATE INDEX q ON items (qty); ANALYZE"#,
                r#"SELECT count(*) > 0 FROM sqlite_stat1"#,
                1_i64,
            )
        }),
    ),
];
