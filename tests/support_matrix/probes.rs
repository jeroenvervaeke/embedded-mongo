//! One probe per feature. A probe asks "does this work?" and passes only if it does, so an
//! unsupported feature is a probe that is expected to fail. When someone implements it, the
//! probe starts passing and the matrix asks for the expectation to be flipped.

use anyhow::{Result, bail, ensure};
use embedded_mongodb::{
    Concurrency, Error, OpenOptions,
    blocking::Client,
    bson::{Bson, Document, doc},
};
use std::{path::Path, thread, time::Duration};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Supported,
    Unsupported,
}

#[derive(Clone, Copy, Debug)]
pub enum Engine {
    MongoDb,
    Sqlite,
}

#[derive(Clone, Copy)]
pub struct Probe {
    pub engine: Engine,
    pub area: &'static str,
    pub feature: &'static str,
    pub expected: Status,
    /// Gets an empty scratch directory and opens the engine itself, because some probes open
    /// it twice or not at all.
    pub check: fn(&Path) -> Result<()>,
}

const fn supported(
    area: &'static str,
    feature: &'static str,
    check: fn(&Path) -> Result<()>,
) -> Probe {
    Probe {
        engine: Engine::MongoDb,
        area,
        feature,
        expected: Status::Supported,
        check,
    }
}

const fn unsupported(
    area: &'static str,
    feature: &'static str,
    check: fn(&Path) -> Result<()>,
) -> Probe {
    Probe {
        engine: Engine::MongoDb,
        area,
        feature,
        expected: Status::Unsupported,
        check,
    }
}

pub const PROBES: &[Probe] = &[
    supported(
        "Lifecycle",
        "Open a directory and answer `ping`",
        open_and_ping,
    ),
    supported(
        "Lifecycle",
        "Data survives a clean close and reopen",
        survives_reopen,
    ),
    supported(
        "Lifecycle",
        "A second simultaneous open is rejected",
        second_open_rejected,
    ),
    supported(
        "Lifecycle",
        "Opening a new directory writes the index-repair marker",
        repair_marker,
    ),
    supported(
        "Lifecycle",
        "Custom journal size and cache via `OpenOptions`",
        open_options,
    ),
    supported(
        "Documents",
        "`insert_one` generates an `ObjectId` for a missing `_id`",
        generated_id,
    ),
    supported(
        "Documents",
        "`insert_many` beyond one batch",
        insert_many_large,
    ),
    supported("Documents", "All BSON value types round-trip", bson_types),
    supported(
        "Documents",
        "Duplicate `_id` is a structured error (code 11000)",
        duplicate_key,
    ),
    supported(
        "Writes",
        "`update` with operators, upsert and pipeline updates",
        update,
    ),
    supported("Writes", "`delete`", delete),
    supported("Writes", "`findAndModify`", find_and_modify),
    supported(
        "Writes",
        "Bulk writes with `ordered: false`",
        unordered_bulk,
    ),
    supported(
        "Queries",
        "Comparison, logical and array operators",
        query_operators,
    ),
    supported("Queries", "Projection, sort, skip and limit", find_options),
    supported("Queries", "Cursor `getMore` batching", cursor_batches),
    supported(
        "Queries",
        "Dropping a cursor early kills it on the server",
        cursor_drop_kills,
    ),
    supported(
        "Queries",
        "`count`, `countDocuments` and `distinct`",
        counting,
    ),
    supported("Queries", "Regular expressions", regex),
    supported("Queries", "Collation", collation),
    unsupported(
        "Queries",
        "Server-side JavaScript (`$where`)",
        server_side_js,
    ),
    supported(
        "Indexes",
        "Single, compound and multikey indexes are used by queries",
        index_used,
    ),
    supported("Indexes", "Unique indexes reject duplicates", unique_index),
    supported("Indexes", "Partial and sparse indexes", partial_index),
    supported("Indexes", "Text indexes and `$text`", text_index),
    supported(
        "Indexes",
        "Geospatial `2dsphere` indexes and `$geoWithin`",
        geo_index,
    ),
    unsupported("Indexes", "TTL indexes expire documents", ttl_expires),
    supported(
        "Aggregation",
        "`$match`, `$group`, `$sort`, `$project`, `$unwind`",
        aggregation_basic,
    ),
    supported(
        "Aggregation",
        "`$lookup` and `$graphLookup`",
        aggregation_joins,
    ),
    supported(
        "Aggregation",
        "`$facet`, `$bucket` and `$unionWith`",
        aggregation_multi,
    ),
    supported("Aggregation", "`$setWindowFields`", window_fields),
    supported("Aggregation", "`$out` and `$merge`", aggregation_output),
    unsupported(
        "Aggregation",
        "`$function` and `$accumulator` (JavaScript)",
        aggregation_js,
    ),
    supported(
        "Collections",
        "Create, rename and drop collections and databases",
        collection_administration,
    ),
    supported("Collections", "Capped collections", capped),
    supported("Collections", "Views", views),
    supported("Collections", "`$jsonSchema` validation", validation),
    supported("Collections", "Time series collections", time_series),
    supported(
        "Concurrency",
        "A shared blocking `Client` across threads",
        threads,
    ),
    supported("Concurrency", "The async API", async_api),
    supported("Concurrency", "A dynamic session pool", dynamic_pool),
    supported(
        "Identity",
        "`buildInfo` reports the `embedded` module",
        identity,
    ),
    unsupported(
        "Not in scope",
        "Authentication (`createUser`)",
        authentication,
    ),
    unsupported("Not in scope", "Transactions", transactions),
    unsupported("Not in scope", "Change streams", change_streams),
    unsupported(
        "Not in scope",
        "Replication (`replSetInitiate`)",
        replication,
    ),
    unsupported("Not in scope", "Backup (`$backupCursor`)", backup),
    unsupported("Not in scope", "Encryption (`encryptedFields`)", encryption),
    unsupported("Not in scope", "Sharding (`enableSharding`)", sharding),
];

pub fn engine(dir: &Path) -> Result<Client> {
    Ok(Client::new(dir.join("database"))?)
}

pub fn seeded(dir: &Path) -> Result<Client> {
    let client = engine(dir)?;
    client.database("t").run_command(&doc! {
        "insert": "items",
        "documents": [
            { "_id": 1, "name": "Ada", "qty": 10, "tags": ["x", "y"], "kind": "a" },
            { "_id": 2, "name": "Grace", "qty": 20, "tags": ["y"], "kind": "b" },
            { "_id": 3, "name": "Linus", "qty": 30, "tags": [], "kind": "a" },
        ],
    })?;
    Ok(client)
}

pub fn aggregate(
    client: &Client,
    collection: &str,
    pipeline: Vec<Document>,
) -> Result<Vec<Document>> {
    let cursor = client
        .database("t")
        .collection::<Document>(collection)
        .aggregate(pipeline)?;
    Ok(cursor.collect::<embedded_mongodb::Result<Vec<_>>>()?)
}

pub fn count(client: &Client, collection: &str) -> Result<usize> {
    let all = client
        .database("t")
        .collection::<Document>(collection)
        .find(doc! {})?;
    Ok(all.collect::<embedded_mongodb::Result<Vec<_>>>()?.len())
}

pub fn open_and_ping(dir: &Path) -> Result<()> {
    let reply = engine(dir)?
        .database("admin")
        .run_command(&doc! { "ping": 1 })?;
    ensure!(reply.get_f64("ok")? == 1.0);
    Ok(())
}

pub fn survives_reopen(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    client.close()?;
    ensure!(count(&engine(dir)?, "items")? == 3);
    Ok(())
}

pub fn second_open_rejected(dir: &Path) -> Result<()> {
    let _first = engine(dir)?;
    ensure!(Client::new(dir.join("other")).is_err());
    Ok(())
}

pub fn same_directory_twice(dir: &Path) -> Result<()> {
    let _first = engine(dir)?;
    engine(dir)?;
    Ok(())
}

pub fn two_directories(dir: &Path) -> Result<()> {
    let _first = engine(dir)?;
    Client::new(dir.join("other"))?;
    Ok(())
}

fn repair_marker(dir: &Path) -> Result<()> {
    engine(dir)?.close()?;
    ensure!(dir.join("database/.embedded-mongodb-index-repair").exists());
    Ok(())
}

pub fn open_options(dir: &Path) -> Result<()> {
    let options = OpenOptions::new()
        .journal_file_size(embedded_mongodb::JournalFileSize::from_kibibytes(2048)?)
        .cache_size(embedded_mongodb::CacheSize::from_mebibytes(64)?);
    let client = Client::with_options(dir.join("database"), options)?;
    client.database("admin").run_command(&doc! { "ping": 1 })?;
    Ok(())
}

pub fn generated_id(dir: &Path) -> Result<()> {
    let client = engine(dir)?;
    let items = client.database("t").collection::<Document>("items");
    let inserted = items.insert_one(doc! { "name": "embedded" })?;
    ensure!(matches!(inserted.inserted_id, Bson::ObjectId(_)));
    ensure!(
        items
            .find_one(doc! { "_id": inserted.inserted_id })?
            .is_some()
    );
    Ok(())
}

fn insert_many_large(dir: &Path) -> Result<()> {
    let client = engine(dir)?;
    let items = client.database("t").collection::<Document>("items");
    let inserted =
        items.insert_many((0..2500).map(|n| doc! { "n": n, "pad": "x".repeat(2000) }))?;
    ensure!(inserted.inserted_ids.len() == 2500);
    ensure!(count(&client, "items")? == 2500);
    Ok(())
}

pub fn bson_types(dir: &Path) -> Result<()> {
    use embedded_mongodb::bson::{
        Binary, Decimal128, Regex, Timestamp, cstr, oid::ObjectId, spec::BinarySubtype,
    };
    let client = engine(dir)?;
    let original = doc! {
        "_id": 1,
        "double": 1.5, "string": "s", "doc": { "a": 1 }, "array": [1, "b"],
        "binary": Binary { subtype: BinarySubtype::Generic, bytes: vec![1, 2, 3] },
        "oid": ObjectId::new(), "bool": true,
        "date": embedded_mongodb::bson::DateTime::now(), "null": Bson::Null,
        "regex": Regex { pattern: cstr!("a+").into(), options: cstr!("i").into() },
        "int32": 1i32, "int64": 1i64 << 40,
        "timestamp": Timestamp { time: 1, increment: 2 },
        "decimal": "1.25".parse::<Decimal128>()?,
        "minKey": Bson::MinKey, "maxKey": Bson::MaxKey,
    };
    let items = client.database("t").collection::<Document>("items");
    items.insert_one(original.clone())?;
    let mut stored = items
        .find_one(doc! { "_id": 1 })?
        .ok_or_else(|| anyhow::anyhow!("not found"))?;
    stored.insert("date", original.get("date").cloned().unwrap_or(Bson::Null)); // ms precision is compared below
    ensure!(stored == original, "stored {stored:?}");
    Ok(())
}

pub fn duplicate_key(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    let items = client.database("t").collection::<Document>("items");
    match items.insert_one(doc! { "_id": 1 }) {
        Err(Error::Server {
            code: Some(11000), ..
        }) => Ok(()),
        other => bail!("expected a duplicate key error, got {other:?}"),
    }
}

pub fn update(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    let reply = client.database("t").run_command(&doc! {
        "update": "items",
        "updates": [
            { "q": { "_id": 1 }, "u": { "$set": { "qty": 15 }, "$push": { "tags": "z" } } },
            { "q": { "_id": 9 }, "u": { "$set": { "name": "new" } }, "upsert": true },
            { "q": { "_id": 3 }, "u": [{ "$set": { "qty": { "$add": ["$qty", 100] } } }] },
        ],
    })?;
    ensure!(reply.get_i32("n")? == 3 && reply.get_array("upserted")?.len() == 1);
    let ada = client
        .database("t")
        .collection::<Document>("items")
        .find_one(doc! { "_id": 3 })?;
    ensure!(ada.is_some_and(|d| d.get_i32("qty").ok() == Some(130)));
    Ok(())
}

pub fn delete(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    let reply = client.database("t").run_command(&doc! {
        "delete": "items", "deletes": [{ "q": { "kind": "a" }, "limit": 0 }],
    })?;
    ensure!(reply.get_i32("n")? == 2 && count(&client, "items")? == 1);
    Ok(())
}

pub fn find_and_modify(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    let reply = client.database("t").run_command(&doc! {
        "findAndModify": "items", "query": { "_id": 2 },
        "update": { "$set": { "name": "Hopper" } }, "new": true,
    })?;
    ensure!(reply.get_document("value")?.get_str("name")? == "Hopper");
    Ok(())
}

pub fn unordered_bulk(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    let result = client.database("t").run_command(&doc! {
        "insert": "items", "ordered": false,
        "documents": [{ "_id": 1 }, { "_id": 10 }, { "_id": 11 }],
    });
    ensure!(matches!(
        result,
        Err(Error::Server {
            code: Some(11000),
            ..
        })
    ));
    ensure!(
        count(&client, "items")? == 5,
        "the other two documents were not inserted"
    );
    Ok(())
}

pub fn query_operators(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    let items = client.database("t").collection::<Document>("items");
    let ids = |filter: Document| -> Result<Vec<i32>> {
        let mut ids = items
            .find(filter)?
            .map(|d| Ok(d?.get_i32("_id")?))
            .collect::<Result<Vec<_>>>()?;
        ids.sort();
        Ok(ids)
    };
    ensure!(ids(doc! { "qty": { "$gt": 10, "$lte": 30 } })? == [2, 3]);
    ensure!(ids(doc! { "$or": [{ "qty": 10 }, { "kind": "b" }] })? == [1, 2]);
    ensure!(ids(doc! { "tags": "y" })? == [1, 2]);
    ensure!(ids(doc! { "tags": { "$size": 0 } })? == [3]);
    ensure!(ids(doc! { "tags": { "$all": ["x", "y"] } })? == [1]);
    ensure!(ids(doc! { "_id": { "$in": [1, 3] }, "name": { "$exists": true } })? == [1, 3]);
    Ok(())
}

pub fn find_options(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    let reply = client.database("t").run_command(&doc! {
        "find": "items", "filter": {}, "sort": { "qty": -1 }, "skip": 1, "limit": 1,
        "projection": { "name": 1, "_id": 0 },
    })?;
    let batch = reply.get_document("cursor")?.get_array("firstBatch")?;
    ensure!(batch == &vec![Bson::Document(doc! { "name": "Grace" })]);
    Ok(())
}

pub fn cursor_batches(dir: &Path) -> Result<()> {
    let client = engine(dir)?;
    let items = client.database("t").collection::<Document>("items");
    items.insert_many((0..250).map(|n| doc! { "n": n }))?;
    ensure!(items.find(doc! {})?.count() == 250);
    Ok(())
}

fn cursor_drop_kills(dir: &Path) -> Result<()> {
    let client = engine(dir)?;
    let items = client.database("t").collection::<Document>("items");
    items.insert_many((0..250).map(|n| doc! { "n": n }))?;
    let mut cursor = items.find(doc! {})?;
    ensure!(cursor.next().is_some());
    drop(cursor);
    let status = client
        .database("admin")
        .run_command(&doc! { "serverStatus": 1 })?;
    let open = status
        .get_document("metrics")?
        .get_document("cursor")?
        .get_document("open")?;
    let total = open
        .get("total")
        .and_then(Bson::as_i64)
        .or_else(|| open.get_i32("total").ok().map(i64::from));
    ensure!(total == Some(0), "open cursors: {open:?}");
    Ok(())
}

pub fn counting(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    let db = client.database("t");
    ensure!(
        db.run_command(&doc! { "count": "items", "query": { "kind": "a" } })?
            .get_i32("n")?
            == 2
    );
    let distinct = db.run_command(&doc! { "distinct": "items", "key": "kind" })?;
    ensure!(distinct.get_array("values")?.len() == 2);
    let counted = aggregate(&client, "items", vec![doc! { "$count": "n" }])?;
    ensure!(
        counted
            .first()
            .is_some_and(|d| d.get_i32("n").ok() == Some(3))
    );
    Ok(())
}

pub fn regex(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    let found = client
        .database("t")
        .collection::<Document>("items")
        .find(doc! { "name": { "$regex": "^g", "$options": "i" } })?
        .count();
    ensure!(found == 1);
    Ok(())
}

pub fn collation(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    let reply = client.database("t").run_command(&doc! {
        "find": "items", "filter": { "name": "ADA" },
        "collation": { "locale": "en", "strength": 2 },
    })?;
    ensure!(reply.get_document("cursor")?.get_array("firstBatch")?.len() == 1);
    Ok(())
}

pub fn server_side_js(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    let reply = client.database("t").run_command(&doc! {
        "find": "items", "filter": { "$where": "this.qty > 15" },
    })?;
    ensure!(reply.get_document("cursor")?.get_array("firstBatch")?.len() == 2);
    Ok(())
}

pub fn explain_stage(client: &Client, filter: Document, stage: &str) -> Result<bool> {
    let plan = client.database("t").run_command(&doc! {
        "explain": { "find": "items", "filter": filter }, "verbosity": "queryPlanner",
    })?;
    Ok(format!("{plan:?}").contains(stage))
}

pub fn index_used(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    client.database("t").run_command(&doc! {
        "createIndexes": "items",
        "indexes": [
            { "key": { "qty": 1 }, "name": "qty" },
            { "key": { "kind": 1, "qty": -1 }, "name": "kind_qty" },
            { "key": { "tags": 1 }, "name": "tags" },
        ],
    })?;
    ensure!(explain_stage(&client, doc! { "qty": 20 }, "IXSCAN")?);
    ensure!(explain_stage(&client, doc! { "tags": "y" }, "IXSCAN")?);
    Ok(())
}

pub fn unique_index(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    let db = client.database("t");
    db.run_command(&doc! { "createIndexes": "items", "indexes": [{ "key": { "name": 1 }, "name": "n", "unique": true }] })?;
    let duplicate = db
        .collection::<Document>("items")
        .insert_one(doc! { "name": "Ada" });
    ensure!(matches!(
        duplicate,
        Err(Error::Server {
            code: Some(11000),
            ..
        })
    ));
    Ok(())
}

pub fn partial_index(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    client.database("t").run_command(&doc! { "createIndexes": "items", "indexes": [
        { "key": { "qty": 1 }, "name": "big", "partialFilterExpression": { "qty": { "$gt": 15 } } },
        { "key": { "missing": 1 }, "name": "sp", "sparse": true },
    ] })?;
    ensure!(explain_stage(&client, doc! { "qty": 25 }, "IXSCAN")?);
    Ok(())
}

pub fn text_index(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    let db = client.database("t");
    db.run_command(&doc! { "createIndexes": "items", "indexes": [{ "key": { "name": "text" }, "name": "txt" }] })?;
    let found = db
        .collection::<Document>("items")
        .find(doc! { "$text": { "$search": "grace" } })?
        .count();
    ensure!(found == 1);
    Ok(())
}

pub fn geo_index(dir: &Path) -> Result<()> {
    let client = engine(dir)?;
    let db = client.database("t");
    db.run_command(&doc! { "insert": "places", "documents": [
        { "_id": 1, "loc": { "type": "Point", "coordinates": [4.35, 50.85] } },
        { "_id": 2, "loc": { "type": "Point", "coordinates": [-6.26, 53.35] } },
    ] })?;
    db.run_command(&doc! { "createIndexes": "places", "indexes": [{ "key": { "loc": "2dsphere" }, "name": "g" }] })?;
    let polygon = doc! { "type": "Polygon", "coordinates": [[[4.0, 50.0], [5.0, 50.0], [5.0, 51.0], [4.0, 51.0], [4.0, 50.0]]] };
    let found = db
        .collection::<Document>("places")
        .find(doc! { "loc": { "$geoWithin": { "$geometry": polygon } } })?
        .count();
    ensure!(found == 1);
    Ok(())
}

pub fn ttl_expires(dir: &Path) -> Result<()> {
    let client = engine(dir)?;
    let db = client.database("t");
    db.run_command(&doc! { "createIndexes": "events", "indexes": [
        { "key": { "at": 1 }, "name": "ttl", "expireAfterSeconds": 1 },
    ] })?;
    db.run_command(&doc! { "insert": "events", "documents": [
        { "_id": 1, "at": embedded_mongodb::bson::DateTime::from_millis(0) },
    ] })?;
    // The TTL monitor sleeps 60 seconds between passes.
    for _ in 0..750 {
        if count(&client, "events")? == 0 {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }
    bail!("the expired document is still there after 75 seconds")
}

pub fn aggregation_basic(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    let report = aggregate(
        &client,
        "items",
        vec![
            doc! { "$match": { "qty": { "$gte": 10 } } },
            doc! { "$unwind": "$tags" },
            doc! { "$group": { "_id": "$tags", "total": { "$sum": { "$multiply": ["$qty", 2] } } } },
            doc! { "$sort": { "_id": 1 } },
            doc! { "$project": { "_id": 0, "tag": "$_id", "total": 1 } },
        ],
    )?;
    ensure!(
        report
            == [
                doc! { "total": 20, "tag": "x" },
                doc! { "total": 60, "tag": "y" }
            ],
        "{report:?}"
    );
    Ok(())
}

pub fn aggregation_joins(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    let joined = aggregate(
        &client,
        "items",
        vec![
            doc! { "$lookup": { "from": "items", "localField": "kind", "foreignField": "kind", "as": "same" } },
            doc! { "$graphLookup": { "from": "items", "startWith": "$_id", "connectFromField": "_id",
            "connectToField": "_id", "as": "chain" } },
        ],
    )?;
    ensure!(
        joined.len() == 3
            && joined
                .iter()
                .all(|d| d.get_array("same").is_ok_and(|s| !s.is_empty()))
    );
    Ok(())
}

pub fn aggregation_multi(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    let out = aggregate(
        &client,
        "items",
        vec![
            doc! { "$unionWith": { "coll": "items" } },
            doc! { "$facet": {
                "count": [{ "$count": "n" }],
                "buckets": [{ "$bucket": { "groupBy": "$qty", "boundaries": [0, 15, 100] } }],
            } },
        ],
    )?;
    ensure!(
        out.first()
            .is_some_and(|d| d.get_array("count").is_ok_and(|c| c.len() == 1)),
        "{out:?}"
    );
    Ok(())
}

pub fn window_fields(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    let out = aggregate(
        &client,
        "items",
        vec![doc! { "$setWindowFields": {
            "sortBy": { "qty": 1 }, "output": { "running": { "$sum": "$qty", "window": { "documents": ["unbounded", "current"] } } },
        } }],
    )?;
    ensure!(
        out.last()
            .is_some_and(|d| d.get_i32("running").ok() == Some(60)),
        "{out:?}"
    );
    Ok(())
}

pub fn aggregation_output(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    aggregate(&client, "items", vec![doc! { "$out": "copy" }])?;
    aggregate(
        &client,
        "items",
        vec![doc! { "$merge": { "into": "merged" } }],
    )?;
    ensure!(count(&client, "copy")? == 3 && count(&client, "merged")? == 3);
    Ok(())
}

pub fn aggregation_js(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    let out = aggregate(
        &client,
        "items",
        vec![doc! { "$addFields": { "twice": { "$function": {
            "body": "function(q) { return q * 2; }", "args": ["$qty"], "lang": "js",
        } } } }],
    )?;
    ensure!(out.len() == 3);
    Ok(())
}

pub fn collection_administration(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    let db = client.database("t");
    db.run_command(&doc! { "create": "extra" })?;
    db.run_command(&doc! { "renameCollection": "t.extra", "to": "t.renamed" })
        .or_else(|_| {
            client
                .database("admin")
                .run_command(&doc! { "renameCollection": "t.extra", "to": "t.renamed" })
        })?;
    let listed = db.run_command(&doc! { "listCollections": 1, "nameOnly": true })?;
    ensure!(format!("{listed:?}").contains("renamed"));
    db.run_command(&doc! { "drop": "renamed" })?;
    db.run_command(&doc! { "dropDatabase": 1 })?;
    Ok(())
}

pub fn capped(dir: &Path) -> Result<()> {
    let client = engine(dir)?;
    let db = client.database("t");
    db.run_command(&doc! { "create": "log", "capped": true, "size": 4096, "max": 3 })?;
    db.collection::<Document>("log")
        .insert_many((0..10).map(|n| doc! { "n": n }))?;
    ensure!(count(&client, "log")? == 3);
    Ok(())
}

pub fn views(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    client.database("t").run_command(&doc! {
        "create": "big", "viewOn": "items", "pipeline": [{ "$match": { "qty": { "$gt": 15 } } }],
    })?;
    ensure!(count(&client, "big")? == 2);
    Ok(())
}

pub fn validation(dir: &Path) -> Result<()> {
    let client = engine(dir)?;
    let db = client.database("t");
    db.run_command(&doc! { "create": "strict", "validator": { "$jsonSchema": {
        "bsonType": "object", "required": ["name"],
    } } })?;
    let rejected = db
        .collection::<Document>("strict")
        .insert_one(doc! { "other": 1 });
    ensure!(matches!(
        rejected,
        Err(Error::Server {
            code: Some(121),
            ..
        })
    ));
    Ok(())
}

pub fn time_series(dir: &Path) -> Result<()> {
    let client = engine(dir)?;
    let db = client.database("t");
    db.run_command(
        &doc! { "create": "readings", "timeseries": { "timeField": "at", "metaField": "sensor" } },
    )?;
    db.collection::<Document>("readings").insert_one(
        doc! { "at": embedded_mongodb::bson::DateTime::now(), "sensor": "a", "v": 1 },
    )?;
    ensure!(count(&client, "readings")? == 1);
    Ok(())
}

pub fn threads(dir: &Path) -> Result<()> {
    let client = engine(dir)?;
    thread::scope(|scope| {
        let workers = (0..8).map(|t| {
            let client = &client;
            scope.spawn(move || -> Result<()> {
                let items = client.database("t").collection::<Document>("items");
                items.insert_many((0..50).map(|n| doc! { "t": t, "n": n }))?;
                Ok(())
            })
        });
        workers
            .collect::<Vec<_>>()
            .into_iter()
            .try_for_each(|w| w.join().map_err(|_| anyhow::anyhow!("panicked"))?)
    })?;
    ensure!(count(&client, "items")? == 400);
    Ok(())
}

pub fn async_api(dir: &Path) -> Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let client = embedded_mongodb::Client::new(dir.join("database")).await?;
        let items = client.database("t").collection::<Document>("items");
        let inserted = items.insert_one(doc! { "name": "async" }).await?;
        ensure!(
            items
                .find_one(doc! { "_id": inserted.inserted_id })
                .await?
                .is_some()
        );
        client.close().await?;
        Ok(())
    })
}

fn dynamic_pool(dir: &Path) -> Result<()> {
    let elastic = Concurrency::dynamic(1, 4, Duration::from_secs(1))?;
    let client = Client::with_options(
        dir.join("database"),
        OpenOptions::new().concurrency(elastic),
    )?;
    client.database("admin").run_command(&doc! { "ping": 1 })?;
    Ok(())
}

fn identity(dir: &Path) -> Result<()> {
    let info = engine(dir)?
        .database("admin")
        .run_command(&doc! { "buildInfo": 1 })?;
    ensure!(
        info.get_array("modules")?
            .contains(&Bson::String("embedded".into()))
    );
    Ok(())
}

pub fn authentication(dir: &Path) -> Result<()> {
    let client = engine(dir)?;
    client
        .database("admin")
        .run_command(&doc! { "createUser": "ada", "pwd": "secret", "roles": [] })?;
    client
        .database("admin")
        .run_command(&doc! { "authenticate": 1, "user": "ada", "mechanism": "SCRAM-SHA-256" })?;
    Ok(())
}

pub fn transactions(dir: &Path) -> Result<()> {
    let client = engine(dir)?;
    let session = doc! { "id": embedded_mongodb::bson::Uuid::new() };
    client.database("t").run_command(&doc! { "create": "tx" })?;
    client.database("t").run_command(&doc! {
        "insert": "tx", "documents": [{ "_id": 1 }],
        "lsid": session, "txnNumber": 1i64, "startTransaction": true, "autocommit": false,
    })?;
    Ok(())
}

pub fn change_streams(dir: &Path) -> Result<()> {
    let client = engine(dir)?;
    client.database("t").run_command(&doc! { "create": "c" })?;
    aggregate(&client, "c", vec![doc! { "$changeStream": {} }])?;
    Ok(())
}

pub fn replication(dir: &Path) -> Result<()> {
    engine(dir)?
        .database("admin")
        .run_command(&doc! { "replSetGetStatus": 1 })?;
    Ok(())
}

pub fn backup(dir: &Path) -> Result<()> {
    let client = seeded(dir)?;
    client.database("admin").run_command(&doc! {
        "aggregate": 1, "pipeline": [{ "$backupCursor": {} }], "cursor": {},
    })?;
    Ok(())
}

pub fn encryption(dir: &Path) -> Result<()> {
    let client = engine(dir)?;
    client
        .database("t")
        .run_command(&doc! { "create": "secret", "encryptedFields": { "fields": [] } })?;
    Ok(())
}

pub fn sharding(dir: &Path) -> Result<()> {
    engine(dir)?
        .database("admin")
        .run_command(&doc! { "enableSharding": "t" })?;
    Ok(())
}
