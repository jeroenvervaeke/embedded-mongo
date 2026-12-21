use crate::{
    compare::Filter,
    engine::Engine,
    measure::{Stats, measure_with_teardown},
    person::people,
    report::{Group, Size},
    size::directory_bytes,
    store::Store,
};
use anyhow::Result;
use std::path::Path;
use tempfile::TempDir;

pub const SEEDED_PEOPLE: i64 = 10_000;
const OPEN_SAMPLES: usize = 20;

pub struct Lifecycle {
    pub groups: Vec<Group>,
    pub sizes: Vec<Size>,
}

/// Opening and sizing, which need an engine of their own rather than the shared one: every
/// store here is closed again before the next is opened.
pub fn run(filter: &Filter) -> Result<Lifecycle> {
    let titles = [
        "open: new database",
        "open: existing database",
        "database size",
    ];
    if !titles.iter().any(|title| filter.wants(title)) {
        return Ok(Lifecycle {
            groups: Vec::new(),
            sizes: Vec::new(),
        });
    }

    let mut directories = Vec::new();
    let mut sizes = Vec::new();
    for engine in Engine::ALL {
        let (directory, size) = seed(engine)?;
        directories.push(directory);
        sizes.push(size);
    }

    let mut groups = Vec::new();
    if filter.wants(titles[0]) {
        groups.push(group(titles[0], |_, engine| open_new(engine))?);
    }
    if filter.wants(titles[1]) {
        let existing = |index: usize, engine| open_existing(engine, directories[index].path());
        groups.push(group(titles[1], existing)?);
    }
    let sizes = if filter.wants(titles[2]) {
        sizes
    } else {
        Vec::new()
    };
    Ok(Lifecycle { groups, sizes })
}

/// `stats` gets the engine and its position in [`Engine::ALL`].
fn group(title: &str, stats: impl Fn(usize, Engine) -> Result<Stats>) -> Result<Group> {
    let mut rows = Vec::new();
    for (index, engine) in Engine::ALL.into_iter().enumerate() {
        rows.push((engine.label(), stats(index, engine)?));
    }
    Ok(Group {
        title: title.to_string(),
        rows,
    })
}

/// Time to open an empty directory and make the first table writable.
fn open_new(engine: Engine) -> Result<Stats> {
    measure_with_teardown(
        OPEN_SAMPLES,
        || Ok(tempfile::tempdir()?),
        |directory: TempDir| {
            let store = engine.open(directory.path())?;
            store.create_table("first")?;
            Ok((store, directory))
        },
        |(store, _directory)| store.close(),
    )
}

/// Time to open a directory that already holds [`SEEDED_PEOPLE`] people.
fn open_existing(engine: Engine, directory: &Path) -> Result<Stats> {
    measure_with_teardown(
        OPEN_SAMPLES,
        || Ok(()),
        |()| engine.open(directory),
        |store: Box<dyn Store>| store.close(),
    )
}

fn seed(engine: Engine) -> Result<(TempDir, Size)> {
    let directory = tempfile::tempdir()?;
    let store = engine.open(directory.path())?;
    store.create_table("people")?;
    store.insert_batch("people", &people(0..SEEDED_PEOPLE))?;
    store.index_age("people")?;
    let open_bytes = directory_bytes(directory.path())?;
    store.close()?;
    let closed_bytes = directory_bytes(directory.path())?;
    Ok((
        directory,
        Size {
            label: engine.label(),
            open_bytes,
            closed_bytes,
        },
    ))
}
