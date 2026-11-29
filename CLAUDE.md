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

## Releases are the owner's call only
- Never start a release on your own: no version bump, no tag, no `cargo publish`,
  no `npm publish`, no `.mcpb` upload, no site deploy, unless the owner explicitly
  says so in this conversation (e.g. "let's go"). Finishing a feature is not a
  reason to release. You may *suggest* a release; never do it unprompted.
- Ordinary pushes to `main` only run CI tests. Nothing is published from them.
- When the owner says go, do the **full release end to end** in one pass
  (RELEASING.md): set-version + CHANGELOG, full clean checks, tag, Release
  workflow, Sign macOS, verify the signed download (codesign/spctl), attach the
  `.mcpb` bundles, `cargo publish` all crates in order, hand the owner the
  `npm publish` command (needs their browser auth), verify `npx -y @prayog/mcp`
  from an empty folder, update README/release notes/site if needed, and report.

## Branches: work on dev, merge by pull request
- All work is committed and pushed to `dev`. Never push to `main`.
- `main` changes only through a pull request from `dev`, after every CI check
  passes (rust, wasm, web, launcher ubuntu + windows). GitHub enforces this.
- Release tags are cut from `main` after the PR is merged (and only on the
  owner's go, see above).
