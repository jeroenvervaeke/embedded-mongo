use super::{Cell, Row, no, row, yes};
use crate::comparison::{mongodb, sqlite};
use crate::probes;
use embedded_mongodb::bson::doc;

pub const ROWS: &[Row] = &[
    row(
        "Queries",
        "Filter, sort and paginate",
        yes("`find`", probes::find_options),
        yes("`SELECT`", sqlite::filter_sort_page),
    ),
    row(
        "Queries",
        "Group and aggregate",
        yes("aggregation pipeline", probes::aggregation_basic),
        yes("`GROUP BY`", sqlite::group_by),
    ),
    row(
        "Queries",
        "Joins",
        yes("`$lookup`", probes::aggregation_joins),
        yes("`JOIN`", sqlite::join),
    ),
    row(
        "Queries",
        "Recursive traversal",
        yes("`$graphLookup`", probes::aggregation_joins),
        yes("`WITH RECURSIVE`", sqlite::recursive),
    ),
    row(
        "Queries",
        "Window functions",
        yes("`$setWindowFields`", probes::window_fields),
        yes("`OVER`", sqlite::window),
    ),
    row(
        "Queries",
        "Regular expressions",
        yes("`$regex`", probes::regex),
        no(
            "`REGEXP` needs a function from the application",
            sqlite::regex,
        ),
    ),
    row(
        "Queries",
        "Case-insensitive comparison",
        yes("ICU collations", probes::collation),
        yes("`NOCASE`, ASCII only", sqlite::nocase),
    ),
    row(
        "Queries",
        "Combine the results of two queries",
        yes("`$unionWith`", probes::aggregation_multi),
        yes("`UNION`", sqlite::union),
    ),
    row(
        "Queries",
        "Store query results",
        yes("`$out`, `$merge`", probes::aggregation_output),
        yes("`CREATE TABLE ... AS SELECT`", sqlite::create_table_as),
    ),
    row(
        "Queries",
        "Stream large results",
        yes("cursors", probes::cursor_batches),
        yes("row iteration", sqlite::stream),
    ),
    row(
        "Queries",
        "Explain a query plan",
        yes("`explain`", probes::index_used),
        yes("`EXPLAIN QUERY PLAN`", sqlite::index_used),
    ),
    row(
        "Queries",
        "Functions written by the application",
        no(
            "`$function` (JavaScript) is rejected",
            probes::aggregation_js,
        ),
        yes("functions registered from Rust", sqlite::user_function),
    ),
    row(
        "Queries",
        "Views",
        yes("views", probes::views),
        yes("`CREATE VIEW`", sqlite::view),
    ),
    row(
        "Queries",
        r#"Match on array contents"#,
        yes(r#"`$elemMatch`"#, |d| {
            mongodb::matches(d, doc! { "tags": { "$elemMatch": { "$eq": "x" } } }, &[1])
        }),
        yes(r#"`json_each`"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"SELECT count(*) FROM json_each('[1,2,3]') WHERE value > 1"#,
                2_i64,
            )
        }),
    ),
    row(
        "Queries",
        r#"Subqueries"#,
        yes(r#"`$lookup` with a pipeline"#, |d| {
            mongodb::yields(
                d,
                vec![
                    doc! { "$lookup": { "from": "items", "pipeline": [{ "$match": { "qty": { "$gt": 15 } } }], "as": "big" } },
                    doc! { "$limit": 1 },
                    doc! { "$project": { "_id": 0, "v": { "$size": "$big" } } },
                ],
                doc! { "v": 2_i32 },
            )
        }),
        yes(r#"correlated subqueries"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"SELECT count(*) FROM items a WHERE EXISTS (SELECT 1 FROM items b WHERE b.kind = a.kind AND b.id <> a.id)"#,
                2_i64,
            )
        }),
    ),
    row(
        "Queries",
        r#"Subtract one result set from another"#,
        Cell::Absent,
        yes(r#"`EXCEPT`"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"SELECT count(*) FROM (SELECT id FROM items EXCEPT SELECT 1)"#,
                2_i64,
            )
        }),
    ),
    row(
        "Queries",
        r#"Left outer join"#,
        yes(r#"`$lookup` keeps unmatched documents"#, |d| {
            mongodb::yields(
                d,
                vec![
                    doc! { "$lookup": { "from": "none", "localField": "_id", "foreignField": "_id", "as": "j" } },
                    doc! { "$count": "v" },
                ],
                doc! { "v": 3_i32 },
            )
        }),
        yes(r#"`LEFT JOIN`"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"SELECT count(*) FROM items a LEFT JOIN items b ON a.id = b.id + 1"#,
                3_i64,
            )
        }),
    ),
    row(
        "Queries",
        r#"Full outer join"#,
        Cell::Absent,
        yes(r#"`FULL JOIN`"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"SELECT count(*) FROM items a FULL JOIN items b ON a.id = b.id + 1"#,
                4_i64,
            )
        }),
    ),
    row(
        "Queries",
        r#"Conditional expressions"#,
        yes(r#"`$cond`"#, |d| {
            mongodb::yields(
                d,
                vec![
                    doc! { "$match": { "_id": 1 } },
                    doc! { "$project": { "_id": 0, "v": { "$cond": [{ "$gt": ["$qty", 5] }, "hi", "lo"] } } },
                ],
                doc! { "v": "hi" },
            )
        }),
        yes(r#"`CASE`"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"SELECT CASE WHEN qty > 5 THEN 'hi' ELSE 'lo' END FROM items WHERE id = 1"#,
                r#"hi"#.to_owned(),
            )
        }),
    ),
    row(
        "Queries",
        r#"String functions"#,
        yes(r#"string operators"#, |d| {
            mongodb::yields(
                d,
                vec![
                    doc! { "$match": { "_id": 1 } },
                    doc! { "$project": { "_id": 0, "v": { "$toUpper": { "$substrCP": ["$name", 0, 2] } } } },
                ],
                doc! { "v": "AD" },
            )
        }),
        yes(r#"string functions"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"SELECT upper(substr(name, 1, 2)) FROM items WHERE id = 1"#,
                r#"AD"#.to_owned(),
            )
        }),
    ),
    row(
        "Queries",
        r#"Date arithmetic"#,
        yes(r#"`$dateAdd`"#, |d| {
            mongodb::yields(
                d,
                vec![
                    doc! { "$match": { "_id": 1 } },
                    doc! { "$project": { "_id": 0, "v": { "$dayOfMonth": { "$dateAdd": { "startDate": { "$toDate": 0_i64 }, "unit": "day", "amount": 2 } } } } },
                ],
                doc! { "v": 3_i32 },
            )
        }),
        yes(r#"date functions on text or numbers"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"SELECT date('1970-01-01', '+2 days')"#,
                r#"1970-01-03"#.to_owned(),
            )
        }),
    ),
    row(
        "Queries",
        r#"Time zones by name"#,
        yes(r#"`timezone` option"#, |d| {
            mongodb::yields(
                d,
                vec![
                    doc! { "$match": { "_id": 1 } },
                    doc! { "$project": { "_id": 0, "v": { "$hour": { "date": { "$toDate": 0_i64 }, "timezone": "Europe/Brussels" } } } },
                ],
                doc! { "v": 1_i32 },
            )
        }),
        no(r#"`datetime` does not recognise a zone name"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"SELECT datetime('now', 'Europe/Brussels') IS NOT NULL"#,
                1_i64,
            )
        }),
    ),
    row(
        "Queries",
        r#"Mathematical functions"#,
        yes(r#"`$sqrt`"#, |d| {
            mongodb::yields(
                d,
                vec![
                    doc! { "$match": { "_id": 1 } },
                    doc! { "$project": { "_id": 0, "v": { "$sqrt": 16 } } },
                ],
                doc! { "v": 4.0 },
            )
        }),
        no(r#"`sqrt` is not in the build"#, |d| {
            sqlite::answers(d, r#""#, r#"SELECT sqrt(16)"#, 4_i64)
        }),
    ),
    row(
        "Queries",
        r#"Bit operations"#,
        yes(r#"`$bitsAllSet`"#, |d| {
            mongodb::matches(d, doc! { "qty": { "$bitsAllSet": 8 } }, &[1, 3])
        }),
        yes(r#"`&`"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"SELECT count(*) FROM items WHERE qty & 8 = 8"#,
                2_i64,
            )
        }),
    ),
    row(
        "Queries",
        r#"Random sample"#,
        yes(r#"`$sample`"#, mongodb::sample),
        yes(r#"`ORDER BY random()`"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"SELECT count(*) FROM (SELECT * FROM items ORDER BY random() LIMIT 2)"#,
                2_i64,
            )
        }),
    ),
    row(
        "Queries",
        r#"Force the use of an index"#,
        yes(r#"`hint`"#, mongodb::hint),
        yes(r#"`INDEXED BY`"#, |d| {
            sqlite::answers(
                d,
                r#"CREATE INDEX q ON items (qty)"#,
                r#"SELECT count(*) FROM items INDEXED BY q WHERE qty > 0"#,
                3_i64,
            )
        }),
    ),
    row(
        "Queries",
        r#"Query parameters"#,
        yes(r#"BSON filters are data"#, probes::query_operators),
        yes(r#"bound parameters"#, sqlite::parameters),
    ),
];
