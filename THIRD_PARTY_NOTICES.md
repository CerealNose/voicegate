# Third-party notices

voicegate is licensed under Apache-2.0 (see `LICENSE`). It includes, or downloads at deploy time, the
third-party components below. Each keeps its own licence.

## tinyasr (source, vendored)

- What: speech recognition library used by the default ASR engine.
- Where: `crates/voicegate-worker/vendor/tinyasr/` (built into `voicegate-worker`).
- Upstream: https://github.com/dkaraush/tinyasr, commit
  `c2e03f26442ab2e4b9e14c3919a85eede2f86d84` (2026-12-29).
- Licence: Apache License 2.0. The full text is in
  `crates/voicegate-worker/vendor/tinyasr/LICENSE`.
- Changes: `Cargo.toml` (crate type, lints, `publish = false`, comments) and an added
  `rustfmt.toml`. The `src/` files and `LICENSE` are unmodified. The header of the vendored
  `Cargo.toml` lists the changes.
- Why vendored: upstream relicensed tinyasr from GPL-3.0 to Apache-2.0 in commit
  `ded454fb883c967cbb970a866170ada4b7f85fc9`. The crates.io release `tinyasr 0.1.0`
  predates that commit and is published under GPL-3.0-or-later, so voicegate does not
  depend on it. The git repository also holds about 1.3 GB of model files, which makes a
  git dependency impractical.

## tinyasr models

- What: INT4 Zipformer/Zapformer recognizer files (`*.tzf.gz`) and the `tinylid` spoken
  language identification model (`tinylid.bin.gz`).
- Where: not in this repository. `scripts/fetch-models.sh` downloads them from
  https://huggingface.co/TelegramMessenger/TinyASR at the revision pinned in
  `models/manifest.toml` (`0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239`).
- Licence: Apache License 2.0 (the model repository's `LICENSE` and model card).
- Training data: the models were trained mainly on YODAS v3
  (https://huggingface.co/datasets/espnet/yodas3, ESPnet). The tinyasr README describes
  it as Creative Commons Attribution 3.0 (CC BY 3.0) audio. The dataset card says the source
  videos were released under CC BY 3.0, and its metadata gives `cc-by-4.0` for the dataset
  itself. Per-source attribution is on the dataset card.
- The Uzbek model was trained in collaboration with kotib.ai (per the tinyasr README).

## Silero VAD

- What: voice activity detection model (`silero_vad.onnx.gz`), used by tinyasr and tinylid.
- Where: downloaded with the tinyasr models from the same Hugging Face repository and
  revision; not in this repository.
- Upstream: https://github.com/snakers4/silero-vad
- Licence: MIT License, Copyright (c) 2020-present Silero Team.

## Test fixture: `crates/voicegate-worker/tests/fixtures/jfk.wav`

- What: an 11-second 16 kHz mono clip used by the gated tinyasr integration test.
- Source: `samples/jfk.wav` in whisper.cpp (https://github.com/ggml-org/whisper.cpp),
  commit `c331e9ca30b539cb5104150cabd654b6d6cd011c`; whisper.cpp is MIT licensed,
  Copyright (c) 2023-2026 The ggml authors.
- Content: a passage of John F. Kennedy's 1961 inaugural address, a work of the US federal
  government.
- SHA-256: `59dfb9a4acb36fe2a2affc14bacbee2920ff435cb13cc314a08c13f66ba7860e`.

## Whisper (optional)

Built only with the `whisper` cargo feature of `voicegate-worker`: whisper-rs
(https://github.com/tazz4843/whisper-rs, Unlicense) and the whisper.cpp sources it builds
(MIT). Whisper model files are supplied by the operator and are not part of voicegate.
