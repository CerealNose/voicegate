# Contributing to voicegate

Thank you for helping. This file covers what is specific to voicegate. The
organisation's [contributing guide](https://github.com/esploro-group/.github/blob/main/CONTRIBUTING.md)
covers how reviews work and how contributions are credited.

voicegate is pre-1.0. The transcription pipeline (API gateway, control plane,
ASR workers) works today; capture, WORM storage, the ledger, retention and the
per-cloud deployment modules are being built. [docs/PLAN.md](docs/PLAN.md) and
[ROADMAP.md](ROADMAP.md) describe the direction.

## Claim an issue first

1. Pick an open, unassigned issue. [Good first issues](https://github.com/esploro-group/voicegate/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22+no%3Aassignee)
   are small and self-contained. Issues labelled `agent-ready` name the files
   involved and list "Done when" criteria.
2. **Comment on the issue to claim it**, and wait until a maintainer assigns you.
3. Hold **one open claim at a time** in this repository. Finish or release it
   before you claim another.
4. If there has been no activity for two weeks, the issue may be reassigned.

Search open issues and pull requests before opening a new one. Questions about
an issue go in the issue. Larger changes, and anything that touches the ledger,
retention, deletion, redaction or authentication, start with a discussion in
the issue before any code.

Compliance, records-management or surveillance background? Issues labelled
`domain-review` need no code, just your judgement on whether a control or a
mapping says what the rule says.

No CLA or DCO sign-off is needed. By opening a pull request you agree that your
contribution is licensed under the project's licence (see [LICENSE](LICENSE)).
The [code of conduct](CODE_OF_CONDUCT.md) applies everywhere in the project.

## Set up

You need a Rust toolchain at or above the workspace `rust-version` (1.85,
edition 2024). Redis is needed for some tests.

```bash
git clone https://github.com/esploro-group/voicegate
cd voicegate
cargo build --workspace
```

## Checks

Run what CI runs (`.github/workflows/ci.yml`) before you push:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo check --all-features
REDIS_URL=redis://localhost:6379 cargo test --all-features
```

`docker run --rm -p 6379:6379 redis:7-alpine` gives you a local Redis for the
tests. If you touch the SDKs, also run the checks in
[sdks/python/README.md](sdks/python/README.md) or
[sdks/node/README.md](sdks/node/README.md).

## Rules for this repository

- **Audio and transcripts stay in the tenancy.** No code path may send audio,
  transcripts or keys to a service outside the firm's own deployment.
- **The ledger is append-only.** Changes to ledger records, hashing or
  `verify` need a design discussion in the issue first.
- **Deletion and redaction are logged.** Anything that removes or changes a
  recording or transcript must write a ledger record.
- **Synthetic data only** in fixtures, tests and docs. Never commit real call
  audio, real transcripts, or names, numbers or account details of real people.
- **No secrets** in code, config examples, fixtures or issues.
- **Plain wording.** Docs are for compliance and engineering readers. State
  what the software does; do not make accuracy, performance or compliance
  claims without a reproducible run or a citation to back them.

## Pull requests

- One topic per pull request, linked to its issue (`Fixes #123`).
- Add or update tests for any behaviour change.
- Add a line to [CHANGELOG.md](CHANGELOG.md) under `## [Unreleased]`.
- Say what you changed, why, and how you tested it.
- **If a coding agent helped, say so in the description.** You are still
  responsible for reading and understanding the whole change and for answering
  review questions about it.

## Security issues

Do not open public issues for security problems. See [SECURITY.md](SECURITY.md).

## Credit

Every merged pull request puts you on this project's contributor wall and the
[org wall](https://github.com/esploro-group), and you are credited by GitHub
handle in the release notes. See the organisation's
[contributing guide](https://github.com/esploro-group/.github/blob/main/CONTRIBUTING.md#credit-and-getting-hired)
for integration credit and the [Esploro talent](https://github.com/esploro-group/talent) hub.

Contributions stay volunteer. Esploro doesn't broker work or take fees.
