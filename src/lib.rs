//! Shortwave for Windows — a native desktop internet radio player.
//!
//! The original Linux application was built on GTK4 + GStreamer. This port
//! keeps the same product model (RadioBrowser catalogue, personal library,
//! persistent settings) on top of Tauri 2, reqwest, rodio and SQLite.

pub mod api;
pub mod audio;
pub mod icy;
pub mod desktop;
#[cfg(windows)]
mod windows_desktop;
pub mod commands;
pub mod database;
pub mod models;
pub mod settings;
pub mod station_request;

use std::sync::Arc;
use tauri::Manager;

#[cfg(test)]
mod capability_tests {
    #[test]
    fn main_window_can_subscribe_to_native_playback_events() {
        let capability: serde_json::Value = serde_json::from_str(
            include_str!("../capabilities/main.json"),
        ).unwrap();
        let windows = capability["windows"].as_array().unwrap();
        assert!(windows.iter().any(|window| window == "main"));
        let permissions = capability["permissions"].as_array().unwrap();
        assert!(permissions.iter().any(|permission| permission == "core:event:allow-listen"));
        assert!(permissions.iter().any(|permission| permission == "core:event:allow-unlisten"));
    }
}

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
            desktop::test_notification,
        ])
        .setup(|app| {
            #[cfg(windows)]
            if let Err(error) = unsafe { windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(windows::core::w!("de.haeckerfelix.Shortwave")) } {
                tracing::warn!("Unable to set Windows application identity: {error}");
            }
            api::cache::Cache::new(api::cache::cache_dir()).prune();
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_title("Shortwave");
            }
            desktop::start(app.handle().clone());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to build Shortwave")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                let state = app.state::<Arc<commands::AppState>>();
                state.exiting.store(true, std::sync::atomic::Ordering::Relaxed);
                state.engine.stop();
            }
        });
}
