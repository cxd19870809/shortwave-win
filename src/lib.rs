//! Shortwave for Windows — a native desktop internet radio player.
//!
//! The original Linux application was built on GTK4 + GStreamer. This port
//! keeps the same product model (RadioBrowser catalogue, personal library,
//! persistent settings) on top of Tauri 2, reqwest, rodio and SQLite.

pub mod api;
pub mod audio;
pub mod commands;
pub mod database;
pub mod models;
pub mod settings;
pub mod station_request;

use std::sync::Arc;
use tauri::Manager;

/// Build and run the desktop application.
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    if let Err(error) = std::fs::create_dir_all(api::cache::data_dir()) {
        tracing::warn!("Unable to create the application data directory: {error}");
    }

    let state = Arc::new(commands::AppState::new());

    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::search_stations,
            commands::play_station,
            commands::pause,
            commands::resume,
            commands::stop,
            commands::get_playback_status,
            commands::set_volume,
            commands::toggle_mute,
            commands::add_station_to_library,
            commands::add_custom_station,
            commands::remove_station_from_library,
            commands::list_library_stations,
            commands::get_settings,
            commands::update_settings,
            commands::start_recording,
            commands::stop_recording,
        ])
        .setup(|app| {
            api::cache::Cache::new(api::cache::cache_dir()).prune();
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_title("Shortwave");
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to start Shortwave");
}
