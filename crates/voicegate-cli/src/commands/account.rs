//! Account command implementation

use anyhow::Result;

use crate::client::VoicegateClient;
use crate::output::{OutputFormat, format_account};

pub async fn run(api_key: &str, endpoint: &str, output: OutputFormat) -> Result<()> {
    let client = VoicegateClient::new(endpoint, api_key);

    let account = client.get_account().await?;
    println!("{}", format_account(&account, output));

    Ok(())
}
