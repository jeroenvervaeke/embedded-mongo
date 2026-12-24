use super::{Cell, Row, no, row, yes};
use crate::comparison::{mongodb, sqlite};
use crate::probes;
use embedded_mongodb::bson::doc;

pub const ROWS: &[Row] = &[
    row(
        "Data model",
        "Generated IDs",
        yes("`ObjectId`", probes::generated_id),
        yes("`INTEGER PRIMARY KEY`", sqlite::generated_id),
    ),
    row(
        "Data model",
        "Binary data",
        yes("BSON binary", probes::bson_types),
        yes("`BLOB`", sqlite::blob),
    ),
    row(
        "Data model",
        "Write without declaring a schema",
        yes("collections", probes::generated_id),
        no(
            "`INSERT` into an undeclared table",
            sqlite::undeclared_table,
        ),
    ),
    row(
        "Data model",
        "Nested objects and arrays",
        yes("BSON documents", probes::query_operators),
        yes("JSON functions", sqlite::json),
    ),
    row(
        "Data model",
        "Date and decimal column types",
        yes("BSON types", probes::bson_types),
        no(
            "`STRICT` tables reject `DATETIME` and `DECIMAL`",
            sqlite::date_and_decimal,
        ),
    ),
    row(
        "Data model",
        "Schema validation",
        yes("`$jsonSchema`", probes::validation),
        yes("`CHECK` constraints", sqlite::check_constraint),
    ),
    row(
        "Data model",
        "Computed fields",
        yes("`$addFields`", mongodb::computed_field),
        yes("generated columns", sqlite::generated_column),
    ),
    row(
        "Data model",
        "Rename and drop tables or collections",
        yes("collection commands", probes::collection_administration),
        yes("`ALTER TABLE`, `DROP TABLE`", sqlite::rename_and_drop),
    ),
    row(
        "Data model",
        "Foreign keys",
        Cell::Absent,
        yes("`REFERENCES`", sqlite::foreign_keys),
    ),
    row(
        "Data model",
        r#"Values larger than 16 MB"#,
        no(r#"documents are limited to 16 MB"#, mongodb::large_value),
        yes(r#"limit of 1 GB by default"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"SELECT length(zeroblob(20000000))"#,
                20000000_i64,
            )
        }),
    ),
    row(
        "Data model",
        r#"64-bit integers"#,
        yes(r#"`long`"#, |d| {
            mongodb::yields(
                d,
                vec![
                    doc! { "$match": { "_id": 1 } },
                    doc! { "$project": { "_id": 0, "v": { "$add": [9007199254740993_i64, 0] } } },
                ],
                doc! { "v": 9007199254740993_i64 },
            )
        }),
        yes(r#"`INTEGER`"#, |d| {
            sqlite::answers(d, r#""#, r#"SELECT 9007199254740993"#, 9007199254740993_i64)
        }),
    ),
    row(
        "Data model",
        r#"Default values"#,
        Cell::Absent,
        yes(r#"`DEFAULT`"#, |d| {
            sqlite::answers(
                d,
                r#"CREATE TABLE t (a, v DEFAULT 'x'); INSERT INTO t (a) VALUES (1)"#,
                r#"SELECT v FROM t"#,
                r#"x"#.to_owned(),
            )
        }),
    ),
    row(
        "Data model",
        r#"Required values"#,
        yes(r#"`required` in `$jsonSchema`"#, probes::validation),
        yes(r#"`NOT NULL`"#, sqlite::not_null),
    ),
    row(
        "Data model",
        r#"Enforced value types"#,
        yes(r#"`bsonType` in `$jsonSchema`"#, mongodb::typed_field),
        yes(r#"`STRICT` tables"#, sqlite::strict_types),
    ),
    row(
        "Data model",
        r#"Cascading deletes"#,
        Cell::Absent,
        yes(r#"`ON DELETE CASCADE`"#, |d| {
            sqlite::answers(
                d,
                r#"CREATE TABLE p (id INTEGER PRIMARY KEY); CREATE TABLE c (p REFERENCES p ON DELETE CASCADE); INSERT INTO p VALUES (1); INSERT INTO c VALUES (1); DELETE FROM p"#,
                r#"SELECT count(*) FROM c"#,
                0_i64,
            )
        }),
    ),
    row(
        "Data model",
        r#"Composite primary key"#,
        yes(r#"compound `_id`"#, |d| {
            mongodb::yields(
                d,
                vec![
                    doc! { "$limit": 1 },
                    doc! { "$project": { "_id": { "a": "$_id", "b": "$kind" } } },
                ],
                doc! { "_id": { "a": 1, "b": "a" } },
            )
        }),
        yes(r#"`PRIMARY KEY (a, b)`"#, |d| {
            sqlite::answers(
                d,
                r#"CREATE TABLE t (a, b, PRIMARY KEY (a, b)); INSERT INTO t VALUES (1, 2)"#,
                r#"SELECT count(*) FROM t"#,
                1_i64,
            )
        }),
    ),
    row(
        "Data model",
        r#"Table clustered on its primary key"#,
        yes(r#"clustered collections"#, |d| {
            mongodb::accepts(
                d,
                doc! { "create": "c", "clusteredIndex": { "key": { "_id": 1 }, "unique": true } },
            )
        }),
        yes(r#"`WITHOUT ROWID`"#, |d| {
            sqlite::answers(
                d,
                r#"CREATE TABLE t (a PRIMARY KEY) WITHOUT ROWID"#,
                r#"SELECT count(*) FROM t"#,
                0_i64,
            )
        }),
    ),
    row(
        "Data model",
        r#"Change the schema rules of existing data"#,
        no(r#"`collMod` is rejected"#, |d| {
            mongodb::accepts(
                d,
                doc! { "collMod": "items", "validator": { "qty": { "$gt": 0 } } },
            )
        }),
        yes(
            r#"`ADD COLUMN`; constraints on old columns cannot be changed"#,
            |d| {
                sqlite::answers(
                    d,
                    r#"ALTER TABLE items ADD COLUMN extra"#,
                    r#"SELECT count(extra) FROM items"#,
                    0_i64,
                )
            },
        ),
    ),
    row(
        "Data model",
        r#"Rename a field or column"#,
        yes(r#"`$rename`"#, |d| {
            mongodb::updates(
                d,
                doc! { "$rename": { "name": "full" } },
                doc! { "full": "Ada" },
            )
        }),
        yes(r#"`RENAME COLUMN`"#, |d| {
            sqlite::answers(
                d,
                r#"ALTER TABLE items RENAME COLUMN name TO full"#,
                r#"SELECT full FROM items WHERE id = 1"#,
                r#"Ada"#.to_owned(),
            )
        }),
    ),
    row(
        "Data model",
        r#"Inspect and convert types"#,
        yes(r#"`$type`, `$toString`"#, |d| {
            mongodb::yields(
                d,
                vec![
                    doc! { "$match": { "_id": 1 } },
                    doc! { "$project": { "_id": 0, "v": { "$type": { "$toString": "$qty" } } } },
                ],
                doc! { "v": "string" },
            )
        }),
        yes(r#"`typeof`, `CAST`"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"SELECT typeof(CAST(qty AS TEXT)) FROM items WHERE id = 1"#,
                r#"text"#.to_owned(),
            )
        }),
    ),
];
