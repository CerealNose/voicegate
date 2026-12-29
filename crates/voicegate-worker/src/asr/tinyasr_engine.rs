//! tinyasr engine: CPU-only INT4 Zipformer transducer models.
//!
//! Model files come from `scripts/fetch-models.sh`, which downloads them from Hugging Face
//! at a pinned revision, checks each against `models/manifest.toml`, unpacks them and
//! writes [`LOCK_FILE`] into the model directory. At startup this engine reads that lock
//! file, checks the SHA-256 of every file it loads, and refuses to start if anything is
//! missing or does not match.
//!
//! Each job is transcribed with the full-context pass ([`tinyasr::Transcription`]) in one
//! language: the job's language, the single configured language, or (with several
//! languages or `"auto"`) the one tinylid hears.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use voicegate_common::{AsrProvenance, Element, ElementType, Monologue, TinyAsrConfig, Transcript};

use super::{AsrEngine, FETCH_SCRIPT, sha256_file};

/// Lock file written into the model directory by `scripts/fetch-models.sh`.
pub const LOCK_FILE: &str = "tinyasr.lock.toml";

/// Upstream tinyasr commit of the vendored source in `vendor/tinyasr`.
pub const VENDORED_COMMIT: &str = "c2e03f26442ab2e4b9e14c3919a85eede2f86d84";

/// What `scripts/fetch-models.sh` installed.
#[derive(Debug, Clone, Deserialize)]
pub struct ModelLock {
    /// Hugging Face repository, e.g. `TelegramMessenger/TinyASR`
    pub repo: String,
    /// Hugging Face commit the files were downloaded at
    pub revision: String,
    /// Default recognizer for each fetched language: code -> file id
    #[serde(default)]
    pub languages: BTreeMap<String, String>,
    /// Installed files
    #[serde(default)]
    pub files: Vec<LockedFile>,
}

/// One installed model file.
#[derive(Debug, Clone, Deserialize)]
pub struct LockedFile {
    /// Manifest id, e.g. `en-ru-uk`, `silero_vad`, `tinylid`
    pub id: String,
    /// `asr`, `vad` or `lid`
    pub kind: String,
    /// Path in the Hugging Face repository, e.g. `models/en-ru-uk.tzf.gz`
    pub source: String,
    /// Unpacked file name in the model directory, e.g. `en-ru-uk.tzf`
    pub file: String,
    /// SHA-256 of the downloaded file (`source`), as recorded in `models/manifest.toml`
    pub sha256: String,
    /// SHA-256 of the unpacked file (`file`)
    pub unpacked_sha256: String,
    /// Languages of a recognizer (`kind = "asr"`)
    #[serde(default)]
    pub languages: Vec<String>,
}

impl ModelLock {
    /// Read the lock file from `dir`.
    pub fn read(dir: &Path) -> anyhow::Result<ModelLock> {
        let path = dir.join(LOCK_FILE);
        let text = std::fs::read_to_string(&path).map_err(|e| {
            anyhow::anyhow!(
                "tinyasr models not found: cannot read {} ({e}). Fetch them with: {FETCH_SCRIPT} {} en",
                path.to_string_lossy(),
                dir.to_string_lossy()
            )
        })?;
        Self::parse(&text).map_err(|e| anyhow::anyhow!("{}: {e}", path.to_string_lossy()))
    }

    /// Parse lock file text.
    pub fn parse(text: &str) -> anyhow::Result<ModelLock> {
        Ok(toml::from_str(text)?)
    }

    fn by_id(&self, id: &str) -> Option<&LockedFile> {
        self.files.iter().find(|f| f.id == id)
    }

    fn of_kind<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a LockedFile> + 'a {
        self.files.iter().filter(move |f| f.kind == kind)
    }

    /// The recognizer for `lang`: the one fetched for it, else the best match among all.
    pub fn recognizer_for(&self, lang: &str) -> Option<&LockedFile> {
        if let Some(f) = best_code(self.languages.keys().map(String::as_str), lang)
            .and_then(|(code, _)| self.languages.get(code))
            .and_then(|id| self.by_id(id))
        {
            return Some(f);
        }
        self.of_kind("asr")
            .filter_map(|f| {
                best_code(f.languages.iter().map(String::as_str), lang).map(|(_, r)| (f, r))
            })
            .min_by_key(|&(_, r)| r)
            .map(|(f, _)| f)
    }
}

/// How well `code` (a model's language code, e.g. `uz-Cyrl`) answers to `lang` (e.g. `uz`,
/// `UZ_cyrl`, `en-US`), ignoring case and `-`/`_`: 0 the same code, 1 `lang` is the code's
/// base language (`uz` for `uz-Latn`), 2 the same base language (`en-US` for `en`).
/// `None` if they differ.
pub fn match_rank(code: &str, lang: &str) -> Option<u8> {
    fn norm(s: &str) -> String {
        s.trim().to_ascii_lowercase().replace('_', "-")
    }
    fn base(s: &str) -> &str {
        s.split('-').next().unwrap_or(s)
    }
    let (code, lang) = (norm(code), norm(lang));
    if lang.is_empty() {
        None
    } else if code == lang {
        Some(0)
    } else if base(&code) == lang {
        Some(1)
    } else if base(&code) == base(&lang) {
        Some(2)
    } else {
        None
    }
}

/// The best match for `lang` among `codes`: the lowest [`match_rank`], first in order on ties.
pub fn best_code<'a>(
    codes: impl IntoIterator<Item = &'a str>,
    lang: &str,
) -> Option<(&'a str, u8)> {
    codes
        .into_iter()
        .filter_map(|c| match_rank(c, lang).map(|r| (c, r)))
        .min_by_key(|&(_, r)| r)
}

/// A loaded recognizer and where it came from.
struct Pack {
    id: String,
    models: tinyasr::Models,
    langs: Vec<String>,
    model_id: String,
    sha256: String,
    unpacked_sha256: String,
}

/// The tinyasr engine.
pub struct TinyAsrEngine {
    packs: Vec<Pack>,
    lid: Option<tinyasr::lid::Model>,
    /// The language for jobs without one, when exactly one is configured
    default_language: Option<String>,
    /// Languages tinylid chooses among
    candidates: Vec<String>,
    revision: String,
    beam: usize,
}

impl TinyAsrEngine {
    /// Load the models for `config` from `config.model_dir`, using `threads` threads per job.
    ///
    /// Fails, naming the fetch script, if a needed file is missing or its SHA-256 does not
    /// match the lock file.
    pub fn new(config: &TinyAsrConfig, threads: usize) -> anyhow::Result<Self> {
        let dir = PathBuf::from(&config.model_dir);
        let lock = ModelLock::read(&dir)?;
        let auto = config.is_auto();
        let fetch_hint = || {
            let langs = if auto {
                "auto".to_string()
            } else {
                config.languages.join(" ")
            };
            format!(
                "Fetch them with: {FETCH_SCRIPT} {} {langs}",
                dir.to_string_lossy()
            )
        };

        // Which recognizers to load
        let mut wanted: Vec<&LockedFile> = Vec::new();
        let mut missing: Vec<String> = Vec::new();
        if auto {
            wanted.extend(lock.of_kind("asr"));
            if wanted.is_empty() {
                missing.push("any recognizer (*.tzf)".to_string());
            }
        } else {
            for lang in &config.languages {
                match lock.recognizer_for(lang) {
                    Some(f) if !wanted.iter().any(|w| w.id == f.id) => wanted.push(f),
                    Some(_) => {}
                    None => missing.push(format!("a recognizer for language {lang:?}")),
                }
            }
        }
        let vad = lock.of_kind("vad").next();
        if vad.is_none() {
            missing.push("silero_vad.onnx".to_string());
        }
        let needs_lid = auto || config.languages.len() > 1;
        let lid_file = lock.of_kind("lid").next();
        if needs_lid && lid_file.is_none() {
            missing.push("tinylid.bin (needed for more than one language or \"auto\")".to_string());
        }
        if !missing.is_empty() {
            anyhow::bail!(
                "tinyasr model files missing from {} (per {LOCK_FILE}): {}. {}",
                dir.to_string_lossy(),
                missing.join(", "),
                fetch_hint()
            );
        }

        // Every file must be present and match its recorded hash
        let check = |f: &LockedFile| -> anyhow::Result<PathBuf> {
            let path = dir.join(&f.file);
            if !path.is_file() {
                anyhow::bail!(
                    "tinyasr model file missing: {} (listed in {LOCK_FILE}). {}",
                    path.to_string_lossy(),
                    fetch_hint()
                );
            }
            let got = sha256_file(&path)?;
            if !got.eq_ignore_ascii_case(&f.unpacked_sha256) {
                anyhow::bail!(
                    "tinyasr model file {} has SHA-256 {got}, but {LOCK_FILE} records {}. \
                     Delete it and fetch again. {}",
                    path.to_string_lossy(),
                    f.unpacked_sha256,
                    fetch_hint()
                );
            }
            Ok(path)
        };

        let vad = vad.expect("checked above");
        let vad_path = check(vad)?;
        let mut packs = Vec::new();
        for f in wanted {
            let path = check(f)?;
            let mut models = tinyasr::Models::load_file(&path, &vad_path)
                .map_err(|e| anyhow::anyhow!("cannot load {}: {e}", path.to_string_lossy()))?;
            models.set_threads(threads.max(1));
            let langs: Vec<String> = models.langs().iter().map(|s| s.to_string()).collect();
            tracing::info!(model = %f.id, languages = ?langs, sha256 = %f.sha256, "Loaded tinyasr model");
            packs.push(Pack {
                id: f.id.clone(),
                models,
                langs,
                model_id: format!("{}/{}", lock.repo, f.source),
                sha256: f.sha256.clone(),
                unpacked_sha256: f.unpacked_sha256.clone(),
            });
        }

        let lid = match (needs_lid, lid_file) {
            (true, Some(f)) => {
                let path = check(f)?;
                let mut lid = tinyasr::lid::Model::from_file(&path)
                    .map_err(|e| anyhow::anyhow!("cannot load {}: {e}", path.to_string_lossy()))?;
                let vad_bytes = std::fs::read(&vad_path)?;
                lid.set_vad(&vad_bytes)
                    .map_err(|e| anyhow::anyhow!("tinylid VAD: {e}"))?;
                lid.set_threads(threads.max(1));
                Some(lid)
            }
            _ => None,
        };

        let candidates = if auto {
            let mut all: Vec<String> = Vec::new();
            for lang in packs.iter().flat_map(|p| p.langs.iter()) {
                if !all.contains(lang) {
                    all.push(lang.clone());
                }
            }
            all
        } else {
            config.languages.clone()
        };
        let default_language =
            (!auto && config.languages.len() == 1).then(|| config.languages[0].clone());

        Ok(Self {
            packs,
            lid,
            default_language,
            candidates,
            revision: lock.revision,
            beam: tinyasr::DEFAULT_BEAM,
        })
    }

    /// The loaded recognizer for `lang` and the model's own code for it.
    fn pack_for(&self, lang: &str) -> Option<(&Pack, String)> {
        self.packs
            .iter()
            .filter_map(|p| {
                best_code(p.langs.iter().map(String::as_str), lang)
                    .map(|(c, r)| (p, c.to_string(), r))
            })
            .min_by_key(|(_, _, r)| *r)
            .map(|(p, c, _)| (p, c))
    }

    fn provenance_for(&self, pack: &Pack) -> AsrProvenance {
        AsrProvenance {
            engine: "tinyasr".to_string(),
            engine_version: engine_version(),
            model_id: pack.model_id.clone(),
            model_revision: Some(self.revision.clone()),
            model_sha256: pack.sha256.clone(),
            loaded_sha256: Some(pack.unpacked_sha256.clone()),
            language: None,
            language_source: None,
            language_probability: None,
        }
    }
}

/// `tinyasr <commit> (format <n>)`
fn engine_version() -> String {
    format!(
        "tinyasr {} (format {})",
        &VENDORED_COMMIT[..12],
        tinyasr::version()
    )
}

impl AsrEngine for TinyAsrEngine {
    fn name(&self) -> &'static str {
        "tinyasr"
    }

    fn transcribe(
        &self,
        samples: &[f32],
        language: &str,
        vocabulary: &[String],
    ) -> anyhow::Result<Transcript> {
        let requested = language.trim();
        let (lang, source, probability) = if !requested.is_empty()
            && !requested.eq_ignore_ascii_case("auto")
        {
            (requested.to_string(), "job", None)
        } else if let Some(lang) = &self.default_language {
            (lang.clone(), "config", None)
        } else {
            let lid = self
                .lid
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("no language given and tinylid is not loaded"))?;
            let candidates: Vec<&str> = self.candidates.iter().map(String::as_str).collect();
            match lid.detect(samples, &candidates) {
                Some((lang, p)) => {
                    tracing::info!(detected_language = %lang, probability = p, "tinylid detected language");
                    (lang, "tinylid", Some(p))
                }
                None => {
                    // No speech (or none in a configured language): nothing to transcribe
                    tracing::info!("tinylid heard no speech in the configured languages");
                    let pack = &self.packs[0];
                    return Ok(Transcript::new().with_provenance(AsrProvenance {
                        language_source: Some("tinylid".to_string()),
                        ..self.provenance_for(pack)
                    }));
                }
            }
        };

        let (pack, code) = self.pack_for(&lang).ok_or_else(|| {
            let loaded: Vec<&str> = self.packs.iter().flat_map(|p| p.langs.iter().map(String::as_str)).collect();
            anyhow::anyhow!(
                "language {lang:?} is not loaded (loaded: {}). Add it to [asr.tinyasr] languages and fetch it with {FETCH_SCRIPT}",
                loaded.join(", ")
            )
        })?;

        let mut job = tinyasr::Transcription::new(&pack.models, &code, self.beam)
            .map_err(|e| anyhow::anyhow!("tinyasr ({}): {e}", pack.id))?;
        if !vocabulary.is_empty() {
            let phrases: Vec<&str> = vocabulary.iter().map(String::as_str).collect();
            // A score of 0 selects tinyasr's default biasing score
            job.set_context_phrases(&phrases, 0.0);
        }
        job.push(samples);
        job.finish();
        let model_lang = job.lang().to_string();
        let words: Vec<tinyasr::Word> = job.by_ref().flatten().collect();

        tracing::debug!(words = words.len(), language = %model_lang, model = %pack.id, "tinyasr transcription complete");

        let mut transcript = Transcript::new();
        if source == "tinylid" {
            transcript = transcript.with_detected_language(Some(model_lang.clone()));
        }
        let monologue = words_to_monologue(&words);
        if !monologue.elements.is_empty() {
            transcript.monologues.push(monologue);
        }
        Ok(transcript.with_provenance(AsrProvenance {
            language: Some(model_lang),
            language_source: Some(source.to_string()),
            language_probability: probability,
            ..self.provenance_for(pack)
        }))
    }

    fn model_info(&self) -> String {
        let ids: Vec<&str> = self.packs.iter().map(|p| p.id.as_str()).collect();
        format!(
            "tinyasr models: {} @ {} (CPU, tinylid: {})",
            ids.join(", "),
            self.revision,
            if self.lid.is_some() { "on" } else { "off" }
        )
    }

    fn provenance(&self) -> AsrProvenance {
        self.provenance_for(&self.packs[0])
    }
}

/// Punctuation that tinyasr attaches to words, split off into `punct` elements.
fn is_punct(c: char) -> bool {
    c.is_ascii_punctuation()
        || matches!(
            c,
            '…' | '—'
                | '–'
                | '«'
                | '»'
                | '“'
                | '”'
                | '„'
                | '‘'
                | '’'
                | '¿'
                | '¡'
                | '。'
                | '、'
                | '，'
                | '！'
                | '？'
                | '；'
                | '：'
                | '「'
                | '」'
                | '『'
                | '』'
                | '（'
                | '）'
                | '،'
                | '؟'
                | '؛'
                | '۔'
                | '।'
                | '॥'
                | '።'
                | '፣'
                | '။'
                | '၊'
                | '׳'
                | '״'
        )
}

fn round_ms(t: f32) -> f64 {
    (t as f64 * 1000.0).round() / 1000.0
}

fn punct(value: String) -> Element {
    Element {
        element_type: ElementType::Punct,
        value,
        ts: None,
        end_ts: None,
        confidence: None,
    }
}

/// Map tinyasr words onto one monologue (speaker 0).
///
/// tinyasr writes punctuation into the word (`"Americans."`); it becomes a separate
/// `punct` element, one per character. Words are separated by a `" "` element unless the
/// next word joins without a space (Chinese characters, Khmer syllables). tinyasr gives no
/// per-word confidence, so `confidence` is left out.
pub fn words_to_monologue(words: &[tinyasr::Word]) -> Monologue {
    let mut m = Monologue::new(0);
    for (i, w) in words.iter().enumerate() {
        let text = w.text.trim();
        if text.is_empty() {
            continue;
        }
        if i > 0 && !w.join && !m.elements.is_empty() {
            m.elements.push(punct(" ".to_string()));
        }
        let core_start = text.find(|c: char| !is_punct(c));
        let Some(start) = core_start else {
            // Punctuation only
            m.elements
                .extend(text.chars().map(|c| punct(c.to_string())));
            continue;
        };
        let end = text
            .char_indices()
            .rev()
            .find(|&(_, c)| !is_punct(c))
            .map(|(i, c)| i + c.len_utf8())
            .unwrap_or(text.len());
        m.elements
            .extend(text[..start].chars().map(|c| punct(c.to_string())));
        m.elements.push(Element {
            element_type: ElementType::Text,
            value: text[start..end].to_string(),
            ts: Some(round_ms(w.start)),
            end_ts: Some(round_ms(w.end)),
            confidence: None,
        });
        m.elements
            .extend(text[end..].chars().map(|c| punct(c.to_string())));
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, start: f32, end: f32, join: bool) -> tinyasr::Word {
        tinyasr::Word {
            text: text.to_string(),
            start,
            end,
            join,
        }
    }

    fn values(m: &Monologue) -> Vec<(&str, &str)> {
        m.elements
            .iter()
            .map(|e| {
                let t = match e.element_type {
                    ElementType::Text => "text",
                    ElementType::Punct => "punct",
                };
                (t, e.value.as_str())
            })
            .collect()
    }

    #[test]
    fn splits_punctuation_and_spaces_words() {
        let m = words_to_monologue(&[
            word("And", 0.48, 0.52, false),
            word("Americans.", 1.6, 2.2, false),
            word("«Ask", 3.52, 3.8, false),
            word("not?»", 4.32, 4.36, false),
        ]);
        assert_eq!(
            values(&m),
            vec![
                ("text", "And"),
                ("punct", " "),
                ("text", "Americans"),
                ("punct", "."),
                ("punct", " "),
                ("punct", "«"),
                ("text", "Ask"),
                ("punct", " "),
                ("text", "not"),
                ("punct", "?"),
                ("punct", "»"),
            ]
        );
        let first = &m.elements[0];
        assert_eq!(first.ts, Some(0.48));
        assert_eq!(first.end_ts, Some(0.52));
        assert_eq!(first.confidence, None);
        assert_eq!(m.speaker, 0);
    }

    #[test]
    fn joined_words_get_no_space() {
        let m = words_to_monologue(&[word("你", 0.0, 0.2, false), word("好。", 0.2, 0.4, true)]);
        assert_eq!(
            values(&m),
            vec![("text", "你"), ("text", "好"), ("punct", "。")]
        );
    }

    #[test]
    fn keeps_combining_marks_and_inner_apostrophes() {
        // Devanagari vowel signs are not punctuation; "don't" keeps its apostrophe
        let m = words_to_monologue(&[word("है।", 0.0, 0.3, false), word("don't", 0.3, 0.6, false)]);
        assert_eq!(
            values(&m),
            vec![
                ("text", "है"),
                ("punct", "।"),
                ("punct", " "),
                ("text", "don't")
            ]
        );
    }

    #[test]
    fn plain_text_and_srt_from_words() {
        let m = words_to_monologue(&[
            word("Ask", 3.52, 3.8, false),
            word("not.", 4.32, 4.36, false),
        ]);
        let mut t = Transcript::new();
        t.monologues.push(m);
        assert_eq!(t.to_plain_text(), "Speaker 0: Ask not.");
        assert!(
            t.to_srt()
                .contains("00:00:03,520 --> 00:00:04,360\nAsk not.")
        );
    }

    #[test]
    fn empty_and_punct_only_words() {
        assert!(words_to_monologue(&[]).elements.is_empty());
        let m = words_to_monologue(&[word(" ", 0.0, 0.1, false), word("—", 0.1, 0.2, false)]);
        assert_eq!(values(&m), vec![("punct", "—")]);
    }

    #[test]
    fn best_code_prefers_exact_matches() {
        let uz = ["en", "uz-Latn", "uz-Latin-Russian", "uz-Cyrl"];
        assert_eq!(best_code(uz, "uz-Cyrl"), Some(("uz-Cyrl", 0)));
        assert_eq!(best_code(uz, "uz"), Some(("uz-Latn", 1)));
        assert_eq!(best_code(uz, "en-US"), Some(("en", 2)));
        assert_eq!(
            best_code(["bg", "sr", "sr_latn"], "sr-Latn"),
            Some(("sr_latn", 0))
        );
        assert_eq!(
            best_code(["zh-Hans", "zh-Hant"], "zh"),
            Some(("zh-Hans", 1))
        );
        assert_eq!(best_code(["fr", "de"], "es"), None);
    }

    #[test]
    fn language_matching() {
        assert_eq!(match_rank("en", "en"), Some(0));
        assert_eq!(match_rank("en", "EN"), Some(0));
        assert_eq!(match_rank("en", "en-US"), Some(2));
        assert_eq!(match_rank("uz-Cyrl", "uz_cyrl"), Some(0));
        assert_eq!(match_rank("uz-Latn", "uz"), Some(1));
        assert_eq!(match_rank("zh-Hans", "zh"), Some(1));
        assert_eq!(match_rank("en", "es"), None);
        assert_eq!(match_rank("en", ""), None);
    }

    const LOCK: &str = r#"
repo = "TelegramMessenger/TinyASR"
revision = "0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239"

[languages]
en = "en-ru-uk"
es = "en-es-it-pt"

[[files]]
id = "silero_vad"
kind = "vad"
source = "models/silero_vad.onnx.gz"
file = "silero_vad.onnx"
sha256 = "00"
unpacked_sha256 = "11"

[[files]]
id = "en-es-it-pt"
kind = "asr"
source = "models/en-es-it-pt.tzf.gz"
file = "en-es-it-pt.tzf"
sha256 = "22"
unpacked_sha256 = "33"
languages = ["en", "es", "it", "pt"]

[[files]]
id = "en-ru-uk"
kind = "asr"
source = "models/en-ru-uk.tzf.gz"
file = "en-ru-uk.tzf"
sha256 = "44"
unpacked_sha256 = "55"
languages = ["en", "ru", "uk"]
"#;

    #[test]
    fn lock_file_parses_and_picks_recognizers() {
        let lock = ModelLock::parse(LOCK).unwrap();
        assert_eq!(lock.revision, "0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239");
        // the fetched default for a language wins over file order
        assert_eq!(lock.recognizer_for("en").unwrap().id, "en-ru-uk");
        assert_eq!(lock.recognizer_for("es").unwrap().id, "en-es-it-pt");
        // a language that was not fetched by name, found in a recognizer's list
        assert_eq!(lock.recognizer_for("uk").unwrap().id, "en-ru-uk");
        assert!(lock.recognizer_for("de").is_none());
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vg-tinyasr-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn missing_lock_file_names_the_fetch_script() {
        let dir = temp_dir("nolock");
        let config = TinyAsrConfig {
            model_dir: dir.to_string_lossy().to_string(),
            languages: vec!["en".to_string()],
        };
        let err = TinyAsrEngine::new(&config, 1).err().unwrap().to_string();
        assert!(
            err.contains(FETCH_SCRIPT) && err.contains(LOCK_FILE),
            "{err}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn missing_language_and_files_are_errors() {
        let dir = temp_dir("nofiles");
        std::fs::write(dir.join(LOCK_FILE), LOCK).unwrap();
        let mut config = TinyAsrConfig {
            model_dir: dir.to_string_lossy().to_string(),
            languages: vec!["de".to_string()],
        };
        let err = TinyAsrEngine::new(&config, 1).err().unwrap().to_string();
        assert!(
            err.contains("\"de\"") && err.contains(FETCH_SCRIPT),
            "{err}"
        );

        // two languages need tinylid, which this lock does not list
        config.languages = vec!["en".to_string(), "es".to_string()];
        let err = TinyAsrEngine::new(&config, 1).err().unwrap().to_string();
        assert!(err.contains("tinylid.bin"), "{err}");

        // listed, but not on disk
        config.languages = vec!["en".to_string()];
        let err = TinyAsrEngine::new(&config, 1).err().unwrap().to_string();
        assert!(
            err.contains("silero_vad.onnx") && err.contains(FETCH_SCRIPT),
            "{err}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn hash_mismatch_is_an_error() {
        let dir = temp_dir("badhash");
        std::fs::write(dir.join(LOCK_FILE), LOCK).unwrap();
        std::fs::write(dir.join("silero_vad.onnx"), b"not the real file").unwrap();
        let config = TinyAsrConfig {
            model_dir: dir.to_string_lossy().to_string(),
            languages: vec!["en".to_string()],
        };
        let err = TinyAsrEngine::new(&config, 1).err().unwrap().to_string();
        assert!(
            err.contains("SHA-256") && err.contains("records 11"),
            "{err}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
