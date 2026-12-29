//! CLI configuration management

use std::path::PathBuf;

use anyhow::Result;
use serde::{Deserialize, Serialize};

/// CLI configuration
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CliConfig {
    #[serde(default)]
    pub auth: AuthConfig,
    #[serde(default)]
    pub defaults: DefaultsConfig,
}

/// Authentication configuration
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AuthConfig {
    pub api_key: Option<String>,
}

/// Default settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DefaultsConfig {
    #[serde(default = "default_endpoint")]
    pub endpoint: String,
    #[serde(default = "default_output")]
    pub output_format: String,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default = "default_poll_interval")]
    pub poll_interval: u64,
    #[serde(default = "default_timeout")]
    pub timeout: u64,
}

fn default_endpoint() -> String {
    "https://voicegate.internal".to_string()
}

fn default_output() -> String {
    "json".to_string()
}

fn default_language() -> String {
    "en".to_string()
}

fn default_poll_interval() -> u64 {
    2
}

fn default_timeout() -> u64 {
    3600
}

impl Default for DefaultsConfig {
    fn default() -> Self {
        Self {
            endpoint: default_endpoint(),
            output_format: default_output(),
            language: default_language(),
            poll_interval: default_poll_interval(),
            timeout: default_timeout(),
        }
    }
}

impl CliConfig {
    /// Get the config file path
    pub fn config_path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("voicegate")
            .join("config.toml")
    }

    /// Load configuration from file
    pub fn load() -> Result<Self> {
        let path = Self::config_path();
        if path.exists() {
            let content = std::fs::read_to_string(&path)?;
            Ok(toml::from_str(&content)?)
        } else {
            Ok(Self::default())
        }
    }

    /// Save configuration to file
    pub fn save(&self) -> Result<()> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let content = toml::to_string_pretty(self)?;
        std::fs::write(&path, content)?;
        Ok(())
    }

    /// Resolve API key from multiple sources
    /// Priority: CLI flag > env var > config file
    pub fn resolve_api_key(&self, cli_key: Option<&str>) -> Option<String> {
        cli_key
            .map(String::from)
            .or_else(|| std::env::var("VOICEGATE_API_KEY").ok())
            .or_else(|| self.auth.api_key.clone())
    }

    /// Resolve endpoint from multiple sources
    pub fn resolve_endpoint(&self, cli_endpoint: Option<&str>) -> String {
        cli_endpoint
            .map(String::from)
            .or_else(|| std::env::var("VOICEGATE_ENDPOINT").ok())
            .unwrap_or_else(|| self.defaults.endpoint.clone())
    }

    /// Set a configuration value
    pub fn set(&mut self, key: &str, value: &str) -> Result<()> {
        match key {
            "api_key" => self.auth.api_key = Some(value.to_string()),
            "endpoint" => self.defaults.endpoint = value.to_string(),
            "output_format" => self.defaults.output_format = value.to_string(),
            "language" => self.defaults.language = value.to_string(),
            "poll_interval" => self.defaults.poll_interval = value.parse()?,
            "timeout" => self.defaults.timeout = value.parse()?,
            _ => anyhow::bail!("Unknown config key: {}", key),
        }
        Ok(())
    }

    /// Get a configuration value
    pub fn get(&self, key: &str) -> Option<String> {
        match key {
            "api_key" => self.auth.api_key.clone(),
            "endpoint" => Some(self.defaults.endpoint.clone()),
            "output_format" => Some(self.defaults.output_format.clone()),
            "language" => Some(self.defaults.language.clone()),
            "poll_interval" => Some(self.defaults.poll_interval.to_string()),
            "timeout" => Some(self.defaults.timeout.to_string()),
            _ => None,
        }
    }
}
