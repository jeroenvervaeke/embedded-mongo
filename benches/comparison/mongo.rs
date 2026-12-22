use crate::{person::Person, store::Store};
use anyhow::{Result, anyhow};
use embedded_mongodb::{
    blocking::Client,
    bson::{Document, doc},
};
use std::path::Path;

pub struct Mongo {
    client: Client,
}

impl Mongo {
    pub fn open(directory: &Path) -> Result<Self> {
        Ok(Self {
            client: Client::new(directory)?,
        })
    }

    /// Runs `update` or `delete` and answers the `n` it reports.
    fn affected(&self, command: Document) -> Result<usize> {
        let response = self.client.database("bench").run_command(&command)?;
        Ok(usize::try_from(response.get_i32("n")?)?)
    }

    fn people(&self, table: &str) -> embedded_mongodb::blocking::Collection<'_, Person> {
        self.client.database("bench").collection(table)
    }

    fn documents(&self, table: &str) -> embedded_mongodb::blocking::Collection<'_, Document> {
        self.client.database("bench").collection(table)
    }
}

impl Store for Mongo {
    fn close(self: Box<Self>) -> Result<()> {
        Ok(self.client.close()?)
    }

    fn create_table(&self, table: &str) -> Result<()> {
        self.client
            .database("bench")
            .run_command(&doc! { "create": table })?;
        Ok(())
    }

    fn insert_each(&self, table: &str, people: &[Person]) -> Result<()> {
        let collection = self.people(table);
        for person in people {
            collection.insert_one(person)?;
        }
        Ok(())
    }

    fn insert_batch(&self, table: &str, people: &[Person]) -> Result<()> {
        self.people(table).insert_many(people)?;
        Ok(())
    }

    fn index_age(&self, table: &str) -> Result<()> {
        let command = doc! {
            "createIndexes": table,
            "indexes": [{ "key": { "age": 1 }, "name": "age_1" }],
        };
        self.client.database("bench").run_command(&command)?;
        Ok(())
    }

    fn find_by_id(&self, table: &str, id: i64) -> Result<Option<Person>> {
        Ok(self.people(table).find_one(doc! { "_id": id })?)
    }

    fn find_by_city(&self, table: &str, city: &str) -> Result<Vec<Person>> {
        Ok(self
            .people(table)
            .find(doc! { "city": city })?
            .try_collect()?)
    }

    fn find_by_age(&self, table: &str, age: i64) -> Result<Vec<Person>> {
        Ok(self
            .people(table)
            .find(doc! { "age": age })?
            .try_collect()?)
    }

    fn group_by_city(&self, table: &str) -> Result<usize> {
        let pipeline = [doc! {
            "$group": { "_id": "$city", "count": { "$sum": 1 }, "average": { "$avg": "$score" } }
        }];
        Ok(self
            .documents(table)
            .aggregate(pipeline)?
            .try_collect()?
            .len())
    }

    fn sum_active(&self, table: &str) -> Result<f64> {
        let pipeline = [
            doc! { "$match": { "active": true } },
            doc! { "$group": { "_id": null, "total": { "$sum": "$score" } } },
        ];
        let rows = self.documents(table).aggregate(pipeline)?.try_collect()?;
        rows.first()
            .ok_or_else(|| anyhow!("sum_active returned no rows"))?
            .get_f64("total")
            .map_err(Into::into)
    }

    fn top_scores(&self, table: &str) -> Result<Vec<i64>> {
        let pipeline = [
            doc! { "$sort": { "score": -1, "_id": 1 } },
            doc! { "$limit": 10 },
            doc! { "$project": { "_id": 1 } },
        ];
        let rows = self.documents(table).aggregate(pipeline)?.try_collect()?;
        rows.iter().map(|row| Ok(row.get_i64("_id")?)).collect()
    }

    fn select_all(&self, table: &str) -> Result<usize> {
        Ok(self.people(table).find(doc! {})?.try_collect()?.len())
    }

    /// A `find` with a projection, like `SELECT name`. The collection API's `find` takes only a
    /// filter, so this sends the command itself. The batch size is large enough that the whole
    /// answer arrives in the first batch, as SQLite hands over its rows without a round trip.
    fn select_names(&self, table: &str, city: &str) -> Result<usize> {
        let response = self.client.database("bench").run_command(&doc! {
            "find": table,
            "filter": { "city": city },
            "projection": { "name": 1, "_id": 0 },
            "batchSize": 10_000,
        })?;
        let batch = response.get_document("cursor")?.get_array("firstBatch")?;
        Ok(batch.len())
    }

    fn update_one(&self, table: &str, id: i64) -> Result<usize> {
        self.affected(doc! {
            "update": table,
            "updates": [{ "q": { "_id": id }, "u": { "$set": { "score": 1.5 } } }],
        })
    }

    fn update_city(&self, table: &str, city: &str) -> Result<usize> {
        self.affected(doc! {
            "update": table,
            "updates": [{ "q": { "city": city }, "u": { "$set": { "active": false } }, "multi": true }],
        })
    }

    fn delete_one(&self, table: &str, id: i64) -> Result<usize> {
        self.affected(doc! {
            "delete": table,
            "deletes": [{ "q": { "_id": id }, "limit": 1 }],
        })
    }

    fn delete_city(&self, table: &str, city: &str) -> Result<usize> {
        self.affected(doc! {
            "delete": table,
            "deletes": [{ "q": { "city": city }, "limit": 0 }],
        })
    }
}
