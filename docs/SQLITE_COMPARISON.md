# Features compared with SQLite

`UPDATE_SUPPORT_REPORT=1 cargo test --test support_matrix` generates this file. Do not edit it by hand.

Yes and No are the results of probes that run against embedded-mongodb and against the SQLite
bundled with `rusqlite`. That build includes the JSON functions, FTS5 and R-Tree. The text after them names what
provides the feature, or what the probe tried. A dash means that the engine has no command or
syntax for a probe to try, so nothing was run.

## Deployment

| Feature | embedded-mongodb | SQLite |
| --- | --- | --- |
| Runs in the application process, data in local files | Yes: a directory | Yes: a file |
| In-memory database | — | Yes: `:memory:` |
| Open the same database twice | No: a second `Client` on the same directory is rejected | Yes: a second connection |
| Open two databases at once | No: a `Client` on a second directory is rejected | Yes: a second connection |
| Read-only open | — | Yes: `SQLITE_OPEN_READ_ONLY` |
| Query several databases in one statement | No: `$lookup` from another database is rejected | Yes: `ATTACH` |

## Data model

| Feature | embedded-mongodb | SQLite |
| --- | --- | --- |
| Generated IDs | Yes: `ObjectId` | Yes: `INTEGER PRIMARY KEY` |
| Binary data | Yes: BSON binary | Yes: `BLOB` |
| Write without declaring a schema | Yes: collections | No: `INSERT` into an undeclared table |
| Nested objects and arrays | Yes: BSON documents | Yes: JSON functions |
| Date and decimal column types | Yes: BSON types | No: `STRICT` tables reject `DATETIME` and `DECIMAL` |
| Schema validation | Yes: `$jsonSchema` | Yes: `CHECK` constraints |
| Computed fields | Yes: `$addFields` | Yes: generated columns |
| Rename and drop tables or collections | Yes: collection commands | Yes: `ALTER TABLE`, `DROP TABLE` |
| Foreign keys | — | Yes: `REFERENCES` |
| Values larger than 16 MB | No: documents are limited to 16 MB | Yes: limit of 1 GB by default |
| 64-bit integers | Yes: `long` | Yes: `INTEGER` |
| Default values | — | Yes: `DEFAULT` |
| Required values | Yes: `required` in `$jsonSchema` | Yes: `NOT NULL` |
| Enforced value types | Yes: `bsonType` in `$jsonSchema` | Yes: `STRICT` tables |
| Cascading deletes | — | Yes: `ON DELETE CASCADE` |
| Composite primary key | Yes: compound `_id` | Yes: `PRIMARY KEY (a, b)` |
| Table clustered on its primary key | Yes: clustered collections | Yes: `WITHOUT ROWID` |
| Change the schema rules of existing data | No: `collMod` is rejected | Yes: `ADD COLUMN`; constraints on old columns cannot be changed |
| Rename a field or column | Yes: `$rename` | Yes: `RENAME COLUMN` |
| Inspect and convert types | Yes: `$type`, `$toString` | Yes: `typeof`, `CAST` |

## Queries

| Feature | embedded-mongodb | SQLite |
| --- | --- | --- |
| Filter, sort and paginate | Yes: `find` | Yes: `SELECT` |
| Group and aggregate | Yes: aggregation pipeline | Yes: `GROUP BY` |
| Joins | Yes: `$lookup` | Yes: `JOIN` |
| Recursive traversal | Yes: `$graphLookup` | Yes: `WITH RECURSIVE` |
| Window functions | Yes: `$setWindowFields` | Yes: `OVER` |
| Regular expressions | Yes: `$regex` | No: `REGEXP` needs a function from the application |
| Case-insensitive comparison | Yes: ICU collations | Yes: `NOCASE`, ASCII only |
| Combine the results of two queries | Yes: `$unionWith` | Yes: `UNION` |
| Store query results | Yes: `$out`, `$merge` | Yes: `CREATE TABLE ... AS SELECT` |
| Stream large results | Yes: cursors | Yes: row iteration |
| Explain a query plan | Yes: `explain` | Yes: `EXPLAIN QUERY PLAN` |
| Functions written by the application | No: `$function` (JavaScript) is rejected | Yes: functions registered from Rust |
| Views | Yes: views | Yes: `CREATE VIEW` |
| Match on array contents | Yes: `$elemMatch` | Yes: `json_each` |
| Subqueries | Yes: `$lookup` with a pipeline | Yes: correlated subqueries |
| Subtract one result set from another | — | Yes: `EXCEPT` |
| Left outer join | Yes: `$lookup` keeps unmatched documents | Yes: `LEFT JOIN` |
| Full outer join | — | Yes: `FULL JOIN` |
| Conditional expressions | Yes: `$cond` | Yes: `CASE` |
| String functions | Yes: string operators | Yes: string functions |
| Date arithmetic | Yes: `$dateAdd` | Yes: date functions on text or numbers |
| Time zones by name | Yes: `timezone` option | No: `datetime` does not recognise a zone name |
| Mathematical functions | Yes: `$sqrt` | No: `sqrt` is not in the build |
| Bit operations | Yes: `$bitsAllSet` | Yes: `&` |
| Random sample | Yes: `$sample` | Yes: `ORDER BY random()` |
| Force the use of an index | Yes: `hint` | Yes: `INDEXED BY` |
| Query parameters | Yes: BSON filters are data | Yes: bound parameters |

## Aggregation

| Feature | embedded-mongodb | SQLite |
| --- | --- | --- |
| Filter groups | Yes: `$match` after `$group` | Yes: `HAVING` |
| Distinct values | Yes: `distinct` | Yes: `DISTINCT` |
| Collect group values into an array | Yes: `$push` | Yes: `json_group_array` |
| Expand arrays into rows | Yes: `$unwind` | Yes: `json_each` |
| Standard deviation | Yes: `$stdDevPop` | No: `stddev` is not built in |
| Median and percentiles | Yes: `$median` | No: `median` is not built in |
| First or top values per group | Yes: `$top` | Yes: window functions |
| Several aggregations in one query | Yes: `$facet` | Yes: subqueries or `FILTER` |
| Histogram buckets | Yes: `$bucket` | Yes: `GROUP BY` an expression |
| Fill gaps in a series | Yes: `$densify` | Yes: recursive CTE |
| Refresh a stored result incrementally | Yes: `$merge` | Yes: `INSERT ... SELECT ... ON CONFLICT` |

## Text search

| Feature | embedded-mongodb | SQLite |
| --- | --- | --- |
| Word stemming | Yes: text index | Yes: `porter` tokenizer |
| Phrases and excluded words | Yes: `$text` phrases and `-` | Yes: phrases and `NOT` |
| Relevance ranking | Yes: `textScore` | Yes: `bm25` |
| Prefix search | No: `$text` matches whole words only | Yes: `fox*` |
| Highlighted matches | — | Yes: `highlight` |
| Sounds-like matching | — | Yes: `soundex` |

## Writes

| Feature | embedded-mongodb | SQLite |
| --- | --- | --- |
| Upsert | Yes: `upsert` | Yes: `ON CONFLICT` |
| Return the row or document that was changed | Yes: `findAndModify` | Yes: `RETURNING` |
| Bulk writes that continue past a duplicate | Yes: `ordered: false` | Yes: `INSERT OR IGNORE` |
| Multi-statement transactions | No: `startTransaction` is rejected | Yes: `BEGIN`, `ROLLBACK` |
| Triggers | — | Yes: `CREATE TRIGGER` |
| Change notifications | No: `$changeStream` is rejected | Yes: update hook, same connection |
| Update or delete many at once | Yes: `multi`, `limit: 0` | Yes: `WHERE` |
| Arithmetic updates | Yes: `$inc` | Yes: `SET qty = qty + 5` |
| Update part of a nested value | Yes: dotted paths | Yes: `json_set` |
| Add to and remove from arrays | Yes: `$push`, `$pull` | Yes: `json_insert`, `json_remove` |
| Update selected array elements | Yes: `arrayFilters` | — |
| Replace a whole row or document | Yes: replacement updates | Yes: `REPLACE` |
| Update from another table or collection | Yes: `$merge` | Yes: `UPDATE ... FROM` |
| A failed multi-row write changes nothing | No: earlier documents of the batch stay | Yes: statements are atomic |
| Savepoints | — | Yes: `SAVEPOINT` |
| Choose durability per write | Yes: write concern `j` | Yes: `PRAGMA synchronous`, per connection |

## Indexes

| Feature | embedded-mongodb | SQLite |
| --- | --- | --- |
| Secondary and compound indexes | Yes: indexes | Yes: `CREATE INDEX` |
| Index on a nested field | Yes: dotted field path | Yes: expression index on `json_extract` |
| Index on every element of an array | Yes: multikey indexes | — |
| Unique indexes | Yes: `unique` | Yes: `UNIQUE` |
| Partial indexes | Yes: `partialFilterExpression` | Yes: `WHERE` on the index |
| Full-text search | Yes: text indexes | Yes: FTS5 |
| Index on fields that are not known in advance | Yes: wildcard index | — |
| Vector search | No: `$vectorSearch` is rejected | — |
| Automatic expiry | No: a TTL index is accepted, nothing expires | — |
| Covering index | Yes: index-only plans | Yes: the query plan reports a covering index |
| Index used for sorting | Yes: indexed sort | Yes: indexed `ORDER BY` |
| Case-insensitive index | Yes: index `collation` | Yes: `COLLATE NOCASE`, ASCII only |
| Hashed index | Yes: `hashed` | — |
| List and drop indexes | Yes: `listIndexes`, `dropIndexes` | Yes: `PRAGMA index_list`, `DROP INDEX` |
| Hide an index from the planner | No: `collMod` is rejected | — |
| Planner statistics | — | Yes: `ANALYZE` |

## Geospatial

| Feature | embedded-mongodb | SQLite |
| --- | --- | --- |
| Spatial index | Yes: `2dsphere` | Yes: R-Tree |
| GeoJSON geometry | Yes: points, lines and polygons | No: `geopoly_json` is not in the build |
| Points inside a rectangle | Yes: `$geoWithin` | Yes: R-Tree range query |
| Points inside a polygon | Yes: `$geoWithin` | No: `geopoly` is not in the build |
| Shapes that intersect | Yes: `$geoIntersects` | Yes: bounding boxes only |
| Nearest first, within a distance | Yes: `$near` | No: no math functions to compute a distance |
| Distance returned with each result | Yes: `$geoNear` | No: no math functions to compute a distance |

## Concurrency

| Feature | embedded-mongodb | SQLite |
| --- | --- | --- |
| Reads while a write is in progress | Yes: WiredTiger | Yes: WAL mode |
| Two write transactions open at once | — | No: the second gets `SQLITE_BUSY` |
| Consistent snapshot across several queries | No: a transaction with read concern `snapshot` is rejected | Yes: read transaction in WAL mode |
| Time limit on a query | Yes: `maxTimeMS` | Yes: progress handler |

## Storage

| Feature | embedded-mongodb | SQLite |
| --- | --- | --- |
| Size-bounded tables or collections | Yes: capped collections | — |
| Time series storage | Yes: time series collections | — |
| Integrity check | Yes: `validate` | Yes: `PRAGMA integrity_check` |
| Tune cache and journal size | Yes: `OpenOptions` | Yes: `PRAGMA` |
| Online backup | No: `$backupCursor` is rejected | Yes: `VACUUM INTO` |
| Encryption at rest | No: `encryptedFields` is rejected | No: `PRAGMA key` is accepted, data stays in plain text |
| Reclaim free space | No: `compact` is rejected | Yes: `VACUUM` |
| Data compression | Yes: `zstd` block compression | — |
| Size statistics | Yes: `dbStats` | Yes: `dbstat` |
| Flush to disk on demand | Yes: `fsync` | Yes: `wal_checkpoint` |

## Observability

| Feature | embedded-mongodb | SQLite |
| --- | --- | --- |
| Engine logs | Yes: `tracing` events | Yes: `sqlite3_log` callback |
| Trace every statement | No: `profile` is rejected | Yes: trace hooks |
| Runtime metrics | Yes: `serverStatus` | Yes: `sqlite3_db_status` |
| List running operations | Yes: `currentOp` | — |

## Programming

| Feature | embedded-mongodb | SQLite |
| --- | --- | --- |
| Writes from several threads | Yes: a shared `Client` | Yes: a connection per thread, one writer at a time |
| Async API | Yes: `Client` | — |
| Commit and rollback hooks | — | Yes: commit hooks |
| Custom aggregate functions | No: `$accumulator` (JavaScript) is rejected | Yes: aggregates registered from Rust |
| Custom collations | — | Yes: collations registered from Rust |
| Typed records | Yes: Serde collections | — |

## Server features

| Feature | embedded-mongodb | SQLite |
| --- | --- | --- |
| Users and authentication | No: `createUser` is rejected | — |
| Replication | No: `replSetGetStatus` is rejected | — |
| Sharding | No: `enableSharding` is rejected | — |
| Restrict what a statement may do | — | Yes: authorizer callback |

## Not compared

- Speed and database size. See [prototype-benchmarks.md](prototype-benchmarks.md).
- Language bindings, platforms, maturity, licensing and support.
- Crash recovery, large data sets and access from several processes.
- SQLite extensions that the bundled build leaves out.
