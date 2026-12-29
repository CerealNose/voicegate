# Roadmap

voicegate is voice AI for regulated finance that runs inside a firm's own
Azure, AWS or GCP tenancy. This page summarises the phases. The full plan,
including the integration plan and open questions, is in
[docs/PLAN.md](docs/PLAN.md).

## Where it stands

The transcription pipeline exists: the API gateway, the control plane, and the
GPU and CPU ASR workers with audio processing, NLP and post-processing.
Everything below is to be built on top of it.

## Phases

| Phase | What it delivers |
|---|---|
| 0 Design | Architecture decision records for storage guarantees per cloud, the ledger format, the identity model and capture connectors; a STRIDE threat model; a records-retention mapping template for compliance teams |
| 1 Core | Object-store trait with WORM backends; the ledger and `voicegate verify`; upload capture; the existing ASR pipeline on the new storage; Terraform for one cloud (Azure first) |
| 2 Capture | SIPREC connector; Microsoft Teams compliance recording bot; retention and legal holds |
| 3 Review | Search, review UI (through deskcore), access logging, export bundles |
| 4 Surveillance and other clouds | Lexicon and rule hooks; AWS and GCP modules; US and Asia-Pacific retention presets |
| 5 Analytics | Vulnerability, complaint and disclosure checks with citations; live assist |
| 6 Voice agents | A gated inbound agent, in shadow mode first, then assisted, with closegate-gated tools and forced hand-off to a human |

## Integrations with esploro-group projects

- **regulus**: policy, purpose codes and redaction.
- **closegate**: approvals for sensitive actions (export, hold release, deletion overrides).
- **mpl**: the runtime layer for voice agents' tool calls.
- **carveout** and **lexcore**: surveillance rule packs with citations.
- **regulog**: the shared canonical JSON and `record_sha256` ledger scheme.
- **deskcore**, adviserdesk and opsdesk: review, meeting notes and investigation files.
- **regllm**: transcripts as evaluation and training data, only with the firm's opt-in and after redaction.

## Open questions

See [docs/PLAN.md, section 7](docs/PLAN.md#7-open-questions). Comment on the
related issues or start a discussion if you have a view.
