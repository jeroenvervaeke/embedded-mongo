# Agent instructions

Read `CONTRIBUTING.md` before changing the engine, `patches/`, the workflows or
`embedded-mongodb-sys/prebuilt.rs`.

- **Squash merges strand the prebuilt manifest.** When a PR that ran `native.yml` with
  `publish=true` is squash-merged, `prebuilt.rs` on master names a `SOURCE_COMMIT` that only
  exists on the PR branch, and `ci.yml`'s `prebuilt-freshness` job fails on master until it
  is fixed. The squash commit only exists after the merge, so the fix is a follow-up PR (master
  takes no direct pushes): open it right after the merge, following "After squash-merging a PR
  that published an engine" in `CONTRIBUTING.md`. The merge is not done until master's
  `ci.yml` is green.
- **Never edit `prebuilt.rs` by hand.** Regenerate it with `scripts/write-prebuilt-manifest`.
- **Rust is pinned** in `rust-toolchain.toml`. Bump it on purpose, and run the full suite
  on the new version before you do.
