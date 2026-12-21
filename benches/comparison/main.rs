// cargo bench --bench comparison [-- <title filter>]
//
// Compares embedded-mongodb with SQLite on identical data, both backed by files in a temporary
// directory. Prints one table per benchmark. Not a criterion bench, because criterion reports
// each function alone and the point here is the side-by-side ratio.

mod compare;
mod engine;
mod lifecycle;
mod measure;
mod mongo;
mod person;
mod reads;
mod report;
mod size;
mod sqlite;
mod store;
mod writes;

use anyhow::Result;
use compare::Filter;
use engine::{Engine, Open};
use lifecycle::SEEDED_PEOPLE;
use person::people;
use reads::READ_TABLE;

fn main() -> Result<()> {
    let filter = Filter(
        std::env::args()
            .skip(1)
            .find(|argument| !argument.starts_with('-')),
    );

    let lifecycle = lifecycle::run(&filter)?;
    let stores = Engine::ALL
        .into_iter()
        .map(Engine::open_in_new_directory)
        .collect::<Result<Vec<_>>>()?;
    seed(&stores)?;

    let mut groups = lifecycle.groups;
    groups.extend(writes::inserts(&stores, &filter)?);
    groups.extend(reads::run(&stores, &filter)?);
    groups.extend(writes::updates(&stores, &filter)?);
    groups.extend(writes::deletes(&stores, &filter)?);

    for group in &groups {
        report::print(group);
    }
    if !lifecycle.sizes.is_empty() {
        report::print_sizes(&lifecycle.sizes, SEEDED_PEOPLE);
    }
    report::print_wins(&groups);
    Ok(())
}

fn seed(stores: &[Open]) -> Result<()> {
    let everyone = people(0..SEEDED_PEOPLE);
    for open in stores {
        open.store.create_table(READ_TABLE)?;
        open.store.insert_batch(READ_TABLE, &everyone)?;
        open.store.index_age(READ_TABLE)?;
    }
    Ok(())
}
