//! Transcribes a real clip with real tinyasr models.
//!
//! Skipped unless `VOICEGATE_TINYASR_MODEL_DIR` names a directory filled by
//! `scripts/fetch-models.sh <dir> en`:
//!
//! ```text
//! scripts/fetch-models.sh /tmp/tinyasr en
//! VOICEGATE_TINYASR_MODEL_DIR=/tmp/tinyasr cargo test -p voicegate-worker --test tinyasr_model -- --nocapture
//! ```
//!
//! The clip, `tests/fixtures/jfk.wav` (11 s, 16 kHz mono, sha256
//! 59dfb9a4acb36fe2a2affc14bacbee2920ff435cb13cc314a08c13f66ba7860e), is
//! `samples/jfk.wav` from whisper.cpp (https://github.com/ggml-org/whisper.cpp, commit
//! c331e9ca30b539cb5104150cabd654b6d6cd011c, MIT). It is a passage of John F. Kennedy's
//! 1961 inaugural address, a work of the US federal government. tinyasr ships no audio
//! clips of its own.

use std::path::Path;

use voicegate_common::{ElementType, TinyAsrConfig};
use voicegate_worker::asr::{AsrEngine, TinyAsrEngine};
use voicegate_worker::audio::AudioProcessor;

#[test]
fn transcribes_jfk_clip_in_english() {
    let Some(model_dir) = std::env::var("VOICEGATE_TINYASR_MODEL_DIR")
        .ok()
        .filter(|d| !d.trim().is_empty())
    else {
        eprintln!("skipped: set VOICEGATE_TINYASR_MODEL_DIR to run (see scripts/fetch-models.sh)");
        return;
    };

    let config = TinyAsrConfig {
        model_dir,
        languages: vec!["en".to_string()],
    };
    let engine = TinyAsrEngine::new(&config, 4).expect("load tinyasr models");

    let wav = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/jfk.wav"))
        .expect("read fixture");
    let samples = AudioProcessor::new().process(&wav).expect("decode wav");
    assert!(samples.len() > 16_000 * 10, "expected about 11 s of audio");

    let transcript = engine.transcribe(&samples, "", &[]).expect("transcribe");
    let text = transcript.to_plain_text();
    println!("{text}");
    println!(
        "{}",
        serde_json::to_string_pretty(&transcript.metadata).unwrap()
    );

    let lower = text.to_lowercase();
    assert!(
        lower.contains("ask not what your country can do for you"),
        "unexpected transcript: {text}"
    );
    assert!(
        lower.contains("fellow americans"),
        "unexpected transcript: {text}"
    );

    // word timestamps are present and in order
    let words: Vec<_> = transcript.monologues[0]
        .elements
        .iter()
        .filter(|e| e.element_type == ElementType::Text)
        .collect();
    assert!(words.len() >= 20);
    let mut last = 0.0;
    for w in &words {
        let (ts, end) = (w.ts.unwrap(), w.end_ts.unwrap());
        assert!(ts >= last - 1e-6 && end >= ts && end <= 11.5, "{w:?}");
        last = ts;
    }

    // provenance names the engine, model, pinned revision and hashes
    let asr = &transcript.metadata.as_ref().expect("metadata").asr;
    assert_eq!(asr.engine, "tinyasr");
    assert_eq!(
        asr.model_id,
        "TelegramMessenger/TinyASR/models/en-ru-uk.tzf.gz"
    );
    assert_eq!(
        asr.model_revision.as_deref(),
        Some("0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239")
    );
    assert_eq!(
        asr.model_sha256,
        "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53"
    );
    assert_eq!(asr.language.as_deref(), Some("en"));
    assert_eq!(asr.language_source.as_deref(), Some("config"));
}

#[test]
fn detects_language_with_tinylid() {
    let Some(model_dir) = std::env::var("VOICEGATE_TINYASR_MODEL_DIR")
        .ok()
        .filter(|d| !d.trim().is_empty())
    else {
        eprintln!("skipped: set VOICEGATE_TINYASR_MODEL_DIR to run (see scripts/fetch-models.sh)");
        return;
    };
    if !Path::new(&model_dir).join("tinylid.bin").is_file() {
        eprintln!("skipped: no tinylid.bin (fetch two or more languages, or 'auto')");
        return;
    }

    let config = TinyAsrConfig {
        model_dir,
        languages: vec!["auto".to_string()],
    };
    let engine = TinyAsrEngine::new(&config, 4).expect("load tinyasr models");
    let wav = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/jfk.wav"))
        .expect("read fixture");
    let samples = AudioProcessor::new().process(&wav).expect("decode wav");

    let transcript = engine
        .transcribe(&samples, "auto", &[])
        .expect("transcribe");
    println!("{}", transcript.to_plain_text());
    assert_eq!(transcript.detected_language.as_deref(), Some("en"));
    let asr = &transcript.metadata.as_ref().expect("metadata").asr;
    assert_eq!(asr.language_source.as_deref(), Some("tinylid"));
    assert!(asr.language_probability.is_some_and(|p| p > 0.5));
    assert!(
        transcript
            .to_plain_text()
            .to_lowercase()
            .contains("ask not what your country can do for you")
    );
}
