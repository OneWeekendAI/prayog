# Contributing

Thanks for helping with Prayog.

- Branch from `main` and open a pull request; do not push to `main` directly.
- Before submitting, run `cargo build --workspace && cargo test --workspace`, and in `web/` run `npm run build && npx vitest run`.
- Keep changes focused, and add or update a test with each behaviour change.
- Generated output (contact sheets, exports, build artefacts) is git-ignored; do not commit it.
- By contributing you agree your work is licensed under Apache-2.0.
