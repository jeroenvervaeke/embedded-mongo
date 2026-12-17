# Where the native library's bytes go

The published `x86_64-unknown-linux-gnu` library is **40,654,808 bytes**. This document
measures where those bytes go.

All figures are bytes from the release `native-786c69e6ba17` (2026-12-16):

| Artifact | SHA-256 |
| --- | --- |
| `libembedded_mongodb_native-x86_64-unknown-linux-gnu.so` | `c432d3f7bc544ee6c6088e2fa734169b671af86715335b121df5b48d61fc1072` |
| `libembedded_mongodb_native-x86_64-unknown-linux-gnu.a` | `0185a5f1a2eb57554133cc183134a94d454dc5b6ec184507c45682059990dd24` |

The same release publishes 40,088,688 bytes for aarch64 Linux, 43,711,760 for aarch64 macOS,
51,337,216 for aarch64 Android and 50,856,896 for x86_64 Android. Those differ in ABI,
unwinding and runtime support. The feature attribution below is from x86_64 Linux.

Four byte counts appear in this document, and they are not interchangeable:

| Count | Artifact | What it is |
| ---: | --- | --- |
| 40,654,808 | Published `.so` | The release build, DT_RELR off and libstdc++ linked statically |
| 36,208,744 | Local relink | Same source, local GCC, DT_RELR on; used only to confirm the link inputs |
| 38,370,689 | Published `.a` | Alloc sections; the basis for feature attribution |
| 33,815,790 | Published `.so` | Same section classes as the 38,370,689 basis |

The published file is 4.4 MB larger than the local relink, and almost all of that is
`.rela.dyn`: 4.0 MB against 75 KB. The release leaves relative relocations unpacked to keep
the glibc 2.28 floor, and links libstdc++ statically so consumers do not need a
compiler-matching runtime.

## Method and limits

The `.so` is stripped, so its functions have no names. The published `.a` is a single
relocatable object with 275,437 section headers, of which 77,056 are individual `.text.*`
sections. Each section carries the symbol it implements and the exact size the compiler gave
it, which is what makes per-feature attribution possible.

The `.a` does not record which Bazel target produced each symbol. I recovered that from the
920 per-target LTO archives in the Bazel output tree: each archive's `.gnu.lto_*` sections
name the symbols its objects define. Joining those names to the `.a` attributed 24.2 MB of
38.4 MB. The remaining 14.2 MB is listed separately below.

A relink of the local objects with `-Wl,-Map` reproduced the local build byte for byte
(36,208,744 bytes), which confirms that the archive set and link flags used for target
attribution are the ones the local build used. It does not confirm the published bytes: those
come from the release build, which disables DT_RELR and links libstdc++ statically. The
feature table is measured from the published `.a`, and the target mapping from the local
archives of the same source tree. 76,756 of the published `.a`'s 120,110 symbols (64%) appear
in those archives. The map itself is unusable for target attribution because GCC's LTO
partitions the objects into 511 anonymous `ltrans` objects.

Limits of the numbers:

- 6.1 MB sits in merged sections that carry no symbol name, mostly string literals.
- 8.1 MB of symbols could not be matched to a target archive, including 3.8 MB of
  anonymous-namespace code inside `src/mongo`.
- The published `.so` is 10.6% smaller than the `.a` in the same section classes
  (33,815,790 against 37,818,877 bytes), because the final link runs `--gc-sections` and
  merges strings. Treat the feature bytes as upper bounds and their shares as the reliable
  number.

REA is the reverse-engineering MCP server this analysis was asked to use. Its native layout
provider reads section, symbol and relocation tables through a caller-supplied Python with
pwntools, pyelftools and Unicorn. It was not configured here, and no Ghidra or rizin provider
is registered, so it could not be used. Its absence does not weaken the size numbers: the
provider would report the same section and relocation tables that `readelf`, `nm` and
`objcopy` produced, and the feature attribution comes from the published `.a` and the link
inputs, not from decompilation. It would have added decompiled function bodies, which this
question does not need.

## Where the file goes

| Section | Bytes | Share |
| --- | ---: | ---: |
| `.text` | 21,885,940 | 53.8% |
| `.rodata` | 8,898,892 | 21.9% |
| `.rela.dyn` | 4,018,512 | 9.9% |
| `.eh_frame` + `.eh_frame_hdr` | 2,779,204 | 6.8% |
| `.data.rel.ro` | 1,559,368 | 3.8% |
| `.gcc_except_table` | 899,598 | 2.2% |
| `.data` | 571,992 | 1.4% |
| `.bss` (occupies no file space) | 591,368 | — |
| Dynamic symbols, PLT, GOT, hash, headers | 41,302 | 0.1% |

Some blocks in that table are not feature code:

- **`.rela.dyn` is 4.0 MB** because the release carries 167,438 dynamic relocations. Packing
  them with `-Wl,-z,pack-relative-relocs` cuts this to roughly 40 KB, but DT_RELR needs
  glibc 2.36 to load, and the published library promises 2.28.
- **Unwind and exception tables are 3.7 MB** (`.eh_frame`, `.eh_frame_hdr`,
  `.gcc_except_table`). MongoDB uses exceptions throughout. `-fno-asynchronous-unwind-tables`
  saved 131,072 bytes when it was tried in the earlier round recorded in
  `native-size-reduction.md`, and cost backtraces from signal handlers.
- **`.rodata` is 8.9 MB, and most of it is string data.** 3.25 MB of the strings is C++
  function signature text used in assertion messages, discussed below.

## Feature sizes

Bytes are text, read-only data, relocatable data, data, `.bss` and exception tables
attributed to each group. The table covers the 24.2 MB that could be assigned to a Bazel
target.

| Feature | Bytes | Share |
| --- | ---: | ---: |
| Query engine (parse, plan, execute) | 4,585,707 | 19.0% |
| Aggregation | 2,252,093 | 9.3% |
| WiredTiger | 1,593,395 | 6.6% |
| Commands, IDL and wire protocol | 1,557,771 | 6.4% |
| Storage layer and catalog | 1,507,955 | 6.2% |
| Decimal128 (Intel library) | 1,476,330 | 6.1% |
| Sharding | 1,361,829 | 5.6% |
| ICU (code and trimmed data) | 1,286,493 | 5.3% |
| Core runtime (BSON, util, base) | 1,129,494 | 4.7% |
| Replication | 935,361 | 3.9% |
| Auth and encryption | 932,079 | 3.9% |
| Core server (service context, options) | 617,324 | 2.6% |
| Indexes and index builds | 616,394 | 2.6% |
| SBE execution engine | 500,680 | 2.1% |
| Time zone data (timelib) | 473,507 | 2.0% |
| Timeseries | 466,933 | 1.9% |
| Networking, transport and client | 428,418 | 1.8% |
| Compression (zstd, snappy, zlib) | 380,022 | 1.6% |
| Change streams | 352,903 | 1.5% |
| Administration and validation | 337,008 | 1.4% |
| Sessions and transactions | 321,382 | 1.3% |
| Support libraries (boost, fmt, yaml, unwind, abseil) | 292,609 | 1.2% |
| Regex (PCRE2) | 271,686 | 1.1% |
| Geo indexes (S2) | 190,671 | 0.8% |
| Observability | 147,780 | 0.6% |
| Text indexes (stemmer) | 145,787 | 0.6% |

The groups follow source packages: `src/mongo/db/query` and `src/mongo/db/exec` are query
engine, `src/mongo/db/pipeline` is aggregation, `src/mongo/db/commands` is commands,
`src/mongo/bson/column` is timeseries, and `src/mongo/db/shard_role/shard_catalog` is storage
and catalog. Two target-level exceptions handle code that sits in a package of another
feature: `change_stream_pipeline` is split out of aggregation into change streams, and
`icu_init` is split out of `src/mongo/util` into ICU. The remaining `src/mongo/db` targets are
split by name: `query_exec` and `query_expressions` count as query engine, `commands` and
`dbcommands_idl` as commands, `fle_*` as encryption, `sbe_values_*` as SBE, and the rest as
core server.

The table measures what is still linked after the patches in `patches/`. The patches removed
parts of SBE, sharding, replication and networking, not all of each. SBE's stage builder and
planners are gone; the bytecode VM and the value representation remain. Sharding's runtime is
gone; `src/mongo/s` routing types and the shard-role plumbing remain. Replication's
coordinator implementation is replaced; the interface, mocks, oplog types and some helpers
remain. The socket stack is gone; client and executor leftovers remain. The cut table below
measures a further cut of what remains.

The earlier round's figures, 4.75 MB for SBE, 2.46 MB for sharding, 1.11 MB for replication
and 0.86 MB for networking, are what each patch removed from the build at that time. They are
not the size of the features in this table and they do not add to the table's rows.

## Largest individual targets

| Target | Package | Bytes | Code | Data |
| --- | --- | ---: | ---: | ---: |
| `wiredtiger` | `src/third_party/wiredtiger` | 1,584,724 | 1,524,715 | 60,009 |
| `intel_decimal128` | `src/third_party/IntelRDFPMathLib20U1` | 1,476,330 | 202,596 | 1,273,734 |
| `pipeline` | `src/mongo/db/pipeline` | 1,284,846 | 1,106,731 | 178,116 |
| `icu_init` | `src/mongo/util` | 809,034 | 2,275 | 806,758 |
| `base` | `src/mongo` | 692,389 | 476,985 | 215,404 |
| `query_exec` | `src/mongo/db` | 671,466 | 616,349 | 55,118 |
| `query_expressions` | `src/mongo/db` | 657,064 | 588,855 | 68,209 |
| `timelib` | `src/third_party/timelib` | 473,507 | 113,381 | 360,126 |
| `icu_common` | `src/third_party/icu4c-57.1/source` | 396,549 | 170,553 | 225,996 |
| `standalone` | `src/mongo/db/commands` | 395,377 | 326,406 | 68,971 |
| `accumulator` | `src/mongo/db/pipeline` | 368,550 | 327,169 | 41,381 |
| `storage_wiredtiger_core` | `src/mongo/db/storage/wiredtiger` | 347,189 | 317,800 | 29,389 |
| `zstd` | `src/third_party/zstandard` | 332,080 | 322,064 | 10,016 |
| `query_sbe` | `src/mongo/db/exec/sbe` | 330,721 | 313,785 | 16,936 |
| `change_stream_pipeline` | `src/mongo/db/pipeline` | 283,443 | 245,732 | 37,711 |
| `pcre2` | `src/third_party/pcre2` | 271,686 | 136,071 | 135,615 |
| `query_planner` | `src/mongo/db/query` | 238,941 | 226,670 | 12,272 |
| `commands` | `src/mongo/db` | 215,260 | 203,039 | 12,221 |
| `server_base` | `src/mongo/db` | 180,601 | 171,955 | 8,646 |
| `express_executor` | `src/mongo/db/exec/express` | 177,848 | 163,934 | 13,915 |
| `query_knobs` | `src/mongo/db/query` | 173,225 | 145,367 | 27,859 |
| `catalog_impl` | `src/mongo/db/shard_role/shard_catalog` | 168,331 | 152,740 | 15,591 |
| `core` | `src/mongo/db/commands` | 163,414 | 142,194 | 21,220 |
| `column` | `src/mongo/bson/column` | 157,654 | 124,517 | 33,137 |
| `write_ops_parsers` | `src/mongo/db/query/write_ops` | 151,979 | 145,150 | 6,829 |

## What is not in the feature table

| Block | Bytes | Why it is not attributed |
| --- | ---: | --- |
| Merged sections (mostly string literals) | 6,139,177 | `.rodata.str1.1` is one section; individual strings carry no target |
| Unmatched mongo code | 3,839,063 | Anonymous-namespace functions whose archive symbol did not match |
| Other unmatched symbols | 2,850,340 | absl, bsoncolumn, immer, timelib locals, template helpers |
| Static libstdc++ and C++ runtime | 1,013,345 | Linked from the compiler's library, not a Bazel target |
| Typeinfo and vtables | 269,346 | Compiler-emitted, no target identity |
| WiredTiger C symbols | 95,350 | Not matched to the WT archive |

The object also carries 2,848,024 bytes of `.eh_frame`, which is one merged section and sits
outside the 38.4 MB basis above.

The 3.2 MB of diagnostic strings inside `.rodata` deserves its own line. MongoDB passes
`std::source_location::current()` to every `uassert`, `massert` and `invariant` call. GCC
materializes the full function name, including template arguments, into read-only data at
each call site. In the published `.so`, 3,251,160 bytes of distinct strings match a C++
signature pattern, and 2,224,633 bytes of the string data contains `[with ...]` template
text. A string counts as a signature when it contains `[with `, or when it has `::` and `(`
and is longer than 40 characters. 16,580 relocations point at Mongo signatures and 16,708 at
Mongo source paths, which confirms that code references each counted string. The text alone
is 3,244,022 bytes of signatures plus 98,603 bytes of paths.

Removing `function_name()` from `MONGO_SOURCE_LOCATION()` should let the linker drop the
signature text and the 397,920 bytes of `.rela.dyn` entries that point at it. Dropping the
file paths as well removes another 98,603 bytes of text and 400,992 bytes of entries. The
assertion line number would remain, but the function and file names would not. I did not
build a patched library to confirm the drop; the string and relocation counts are the
evidence, and the linker's `--gc-sections` removes unreferenced sections.

The relocation saving does not stack with DT_RELR: packed relocations already reduce the whole
table to about 40 KB. After DT_RELR, the saving is the string text alone.

## Candidate cuts

The first three rows do not remove a feature.

| Cut | Bytes | Constraint |
| --- | ---: | --- |
| Pack relocations (DT_RELR) | ~4,000,000 | Requires glibc 2.36 instead of 2.28 |
| Drop `source_location` function names | ~3,250,000 | Assertion messages lose the function name; adds 398,000 without DT_RELR |
| Drop static libstdc++ | ~1,000,000 | Host needs a libstdc++ as new as the build compiler |
| Aggregation pipeline | 2,250,000 | No `aggregate`; `find` still works |
| Decimal128 | 1,480,000 | No Decimal128 type or arithmetic |
| Sharding | 1,360,000 | `CollectionMetadata` is built on `ChunkManager` |
| ICU collation and normalization | 1,290,000 | No collation, SASLprep or X.509 DN normalization |
| Replication | 940,000 | Oplog types are used by the write path; only the rest goes |
| Auth and encryption | 930,000 | No auth, SASL or FLE |
| SBE | 500,000 | The classic engine runs the same queries; needs `internalQueryFrameworkControl=forceClassicEngine` |
| Time zone data | 470,000 | No time zone database |
| Timeseries | 470,000 | No timeseries collections |
| Networking leftovers | 430,000 | Already mostly removed; the rest is referenced by cut paths |
| Change streams | 350,000 | Already unsupported by the bindings |
| Administration and validation | 340,000 | No `validate`, no admission control |
| Sessions and transactions | 320,000 | Session plumbing is used by commands |
| Regex | 270,000 | No `$regex` |
| Geo indexes | 190,000 | No `2dsphere` |
| Text indexes | 150,000 | No text index |

Bytes is the full size of the group. Where the constraint column says the cut is partial,
the achievable saving is lower.

Engine-wide blocks:

- `.eh_frame` and `.gcc_except_table` are 3.7 MB and exist because the engine uses exceptions.
- The remaining string data is about 2.7 MB in the object and holds field names, command
  names and error text.
- The query engine is 4.6 MB and handles `find` through the planner, matcher and executor.
- WiredTiger and its adapter are 1.9 MB and store the collection data.
- Static initialization is about 1.9 MB of `.text.startup` constructors, one per command and
  service. Those bytes are inside the 24.2 MB feature table. The objects the constructors
  keep alive are larger: the earlier round measured 18 MB of them.

## Reproducing the measurement

```sh
# Per-function sizes from the published static archive.
ar x libembedded_mongodb_native-x86_64-unknown-linux-gnu.a
readelf -SW embedded_mongodb_native.o

# Confirm the local link inputs reproduce the local build. This produces 36,208,744
# bytes with DT_RELR on, not the published 40,654,808. Retarget the output first,
# because the params file points at the Bazel output and would overwrite it.
cd ~/.cache/bazel/_bazel_$USER/*/execroot/_main
P=$(find bazel-out -name 'libembedded_mongodb_native.so-0.params' | head -1)
cp "$P" /tmp/probe.params
sed -i 's|^bazel-out/.*libembedded_mongodb_native.so$|/tmp/probe.so|' /tmp/probe.params
g++ @/tmp/probe.params

# The per-target archives are the .lo inputs in that params file.
grep '\.lo$' "$P" | sort -u > /tmp/archives.txt
```

The join used a one-off script, not a tool committed to the repository. It has three steps.
For each archive in `/tmp/archives.txt`, read the `.gnu.lto_*` section names of every member;
strip the `.gnu.lto_` prefix and the trailing `.<n>.<hash>`; that is the set of symbols the
target defines. From the extracted `.a`, take the name and size of every `.text.*`,
`.rodata.*`, `.data.rel.ro.*`, `.data.*`, `.bss.*` and `.gcc_except_table.*` section. Join the
two on the symbol name, split each size evenly when a symbol is defined by more than one
target, and sum by target.
