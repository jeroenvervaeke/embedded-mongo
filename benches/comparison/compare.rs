use crate::{engine::Open, measure::measure, person::people, report::Group, store::Store};
use anyhow::{Result, ensure};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Which benchmarks to run: those whose title contains the command line argument.
pub struct Filter(pub Option<String>);

impl Filter {
    pub fn wants(&self, title: &str) -> bool {
        self.0
            .as_deref()
            .is_none_or(|filter| title.contains(filter))
    }
}

/// A table no earlier sample has used, so samples never collide.
pub fn fresh_table() -> String {
    static TABLES: AtomicUsize = AtomicUsize::new(0);
    format!("table_{}", TABLES.fetch_add(1, Ordering::Relaxed))
}

/// An empty table of `rows` people, for benchmarks that destroy what they start with.
pub fn table_of_people(store: &dyn Store, rows: i64) -> Result<String> {
    let table = fresh_table();
    store.create_table(&table)?;
    store.insert_batch(&table, &people(0..rows))?;
    Ok(table)
}

pub fn empty_table(store: &dyn Store) -> Result<String> {
    let table = fresh_table();
    store.create_table(&table)?;
    Ok(table)
}

/// Runs one benchmark on every open engine. `setup` is not timed and feeds `routine`.
pub fn compare<S>(
    stores: &[Open],
    title: impl Into<String>,
    samples: usize,
    setup: impl Fn(&dyn Store) -> Result<S>,
    routine: impl Fn(&dyn Store, S) -> Result<()>,
) -> Result<Group> {
    let mut rows = Vec::new();
    for open in stores {
        let store = open.store.as_ref();
        let stats = measure(samples, || setup(store), |input| routine(store, input))?;
        rows.push((open.engine.label(), stats));
    }
    Ok(Group {
        title: title.into(),
        rows,
    })
}

pub fn expect(actual: usize, expected: usize) -> Result<()> {
    ensure!(actual == expected, "expected {expected}, got {actual}");
    Ok(())
}
