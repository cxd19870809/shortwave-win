//! Observe playback even when the webview is unfocused or throttled.
use std::sync::atomic::Ordering;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager, State};

use crate::audio::PlaybackState;
use crate::commands::{playback_status, AppState, PlaybackStatus};

pub enum DesktopCommand {
    Refresh,
    Play,
    Pause,
    Stop,
    Next,
    Previous,
    TestNotification(mpsc::SyncSender<Result<(), String>>),
}

pub(crate) fn refresh(state: &AppState) {
    if let Some(sender) = state.desktop_tx.lock().as_ref() {
        let _ = sender.send(DesktopCommand::Refresh);
    }
}

#[tauri::command]
pub fn test_notification(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let sender = state.desktop_tx.lock().clone().ok_or("桌面服务尚未就绪")?;
    let (tx, rx) = mpsc::sync_channel(1);
    sender
        .send(DesktopCommand::TestNotification(tx))
        .map_err(|_| "桌面服务已停止")?;
    rx.recv_timeout(Duration::from_secs(4))
        .map_err(|_| "通知请求超时")?
}

pub fn start(app: tauri::AppHandle) {
    let state = Arc::clone(app.state::<Arc<AppState>>().inner());
    let (tx, rx) = mpsc::channel();
    *state.desktop_tx.lock() = Some(tx.clone());
    #[cfg(windows)]
    let hwnd = app
        .get_webview_window("main")
        .and_then(|window| window.hwnd().ok())
        .map(|handle| handle.0 as isize);
    let result = std::thread::Builder::new().name("shortwave-desktop".into()).spawn(move || {
        #[cfg(windows)]
        let mut native = match crate::windows_desktop::WindowsDesktop::new(hwnd, tx) {
            Ok(native) => Some(native),
            Err(error) => { tracing::warn!("Windows desktop integration unavailable: {error}"); None }
        };
        let mut previous = String::new();
        let mut notifications = NotificationPolicy::default();
        while !state.exiting.load(Ordering::Relaxed) {
            match rx.recv_timeout(Duration::from_millis(250)) {
                Ok(DesktopCommand::TestNotification(reply)) => {
                    #[cfg(windows)]
                    let result = native.as_mut().ok_or_else(|| "Windows 通知服务不可用".to_string())
                        .and_then(|native| native.notify("Shortwave", "桌面通知已就绪。电台或曲目更新时会在这里显示。"));
                    #[cfg(not(windows))]
                    let result = Err("此版本的桌面通知仅支持 Windows".to_string());
                    let _ = reply.send(result);
                }
                Ok(DesktopCommand::Refresh) => previous.clear(),
                Ok(action) => apply_action(&state, action),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            let status = playback_status(&state);
            let serialized = serde_json::to_string(&status).unwrap_or_default();
            if serialized != previous {
                tracing::debug!(mode = status.state_name, track = ?status.track_title, "Synchronizing desktop playback");
                #[cfg(windows)]
                if let Some(native) = native.as_mut() {
                    if let Err(error) = native.update(&status, !library_stations(&state).is_empty()) {
                        tracing::warn!("Unable to update Windows media session: {error}");
                    }
                }
                let _ = app.emit("playback-changed", &status);
                tracing::debug!("Desktop playback synchronized");
                previous = serialized;
            }
            if let Some((title, body)) = notifications.update(&status, state.settings.lock().notifications, Instant::now()) {
                #[cfg(windows)]
                if let Some(native) = native.as_mut() {
                    if let Err(error) = native.notify(&title, &body) { tracing::warn!("Desktop notification failed: {error}"); }
                }
                #[cfg(not(windows))]
                let _ = (title, body);
            }
        }
    });
    if let Err(error) = result {
        tracing::error!("Unable to start desktop integration: {error}");
    }
}

fn library_stations(state: &AppState) -> Vec<crate::models::Station> {
    state
        .library
        .lock()
        .as_ref()
        .map(|library| library.list_stations())
        .unwrap_or_default()
}

fn apply_action(state: &AppState, action: DesktopCommand) {
    match action {
        DesktopCommand::Play => {
            if state.engine.state() == PlaybackState::Paused {
                state.engine.resume();
            } else if matches!(
                state.engine.state(),
                PlaybackState::Stopped | PlaybackState::Error
            ) {
                let station = state.current_station.lock().clone();
                if let Some(station) = station {
                    if let Err(error) = crate::commands::begin_station(station, state) {
                        tracing::warn!("Media play failed: {error}");
                    }
                }
            }
        }
        DesktopCommand::Pause => state.engine.pause(),
        DesktopCommand::Stop => {
            state.engine.stop();
            *state.current_station.lock() = None;
        }
        DesktopCommand::Next | DesktopCommand::Previous => {
            let stations = library_stations(state);
            if stations.is_empty() {
                return;
            }
            let current = state
                .current_station
                .lock()
                .as_ref()
                .map(|station| station.uuid.clone());
            let index = stations
                .iter()
                .position(|station| Some(&station.uuid) == current.as_ref());
            let index = match (index, action) {
                (Some(index), DesktopCommand::Previous) => {
                    (index + stations.len() - 1) % stations.len()
                }
                (Some(index), _) => (index + 1) % stations.len(),
                (None, _) => 0,
            };
            if let Err(error) = crate::commands::begin_station(stations[index].clone(), state) {
                tracing::warn!("Media station change failed: {error}");
            }
        }
        DesktopCommand::TestNotification(_) | DesktopCommand::Refresh => {}
    }
}

/// Deduplicate resumes and repeated ICY blocks; coalesce quick changes into
/// one latest notification, at most once per 15 seconds, without a queue.
#[derive(Default)]
struct NotificationPolicy {
    observed: Option<(String, Option<String>)>,
    pending: Option<(String, String)>,
    last_sent: Option<Instant>,
}

impl NotificationPolicy {
    fn update(
        &mut self,
        status: &PlaybackStatus,
        enabled: bool,
        now: Instant,
    ) -> Option<(String, String)> {
        if !enabled {
            self.pending = None;
        }
        if matches!(status.state_name, "stopped" | "error" | "loading") {
            self.observed = None;
            self.pending = None;
            return None;
        }
        if status.state_name != "playing" {
            return None;
        }
        let station = status.station.as_ref()?;
        let key = (station.uuid.clone(), status.track_title.clone());
        if self.observed.as_ref() != Some(&key) {
            self.pending = enabled.then(|| {
                (
                    station.metadata.name.clone(),
                    status
                        .track_title
                        .clone()
                        .unwrap_or_else(|| "正在播放".into()),
                )
            });
            self.observed = Some(key);
        }
        if !enabled {
            self.pending = None;
            return None;
        }
        if self
            .last_sent
            .is_some_and(|last| now.duration_since(last) < Duration::from_secs(15))
        {
            return None;
        }
        let notification = self.pending.take()?;
        self.last_sent = Some(now);
        Some(notification)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn status(title: Option<&str>) -> PlaybackStatus {
        let station = crate::models::Station::new(
            "test".into(),
            true,
            crate::models::StationMetadata::new(
                "Test Radio".into(),
                url::Url::parse("http://localhost/stream").unwrap(),
            ),
        );
        PlaybackStatus {
            state: 2,
            state_name: "playing",
            track_title: title.map(str::to_string),
            error: None,
            station: Some(station),
            volume: 0.8,
            muted: false,
            recording_path: None,
        }
    }
    #[test]
    fn notification_policy_deduplicates_coalesces_and_honors_opt_out() {
        let mut policy = NotificationPolicy::default();
        let now = Instant::now();
        assert!(policy.update(&status(Some("A")), true, now).is_some());
        assert!(policy
            .update(&status(Some("A")), true, now + Duration::from_secs(20))
            .is_none());
        assert!(policy
            .update(&status(Some("B")), true, now + Duration::from_secs(21))
            .is_some());
        assert!(policy
            .update(&status(Some("C")), true, now + Duration::from_secs(22))
            .is_none());
        assert!(policy
            .update(&status(Some("D")), true, now + Duration::from_secs(23))
            .is_none());
        assert_eq!(
            policy
                .update(&status(Some("D")), true, now + Duration::from_secs(36))
                .unwrap()
                .1,
            "D"
        );
        assert!(policy
            .update(&status(Some("E")), false, now + Duration::from_secs(60))
            .is_none());
        assert!(policy
            .update(&status(Some("E")), true, now + Duration::from_secs(61))
            .is_none());
        let mut paused = status(Some("E"));
        paused.state_name = "paused";
        assert!(policy
            .update(&paused, true, now + Duration::from_secs(62))
            .is_none());
        assert!(policy
            .update(&status(Some("E")), true, now + Duration::from_secs(63))
            .is_none());
    }
}
