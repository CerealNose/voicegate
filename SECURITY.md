# Security

## Reporting a vulnerability

Please **do not** open a public issue for a security problem. Report it
privately through GitHub: on this repository, open the **Security** tab and
choose **Report a vulnerability**. If that is not available to you, email
hello@esploro.group and ask for a private channel.

Include:

- What is affected (crate, endpoint, configuration) and the commit you tested.
- Steps to reproduce, using synthetic audio and data only.
- The impact as you understand it.

Never include real call audio, transcripts or personal data in a report.

## Response targets

These are best-effort targets while voicegate is maintained by a small team.

| Severity | Acknowledgement | Fix or mitigation |
|---|---|---|
| Critical (ledger or WORM bypass, audio leaving the tenancy, authentication bypass) | 2 business days | 14 days |
| High (partial bypass, cross-tenant or cross-user access) | 5 business days | 30 days |
| Medium or low | 10 business days | Next release |

We prefer coordinated disclosure: please give us a chance to ship a fix before
publishing details.

## How fixes are published

Security fixes land on `main` as normal commits, and the changelog records each
one. With your permission, we credit you there by your GitHub handle. We agree
the timing of any public details with you, following the targets above.

## Supported versions

voicegate is pre-1.0 (workspace version `0.1.0`). Security fixes land on `main`.

## Scope

In scope:

- The API gateway, control plane, ASR workers and CLI in `crates/`.
- The SDKs in `sdks/`.
- The container and deployment files in this repository, as shipped.
- Once built: capture connectors, the ledger and `verify`, retention and legal
  hold, redaction, search and export.

Things we treat as security issues include: audio, transcripts or keys reaching
a service outside the firm's deployment; a way to change or delete a recording,
transcript or ledger record without a ledger entry; a way to read another
tenant's or another user's data; API key or token handling that leaks secrets
to logs.

Out of scope:

- The firm's own cloud account, network and identity provider configuration.
- Vulnerabilities in third-party ASR models themselves, as opposed to how
  voicegate loads and runs them.
- Findings that need an already-compromised host or cloud administrator account.

## Running voicegate with real recordings

voicegate is not yet ready for production recording. Before pointing any
deployment at real calls, check at least:

- [ ] The object store is in WORM mode (S3 Object Lock in compliance mode,
      Azure immutable blob storage, or GCS bucket lock) with the firm's own key.
- [ ] No endpoint is reachable from the public internet.
- [ ] API keys and cloud credentials live in the firm's secrets manager, not in
      `.env` or config files.
- [ ] Retention periods have been set and reviewed by the firm's compliance team.
- [ ] Access to recordings and transcripts is limited to named roles and logged.
