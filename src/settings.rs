//! Persistent user preferences stored as JSON under the app's data folder.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::audio::RecordingMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LibrarySorting {
    Name,
    Country,
    Language,
    Codec,
    Bitrate,
    Tags,
    Votes,
}

impl Default for LibrarySorting {
    fn default() -> Self {
        LibrarySorting::Name
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SortingType {
    Ascending,
    Descending,
}

impl Default for SortingType {
    fn default() -> Self {
        SortingType::Ascending
    }
}

/// User-facing settings. Unknown fields from older builds are ignored and
/// missing fields fall back to defaults, making upgrades non-destructive.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub api_lookup_domain: String,
    pub library_sorting: LibrarySorting,
    pub library_sorting_type: SortingType,
    pub playback_last_station: String,
    pub playback_past_tracks_count: i32,
    pub playback_volume: f64,
    pub recording_maximum_duration: i32,
    pub recording_minimum_duration: i32,
    pub recording_mode: RecordingMode,
    pub recording_track_directory: String,
    pub window_width: i32,
    pub window_height: i32,
    pub background_playback: bool,
    pub notifications: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            api_lookup_domain: "all.api.radio-browser.info".into(),
            library_sorting: LibrarySorting::default(),
            library_sorting_type: SortingType::default(),
            playback_last_station: String::new(),
            playback_past_tracks_count: 10,
            playback_volume: 0.8,
            recording_maximum_duration: 900,
            recording_minimum_duration: 30,
            recording_mode: RecordingMode::default(),
            recording_track_directory: String::new(),
            window_width: 1120,
            window_height: 720,
            background_playback: false,
            notifications: false,
        }
    }
}

fn settings_path() -> PathBuf {
    crate::api::cache::data_dir().join("settings.json")
}

pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub fn load() -> Self {
        Self { path: settings_path() }
    }

    /// Read and sanitise persisted settings. A damaged file never prevents
    /// the app from starting; defaults are used instead.
    pub fn read(&self) -> Settings {
        let mut settings = fs::read_to_string(&self.path)
            .ok()
            .and_then(|text| serde_json::from_str::<Settings>(&text).ok())
            .unwrap_or_default();
        if !settings.playback_volume.is_finite() {
            settings.playback_volume = Settings::default().playback_volume;
        }
        settings.playback_volume = settings.playback_volume.clamp(0.0, 1.0);
        if settings.api_lookup_domain.trim().is_empty() {
            settings.api_lookup_domain = Settings::default().api_lookup_domain;
        }
        settings
    }

    pub fn save(&self, settings: &Settings) -> Result<(), String> {
        let json = serde_json::to_string_pretty(settings)
            .map_err(|error| format!("无法序列化设置：{error}"))?;
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("无法创建设置目录：{error}"))?;
        }
        // Write to a sibling temp file first so a crash cannot leave a
        // half-written settings.json behind.
        let temp = self.path.with_extension("json.tmp");
        fs::write(&temp, json).map_err(|error| format!("无法保存设置：{error}"))?;
        fs::rename(&temp, &self.path).map_err(|error| format!("无法更新设置文件：{error}"))
    }
}
