use crate::{person::Person, store::Store};
use anyhow::Result;
use rusqlite::{CachedStatement, Connection, Row, params};
use std::path::Path;

/// How SQLite trades durability for speed. MongoDB's WiredTiger journals writes without
/// syncing every commit, which `Wal` matches best; `Default` is what `Connection::open` gives.
#[derive(Clone, Copy)]
pub enum Durability {
    Default,
    Wal,
}

pub struct Sqlite {
    connection: Connection,
}

impl Sqlite {
    pub fn open(directory: &Path, durability: Durability) -> Result<Self> {
        let connection = Connection::open(directory.join("bench.sqlite"))?;
        if let Durability::Wal = durability {
            connection.pragma_update(None, "journal_mode", "WAL")?;
            connection.pragma_update(None, "synchronous", "NORMAL")?;
        }
        Ok(Self { connection })
    }

    fn execute(&self, sql: &str, parameter: impl rusqlite::ToSql) -> Result<usize> {
        Ok(self.connection.prepare_cached(sql)?.execute([parameter])?)
    }

    fn query_people(&self, sql: &str, parameter: impl rusqlite::ToSql) -> Result<Vec<Person>> {
        let mut statement = self.connection.prepare_cached(sql)?;
        let rows = statement.query_map([parameter], to_person)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

impl Store for Sqlite {
    fn close(self: Box<Self>) -> Result<()> {
        self.connection.close().map_err(|(_, error)| error.into())
    }

    fn create_table(&self, table: &str) -> Result<()> {
        self.connection.execute_batch(&format!(
            "CREATE TABLE {table} (id INTEGER PRIMARY KEY, name TEXT NOT NULL, age INTEGER NOT NULL, \
             city TEXT NOT NULL, score REAL NOT NULL, active INTEGER NOT NULL)"
        ))?;
        Ok(())
    }

    fn insert_each(&self, table: &str, people: &[Person]) -> Result<()> {
        let mut statement = self.connection.prepare_cached(&insert_sql(table))?;
        for person in people {
            insert_person(&mut statement, person)?;
        }
        Ok(())
    }

    fn insert_batch(&self, table: &str, people: &[Person]) -> Result<()> {
        let transaction = self.connection.unchecked_transaction()?;
        {
            let mut statement = transaction.prepare_cached(&insert_sql(table))?;
            for person in people {
                insert_person(&mut statement, person)?;
            }
        }
        Ok(transaction.commit()?)
    }

    fn index_age(&self, table: &str) -> Result<()> {
        self.connection
            .execute_batch(&format!("CREATE INDEX {table}_age ON {table} (age)"))?;
        Ok(())
    }

    fn find_by_id(&self, table: &str, id: i64) -> Result<Option<Person>> {
        let sql = format!("SELECT id, name, age, city, score, active FROM {table} WHERE id = ?1");
        Ok(self.query_people(&sql, id)?.pop())
    }

    fn find_by_city(&self, table: &str, city: &str) -> Result<Vec<Person>> {
        let sql = format!("SELECT id, name, age, city, score, active FROM {table} WHERE city = ?1");
        self.query_people(&sql, city)
    }

    fn find_by_age(&self, table: &str, age: i64) -> Result<Vec<Person>> {
        let sql = format!("SELECT id, name, age, city, score, active FROM {table} WHERE age = ?1");
        self.query_people(&sql, age)
    }

    fn group_by_city(&self, table: &str) -> Result<usize> {
        let sql = format!("SELECT city, COUNT(*), AVG(score) FROM {table} GROUP BY city");
        let mut statement = self.connection.prepare_cached(&sql)?;
        let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?.len())
    }

    fn select_all(&self, table: &str) -> Result<usize> {
        let sql = format!("SELECT id, name, age, city, score, active FROM {table}");
        let mut statement = self.connection.prepare_cached(&sql)?;
        let rows = statement.query_map([], to_person)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?.len())
    }

    fn select_names(&self, table: &str, city: &str) -> Result<usize> {
        let sql = format!("SELECT name FROM {table} WHERE city = ?1");
        let mut statement = self.connection.prepare_cached(&sql)?;
        let rows = statement.query_map([city], |row| row.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?.len())
    }

    fn sum_active(&self, table: &str) -> Result<f64> {
        let sql = format!("SELECT SUM(score) FROM {table} WHERE active = 1");
        Ok(self.connection.query_row(&sql, [], |row| row.get(0))?)
    }

    fn top_scores(&self, table: &str) -> Result<Vec<i64>> {
        let sql = format!("SELECT id FROM {table} ORDER BY score DESC, id LIMIT 10");
        let mut statement = self.connection.prepare_cached(&sql)?;
        let rows = statement.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    fn update_one(&self, table: &str, id: i64) -> Result<usize> {
        self.execute(&format!("UPDATE {table} SET score = 1.5 WHERE id = ?1"), id)
    }

    fn update_city(&self, table: &str, city: &str) -> Result<usize> {
        self.execute(
            &format!("UPDATE {table} SET active = 0 WHERE city = ?1"),
            city,
        )
    }

    fn delete_one(&self, table: &str, id: i64) -> Result<usize> {
        self.execute(&format!("DELETE FROM {table} WHERE id = ?1"), id)
    }

    fn delete_city(&self, table: &str, city: &str) -> Result<usize> {
        self.execute(&format!("DELETE FROM {table} WHERE city = ?1"), city)
    }
}

fn insert_sql(table: &str) -> String {
    format!(
        "INSERT INTO {table} (id, name, age, city, score, active) VALUES (?1, ?2, ?3, ?4, ?5, ?6)"
    )
}

fn insert_person(statement: &mut CachedStatement<'_>, person: &Person) -> rusqlite::Result<()> {
    statement.execute(params![
        person.id,
        person.name,
        person.age,
        person.city,
        person.score,
        person.active
    ])?;
    Ok(())
}

fn to_person(row: &Row<'_>) -> rusqlite::Result<Person> {
    Ok(Person {
        id: row.get(0)?,
        name: row.get(1)?,
        age: row.get(2)?,
        city: row.get(3)?,
        score: row.get(4)?,
        active: row.get(5)?,
    })
}
