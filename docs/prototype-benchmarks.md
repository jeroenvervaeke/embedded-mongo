# Prototype benchmarks: embedded-mongodb and SQLite

These are the first numbers comparing embedded-mongodb with SQLite. They are prototype
measurements from one machine, taken with a library that is built for size. Read them as a rough
picture of where the engine stands, not as its performance ceiling.

## The engine under test

The benchmark uses the prebuilt native library that the repository downloads by default. It does
not build the engine from source.

| | |
| --- | --- |
| Release | `native-786c69e6ba17` |
| Built from repository commit | `8e40bdce72e8d159b0262351f9c8553ee66458db` |
| Asset | `libembedded_mongodb_native-aarch64-apple-darwin.so` |
| Asset SHA-256 | `188b6e862adbb8fb9f743408aed9631b782870ba1b8caa466b1c4299d4ddfa5d` |
| MongoDB source | `9dccc7bbb3d623bdc4a878b01be738d931549bb7` |

**This library is built for size, not for performance.** The build passes
`--//bazel/config:opt=size` (`-Os` instead of `-O2`), links with LTO, garbage-collects unused
sections and applies the patches in `patches/`, which remove the slot-based execution engine
(SBE), replication, sharding and the network stack. `docs/native-size-reduction.md` describes
each step. A build optimized for speed would likely be faster, and the classic execution engine
that remains after the SBE patch may be slower for some queries than the full server. This
benchmark does not measure either effect. Re-run it against a speed-optimized build before drawing
conclusions about the engine itself.

## Setup

| | |
| --- | --- |
| Date | 2026-12-21 |
| Machine | Apple M2 Max, 12 cores, macOS 27.2.1 |
| Rust | 1.100.1, `cargo bench` (release profile, thin LTO) |
| SQLite | `rusqlite` 0.37 with the bundled SQLite |

Every engine stores its data in files in its own temporary directory. SQLite runs on disk, never
in memory. There are three contestants:

- **embedded-mongodb**: the blocking `Client` with default options.
- **sqlite (default)**: `Connection::open` with no pragmas. The rollback journal syncs on every
  commit.
- **sqlite (wal)**: `journal_mode=WAL` and `synchronous=NORMAL`. This is the closest match to
  WiredTiger, which journals writes without syncing every commit.

## Method

- Each record is a `Person`: an integer id, a name, an age, a city, a score and a flag. The same
  deterministic data goes into every engine. The id is `_id` in MongoDB and the primary key in
  SQLite.
- The read benchmarks run on 10,000 people. Both engines index the primary key. A secondary index
  on `age` exists on both. Nothing else is indexed.
- Each benchmark runs 3 warm-up rounds and then 20 to 500 timed samples. The tables show the
  median. The program also prints the 95th percentile and a ratio to the fastest engine.
- Insert benchmarks write into a new, empty table or collection for every sample. Creating it is
  not timed. Update benchmarks run on the read table after the reads. Delete benchmarks fill a new
  table with 1,000 people for every sample, which is not timed.
- Reads deserialize into the same `Person` struct on both sides. Every benchmark checks how many
  records it returned or changed.
- The Rust API of embedded-mongodb has no update, delete or projection methods. The benchmark sends
  the `update`, `delete` and `find` (with projection) commands directly. Aggregations use
  `aggregate` with a pipeline, and SQLite runs the equivalent SQL.
- Opening and database size are measured first, with a separate engine per sample, because the
  process can hold only one embedded-mongodb client at a time.

## Results

Times are medians. Lower is better.

### Opening

| Benchmark | embedded-mongodb | sqlite (default) | sqlite (wal) |
| --- | ---: | ---: | ---: |
| Open a new database and create the first table | 110 ms | 0.87 ms | 1.07 ms |
| Open an existing database of 10,000 people | 90.7 ms | 0.11 ms | 0.56 ms |

### Inserts

| Benchmark | embedded-mongodb | sqlite (default) | sqlite (wal) |
| --- | ---: | ---: | ---: |
| x1 | 289 µs | 424 µs | 19.4 µs |
| x10, one call per document | 862 µs | 4.03 ms | 146 µs |
| x10, one batch | 235 µs | 469 µs | 21.5 µs |
| x100, one call per document | 2.99 ms | 41.0 ms | 1.54 ms |
| x100, one batch | 545 µs | 600 µs | 46.2 µs |
| x1000, one call per document | 14.0 ms | 448 ms | 16.0 ms |
| x1000, one batch | 1.95 ms | 1.05 ms | 448 µs |

A batch is one `insert_many` call for embedded-mongodb and one transaction for SQLite.

### Reads

| Benchmark | embedded-mongodb | sqlite (default) | sqlite (wal) |
| --- | ---: | ---: | ---: |
| Find one by `_id` | 15.5 µs | 5.3 µs | 1.5 µs |
| Find many, no index (500 of 10,000) | 2.20 ms | 432 µs | 379 µs |
| Find many, indexed (about 167 of 10,000) | 300 µs | 147 µs | 47.9 µs |
| Select all (10,000 documents) | 13.8 ms | 1.73 ms | 1.63 ms |
| Select names only (500 of 10,000) | 1.86 ms | 375 µs | 329 µs |
| Aggregate: group by city | 4.30 ms | 1.92 ms | 1.88 ms |
| Aggregate: filter and sum | 3.39 ms | 383 µs | 329 µs |
| Aggregate: top 10 by score | 2.63 ms | 390 µs | 380 µs |

### Updates and deletes

| Benchmark | embedded-mongodb | sqlite (default) | sqlite (wal) |
| --- | ---: | ---: | ---: |
| Update one by `_id` | 19.6 µs | 415 µs | 14.9 µs |
| Update many (500 of 10,000) | 3.20 ms | 362 µs | 343 µs |
| Delete one by `_id` | 49.9 µs | 429 µs | 17.5 µs |
| Delete many (50 of 1,000) | 649 µs | 725 µs | 139 µs |

### Database size

10,000 people and one secondary index.

| Engine | Open | After a clean close | Per document |
| --- | ---: | ---: | ---: |
| embedded-mongodb | 8.2 MiB | 9.3 MiB | 978 B |
| sqlite (default) | 472 KiB | 472 KiB | 48 B |
| sqlite (wal) | 523 KiB | 472 KiB | 48 B |

## Observations

- sqlite (wal) is the fastest in 18 of the 21 timed benchmarks, sqlite (default) in 2, and
  embedded-mongodb in 1 (x1000 inserts, one call per document, where sqlite (wal) is 1.1x slower).
- sqlite (default) is slow on writes that commit one at a time, because it syncs on every commit.
  embedded-mongodb is faster than it in all inserts except the x1000 batch, and in single updates
  and deletes.
- Compared with sqlite (wal), embedded-mongodb is 6x to 10x slower on single-document reads and
  filters, 2x to 10x slower on aggregations, and 8x slower when it selects every document. These
  gaps are the part most likely to change with a speed-optimized build.
- Opening takes about 100 ms for embedded-mongodb and under 1.1 ms for SQLite. This cost is paid
  once per process.
- embedded-mongodb stores the same data in about 20 times the space. The directory is larger
  after a clean close (9.3 MiB) than while open (8.2 MiB). This benchmark does not explain why.
- On one-call-per-document writes, embedded-mongodb and sqlite (wal) are within 1.1x to 1.9x of
  each other at 100 and 1,000 documents. SQLite pulls ahead when it can commit a whole batch in
  one transaction.

## Limitations

- One machine, one run per number. No confidence intervals.
- The selects that need the full result set pass through cursor batching in embedded-mongodb: the
  first batch holds 101 documents and the rest arrive through `getMore`. The projected select
  asks for the whole answer in one batch, the full select does not.
- The data set is small (10,000 small documents) and fits in cache on both engines. The benchmark
  says nothing about data larger than memory or about concurrent access.
- The durability settings of the engines are close but not identical. sqlite (wal) is the fairer
  comparison for writes, and sqlite (default) shows what an application gets without tuning.

## Reproducing

```sh
cargo bench --bench comparison                 # everything
cargo bench --bench comparison -- "find"       # titles containing "find"
```

The benchmark lives in `benches/comparison/`. The build must use the prebuilt library, so the
`mongo` submodule has to be at the commit named in `embedded-mongodb-sys/prebuilt.rs`, or the
build stops with a freshness error.
