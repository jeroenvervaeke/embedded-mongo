use super::{Cell, Row, no, row, yes};
use crate::comparison::{mongodb, sqlite};

pub const ROWS: &[Row] = &[
    row(
        "Text search",
        r#"Word stemming"#,
        yes(r#"text index"#, mongodb::stemming),
        yes(r#"`porter` tokenizer"#, |d| {
            sqlite::answers(
                d,
                r#"CREATE VIRTUAL TABLE f USING fts5(body, tokenize = 'porter'); INSERT INTO f VALUES ('the quick brown foxes'), ('lazy dogs')"#,
                r#"SELECT count(*) FROM f WHERE f MATCH 'fox'"#,
                1_i64,
            )
        }),
    ),
    row(
        "Text search",
        r#"Phrases and excluded words"#,
        yes(r#"`$text` phrases and `-`"#, mongodb::phrase),
        yes(r#"phrases and `NOT`"#, |d| {
            sqlite::answers(
                d,
                r#"CREATE VIRTUAL TABLE f USING fts5(body, tokenize = 'porter'); INSERT INTO f VALUES ('the quick brown foxes'), ('lazy dogs')"#,
                r#"SELECT count(*) FROM f WHERE f MATCH '"quick brown" NOT lazy' "#,
                1_i64,
            )
        }),
    ),
    row(
        "Text search",
        r#"Relevance ranking"#,
        yes(r#"`textScore`"#, mongodb::text_score),
        yes(r#"`bm25`"#, |d| {
            sqlite::answers(
                d,
                r#"CREATE VIRTUAL TABLE f USING fts5(body, tokenize = 'porter'); INSERT INTO f VALUES ('the quick brown foxes'), ('lazy dogs')"#,
                r#"SELECT count(*) FROM (SELECT bm25(f) AS s FROM f WHERE f MATCH 'fox') WHERE s < 0"#,
                1_i64,
            )
        }),
    ),
    row(
        "Text search",
        r#"Prefix search"#,
        no(r#"`$text` matches whole words only"#, mongodb::prefix),
        yes(r#"`fox*`"#, |d| {
            sqlite::answers(
                d,
                r#"CREATE VIRTUAL TABLE f USING fts5(body, tokenize = 'porter'); INSERT INTO f VALUES ('the quick brown foxes'), ('lazy dogs')"#,
                r#"SELECT count(*) FROM f WHERE f MATCH 'qui*'"#,
                1_i64,
            )
        }),
    ),
    row(
        "Text search",
        r#"Highlighted matches"#,
        Cell::Absent,
        yes(r#"`highlight`"#, |d| {
            sqlite::answers(
                d,
                r#"CREATE VIRTUAL TABLE f USING fts5(body, tokenize = 'porter'); INSERT INTO f VALUES ('the quick brown foxes'), ('lazy dogs')"#,
                r#"SELECT highlight(f, 0, '[', ']') FROM f WHERE f MATCH 'dog'"#,
                r#"lazy [dogs]"#.to_owned(),
            )
        }),
    ),
    row(
        "Text search",
        r#"Sounds-like matching"#,
        Cell::Absent,
        yes(r#"`soundex`"#, |d| {
            sqlite::answers(
                d,
                r#""#,
                r#"SELECT soundex('Robert') = soundex('Rupert')"#,
                1_i64,
            )
        }),
    ),
];
