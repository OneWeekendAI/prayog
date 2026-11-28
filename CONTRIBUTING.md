# Contributing

Thanks for helping with Prayog. Issues and pull requests are welcome at https://github.com/OneWeekendAI/prayog.

## Workflow

- Branch from `main` and open a pull request; do not push to `main` directly.
- Keep changes focused, and add or update a test with each behaviour change.
- Generated output (contact sheets, exports, build artefacts) is git-ignored; do not commit it.
- By contributing you agree your work is licensed under Apache-2.0.

## Build and check

Prerequisites: Rust (the pinned toolchain in `rust-toolchain.toml` installs itself), Node 18+, and for the web app the `wasm32-unknown-unknown` target plus `wasm-pack` (or `wasm-bindgen-cli`).

Clear old build output before every new build, then build WASM before the web app:

```sh
scripts/clean.sh          # removes target/, web/dist, web/src/wasm, dist-mcpb/, release-assets/
cargo build --workspace && cargo test --workspace
scripts/build-wasm.sh
cd web && npm ci && npm run build && npx vitest run
```

CI also runs `scripts/set-version.sh --check` and clippy with `-D warnings`.

## One version number

The version lives only in the root `Cargo.toml` (`[workspace.package] version`). Never edit versions by hand: `scripts/set-version.sh X.Y.Z` syncs every crate, the npm launcher, the `.mcpb` manifest and `web/package.json`. Add a `## X.Y.Z` section to `CHANGELOG.md`, then run `scripts/set-version.sh --check`.

## Docs

The README is the only documentation, plus `CHANGELOG.md`, `RELEASING.md` and `THIRD_PARTY_LICENSES.md`. Do not add a docs folder. Tool counts in the README come from the registry test in `crates/prayog-tools/tests/tools.rs`; update the README when that count changes.

Releases are described in [RELEASING.md](RELEASING.md).
