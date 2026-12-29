//! Data models for Voicegate API
//!
//! These models follow the Rev.ai job API shape, so existing clients for that API can point at voicegate.

mod account;
mod error;
mod job;
mod nlp;
mod transcript;
mod vocabulary;

pub use account::*;
pub use error::*;
pub use job::*;
pub use nlp::*;
pub use transcript::*;
pub use vocabulary::*;
