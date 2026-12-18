//! Station metadata model — Windows port of `StationMetadata` (src/api/station_metadata.rs).
//!
//! Field names are kept identical to the radio-browser.info JSON shape so that
//! the serde round-trip with the community database works exactly like on Linux.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt::Write;
use std::str::FromStr;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StationMetadata {
    pub changeuuid: String,
    pub stationuuid: String,
    pub name: String,
    #[serde(serialize_with = "url_to_str")]
    #[serde(deserialize_with = "str_to_url")]
    pub url: Option<url::Url>,
    #[serde(serialize_with = "url_to_str")]
    #[serde(deserialize_with = "str_to_url")]
    pub url_resolved: Option<url::Url>,
    #[serde(serialize_with = "url_to_str")]
    #[serde(deserialize_with = "str_to_url")]
    pub homepage: Option<url::Url>,
    #[serde(serialize_with = "url_to_str")]
    #[serde(deserialize_with = "str_to_url")]
    pub favicon: Option<url::Url>,
    pub tags: String,
    pub country: String,
    pub countrycode: String,
    pub state: String,
    pub language: String,
    pub languagecodes: String,
    pub votes: i32,
    pub lastchangetime: Option<String>,
    pub lastchangetime_iso8601: Option<String>,
    pub codec: String,
    pub bitrate: i32,
    pub hls: i32,
    pub lastcheckok: i32,
    pub lastchecktime: Option<String>,
    pub lastchecktime_iso8601: Option<String>,
    pub lastcheckoktime: Option<String>,
    pub lastcheckoktime_iso8601: Option<String>,
    pub lastlocalchecktime: Option<String>,
    pub clicktimestamp: Option<String>,
    pub clicktimestamp_iso8601: Option<String>,
    pub clickcount: i32,
    pub clicktrend: i32,
    pub ssl_error: i32,
    pub geo_lat: Option<f32>,
    pub geo_long: Option<f32>,
    pub has_extended_info: bool,
}

impl StationMetadata {
    /// Tags formatted like the GNOME UI ("Rock, Pop", title-cased).
    /// Mirrors `StationMetadata::formatted_tags()` from the Linux source.
    pub fn formatted_tags(&self) -> String {
        let mut out = String::new();
        for tag in self.tags.split(',') {
            let tag = tag.trim();
            if tag.is_empty() {
                continue;
            }
            let _ = write!(out, ", {}", title_case(tag));
        }
        if out.starts_with(", ") {
            out[2..].to_string()
        } else {
            out
        }
    }

    /// Metadata for a manually added local station (src/ui/add_station_dialog.rs).
    pub fn new(name: String, url: url::Url) -> Self {
        Self {
            name,
            url: Some(url.clone()),
            url_resolved: Some(url),
            ..Default::default()
        }
    }
}

/// Minimal title-casing so we do not need the `cruet` crate on Windows.
fn title_case(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase(),
        None => String::new(),
    }
}

fn url_to_str<S>(url: &Option<url::Url>, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    let value = url.as_ref().map(|u| u.as_str()).unwrap_or("");
    serializer.serialize_str(value)
}

fn str_to_url<'de, D>(deserializer: D) -> Result<Option<url::Url>, D::Error>
where
    D: Deserializer<'de>,
{
    let s = String::deserialize(deserializer)?;
    Ok(url::Url::from_str(&s).ok())
}

/// A station as used by the UI layer (wraps metadata + optional custom cover).
/// Windows port of `SwStation` (src/api/station.rs) — a plain struct instead of
/// a GObject, shared via `Arc`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Station {
    pub uuid: String,
    pub is_local: bool,
    pub metadata: StationMetadata,
    /// Custom cover image bytes (local stations). Favicon downloads are
    /// resolved lazily on the frontend to keep the Rust side simple.
    #[serde(skip)]
    pub custom_cover: Option<Vec<u8>>,
    /// Stations fetched from radio-browser whose metadata update failed.
    #[serde(default)]
    pub orphaned: bool,
}

impl Station {
    pub fn new(uuid: String, is_local: bool, metadata: StationMetadata) -> Self {
        Station {
            uuid,
            is_local,
            metadata,
            custom_cover: None,
            orphaned: false,
        }
    }

    pub fn title(&self) -> &str {
        &self.metadata.name
    }

    /// Best stream URL, preferring the server-resolved one (same order as
    /// `SwPlayer::set_station` in the Linux source).
    pub fn stream_url(&self) -> Option<&url::Url> {
        self.metadata
            .url_resolved
            .as_ref()
            .or(self.metadata.url.as_ref())
    }

    pub fn set_metadata(&mut self, metadata: StationMetadata) {
        // Keep the uuid in sync, exactly like `SwStation::set_metadata`.
        let mut metadata = metadata;
        metadata.stationuuid = self.uuid.clone();
        self.metadata = metadata;
    }
}
