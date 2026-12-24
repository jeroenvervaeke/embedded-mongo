//! The SQLite side of the comparison. A probe passes only if the feature works.

use anyhow::{Result, ensure};
use rusqlite::{
    Connection, OpenFlags, ffi,
    functions::{Aggregate, Context, FunctionFlags},
    hooks::{AuthAction, AuthContext, Authorization},
    trace::TraceEventCodes,
    types::FromSql,
};
use std::{
    fs,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

pub fn survives_reopen(dir: &Path) -> Result<()> {
    seeded(dir)?.close().map_err(|(_, error)| error)?;
    ensure!(one::<i64>(&open(dir)?, "SELECT count(*) FROM items")? == 3);
    Ok(())
}

pub fn in_memory(_: &Path) -> Result<()> {
    let db = Connection::open_in_memory()?;
    ensure!(one::<i64>(&db, "SELECT 1")? == 1);
    Ok(())
}

pub fn same_file_twice(dir: &Path) -> Result<()> {
    let _first = seeded(dir)?;
    ensure!(one::<i64>(&open(dir)?, "SELECT count(*) FROM items")? == 3);
    Ok(())
}

pub fn two_files(dir: &Path) -> Result<()> {
    let _first = seeded(dir)?;
    Connection::open(dir.join("other.sqlite"))?.execute_batch("CREATE TABLE t (a)")?;
    Ok(())
}

pub fn undeclared_table(dir: &Path) -> Result<()> {
    open(dir)?.execute_batch("INSERT INTO items (name) VALUES ('embedded')")?;
    Ok(())
}

pub fn json(dir: &Path) -> Result<()> {
    let db = open(dir)?;
    let y: String = one(
        &db,
        r#"SELECT json_extract('{"a":{"b":["x","y"]}}', '$.a.b[1]')"#,
    )?;
    ensure!(y == "y");
    Ok(())
}

pub fn date_and_decimal(dir: &Path) -> Result<()> {
    open(dir)?.execute_batch("CREATE TABLE t (at DATETIME, price DECIMAL) STRICT")?;
    Ok(())
}

pub fn check_constraint(dir: &Path) -> Result<()> {
    let db = open(dir)?;
    db.execute_batch("CREATE TABLE t (qty INTEGER CHECK (qty > 0))")?;
    rejected(&db, "INSERT INTO t VALUES (0)", "CHECK constraint failed")
}

pub fn foreign_keys(dir: &Path) -> Result<()> {
    let db = open(dir)?;
    db.execute_batch(
        "PRAGMA foreign_keys = ON;
         CREATE TABLE parent (id INTEGER PRIMARY KEY);
         CREATE TABLE child (parent INTEGER REFERENCES parent)",
    )?;
    rejected(
        &db,
        "INSERT INTO child VALUES (9)",
        "FOREIGN KEY constraint failed",
    )
}

pub fn filter_sort_page(dir: &Path) -> Result<()> {
    let sql = "SELECT name FROM items WHERE qty > 0 ORDER BY qty DESC LIMIT 1 OFFSET 1";
    ensure!(one::<String>(&seeded(dir)?, sql)? == "Grace");
    Ok(())
}

pub fn group_by(dir: &Path) -> Result<()> {
    let sql = "SELECT sum(qty) FROM items GROUP BY kind ORDER BY kind LIMIT 1";
    ensure!(one::<i64>(&seeded(dir)?, sql)? == 40);
    Ok(())
}

pub fn join(dir: &Path) -> Result<()> {
    let sql = "SELECT count(*) FROM items a JOIN items b ON a.kind = b.kind";
    ensure!(one::<i64>(&seeded(dir)?, sql)? == 5);
    Ok(())
}

pub fn recursive(dir: &Path) -> Result<()> {
    let sql = "WITH RECURSIVE chain(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM chain WHERE n < 3)
               SELECT sum(n) FROM chain";
    ensure!(one::<i64>(&open(dir)?, sql)? == 6);
    Ok(())
}

pub fn window(dir: &Path) -> Result<()> {
    let sql = "SELECT sum(qty) OVER (ORDER BY qty) AS running FROM items ORDER BY running DESC";
    ensure!(one::<i64>(&seeded(dir)?, sql)? == 60);
    Ok(())
}

pub fn regex(dir: &Path) -> Result<()> {
    let sql = "SELECT count(*) FROM items WHERE name REGEXP '^G'";
    ensure!(one::<i64>(&seeded(dir)?, sql)? == 1);
    Ok(())
}

pub fn nocase(dir: &Path) -> Result<()> {
    let sql = "SELECT count(*) FROM items WHERE name = 'ADA' COLLATE NOCASE";
    ensure!(one::<i64>(&seeded(dir)?, sql)? == 1);
    Ok(())
}

pub fn view(dir: &Path) -> Result<()> {
    let db = seeded(dir)?;
    db.execute_batch("CREATE VIEW big AS SELECT * FROM items WHERE qty > 15")?;
    ensure!(one::<i64>(&db, "SELECT count(*) FROM big")? == 2);
    Ok(())
}

pub fn upsert(dir: &Path) -> Result<()> {
    let db = seeded(dir)?;
    db.execute_batch(
        "INSERT INTO items (id, name, qty, kind) VALUES (1, 'Ada', 99, 'a')
         ON CONFLICT (id) DO UPDATE SET qty = excluded.qty",
    )?;
    ensure!(one::<i64>(&db, "SELECT qty FROM items WHERE id = 1")? == 99);
    Ok(())
}

pub fn returning(dir: &Path) -> Result<()> {
    let sql = "UPDATE items SET name = 'Hopper' WHERE id = 2 RETURNING name";
    ensure!(one::<String>(&seeded(dir)?, sql)? == "Hopper");
    Ok(())
}

pub fn transaction(dir: &Path) -> Result<()> {
    let db = seeded(dir)?;
    db.execute_batch("BEGIN; DELETE FROM items; ROLLBACK")?;
    ensure!(one::<i64>(&db, "SELECT count(*) FROM items")? == 3);
    Ok(())
}

pub fn trigger(dir: &Path) -> Result<()> {
    let db = seeded(dir)?;
    db.execute_batch(
        "CREATE TABLE log (id);
         CREATE TRIGGER deleted AFTER DELETE ON items BEGIN INSERT INTO log VALUES (old.id); END;
         DELETE FROM items",
    )?;
    ensure!(one::<i64>(&db, "SELECT count(*) FROM log")? == 3);
    Ok(())
}

pub fn update_hook(dir: &Path) -> Result<()> {
    let db = seeded(dir)?;
    let changes = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&changes);
    db.update_hook(Some(move |_, _: &str, _: &str, _| {
        seen.fetch_add(1, Ordering::SeqCst);
    }));
    db.execute_batch("UPDATE items SET qty = 0")?;
    ensure!(changes.load(Ordering::SeqCst) == 3);
    Ok(())
}

pub fn index_used(dir: &Path) -> Result<()> {
    let db = seeded(dir)?;
    db.execute_batch("CREATE INDEX kind_qty ON items (kind, qty)")?;
    uses_index(
        &db,
        "SELECT * FROM items WHERE kind = 'a' AND qty = 10",
        "kind_qty",
    )
}

pub fn unique_index(dir: &Path) -> Result<()> {
    let db = seeded(dir)?;
    db.execute_batch("CREATE UNIQUE INDEX name ON items (name)")?;
    rejected(
        &db,
        "INSERT INTO items (name) VALUES ('Ada')",
        "UNIQUE constraint failed",
    )
}

pub fn partial_index(dir: &Path) -> Result<()> {
    let db = seeded(dir)?;
    db.execute_batch("CREATE INDEX big ON items (qty) WHERE qty > 15")?;
    uses_index(
        &db,
        "SELECT * FROM items WHERE qty > 15 AND qty = 30",
        "big",
    )
}

pub fn full_text(dir: &Path) -> Result<()> {
    let db = open(dir)?;
    db.execute_batch(
        "CREATE VIRTUAL TABLE t USING fts5(name); INSERT INTO t VALUES ('Grace'), ('Ada')",
    )?;
    ensure!(one::<i64>(&db, "SELECT count(*) FROM t WHERE t MATCH 'grace'")? == 1);
    Ok(())
}

pub fn rtree(dir: &Path) -> Result<()> {
    let db = open(dir)?;
    db.execute_batch(
        "CREATE VIRTUAL TABLE places USING rtree(id, west, east, south, north);
         INSERT INTO places VALUES (1, 4.35, 4.35, 50.85, 50.85), (2, -6.26, -6.26, 53.35, 53.35)",
    )?;
    let sql = "SELECT count(*) FROM places
               WHERE west >= 4 AND east <= 5 AND south >= 50 AND north <= 51";
    ensure!(one::<i64>(&db, sql)? == 1);
    Ok(())
}

pub fn vacuum_into(dir: &Path) -> Result<()> {
    let db = seeded(dir)?;
    let copy = dir.join("copy.sqlite");
    let path = copy
        .to_str()
        .ok_or_else(|| anyhow::anyhow!("non UTF-8 path"))?;
    db.execute("VACUUM INTO ?1", [path])?;
    ensure!(one::<i64>(&Connection::open(copy)?, "SELECT count(*) FROM items")? == 3);
    Ok(())
}

pub fn generated_id(dir: &Path) -> Result<()> {
    let db = seeded(dir)?;
    db.execute_batch("INSERT INTO items (name) VALUES ('embedded')")?;
    ensure!(db.last_insert_rowid() == 4);
    Ok(())
}

pub fn blob(dir: &Path) -> Result<()> {
    ensure!(one::<Vec<u8>>(&open(dir)?, "SELECT x'010203'")? == [1, 2, 3]);
    Ok(())
}

pub fn generated_column(dir: &Path) -> Result<()> {
    let db = open(dir)?;
    db.execute_batch("CREATE TABLE t (a, twice AS (a * 2)); INSERT INTO t VALUES (21)")?;
    ensure!(one::<i64>(&db, "SELECT twice FROM t")? == 42);
    Ok(())
}

pub fn rename_and_drop(dir: &Path) -> Result<()> {
    seeded(dir)?.execute_batch("ALTER TABLE items RENAME TO renamed; DROP TABLE renamed")?;
    Ok(())
}

pub fn union(dir: &Path) -> Result<()> {
    let sql = "SELECT count(*) FROM (SELECT id FROM items UNION ALL SELECT id FROM items)";
    ensure!(one::<i64>(&seeded(dir)?, sql)? == 6);
    Ok(())
}

pub fn create_table_as(dir: &Path) -> Result<()> {
    let db = seeded(dir)?;
    db.execute_batch("CREATE TABLE copy AS SELECT * FROM items")?;
    ensure!(one::<i64>(&db, "SELECT count(*) FROM copy")? == 3);
    Ok(())
}

pub fn stream(dir: &Path) -> Result<()> {
    let db = seeded(dir)?;
    let mut statement = db.prepare("SELECT id FROM items")?;
    let mut rows = statement.query([])?;
    let mut seen = 0;
    while rows.next()?.is_some() {
        seen += 1;
    }
    ensure!(seen == 3);
    Ok(())
}

pub fn user_function(dir: &Path) -> Result<()> {
    let db = open(dir)?;
    db.create_scalar_function("twice", 1, FunctionFlags::SQLITE_UTF8, |context| {
        Ok(context.get::<i64>(0)? * 2)
    })?;
    ensure!(one::<i64>(&db, "SELECT twice(21)")? == 42);
    Ok(())
}

pub fn insert_or_ignore(dir: &Path) -> Result<()> {
    let db = seeded(dir)?;
    db.execute_batch("INSERT OR IGNORE INTO items (id) VALUES (1), (10), (11)")?;
    ensure!(one::<i64>(&db, "SELECT count(*) FROM items")? == 5);
    Ok(())
}

pub fn expression_index(dir: &Path) -> Result<()> {
    let db = open(dir)?;
    db.execute_batch(
        "CREATE TABLE t (doc TEXT); CREATE INDEX city ON t (json_extract(doc, '$.a.city'))",
    )?;
    uses_index(
        &db,
        "SELECT * FROM t WHERE json_extract(doc, '$.a.city') = 'x'",
        "city",
    )
}

pub fn geojson(dir: &Path) -> Result<()> {
    let sql = "SELECT geopoly_json('[[0,0],[1,0],[0,1],[0,0]]')";
    one::<String>(&open(dir)?, sql)?;
    Ok(())
}

pub fn inside_polygon(dir: &Path) -> Result<()> {
    let sql = "SELECT geopoly_contains_point('[[0,0],[4,0],[0,4],[0,0]]', 1, 1)";
    ensure!(one::<i64>(&open(dir)?, sql)? > 0);
    Ok(())
}

pub fn rtree_overlap(dir: &Path) -> Result<()> {
    let db = open(dir)?;
    db.execute_batch(
        "CREATE VIRTUAL TABLE boxes USING rtree(id, west, east, south, north);
         INSERT INTO boxes VALUES (1, 0, 2, 0, 2), (2, 5, 6, 5, 6)",
    )?;
    let sql = "SELECT count(*) FROM boxes
               WHERE west <= 3 AND east >= 1 AND south <= 3 AND north >= 1";
    ensure!(one::<i64>(&db, sql)? == 1);
    Ok(())
}

pub fn distance(dir: &Path) -> Result<()> {
    let sql = "SELECT acos(sin(0.1) * sin(0.2) + cos(0.1) * cos(0.2) * cos(0.3))";
    one::<f64>(&open(dir)?, sql)?;
    Ok(())
}

pub fn integrity_check(dir: &Path) -> Result<()> {
    ensure!(one::<String>(&seeded(dir)?, "PRAGMA integrity_check")? == "ok");
    Ok(())
}

pub fn tuning(dir: &Path) -> Result<()> {
    let db = open(dir)?;
    db.execute_batch("PRAGMA cache_size = -65536")?;
    ensure!(one::<i64>(&db, "PRAGMA cache_size")? == -65536);
    ensure!(one::<i64>(&db, "PRAGMA journal_size_limit = 2097152")? == 2_097_152);
    Ok(())
}

/// A build without encryption ignores `PRAGMA key`, so this looks for the plain text on disk.
pub fn encryption(dir: &Path) -> Result<()> {
    let db = open(dir)?;
    db.execute_batch(
        "PRAGMA key = 'secret'; CREATE TABLE t (a); INSERT INTO t VALUES ('plaintext-marker')",
    )?;
    let file = fs::read(dir.join("database.sqlite"))?;
    let marker = b"plaintext-marker";
    ensure!(
        !file.windows(marker.len()).any(|window| window == marker),
        "the value is stored in plain text"
    );
    Ok(())
}

pub fn threads(dir: &Path) -> Result<()> {
    let db = open(dir)?;
    db.execute_batch("CREATE TABLE t (n)")?;
    thread::scope(|scope| {
        let workers = (0..8).map(|_| {
            scope.spawn(|| -> Result<()> {
                let db = open(dir)?;
                db.busy_timeout(Duration::from_secs(30))?;
                for n in 0..50 {
                    db.execute("INSERT INTO t VALUES (?1)", [n])?;
                }
                Ok(())
            })
        });
        workers
            .collect::<Vec<_>>()
            .into_iter()
            .try_for_each(|w| w.join().map_err(|_| anyhow::anyhow!("panicked"))?)
    })?;
    ensure!(one::<i64>(&db, "SELECT count(*) FROM t")? == 400);
    Ok(())
}

pub fn read_only(dir: &Path) -> Result<()> {
    seeded(dir)?;
    let db = Connection::open_with_flags(
        dir.join("database.sqlite"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?;
    ensure!(one::<i64>(&db, "SELECT count(*) FROM items")? == 3);
    rejected(&db, "DELETE FROM items", "readonly")
}

pub fn not_null(dir: &Path) -> Result<()> {
    let db = open(dir)?;
    db.execute_batch("CREATE TABLE t (a NOT NULL)")?;
    rejected(
        &db,
        "INSERT INTO t VALUES (NULL)",
        "NOT NULL constraint failed",
    )
}

pub fn strict_types(dir: &Path) -> Result<()> {
    let db = open(dir)?;
    db.execute_batch("CREATE TABLE t (a INTEGER) STRICT")?;
    rejected(&db, "INSERT INTO t VALUES ('x')", "cannot store TEXT")
}

pub fn parameters(dir: &Path) -> Result<()> {
    let count: i64 = seeded(dir)?.query_row(
        "SELECT count(*) FROM items WHERE name = ?1",
        ["Ada' OR 1 --"],
        |row| row.get(0),
    )?;
    ensure!(count == 0);
    Ok(())
}

pub fn batch_is_atomic(dir: &Path) -> Result<()> {
    let db = seeded(dir)?;
    rejected(
        &db,
        "INSERT INTO items (id) VALUES (10), (1)",
        "UNIQUE constraint failed",
    )?;
    ensure!(one::<i64>(&db, "SELECT count(*) FROM items")? == 3);
    Ok(())
}

pub fn covering_index(dir: &Path) -> Result<()> {
    let db = seeded(dir)?;
    db.execute_batch("CREATE INDEX q ON items (qty)")?;
    uses_index(
        &db,
        "SELECT qty FROM items WHERE qty > 0",
        "COVERING INDEX q",
    )
}

pub fn indexed_sort(dir: &Path) -> Result<()> {
    let db = seeded(dir)?;
    db.execute_batch("CREATE INDEX q ON items (qty)")?;
    uses_index(&db, "SELECT name FROM items ORDER BY qty", "INDEX q")
}

pub fn read_during_write(dir: &Path) -> Result<()> {
    let writer = wal(dir)?;
    writer.execute_batch("BEGIN IMMEDIATE; DELETE FROM items")?;
    ensure!(one::<i64>(&open(dir)?, "SELECT count(*) FROM items")? == 3);
    Ok(())
}

pub fn two_writers(dir: &Path) -> Result<()> {
    let first = wal(dir)?;
    first.execute_batch("BEGIN IMMEDIATE")?;
    open(dir)?.execute_batch("BEGIN IMMEDIATE")?;
    Ok(())
}

pub fn snapshot(dir: &Path) -> Result<()> {
    let writer = wal(dir)?;
    let reader = open(dir)?;
    reader.execute_batch("BEGIN")?;
    ensure!(one::<i64>(&reader, "SELECT count(*) FROM items")? == 3);
    writer.execute_batch("DELETE FROM items")?;
    ensure!(one::<i64>(&reader, "SELECT count(*) FROM items")? == 3);
    Ok(())
}

pub fn interrupt(dir: &Path) -> Result<()> {
    let db = open(dir)?;
    db.progress_handler(1000, Some(|| true));
    let endless = "WITH RECURSIVE s(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM s)
                   SELECT count(*) FROM s";
    rejected(&db, endless, "interrupted")
}

pub fn logs(dir: &Path) -> Result<()> {
    static LINES: AtomicUsize = AtomicUsize::new(0);
    // SAFETY: the probe process has not used SQLite yet, and the callback only counts.
    unsafe {
        rusqlite::trace::config_log(Some(|_, _| {
            LINES.fetch_add(1, Ordering::SeqCst);
        }))?;
    }
    ensure!(open(dir)?.execute_batch("SELECT * FROM missing").is_err());
    ensure!(LINES.load(Ordering::SeqCst) > 0);
    Ok(())
}

pub fn trace(dir: &Path) -> Result<()> {
    static SEEN: AtomicUsize = AtomicUsize::new(0);
    let db = open(dir)?;
    db.trace_v2(
        TraceEventCodes::SQLITE_TRACE_STMT,
        Some(|_| {
            SEEN.fetch_add(1, Ordering::SeqCst);
        }),
    );
    db.execute_batch("SELECT 1")?;
    ensure!(SEEN.load(Ordering::SeqCst) == 1);
    Ok(())
}

pub fn status(dir: &Path) -> Result<()> {
    let db = seeded(dir)?;
    let (mut current, mut highest) = (0, 0);
    // SAFETY: the handle is open for the whole call and both pointers are valid.
    let code = unsafe {
        ffi::sqlite3_db_status(
            db.handle(),
            ffi::SQLITE_DBSTATUS_CACHE_USED,
            &mut current,
            &mut highest,
            0,
        )
    };
    ensure!(code == ffi::SQLITE_OK && current > 0);
    Ok(())
}

pub fn commit_hook(dir: &Path) -> Result<()> {
    let db = seeded(dir)?;
    db.commit_hook(Some(|| true));
    ensure!(db.execute_batch("DELETE FROM items").is_err());
    ensure!(one::<i64>(&db, "SELECT count(*) FROM items")? == 3);
    Ok(())
}

pub fn user_aggregate(dir: &Path) -> Result<()> {
    struct Product;
    impl Aggregate<i64, i64> for Product {
        fn init(&self, _: &mut Context<'_>) -> rusqlite::Result<i64> {
            Ok(1)
        }
        fn step(&self, context: &mut Context<'_>, product: &mut i64) -> rusqlite::Result<()> {
            *product *= context.get::<i64>(0)?;
            Ok(())
        }
        fn finalize(&self, _: &mut Context<'_>, product: Option<i64>) -> rusqlite::Result<i64> {
            Ok(product.unwrap_or(1))
        }
    }
    let db = seeded(dir)?;
    db.create_aggregate_function("product", 1, FunctionFlags::SQLITE_UTF8, Product)?;
    ensure!(one::<i64>(&db, "SELECT product(qty) FROM items")? == 6000);
    Ok(())
}

pub fn custom_collation(dir: &Path) -> Result<()> {
    let db = seeded(dir)?;
    db.create_collation("reverse", |a, b| b.cmp(a))?;
    let sql = "SELECT name FROM items ORDER BY name COLLATE reverse";
    ensure!(one::<String>(&db, sql)? == "Linus");
    Ok(())
}

pub fn authorizer(dir: &Path) -> Result<()> {
    let db = seeded(dir)?;
    db.authorizer(Some(|context: AuthContext<'_>| match context.action {
        AuthAction::Delete { .. } => Authorization::Deny,
        _ => Authorization::Allow,
    }));
    rejected(&db, "DELETE FROM items", "not authorized")
}

fn wal(dir: &Path) -> Result<Connection> {
    let db = seeded(dir)?;
    db.execute_batch("PRAGMA journal_mode = WAL")?;
    Ok(db)
}

/// Runs `setup` on the seeded database, then expects `query` to answer `want`.
pub fn answers<T: FromSql + PartialEq + std::fmt::Debug>(
    dir: &Path,
    setup: &str,
    query: &str,
    want: T,
) -> Result<()> {
    let db = seeded(dir)?;
    db.execute_batch(setup)?;
    let got: T = one(&db, query)?;
    ensure!(got == want, "got {got:?}, wanted {want:?}");
    Ok(())
}

fn open(dir: &Path) -> Result<Connection> {
    Ok(Connection::open(dir.join("database.sqlite"))?)
}

fn seeded(dir: &Path) -> Result<Connection> {
    let db = open(dir)?;
    db.execute_batch(
        "CREATE TABLE items (id INTEGER PRIMARY KEY, name TEXT, qty INTEGER, kind TEXT);
         INSERT INTO items VALUES (1, 'Ada', 10, 'a'), (2, 'Grace', 20, 'b'), (3, 'Linus', 30, 'a')",
    )?;
    Ok(db)
}

fn one<T: FromSql>(db: &Connection, sql: &str) -> Result<T> {
    Ok(db.query_row(sql, [], |row| row.get(0))?)
}

fn rejected(db: &Connection, sql: &str, reason: &str) -> Result<()> {
    let error = db.execute_batch(sql).err();
    ensure!(
        error
            .as_ref()
            .is_some_and(|e| e.to_string().contains(reason)),
        "expected \"{reason}\", got {error:?}"
    );
    Ok(())
}

fn uses_index(db: &Connection, query: &str, index: &str) -> Result<()> {
    let plan: String =
        db.query_row(&format!("EXPLAIN QUERY PLAN {query}"), [], |row| row.get(3))?;
    ensure!(plan.contains(index), "{plan}");
    Ok(())
}
