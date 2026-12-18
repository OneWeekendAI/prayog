# Prayog — agent rules

## Build and test on GitHub, not on the owner's Mac
Prayog has the lowest priority on the owner's machine. The test suite, clippy, the
WASM and web builds, the MCP smoke test and every release step run in GitHub
Actions. Push to `dev`; the dev -> main pull request runs CI (`ci-ok` is the
required check); open it if none is open (`gh pr create --base main --head dev`),
or run CI on `dev` by hand (`gh workflow run ci.yml --ref dev`). Read the results
with `gh pr checks` / `gh run view --log-failed`.

- Do not run the full suite or release builds locally. If a quick local check is
  unavoidable (one targeted test while debugging), cap it: `CARGO_BUILD_JOBS=2
  taskpolicy -b nice -n 19 cargo test -p <crate> <name>`, then `scripts/clean.sh`
  (`target/` once reached 36 GB).
- Golden frame digests come from the Linux runner only: Actions > Refresh goldens
  > Run workflow on `dev`. Never regenerate them on macOS.
- Never commit build output; it is all in `.gitignore`.

## One version number
The version lives only in the root `Cargo.toml` (`[workspace.package] version`).
Change it with `scripts/set-version.sh X.Y.Z`; it syncs the npm launcher, the
.mcpb manifest and web/package.json. Add a `## X.Y.Z` CHANGELOG section, then
`scripts/set-version.sh --check` (CI runs it too). Never edit versions by hand.

## Releases are the owner's call only
- Never start a release on your own: no version bump, no Ship release / Release /
  Publish run, no `cargo publish`, no `npm publish`, unless the owner explicitly
  says so in this conversation (e.g. "let's go"). Finishing a feature is not a
  reason to release. You may *suggest* a release; never do it unprompted.
- Pushes to `main` run CI. A push that changes `site/` also deploys the site
  (Deploy site workflow); nothing else is published from a push.
- When the owner says go (RELEASING.md): bump with set-version + CHANGELOG on
  `dev`, get the dev -> main PR green and let the owner merge it, then run
  **Ship release** on `main` (`gh workflow run ship-release.yml --ref main`). It
  builds, tags, signs and notarizes macOS, attaches the `.mcpb` bundles, publishes
  the crates and npm, and smoke-tests the published package. Watch it, fix and
  rerun a failed step (Sign macOS / Publish can be run alone for a tag), update
  README/release notes if needed, and report.

## Branches: work on dev, merge by pull request
- All work is committed and pushed to `dev`. Never push to `main`.
- `main` changes only through a pull request from `dev`, after CI passes
  (`ci-ok`) and review threads are resolved. GitHub enforces this with the
  "Protect main" ruleset; nobody can bypass it, force-push or delete `main`.
- `dev` cannot be force-pushed or deleted; `v*` tags cannot be moved or deleted.
- Release tags are created only by the Release workflow (via Ship release), on
  `main`, on the owner's go (see above).
