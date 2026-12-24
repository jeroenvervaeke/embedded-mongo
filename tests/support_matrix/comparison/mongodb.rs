//! MongoDB probes for comparison rows that the support matrix has no probe for.

use crate::probes::{aggregate, engine, explain_stage, seeded};
use anyhow::{Result, ensure};
use embedded_mongodb::{
    Error,
    blocking::Client,
    bson::{Bson, Document, doc},
};
use serde::{Deserialize, Serialize};
use std::{
    io,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
};

pub fn computed_field(dir: &Path) -> Result<()> {
    let out = aggregate(
        &seeded(dir)?,
        "items",
        vec![
            doc! { "$match": { "_id": 1 } },
            doc! { "$addFields": { "twice": { "$multiply": ["$qty", 2] } } },
        ],
    )?;
    ensure!(
        out.first()
            .is_some_and(|d| d.get_i32("twice").ok() == Some(20))
    );
    Ok(())
}

pub fn nested_index(dir: &Path) -> Result<()> {
    let client = engine(dir)?;
    create_index(&client, "items", doc! { "a.city": 1 })?;
    ensure!(explain_stage(&client, doc! { "a.city": "x" }, "IXSCAN")?);
    Ok(())
}

pub fn wildcard_index(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    create_index(&client, "items", doc! { "$**": 1 })?;
    ensure!(explain_stage(&client, doc! { "name": "Ada" }, "IXSCAN")?);
    Ok(())
}

pub fn vector_search(dir: &Path) -> Result<()> {
    aggregate(
        &seeded(dir)?,
        "items",
        vec![doc! { "$vectorSearch": {
            "index": "v", "path": "v", "queryVector": [1.0, 0.0], "numCandidates": 1, "limit": 1,
        } }],
    )?;
    Ok(())
}

pub fn geojson(dir: &Path) -> Result<()> {
    let client = places(dir)?;
    client.database("t").run_command(&doc! { "insert": "places", "documents": [
        { "_id": 10, "loc": { "type": "LineString", "coordinates": [[0.0, 0.0], [1.0, 1.0]] } },
        { "_id": 11, "loc": { "type": "Polygon", "coordinates": [[[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [0.0, 0.0]]] } },
    ] })?;
    ensure!(crate::probes::count(&client, "places")? == 4);
    Ok(())
}

pub fn inside_polygon(dir: &Path) -> Result<()> {
    let triangle = doc! { "type": "Polygon", "coordinates": [[[4.0, 50.0], [5.0, 50.0], [4.0, 52.0], [4.0, 50.0]]] };
    let found = ids(
        &places(dir)?,
        doc! { "loc": { "$geoWithin": { "$geometry": triangle } } },
    )?;
    ensure!(found == [1], "{found:?}");
    Ok(())
}

pub fn intersects(dir: &Path) -> Result<()> {
    let client = places(dir)?;
    client.database("t").run_command(&doc! { "insert": "places", "documents": [
        { "_id": 3, "loc": { "type": "LineString", "coordinates": [[10.0, 0.0], [12.0, 2.0]] } },
    ] })?;
    let line = doc! { "type": "LineString", "coordinates": [[10.0, 2.0], [12.0, 0.0]] };
    let found = ids(
        &client,
        doc! { "loc": { "$geoIntersects": { "$geometry": line } } },
    )?;
    ensure!(found == [3], "{found:?}");
    Ok(())
}

pub fn near(dir: &Path) -> Result<()> {
    let found = ids(
        &places(dir)?,
        doc! { "loc": { "$near": { "$geometry": brussels(), "$maxDistance": 1_000_000 } } },
    )?;
    ensure!(found == [1, 2], "{found:?}");
    Ok(())
}

pub fn geo_near(dir: &Path) -> Result<()> {
    let out = aggregate(
        &places(dir)?,
        "places",
        vec![
            doc! { "$geoNear": { "near": brussels(), "distanceField": "meters", "spherical": true } },
        ],
    )?;
    let meters = out
        .iter()
        .map(|d| d.get_f64("meters"))
        .collect::<Result<Vec<_>, _>>()?;
    ensure!(meters.len() == 2 && meters[1] > 700_000.0, "{meters:?}");
    Ok(())
}

pub fn validate(dir: &Path) -> Result<()> {
    let reply = seeded(dir)?
        .database("t")
        .run_command(&doc! { "validate": "items" })?;
    ensure!(reply.get_bool("valid")?);
    Ok(())
}

pub fn large_value(dir: &Path) -> Result<()> {
    let client = engine(dir)?;
    client
        .database("t")
        .collection::<Document>("big")
        .insert_one(doc! { "v": "x".repeat(20_000_000) })?;
    Ok(())
}

pub fn typed_field(dir: &Path) -> Result<()> {
    let client = engine(dir)?;
    let db = client.database("t");
    db.run_command(&doc! { "create": "typed", "validator": {
        "$jsonSchema": { "properties": { "a": { "bsonType": "int" } } },
    } })?;
    let rejected = db
        .collection::<Document>("typed")
        .insert_one(doc! { "a": "x" });
    ensure!(matches!(
        rejected,
        Err(Error::Server {
            code: Some(121),
            ..
        })
    ));
    Ok(())
}

pub fn sample(dir: &Path) -> Result<()> {
    let out = aggregate(
        &seeded(dir)?,
        "items",
        vec![doc! { "$sample": { "size": 2 } }],
    )?;
    ensure!(out.len() == 2);
    Ok(())
}

pub fn hint(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    create_index(&client, "items", doc! { "qty": 1 })?;
    accepted(&client, doc! { "find": "items", "hint": "probed" })
}

pub fn stemming(dir: &Path) -> Result<()> {
    text_finds(dir, "fox", &[1])
}

pub fn phrase(dir: &Path) -> Result<()> {
    text_finds(dir, "\"quick brown\" -lazy", &[1])
}

pub fn prefix(dir: &Path) -> Result<()> {
    text_finds(dir, "qui", &[1])
}

pub fn text_score(dir: &Path) -> Result<()> {
    let client = articles(dir)?;
    let out = aggregate(
        &client,
        "articles",
        vec![
            doc! { "$match": { "$text": { "$search": "fox" } } },
            doc! { "$project": { "score": { "$meta": "textScore" } } },
        ],
    )?;
    ensure!(out.first().is_some_and(|d| d.get_f64("score").is_ok()));
    Ok(())
}

pub fn array_filters(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    client
        .database("t")
        .run_command(&doc! { "update": "items", "updates": [{
            "q": { "_id": 1 },
            "u": { "$set": { "tags.$[t]": "z" } },
            "arrayFilters": [{ "t": "y" }],
        }] })?;
    ensure!(item_ids(&client, "items", doc! { "tags": ["x", "z"] })? == [1]);
    Ok(())
}

pub fn batch_is_atomic(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    let result = client.database("t").run_command(&doc! {
        "insert": "items", "documents": [{ "_id": 10 }, { "_id": 1 }],
    });
    ensure!(result.is_err(), "the duplicate was accepted");
    ensure!(
        crate::probes::count(&client, "items")? == 3,
        "the first document stayed"
    );
    Ok(())
}

pub fn covered(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    create_index(&client, "items", doc! { "qty": 1 })?;
    let plan = client.database("t").run_command(&doc! { "explain": {
        "find": "items", "filter": { "qty": { "$gt": 0 } }, "projection": { "qty": 1, "_id": 0 },
    } })?;
    let plan = format!("{:?}", plan.get_document("queryPlanner")?);
    ensure!(plan.contains("IXSCAN") && !plan.contains("FETCH"), "{plan}");
    Ok(())
}

pub fn indexed_sort(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    create_index(&client, "items", doc! { "qty": 1 })?;
    let plan = client.database("t").run_command(&doc! {
        "explain": { "find": "items", "sort": { "qty": 1 } },
    })?;
    let plan = format!("{:?}", plan.get_document("queryPlanner")?);
    ensure!(plan.contains("IXSCAN") && !plan.contains("SORT"), "{plan}");
    Ok(())
}

pub fn drop_index(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    create_index(&client, "items", doc! { "qty": 1 })?;
    accepted(&client, doc! { "dropIndexes": "items", "index": "probed" })?;
    let listed = client
        .database("t")
        .run_command(&doc! { "listIndexes": "items" })?;
    ensure!(
        listed
            .get_document("cursor")?
            .get_array("firstBatch")?
            .len()
            == 1
    );
    Ok(())
}

pub fn hidden_index(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    create_index(&client, "items", doc! { "qty": 1 })?;
    accepted(
        &client,
        doc! { "collMod": "items", "index": { "name": "probed", "hidden": true } },
    )?;
    ensure!(!explain_stage(&client, doc! { "qty": 20 }, "IXSCAN")?);
    Ok(())
}

pub fn time_limit(dir: &Path) -> Result<()> {
    let client = engine(dir)?;
    let items = client.database("t").collection::<Document>("items");
    items.insert_many((0..2000).map(|n| doc! { "n": n }))?;
    let slow = client.database("t").run_command(&doc! {
        "aggregate": "items", "cursor": {}, "maxTimeMS": 1,
        "pipeline": [
            { "$lookup": { "from": "items", "pipeline": [{ "$match": {} }], "as": "all" } },
            { "$count": "n" },
        ],
    });
    ensure!(
        matches!(slow, Err(Error::Server { code: Some(50), .. })),
        "{slow:?}"
    );
    Ok(())
}

/// Reads ten times while another thread is writing without pause.
pub fn read_during_writes(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    let stop = AtomicBool::new(false);
    let written = AtomicUsize::new(0);
    thread::scope(|scope| {
        let writer = scope.spawn(|| -> Result<()> {
            let log = client.database("t").collection::<Document>("log");
            while !stop.load(Ordering::SeqCst) {
                log.insert_one(doc! {})?;
                written.fetch_add(1, Ordering::SeqCst);
            }
            Ok(())
        });
        let reads = (0..10).try_for_each(|_| -> Result<()> {
            let before = written.load(Ordering::SeqCst);
            while written.load(Ordering::SeqCst) == before && !writer.is_finished() {
                thread::yield_now();
            }
            ensure!(crate::probes::count(&client, "items")? == 3);
            Ok(())
        });
        stop.store(true, Ordering::SeqCst);
        writer.join().map_err(|_| anyhow::anyhow!("panicked"))??;
        reads
    })
}

pub fn fsync(dir: &Path) -> Result<()> {
    admin(dir, doc! { "fsync": 1 })
}

pub fn current_op(dir: &Path) -> Result<()> {
    admin(dir, doc! { "currentOp": 1 })
}

pub fn logs(dir: &Path) -> Result<()> {
    let buffer = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&buffer);
    tracing_subscriber::fmt()
        .with_writer(move || Sink(Arc::clone(&sink)))
        .init();
    engine(dir)?.close()?;
    let written = buffer.lock().map_err(|_| anyhow::anyhow!("poisoned"))?;
    ensure!(String::from_utf8_lossy(&written).contains("embedded_mongodb::mongo"));
    Ok(())
}

pub fn typed_records(dir: &Path) -> Result<()> {
    #[derive(Serialize, Deserialize, PartialEq, Debug)]
    struct Item {
        name: String,
    }
    let client = engine(dir)?;
    let items = client.database("t").collection::<Item>("items");
    let item = Item { name: "Ada".into() };
    items.insert_one(&item)?;
    ensure!(items.find_one(doc! {})? == Some(item));
    Ok(())
}

struct Sink(Arc<Mutex<Vec<u8>>>);

impl io::Write for Sink {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if let Ok(mut buffer) = self.0.lock() {
            buffer.extend_from_slice(bytes);
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn admin(dir: &Path, command: Document) -> Result<()> {
    engine(dir)?.database("admin").run_command(&command)?;
    Ok(())
}

fn accepted(client: &Client, command: Document) -> Result<()> {
    client.database("t").run_command(&command)?;
    Ok(())
}

fn text_finds(dir: &Path, search: &str, want: &[i32]) -> Result<()> {
    let found = item_ids(
        &articles(dir)?,
        "articles",
        doc! { "$text": { "$search": search } },
    )?;
    ensure!(found == want, "{found:?}");
    Ok(())
}

fn articles(dir: &Path) -> Result<Client> {
    let client = engine(dir)?;
    client
        .database("t")
        .run_command(&doc! { "insert": "articles", "documents": [
            { "_id": 1, "body": "the quick brown foxes" },
            { "_id": 2, "body": "lazy dogs" },
        ] })?;
    create_index(&client, "articles", doc! { "body": "text" })?;
    Ok(client)
}

/// Runs `pipeline` on the seeded items and expects its first result to be `want`.
pub fn yields(dir: &Path, pipeline: Vec<Document>, want: Document) -> Result<()> {
    let out = aggregate(&seeded(dir)?, "items", pipeline)?;
    ensure!(out.first() == Some(&want), "{out:?}");
    Ok(())
}

/// Expects `filter` to match exactly the seeded items numbered `want`.
pub fn matches(dir: &Path, filter: Document, want: &[i32]) -> Result<()> {
    let mut found = item_ids(&seeded(dir)?, "items", filter)?;
    found.sort_unstable();
    ensure!(found == want, "{found:?}");
    Ok(())
}

/// Applies `update` to item 1 and expects the document to then match `after`.
pub fn updates(dir: &Path, update: Document, after: Document) -> Result<()> {
    let client = seeded(dir)?;
    client.database("t").run_command(&doc! {
        "update": "items", "updates": [{ "q": { "_id": 1 }, "u": update }],
    })?;
    let mut filter = after;
    filter.insert("_id", 1);
    ensure!(item_ids(&client, "items", filter)? == [1]);
    Ok(())
}

/// Runs a command on the seeded database and requires it to succeed.
pub fn accepts(dir: &Path, command: Document) -> Result<()> {
    seeded(dir)?.database("t").run_command(&command)?;
    Ok(())
}

/// Brussels and Dublin, with a spatial index.
fn places(dir: &Path) -> Result<Client> {
    let client = engine(dir)?;
    client
        .database("t")
        .run_command(&doc! { "insert": "places", "documents": [
            { "_id": 1, "loc": { "type": "Point", "coordinates": [4.35, 50.85] } },
            { "_id": 2, "loc": { "type": "Point", "coordinates": [-6.26, 53.35] } },
        ] })?;
    create_index(&client, "places", doc! { "loc": "2dsphere" })?;
    Ok(client)
}

fn brussels() -> Document {
    doc! { "type": "Point", "coordinates": [4.35, 50.85] }
}

fn create_index(client: &Client, collection: &str, key: Document) -> Result<()> {
    client.database("t").run_command(&doc! {
        "createIndexes": collection, "indexes": [{ "key": key, "name": "probed" }],
    })?;
    Ok(())
}

fn ids(client: &Client, filter: Document) -> Result<Vec<i32>> {
    item_ids(client, "places", filter)
}

fn item_ids(client: &Client, collection: &str, filter: Document) -> Result<Vec<i32>> {
    client
        .database("t")
        .collection::<Document>(collection)
        .find(filter)?
        .map(|document| match document?.get("_id") {
            Some(Bson::Int32(id)) => Ok(*id),
            other => anyhow::bail!("unexpected _id {other:?}"),
        })
        .collect()
}
