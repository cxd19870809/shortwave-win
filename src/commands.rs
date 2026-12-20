//! Tauri command layer: the only bridge between the webview and native state.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use parking_lot::Mutex;
use serde::Serialize;
use tauri::{Emitter, State};

use crate::api::client;
use crate::audio::{state_to_u32, Engine, PlaybackState};
use crate::database::Library;
use crate::models::{Station, StationMetadata};
use crate::settings::{Settings, SettingsStore};
use crate::station_request::StationRequest;

pub struct AppState {
    pub desktop_tx: Mutex<Option<std::sync::mpsc::Sender<crate::desktop::DesktopCommand>>>,
    pub exiting: std::sync::atomic::AtomicBool,
    pub engine: Engine,
    pub library: Mutex<Option<Library>>,
    pub settings: Mutex<Settings>,
    pub store: SettingsStore,
    pub current_station: Mutex<Option<Station>>,
}

impl AppState {
    pub fn new() -> Self {
        let store = SettingsStore::load();
        let settings = store.read();
        let engine = Engine::new(settings.playback_volume as f32);
        let library = match Library::open() {
            Ok(library) => Some(library),
            Err(error) => {
                tracing::error!("Library unavailable: {error}");
                None
            }
        };
        Self {
            desktop_tx: Mutex::new(None),
            exiting: std::sync::atomic::AtomicBool::new(false),
            engine,
            library: Mutex::new(library),
            settings: Mutex::new(settings),
            store,
            current_station: Mutex::new(None),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct SearchResult {
    pub stations: Vec<StationMetadata>,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlaybackStatus {
    pub track_title: Option<String>,
    pub state: u32,
    pub state_name: &'static str,
    pub error: Option<String>,
    pub station: Option<Station>,
    pub volume: f64,
    pub muted: bool,
    pub recording_path: Option<String>,
}

fn emit_status(app: &tauri::AppHandle, state: &AppState) {
    let _ = app.emit("playback-changed", playback_status(state));
}

pub(crate) fn playback_status(state: &AppState) -> PlaybackStatus {
    let playback = state.engine.state();
    let name = match playback {
        PlaybackState::Stopped => "stopped",
        PlaybackState::Loading => "loading",
        PlaybackState::Playing => "playing",
        PlaybackState::Paused => "paused",
        PlaybackState::Error => "error",
    };
    PlaybackStatus {
        track_title: state.engine.track_title(),
        state: state_to_u32(playback),
        state_name: name,
        error: state.engine.error(),
        station: state.current_station.lock().clone(),
        volume: state.engine.get_volume(),
        muted: state.engine.is_muted(),
        recording_path: state.engine.recording_path(),
    }
}

/// Search the community RadioBrowser catalogue by name and optional filters.
#[tauri::command]
pub async fn search_stations(
    query: Option<String>,
    country: Option<String>,
    tag: Option<String>,
    language: Option<String>,
    limit: Option<u32>,
    state: State<'_, Arc<AppState>>,
) -> Result<SearchResult, String> {
    let clean = |value: Option<String>| {
        value
            .map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty())
    };
    let name = clean(query);
    let country = clean(country);
    let tag = clean(tag);
    let language = clean(language);
    let domain = state.settings.lock().api_lookup_domain.clone();
    let request = StationRequest {
        name,
        country,
        country_exact: Some(true),
        tag,
        tag_exact: Some(true),
        language,
        language_exact: Some(true),
        bitrate_min: Some(32),
        order: Some("votes".into()),
        reverse: Some(true),
        limit: Some(limit.unwrap_or(48).clamp(1, 100)),
        hidebroken: Some(true),
        ..Default::default()
    };
    let stations = client::search_stations(&domain, &request).await?;
    let count = stations.len();
    Ok(SearchResult { stations, count })
}

/// Begin streaming a station. `station` is the object shown in the UI, so
/// playback starts immediately without an extra catalogue round-trip.
#[tauri::command]
pub fn play_station(
    station: Station,
    state: State<'_, Arc<AppState>>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    begin_station(station, &state)?;
    emit_status(&app, &state);
    Ok(())
}

pub(crate) fn begin_station(mut station: Station, state: &AppState) -> Result<(), String> {
    if station.uuid.trim().is_empty() {
        station.uuid = station.metadata.stationuuid.clone();
    }
    if station.uuid.trim().is_empty() {
        station.uuid = uuid::Uuid::new_v4().to_string();
    }
    station.metadata.stationuuid = station.uuid.clone();
    let url = station
        .stream_url()
        .cloned()
        .ok_or_else(|| "这个电台没有可用的流媒体地址".to_string())?;
    state.engine.play(url.as_str())?;
    *state.current_station.lock() = Some(station);
    Ok(())
}

#[tauri::command]
pub fn pause(state: State<'_, Arc<AppState>>, app: tauri::AppHandle) -> Result<(), String> {
    state.engine.pause();
    emit_status(&app, &state);
    Ok(())
}

#[tauri::command]
pub fn resume(state: State<'_, Arc<AppState>>, app: tauri::AppHandle) -> Result<(), String> {
    state.engine.resume();
    emit_status(&app, &state);
    Ok(())
}

#[tauri::command]
pub fn stop(state: State<'_, Arc<AppState>>, app: tauri::AppHandle) -> Result<(), String> {
    state.engine.stop();
    *state.current_station.lock() = None;
    emit_status(&app, &state);
    Ok(())
}

#[tauri::command]
pub fn get_playback_status(state: State<'_, Arc<AppState>>) -> PlaybackStatus {
    playback_status(&state)
}

#[tauri::command]
pub fn set_volume(
    volume: f64,
    state: State<'_, Arc<AppState>>,
    app: tauri::AppHandle,
) -> Result<f64, String> {
    if !volume.is_finite() {
        return Err("音量必须是有效数字".into());
    }
    let volume = volume.clamp(0.0, 1.0);
    state.engine.set_volume(volume);
    {
        let mut settings = state.settings.lock();
        settings.playback_volume = volume;
        state.store.save(&settings)?;
    }
    emit_status(&app, &state);
    Ok(volume)
}

#[tauri::command]
pub fn toggle_mute(state: State<'_, Arc<AppState>>, app: tauri::AppHandle) -> bool {
    let muted = state.engine.toggle_mute();
    emit_status(&app, &state);
    muted
}

fn library_snapshot(state: &AppState) -> Result<Vec<Station>, String> {
    let guard = state.library.lock();
    let library = guard.as_ref().ok_or_else(|| "媒体库不可用，请检查数据目录权限".to_string())?;
    Ok(library.list_stations())
}

#[tauri::command]
pub fn add_station_to_library(
    mut station: Station,
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<Station>, String> {
    if station.stream_url().is_none() {
        return Err("这个电台没有可用的流媒体地址，无法收藏".into());
    }
    if station.uuid.trim().is_empty() {
        station.uuid = station.metadata.stationuuid.clone();
    }
    if station.uuid.trim().is_empty() {
        station.uuid = uuid::Uuid::new_v4().to_string();
    }
    station.metadata.stationuuid = station.uuid.clone();
    let guard = state.library.lock();
    let library = guard.as_ref().ok_or_else(|| "媒体库不可用，请检查数据目录权限".to_string())?;
    library.add_station(&station)?;
    crate::desktop::refresh(&state);
    Ok(library.list_stations())
}

#[tauri::command]
pub fn add_custom_station(
    name: String,
    url: String,
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<Station>, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("请输入电台名称".into());
    }
    if name.chars().count() > 120 {
        return Err("电台名称过长（最多 120 个字符）".into());
    }
    let parsed = url::Url::parse(url.trim()).map_err(|_| "请输入有效的流媒体 URL".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("仅支持 http:// 或 https:// 开头的音频流地址".into());
    }
    let uuid = uuid::Uuid::new_v4().to_string();
    let mut station = Station::new(uuid, true, StationMetadata::new(name.to_string(), parsed));
    station.metadata.stationuuid = station.uuid.clone();
    let guard = state.library.lock();
    let library = guard.as_ref().ok_or_else(|| "媒体库不可用，请检查数据目录权限".to_string())?;
    library.add_station(&station)?;
    crate::desktop::refresh(&state);
    Ok(library.list_stations())
}

#[tauri::command]
pub fn remove_station_from_library(
    uuid: String,
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<Station>, String> {
    {
        let guard = state.library.lock();
        let library = guard.as_ref().ok_or_else(|| "媒体库不可用，请检查数据目录权限".to_string())?;
        library.remove_station(&uuid)?;
    }
    crate::desktop::refresh(&state);
    library_snapshot(&state)
}

#[tauri::command]
pub fn list_library_stations(state: State<'_, Arc<AppState>>) -> Result<Vec<Station>, String> {
    library_snapshot(&state)
}

#[tauri::command]
pub fn get_settings(state: State<'_, Arc<AppState>>) -> Settings {
    state.settings.lock().clone()
}

#[tauri::command]
pub fn update_settings(
    mut settings: Settings,
    state: State<'_, Arc<AppState>>,
    app: tauri::AppHandle,
) -> Result<Settings, String> {
    if !settings.playback_volume.is_finite() {
        return Err("音量必须是有效数字".into());
    }
    settings.playback_volume = settings.playback_volume.clamp(0.0, 1.0);
    settings.api_lookup_domain = settings.api_lookup_domain.trim().trim_end_matches('/').to_string();
    if settings.api_lookup_domain.is_empty() {
        settings.api_lookup_domain = Settings::default().api_lookup_domain;
    }
    settings.recording_track_directory = settings.recording_track_directory.trim().to_string();
    state.store.save(&settings)?;
    state.engine.set_volume(settings.playback_volume);
    *state.settings.lock() = settings.clone();
    emit_status(&app, &state);
    Ok(settings)
}

fn sanitize_filename(input: &str) -> String {
    let cleaned: String = input
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .take(64)
        .collect();
    let trimmed = cleaned.trim().trim_matches('.').trim();
    if trimmed.is_empty() { "radio".into() } else { trimmed.to_string() }
}

#[tauri::command]
pub fn start_recording(state: State<'_, Arc<AppState>>, app: tauri::AppHandle) -> Result<String, String> {
    if state.engine.recording_path().is_some() {
        return Err("已经有一个录制任务正在进行".into());
    }
    let directory_setting = state.settings.lock().recording_track_directory.clone();
    let directory: PathBuf = if directory_setting.is_empty() {
        dirs::audio_dir().unwrap_or_else(crate::api::cache::data_dir).join("Shortwave Recordings")
    } else {
        PathBuf::from(directory_setting)
    };
    let station_name = state
        .current_station
        .lock()
        .as_ref()
        .map(|station| station.title().to_string())
        .unwrap_or_else(|| "radio".into());
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default();
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.subsec_millis())
        .unwrap_or_default();
    let filename = format!("{} {}-{:03}.wav", sanitize_filename(&station_name), seconds, millis);
    let path = directory.join(filename);
    let path_text = path.to_string_lossy().to_string();
    state.engine.start_recording(&path_text)?;
    emit_status(&app, &state);
    Ok(path_text)
}

#[tauri::command]
pub fn stop_recording(state: State<'_, Arc<AppState>>, app: tauri::AppHandle) -> Result<Option<String>, String> {
    let path = state.engine.stop_recording()?;
    emit_status(&app, &state);
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filename_is_safe_and_never_empty() {
        assert_eq!(sanitize_filename("Radio: Live / 24?"), "Radio_ Live _ 24_");
        assert_eq!(sanitize_filename("   "), "radio");
        assert_eq!(sanitize_filename("..\\..\\evil"), "_.._evil");
    }
}
