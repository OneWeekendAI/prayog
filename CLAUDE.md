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
