//! Shortwave for Windows — API error type.
//!
//! Ports src/api/error.rs from Linux.

use serde::Serialize;

#[derive(Debug, thiserror::Error, Serialize)]
pub enum ApiError {
    #[error("deserialization error: {0}")]
    Deserializer(String),
    #[error("network error: {0}")]
    Network(String),
    #[error("unsupported URL scheme")]
    UnsupportedUrlScheme,
    #[error("no server available")]
    NoServerAvailable,
    #[error("invalid HTTP status: {0}")]
    InvalidHttpStatus(String),
    #[error("io error: {0}")]
    Io(String),
}
