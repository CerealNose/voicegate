//! Config command implementation

use anyhow::Result;

use crate::ConfigCommands;
use crate::config::CliConfig;
use crate::output::{print_error, print_info, print_success};

pub async fn run(command: &ConfigCommands, config: &CliConfig) -> Result<()> {
    match command {
        ConfigCommands::Init => init_config().await,

        ConfigCommands::Set { key, value } => {
            let mut config = config.clone();
            config.set(key, value)?;
            config.save()?;
            print_success(&format!("Set {} = {}", key, value));
            Ok(())
        }

        ConfigCommands::Get { key } => match config.get(key) {
            Some(value) => {
                println!("{}", value);
                Ok(())
            }
            None => {
                print_error(&format!("Unknown config key: {}", key));
                std::process::exit(1);
            }
        },

        ConfigCommands::Path => {
            println!("{}", CliConfig::config_path().display());
            Ok(())
        }
    }
}

async fn init_config() -> Result<()> {
    print_info("Voicegate CLI Setup");
    println!();

    // Get API key
    eprint!("Enter your API key: ");
    let mut api_key = String::new();
    std::io::stdin().read_line(&mut api_key)?;
    let api_key = api_key.trim();

    if api_key.is_empty() {
        print_error("API key cannot be empty");
        std::process::exit(1);
    }

    // Validate API key format
    if !api_key.starts_with("voicegate_") {
        print_error("Invalid API key format. Keys should start with 'voicegate_'");
        std::process::exit(1);
    }

    // Get endpoint (optional)
    eprint!("API endpoint (press Enter for default https://voicegate.internal): ");
    let mut endpoint = String::new();
    std::io::stdin().read_line(&mut endpoint)?;
    let endpoint = endpoint.trim();

    // Create config
    let mut config = CliConfig::default();
    config.auth.api_key = Some(api_key.to_string());
    if !endpoint.is_empty() {
        config.defaults.endpoint = endpoint.to_string();
    }

    // Save
    config.save()?;

    println!();
    print_success(&format!(
        "Configuration saved to: {}",
        CliConfig::config_path().display()
    ));
    print_info("You can now use the CLI without specifying --api-key");

    Ok(())
}
