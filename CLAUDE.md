# Agent instructions

Read `CONTRIBUTING.md` before changing the engine, `patches/`, the workflows or
`embedded-mongodb-sys/prebuilt.rs`.

- **Squash merges strand the prebuilt manifest.** When a PR that ran `native.yml` with
  `publish=true` is squash-merged, `prebuilt.rs` on master names a `SOURCE_COMMIT` that only
  exists on the PR branch, and `ci.yml`'s `prebuilt-freshness` job fails on master. Right
  after such a merge, open a follow-up PR that points the manifest at the squash commit,
  following "After squash-merging a PR that published an engine" in `CONTRIBUTING.md`. A
  merge is not done until master's `ci.yml` is green.
- **Never edit `prebuilt.rs` by hand.** Regenerate it with `scripts/write-prebuilt-manifest`.
- **Rust is pinned** in `rust-toolchain.toml`. Bump it on purpose, and run the full suite
  on the new version before you do.
