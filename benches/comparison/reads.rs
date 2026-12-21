use crate::{
    compare::{Filter, compare, expect},
    engine::Open,
    lifecycle::SEEDED_PEOPLE,
    person::{CITIES, city},
    report::Group,
};
use anyhow::{Result, ensure};
use std::cell::Cell;

pub const READ_TABLE: &str = "people";

/// Next id to look up: strides through the table so no two calls in a row hit the same page.
fn next_id(previous: &Cell<i64>) -> i64 {
    previous.set((previous.get() + 7919) % SEEDED_PEOPLE);
    previous.get()
}

pub fn run(stores: &[Open], filter: &Filter) -> Result<Vec<Group>> {
    let per_city = SEEDED_PEOPLE as usize / CITIES;
    let busiest = city(3);
    let id = Cell::new(0);
    let mut groups = Vec::new();
    let mut add = |group: Option<Group>| groups.extend(group);

    let title = "find one by _id";
    add(filter
        .wants(title)
        .then(|| {
            compare(
                stores,
                title,
                500,
                |_| Ok(()),
                |s, ()| {
                    expect(
                        s.find_by_id(READ_TABLE, next_id(&id))?.into_iter().count(),
                        1,
                    )
                },
            )
        })
        .transpose()?);

    let title = "find many, no index (500 of 10000)";
    add(filter
        .wants(title)
        .then(|| {
            compare(
                stores,
                title,
                50,
                |_| Ok(()),
                |s, ()| expect(s.find_by_city(READ_TABLE, &busiest)?.len(), per_city),
            )
        })
        .transpose()?);

    let title = "find many, indexed (~167 of 10000)";
    add(filter
        .wants(title)
        .then(|| {
            compare(
                stores,
                title,
                100,
                |_| Ok(()),
                |s, ()| {
                    expect(
                        s.find_by_age(READ_TABLE, 30)?.len(),
                        SEEDED_PEOPLE as usize / 60 + 1,
                    )
                },
            )
        })
        .transpose()?);

    let title = "select all (10000 documents)";
    add(filter
        .wants(title)
        .then(|| {
            compare(
                stores,
                title,
                20,
                |_| Ok(()),
                |s, ()| expect(s.select_all(READ_TABLE)?, SEEDED_PEOPLE as usize),
            )
        })
        .transpose()?);

    let title = "select names only (500 of 10000)";
    add(filter
        .wants(title)
        .then(|| {
            compare(
                stores,
                title,
                50,
                |_| Ok(()),
                |s, ()| expect(s.select_names(READ_TABLE, &busiest)?, per_city),
            )
        })
        .transpose()?);

    let title = "aggregate: group by city";
    add(filter
        .wants(title)
        .then(|| {
            compare(
                stores,
                title,
                50,
                |_| Ok(()),
                |s, ()| expect(s.group_by_city(READ_TABLE)?, CITIES),
            )
        })
        .transpose()?);

    let title = "aggregate: filter and sum";
    add(filter
        .wants(title)
        .then(|| {
            compare(
                stores,
                title,
                50,
                |_| Ok(()),
                |s, ()| {
                    ensure!(s.sum_active(READ_TABLE)? > 0.0, "empty sum");
                    Ok(())
                },
            )
        })
        .transpose()?);

    let title = "aggregate: top 10 by score";
    add(filter
        .wants(title)
        .then(|| {
            compare(
                stores,
                title,
                50,
                |_| Ok(()),
                |s, ()| expect(s.top_scores(READ_TABLE)?.len(), 10),
            )
        })
        .transpose()?);

    Ok(groups)
}
