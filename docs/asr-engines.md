# ASR engines

The voicegate worker turns audio into transcripts with one ASR engine. You choose it in
config; the worker runs exactly that engine. If the engine cannot start (model files
missing, a hash that does not match, a build without the engine), the worker exits with a
non-zero status and an error message. It never switches to a different engine.

| Engine | Default | Runs on | Build | Models |
| --- | --- | --- | --- | --- |
| `tinyasr` | yes | CPU only | default build | INT4 recognizers, about 30-38 MiB each, 75 languages |
| `whisper` | no | GPU or CPU | `--features whisper` (needs the whisper.cpp toolchain) | a ggml Whisper model you supply |

## tinyasr (default)

[tinyasr](https://github.com/dkaraush/tinyasr) is a Rust speech recognition library with
quantized INT4 Zipformer transducer models. It needs no GPU and no external runtime, so a
worker runs on ordinary CPU nodes in your own tenancy.

What the worker uses:

- **Full-context pass** over each recording (`tinyasr::Transcription`, beam width 4).
- **Punctuation and capitalization** from the model. Punctuation becomes separate `punct`
  elements in the transcript.
- **Word timestamps** for every word (`ts`, `end_ts` in seconds).
- **Silero VAD**, built in, to find speech and cut long recordings into sentence-sized
  pieces. Long recordings use constant memory.
- **tinylid** spoken-language identification, when more than one language is configured
  or `languages = ["auto"]`.
- **Custom vocabulary**: a job's vocabulary phrases bias the beam search
  (`set_context_phrases`).

What it does not provide: per-word confidence (the `confidence` field is left out) and
speaker separation (every word is in speaker 0's monologue, as with Whisper today).

Each recognizer file covers one or more languages, and each job is recognized in exactly
one of them. The worker loads only the recognizers for the configured languages.

| Model id | Languages (codes as the model reports them) | Download, MiB |
| --- | --- | --- |
| `am` | am | 35.0 |
| `ar` | ar, ar-EG, ar-Levantine, ar-Gulf, ar-IQ, ar-MA, ar-DZ, ar-TN, ar-LY, ar-SD, ar-YE, ar-MR | 29.8 |
| `be` | be | 35.1 |
| `bg-sr-hr-bs-sl-mk` | bg, sr, sr_latn, hr, bs, sl, mk | 35.1 |
| `bn` | bn | 34.2 |
| `el` | el | 34.2 |
| `en-es-it-pt` | en, es, it, pt | 30.7 |
| `en-fa` | en, fa | 28.7 |
| `en-km` | en, km | 28.7 |
| `en-ru-uk` | en, ru, uk | 31.9 |
| `fa` | fa | 34.2 |
| `fr-de` | fr, de | 30.8 |
| `gu-bn-pa-si-or-as` | gu, bn, pa, si, or, as | 36.5 |
| `he` | he | 36.0 |
| `hi-mr-ur` | hi, hi-Deva, mr, mr-Deva, ur | 30.4 |
| `hu-fi-et` | hu, fi, et | 36.0 |
| `id-ms` | id, ms | 29.9 |
| `ja` | ja, ja-Hira, ja-Kana | 37.0 |
| `ka-hy` | ka, hy | 35.1 |
| `kk-ky` | kk, ky | 36.0 |
| `ko` | ko | 36.0 |
| `ku` | ku-Kurmanji, ku-Sorani | 35.1 |
| `lt-lv` | lt, lv | 35.1 |
| `mn` | mn | 35.0 |
| `my` | my | 34.2 |
| `nl-sv-no-da-is-af` | nl, sv, no-Bokmål, no-Nynorsk, da, is, af | 36.5 |
| `pl-cs-sk` | pl, cs, sk | 30.3 |
| `ro-sq` | ro, sq | 35.1 |
| `ta-te-kn-ml` | ta, te, kn, ml | 37.0 |
| `tg` | tg | 35.0 |
| `th-lo` | th, lo | 35.1 |
| `tk` | tk | 35.1 |
| `tr-az` | tr, az | 29.9 |
| `tt-ba` | tt, ba | 36.0 |
| `uz` | en, uz-Latn, uz-Latin-Russian, uz-Cyrl | 32.6 |
| `vi` | vi | 35.1 |
| `yue` | yue | 37.9 |
| `zh` | zh-Hans, zh-Hant | 35.5 |

`models/manifest.toml` maps each language code to the recognizer fetched for it. Where a
language is in several files, the defaults are `en` -> `en-ru-uk`, `fa` -> `fa` and
`bn` -> `bn`. Pass a model id (for example `en-es-it-pt`) to fetch a specific file.

The tinyasr source is vendored at `crates/voicegate-worker/vendor/tinyasr` (Apache-2.0,
upstream commit `c2e03f2`). The crates.io release `tinyasr 0.1.0` is GPL-3.0-or-later and
is not used. See `THIRD_PARTY_NOTICES.md`.

## Whisper (optional)

The Whisper engine wraps whisper.cpp through whisper-rs. It is for deployments that
already run Whisper models, or that want a GPU. It is not in the default build:

```bash
cargo build -p voicegate-worker --release --features whisper
```

This needs the whisper.cpp build toolchain (CMake, a C/C++ compiler, and libclang for
bindgen). Set `[asr] engine = "whisper"` and point `model_path` at a ggml Whisper model
file. A worker built without the feature refuses `engine = "whisper"` at startup. A
missing Whisper model file is also a startup error.

## Configuration

The worker reads defaults, then the TOML file named by `VOICEGATE_CONFIG` (if set), then
these environment variables:

| Setting | Config key | Environment variable | Default |
| --- | --- | --- | --- |
| Engine | `[asr] engine` | `VOICEGATE_ASR_ENGINE` | `"tinyasr"` |
| tinyasr model directory | `[asr.tinyasr] model_dir` | `VOICEGATE_TINYASR_MODEL_DIR` | `"/models/tinyasr"` |
| tinyasr languages | `[asr.tinyasr] languages` | `VOICEGATE_TINYASR_LANGUAGES` (comma-separated) | `["en"]` |
| Threads per transcription | `[asr] workers` | | `4` |
| Whisper model file | `[asr] model_path` | `VOICEGATE_MODEL_PATH` | `"/models/whisper-large-v3-turbo"` |
| Whisper GPU | `[asr] use_gpu`, and `VOICEGATE_WORKER_TYPE=cpu` turns it off | | `true` |

```toml
[asr]
engine = "tinyasr"

[asr.tinyasr]
model_dir = "/models/tinyasr"
languages = ["en"]          # or ["en", "de"], or ["auto"]
```

An unknown engine name is a startup error.

### How a job's language is chosen (tinyasr)

1. The job's `language`, if set and not `auto`. It must be one of the loaded languages;
   otherwise the job fails with an error that lists them. Codes match without regard to
   case or `-`/`_`, and a base code finds its first variant (`uz` -> `uz-Latn`,
   `zh` -> `zh-Hans`, `en-US` -> `en`).
2. Otherwise, with exactly one configured language, that language.
3. Otherwise (several languages, or `auto`), tinylid listens to the first 30 seconds of
   speech and picks among the loaded languages. The transcript's `detected_language` is
   set. If tinylid hears no speech, the transcript is empty.

With `languages = ["auto"]` the worker loads every recognizer in `model_dir`.

## Fetching models

Model files are never committed to the repository (`.gitignore` excludes them). Fetch
them into the model directory before starting a worker:

```bash
scripts/fetch-models.sh /models/tinyasr en          # en-ru-uk + Silero VAD
scripts/fetch-models.sh /models/tinyasr en de fr    # en-ru-uk, fr-de, tinylid, VAD
scripts/fetch-models.sh /models/tinyasr auto        # every recognizer, tinylid, VAD
```

The script:

- downloads each file with `curl -fL` from
  `https://huggingface.co/TelegramMessenger/TinyASR/resolve/<revision>/<path>`, where
  `<revision>` is the commit pinned in `models/manifest.toml` (never `main`);
- checks the download against the `sha256` in the manifest, unpacks it, and checks the
  unpacked file against `unpacked_sha256`; a mismatch deletes the file and exits non-zero;
- skips files already present with the right hash;
- writes `tinyasr.lock.toml` into the model directory, listing every verified file, its
  hashes, the revision and the language map. The worker reads this file at startup and
  checks the SHA-256 of every file it loads against it.

It needs `bash`, `curl`, `gzip`, `awk` and `sha256sum` (or `shasum`). For a cluster with
no internet access, run the script on a machine that has access and copy the model
directory, including `tinyasr.lock.toml`, into the cluster's storage.

The manifest records all 38 recognizers, tinylid and Silero VAD at revision
`0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239`. Each hash was computed from a downloaded file
and matched the SHA-256 that Hugging Face publishes for it. To move to a newer revision,
download every file at the new commit, recompute both hashes, and update the manifest.

If a file is missing at startup, the worker exits with a message such as:

```text
Error: tinyasr model files missing from /models/tinyasr (per tinyasr.lock.toml):
a recognizer for language "de". Fetch them with: scripts/fetch-models.sh /models/tinyasr en de
```

## Provenance

Every transcript records which engine and model produced it, under `metadata.asr`, so the
ledger can show it:

```json
"metadata": {
  "asr": {
    "engine": "tinyasr",
    "engine_version": "tinyasr c2e03f26442a (format 10)",
    "model_id": "TelegramMessenger/TinyASR/models/en-ru-uk.tzf.gz",
    "model_revision": "0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239",
    "model_sha256": "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53",
    "loaded_sha256": "78ab8bfdf294829dcc804ec9403283bb9ce4e69483ea59812c49ea5934b7ee69",
    "language": "en",
    "language_source": "config"
  }
}
```

| Field | Meaning |
| --- | --- |
| `engine` | `tinyasr` or `whisper` |
| `engine_version` | tinyasr: vendored source commit and model format version; whisper: the whisper-rs version |
| `model_id` | tinyasr: `<HF repo>/<path>`; whisper: the model file name |
| `model_revision` | Hugging Face commit the model was downloaded at (tinyasr; absent for whisper) |
| `model_sha256` | SHA-256 of the model as published (tinyasr: the `.tzf.gz`, the same value Hugging Face shows); whisper: of the model file, computed at startup |
| `loaded_sha256` | tinyasr: SHA-256 of the unpacked `.tzf` the worker loaded |
| `language` | language the audio was recognized in (the model's own code) |
| `language_source` | `job`, `config`, `tinylid` (tinyasr) or `whisper` (Whisper auto-detection) |
| `language_probability` | tinylid's probability for the detected language, when detected |

Transcripts written before this change have no `metadata` and still parse.

## Tests

Unit tests need no model files: `cargo test -p voicegate-worker`. The integration test in
`crates/voicegate-worker/tests/tinyasr_model.rs` transcribes a real 11-second clip and runs
only when `VOICEGATE_TINYASR_MODEL_DIR` is set:

```bash
scripts/fetch-models.sh /tmp/tinyasr en
VOICEGATE_TINYASR_MODEL_DIR=/tmp/tinyasr cargo test -p voicegate-worker --test tinyasr_model -- --nocapture
```
