# Prayog — agent rules

## Clean before every build
Build caches grow fast (`target/` reached 36 GB). Before any new build, clear
the previous build output first, then build fresh:

```sh
scripts/clean.sh        # removes target/, web/dist, web/src/wasm, dist-mcpb/, release-assets/
```

- Applies to Rust (`cargo build`, `cargo test`, cargo-dist), WASM
  (`scripts/build-wasm.sh`) and web (`npm run build`) builds.
- After cleaning, run `scripts/build-wasm.sh` before building `web/`.
- Never commit build output; it is all in `.gitignore`.

## One version number
The version lives only in the root `Cargo.toml` (`[workspace.package] version`).
Change it with `scripts/set-version.sh X.Y.Z`; it syncs the npm launcher, the
.mcpb manifest and web/package.json. Add a `## X.Y.Z` CHANGELOG section, then
`scripts/set-version.sh --check` (CI runs it too). Never edit versions by hand.
