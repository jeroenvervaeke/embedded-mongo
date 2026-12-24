use super::{Cell, Row, no, row, yes};
use crate::comparison::{mongodb, sqlite};
use crate::probes;
use embedded_mongodb::bson::doc;

pub const ROWS: &[Row] = &[
    row(
        "Writes",
        "Upsert",
        yes("`upsert`", probes::update),
        yes("`ON CONFLICT`", sqlite::upsert),
    ),
    row(
        "Writes",
        "Return the row or document that was changed",
        yes("`findAndModify`", probes::find_and_modify),
        yes("`RETURNING`", sqlite::returning),
    ),
    row(
        "Writes",
        "Bulk writes that continue past a duplicate",
        yes("`ordered: false`", probes::unordered_bulk),
        yes("`INSERT OR IGNORE`", sqlite::insert_or_ignore),
    ),
    row(
        "Writes",
        "Multi-statement transactions",
        no("`startTransaction` is rejected", probes::transactions),
        yes("`BEGIN`, `ROLLBACK`", sqlite::transaction),
    ),
    row(
        "Writes",
        "Triggers",
        Cell::Absent,
        yes("`CREATE TRIGGER`", sqlite::trigger),
    ),
    row(
        "Writes",
        "Change notifications",
        no("`$changeStream` is rejected", probes::change_streams),
        yes("update hook, same connection", sqlite::update_hook),
    ),
    row(
        "Writes",
        r#"Update or delete many at once"#,
        yes(r#"`multi`, `limit: 0`"#, probes::delete),
        yes(r#"`WHERE`"#, |d| {
            sqlite::answers(
                d,
                r#"DELETE FROM items WHERE kind = 'a'"#,
                r#"SELECT count(*) FROM items"#,
                1_i64,
            )
        }),
    ),
    row(
        "Writes",
        r#"Arithmetic updates"#,
        yes(r#"`$inc`"#, |d| {
            mongodb::updates(d, doc! { "$inc": { "qty": 5 } }, doc! { "qty": 15 })
        }),
        yes(r#"`SET qty = qty + 5`"#, |d| {
            sqlite::answers(
                d,
                r#"UPDATE items SET qty = qty + 5 WHERE id = 1"#,
                r#"SELECT qty FROM items WHERE id = 1"#,
                15_i64,
            )
        }),
    ),
    row(
        "Writes",
        r#"Update part of a nested value"#,
        yes(r#"dotted paths"#, |d| {
            mongodb::updates(d, doc! { "$set": { "a.b": 1 } }, doc! { "a.b": 1 })
        }),
        yes(r#"`json_set`"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"SELECT json_set('{"a":{}}', '$.a.b', 1)"#,
                r#"{"a":{"b":1}}"#.to_owned(),
            )
        }),
    ),
    row(
        "Writes",
        r#"Add to and remove from arrays"#,
        yes(r#"`$push`, `$pull`"#, |d| {
            mongodb::updates(d, doc! { "$pull": { "tags": "x" } }, doc! { "tags": ["y"] })
        }),
        yes(r#"`json_insert`, `json_remove`"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"SELECT json_remove(json_insert('[1,2]', '$[#]', 3), '$[0]')"#,
                r#"[2,3]"#.to_owned(),
            )
        }),
    ),
    row(
        "Writes",
        r#"Update selected array elements"#,
        yes(r#"`arrayFilters`"#, mongodb::array_filters),
        Cell::Absent,
    ),
    row(
        "Writes",
        r#"Replace a whole row or document"#,
        yes(r#"replacement updates"#, |d| {
            mongodb::updates(
                d,
                doc! { "name": "new" },
                doc! { "name": "new", "qty": { "$exists": false } },
            )
        }),
        yes(r#"`REPLACE`"#, |d| {
            sqlite::answers(
                d,
                r#"REPLACE INTO items (id, name) VALUES (1, 'new')"#,
                r#"SELECT count(qty) FROM items WHERE id = 1"#,
                0_i64,
            )
        }),
    ),
    row(
        "Writes",
        r#"Update from another table or collection"#,
        yes(r#"`$merge`"#, probes::aggregation_output),
        yes(r#"`UPDATE ... FROM`"#, |d| {
            sqlite::answers(
                d,
                r#"UPDATE items SET qty = o.qty FROM (SELECT 20 AS qty) o WHERE id = 1"#,
                r#"SELECT qty FROM items WHERE id = 1"#,
                20_i64,
            )
        }),
    ),
    row(
        "Writes",
        r#"A failed multi-row write changes nothing"#,
        no(
            r#"earlier documents of the batch stay"#,
            mongodb::batch_is_atomic,
        ),
        yes(r#"statements are atomic"#, sqlite::batch_is_atomic),
    ),
    row(
        "Writes",
        r#"Savepoints"#,
        Cell::Absent,
        yes(r#"`SAVEPOINT`"#, |d| {
            sqlite::answers(
                d,
                r#"BEGIN; SAVEPOINT s; DELETE FROM items; ROLLBACK TO s; COMMIT"#,
                r#"SELECT count(*) FROM items"#,
                3_i64,
            )
        }),
    ),
    row(
        "Writes",
        r#"Choose durability per write"#,
        yes(r#"write concern `j`"#, |d| {
            mongodb::accepts(
                d,
                doc! { "insert": "items", "documents": [{ "_id": 9 }], "writeConcern": { "w": 1, "j": true } },
            )
        }),
        yes(r#"`PRAGMA synchronous`, per connection"#, |d| {
            sqlite::answers(
                d,
                r#"PRAGMA synchronous = FULL"#,
                r#"PRAGMA synchronous"#,
                2_i64,
            )
        }),
    ),
];
