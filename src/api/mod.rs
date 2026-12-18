//! Shortwave for Windows — RadioBrowser API client + cache.
//!
//! Ports src/api/mod.rs, client.rs, cache.rs, error.rs from Linux.

pub mod cache;
pub mod client;
pub mod error;

pub use error::ApiError;

pub const STATION_SEARCH: &str = "json/stations/search";
pub const STATION_BY_UUID: &str = "json/stations/byuuid";
pub const STATS: &str = "json/stats";

// Re-export StationMetadata so other modules can use `crate::api::StationMetadata`
pub use crate::models::StationMetadata;
