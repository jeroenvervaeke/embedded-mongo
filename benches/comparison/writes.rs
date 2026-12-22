use crate::{
    compare::{Filter, compare, empty_table, expect, table_of_people},
    engine::Open,
    person::{CITIES, city, people},
    reads::READ_TABLE,
    report::Group,
};
use anyhow::Result;
use std::cell::Cell;

const INSERT_SIZES: [(usize, usize); 4] = [(1, 200), (10, 100), (100, 50), (1000, 20)];
const DELETE_TABLE_ROWS: i64 = 1000;

pub fn inserts(stores: &[Open], filter: &Filter) -> Result<Vec<Group>> {
    let mut groups = Vec::new();
    for (count, samples) in INSERT_SIZES {
        let batch = people(0..count as i64);
        if count > 1 {
            let title = format!("insert x{count}, one call per document");
            if filter.wants(&title) {
                groups.push(compare(
                    stores,
                    title,
                    samples,
                    |s| empty_table(s),
                    |s, table| s.insert_each(&table, &batch),
                )?);
            }
        }
        let title = match count {
            1 => "insert x1".to_string(),
            _ => format!("insert x{count}, one batch"),
        };
        if filter.wants(&title) {
            groups.push(compare(
                stores,
                title,
                samples,
                |s| empty_table(s),
                |s, table| s.insert_batch(&table, &batch),
            )?);
        }
    }
    Ok(groups)
}

/// Runs on the table the reads used, so it must come after them.
pub fn updates(stores: &[Open], filter: &Filter) -> Result<Vec<Group>> {
    let mut groups = Vec::new();
    let busiest = city(3);

    let title = "update one by _id";
    if filter.wants(title) {
        let id = Cell::new(0);
        groups.push(compare(
            stores,
            title,
            200,
            |_| Ok(()),
            |s, ()| {
                id.set((id.get() + 7919) % 10_000);
                expect(s.update_one(READ_TABLE, id.get())?, 1)
            },
        )?);
    }

    let title = "update many (500 of 10000)";
    if filter.wants(title) {
        groups.push(compare(
            stores,
            title,
            30,
            |_| Ok(()),
            |s, ()| expect(s.update_city(READ_TABLE, &busiest)?, 10_000 / CITIES),
        )?);
    }
    Ok(groups)
}

pub fn deletes(stores: &[Open], filter: &Filter) -> Result<Vec<Group>> {
    let mut groups = Vec::new();
    let setup = |s: &dyn crate::store::Store| table_of_people(s, DELETE_TABLE_ROWS);

    let title = "delete one by _id";
    if filter.wants(title) {
        groups.push(compare(stores, title, 50, setup, |s, table| {
            expect(s.delete_one(&table, 500)?, 1)
        })?);
    }

    let title = "delete many (50 of 1000)";
    if filter.wants(title) {
        let city = city(3);
        groups.push(compare(stores, title, 50, setup, |s, table| {
            expect(
                s.delete_city(&table, &city)?,
                DELETE_TABLE_ROWS as usize / CITIES,
            )
        })?);
    }
    Ok(groups)
}
