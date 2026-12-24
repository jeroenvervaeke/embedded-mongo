use super::{Row, no, row, yes};
use crate::comparison::{mongodb, sqlite};
use crate::probes;
use embedded_mongodb::bson::doc;

pub const ROWS: &[Row] = &[
    row(
        "Aggregation",
        r#"Filter groups"#,
        yes(r#"`$match` after `$group`"#, |d| {
            mongodb::yields(
                d,
                vec![
                    doc! { "$group": { "_id": "$kind", "n": { "$sum": 1 } } },
                    doc! { "$match": { "n": { "$gt": 1 } } },
                ],
                doc! { "_id": "a", "n": 2 },
            )
        }),
        yes(r#"`HAVING`"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"SELECT kind FROM items GROUP BY kind HAVING count(*) > 1"#,
                r#"a"#.to_owned(),
            )
        }),
    ),
    row(
        "Aggregation",
        r#"Distinct values"#,
        yes(r#"`distinct`"#, probes::counting),
        yes(r#"`DISTINCT`"#, |d| {
            sqlite::answers(d, r#""#, r#"SELECT count(DISTINCT kind) FROM items"#, 2_i64)
        }),
    ),
    row(
        "Aggregation",
        r#"Collect group values into an array"#,
        yes(r#"`$push`"#, |d| {
            mongodb::yields(
                d,
                vec![
                    doc! { "$group": { "_id": null, "v": { "$push": "$_id" } } },
                    doc! { "$project": { "_id": 0 } },
                ],
                doc! { "v": [1, 2, 3] },
            )
        }),
        yes(r#"`json_group_array`"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"SELECT json_group_array(id) FROM items"#,
                r#"[1,2,3]"#.to_owned(),
            )
        }),
    ),
    row(
        "Aggregation",
        r#"Expand arrays into rows"#,
        yes(r#"`$unwind`"#, probes::aggregation_basic),
        yes(r#"`json_each`"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"SELECT sum(value) FROM json_each('[1,2,3]')"#,
                6_i64,
            )
        }),
    ),
    row(
        "Aggregation",
        r#"Standard deviation"#,
        yes(r#"`$stdDevPop`"#, |d| {
            mongodb::yields(
                d,
                vec![
                    doc! { "$group": { "_id": null, "v": { "$stdDevPop": "$_id" } } },
                    doc! { "$project": { "_id": 0 } },
                    doc! { "$project": { "v": { "$round": ["$v", 2] } } },
                ],
                doc! { "v": 0.82 },
            )
        }),
        no(r#"`stddev` is not built in"#, |d| {
            sqlite::answers(d, r#""#, r#"SELECT stddev(qty) FROM items"#, 0_i64)
        }),
    ),
    row(
        "Aggregation",
        r#"Median and percentiles"#,
        yes(r#"`$median`"#, |d| {
            mongodb::yields(
                d,
                vec![
                    doc! { "$group": { "_id": null, "v": { "$median": { "input": "$qty", "method": "approximate" } } } },
                    doc! { "$project": { "_id": 0 } },
                ],
                doc! { "v": 20.0 },
            )
        }),
        no(r#"`median` is not built in"#, |d| {
            sqlite::answers(d, r#""#, r#"SELECT median(qty) FROM items"#, 20_i64)
        }),
    ),
    row(
        "Aggregation",
        r#"First or top values per group"#,
        yes(r#"`$top`"#, |d| {
            mongodb::yields(
                d,
                vec![
                    doc! { "$group": { "_id": null, "v": { "$top": { "sortBy": { "qty": -1 }, "output": "$name" } } } },
                    doc! { "$project": { "_id": 0 } },
                ],
                doc! { "v": "Linus" },
            )
        }),
        yes(r#"window functions"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"SELECT name FROM (SELECT name, row_number() OVER (ORDER BY qty DESC) AS r FROM items) WHERE r = 1"#,
                r#"Linus"#.to_owned(),
            )
        }),
    ),
    row(
        "Aggregation",
        r#"Several aggregations in one query"#,
        yes(r#"`$facet`"#, probes::aggregation_multi),
        yes(r#"subqueries or `FILTER`"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"SELECT count(*) FILTER (WHERE kind = 'a') FROM items"#,
                2_i64,
            )
        }),
    ),
    row(
        "Aggregation",
        r#"Histogram buckets"#,
        yes(r#"`$bucket`"#, probes::aggregation_multi),
        yes(r#"`GROUP BY` an expression"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"SELECT count(*) FROM items GROUP BY qty / 15 ORDER BY qty / 15 LIMIT 1"#,
                1_i64,
            )
        }),
    ),
    row(
        "Aggregation",
        r#"Fill gaps in a series"#,
        yes(r#"`$densify`"#, |d| {
            mongodb::yields(
                d,
                vec![
                    doc! { "$densify": { "field": "qty", "range": { "step": 5, "bounds": "full" } } },
                    doc! { "$count": "v" },
                ],
                doc! { "v": 5_i32 },
            )
        }),
        yes(r#"recursive CTE"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"WITH RECURSIVE s(n) AS (SELECT 10 UNION ALL SELECT n + 5 FROM s WHERE n < 30) SELECT count(*) FROM s LEFT JOIN items ON qty = n"#,
                5_i64,
            )
        }),
    ),
    row(
        "Aggregation",
        r#"Refresh a stored result incrementally"#,
        yes(r#"`$merge`"#, probes::aggregation_output),
        yes(r#"`INSERT ... SELECT ... ON CONFLICT`"#, |d| {
            sqlite::answers(
                d,
                r#"CREATE TABLE c (id PRIMARY KEY, qty); INSERT INTO c VALUES (1, 0); INSERT INTO c SELECT id, qty FROM items WHERE true ON CONFLICT (id) DO UPDATE SET qty = excluded.qty"#,
                r#"SELECT qty FROM c WHERE id = 1"#,
                10_i64,
            )
        }),
    ),
];
