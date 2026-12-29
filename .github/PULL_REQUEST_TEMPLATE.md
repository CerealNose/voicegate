## What and why

Fixes #

## How I tested it

<!-- Commands you ran, and their output if relevant. -->

## Checklist

- [ ] `cargo fmt --all -- --check` and `cargo clippy --all-targets -- -D warnings` pass
- [ ] `cargo test --all-features` passes (some tests need Redis)
- [ ] Tests added or updated for any behaviour change
- [ ] A line in `CHANGELOG.md` under `## [Unreleased]`
- [ ] No audio, transcripts or keys sent outside the firm's deployment
- [ ] Any deletion, redaction or change to a recording or transcript writes a ledger record
- [ ] Synthetic data only; no secrets, real call audio, real transcripts or personal data in code, fixtures, docs or this description
- [ ] If a coding agent helped, I've said so here, and I've read and understood the whole change
