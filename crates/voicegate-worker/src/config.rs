//! Worker configuration loading
//!
//! Starts from [`AppConfig::default`], merges the TOML file named by `VOICEGATE_CONFIG`
//! (if set), then applies the `VOICEGATE_*` environment overrides.

use voicegate_common::AppConfig;

/// Environment variable naming an optional TOML config file.
pub const ENV_CONFIG_FILE: &str = "VOICEGATE_CONFIG";

/// Load the worker configuration.
pub fn load() -> anyhow::Result<AppConfig> {
    let file = std::env::var(ENV_CONFIG_FILE)
        .ok()
        .filter(|p| !p.trim().is_empty());
    let mut config = from_file(file.as_deref())?;
    config.apply_env_overrides()?;
    Ok(config)
}

/// Defaults, with the TOML file at `path` (if any) merged over them.
pub fn from_file(path: Option<&str>) -> anyhow::Result<AppConfig> {
    let mut builder =
        config::Config::builder().add_source(config::Config::try_from(&AppConfig::default())?);
    if let Some(path) = path {
        builder =
            builder.add_source(config::File::new(path, config::FileFormat::Toml).required(true));
    }
    let config = builder
        .build()
        .map_err(|e| anyhow::anyhow!("cannot read config {}: {e}", path.unwrap_or("(defaults)")))?;
    Ok(config.try_deserialize()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use voicegate_common::AsrEngineKind;

    #[test]
    fn defaults_without_file() {
        let c = from_file(None).unwrap();
        assert_eq!(c.asr.engine, AsrEngineKind::Tinyasr);
        assert_eq!(c.asr.tinyasr.model_dir, "/models/tinyasr");
        assert_eq!(c.asr.tinyasr.languages, vec!["en"]);
    }

    #[test]
    fn file_overrides_asr_section() {
        let dir = std::env::temp_dir().join(format!("vg-config-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("worker.toml");
        std::fs::write(
            &path,
            r#"
[asr]
engine = "whisper"
model_path = "/m/ggml.bin"

[asr.tinyasr]
model_dir = "/srv/tinyasr"
languages = ["de", "fr"]
"#,
        )
        .unwrap();
        let c = from_file(Some(path.to_str().unwrap())).unwrap();
        assert_eq!(c.asr.engine, AsrEngineKind::Whisper);
        assert_eq!(c.asr.model_path, "/m/ggml.bin");
        assert_eq!(c.asr.tinyasr.model_dir, "/srv/tinyasr");
        assert_eq!(c.asr.tinyasr.languages, vec!["de", "fr"]);
        // untouched sections keep their defaults
        assert_eq!(c.storage.bucket, "voicegate-data");

        std::fs::write(&path, "[asr]\nengine = \"kaldi\"\n").unwrap();
        assert!(from_file(Some(path.to_str().unwrap())).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn missing_file_is_an_error() {
        assert!(from_file(Some("/nonexistent/voicegate.toml")).is_err());
    }
}
