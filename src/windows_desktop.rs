//! Native SMTC (including system media keys) and unpackaged WinRT toasts.
use crate::commands::PlaybackStatus;
use crate::desktop::DesktopCommand;
use std::sync::mpsc::Sender;
use windows::core::{w, HSTRING};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
    SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Registry::*;
use windows::Win32::System::WinRT::{
    ISystemMediaTransportControlsInterop, RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED,
};
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};

const APP_ID: &str = "de.haeckerfelix.Shortwave";

pub struct WindowsDesktop {
    controls: Option<SystemMediaTransportControls>,
    button_token: Option<i64>,
    registered: bool,
}

impl WindowsDesktop {
    pub fn new(hwnd: Option<isize>, sender: Sender<DesktopCommand>) -> windows::core::Result<Self> {
        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED)?;
        }
        let mut desktop = Self {
            controls: None,
            button_token: None,
            registered: false,
        };
        if let Some(hwnd) = hwnd {
            match desktop.attach(hwnd, sender) {
                Ok(()) => tracing::info!("Windows media controls ready"),
                Err(error) => tracing::warn!("Unable to attach SMTC: {error}"),
            }
        }
        Ok(desktop)
    }

    fn attach(&mut self, hwnd: isize, sender: Sender<DesktopCommand>) -> windows::core::Result<()> {
        let interop: ISystemMediaTransportControlsInterop = windows::core::factory::<
            SystemMediaTransportControls,
            ISystemMediaTransportControlsInterop,
        >()?;
        let controls: SystemMediaTransportControls =
            unsafe { interop.GetForWindow(HWND(hwnd as *mut _))? };
        controls.SetIsPlayEnabled(true)?;
        controls.SetIsPauseEnabled(true)?;
        controls.SetIsStopEnabled(true)?;
        controls.SetIsNextEnabled(false)?;
        controls.SetIsPreviousEnabled(false)?;
        controls.SetIsFastForwardEnabled(false)?;
        controls.SetIsRewindEnabled(false)?;
        controls.SetIsEnabled(false)?;
        let handler = TypedEventHandler::<
            SystemMediaTransportControls,
            SystemMediaTransportControlsButtonPressedEventArgs,
        >::new(move |_, args| {
            let button = args.ok()?.Button()?;
            let action = match button {
                SystemMediaTransportControlsButton::Play => DesktopCommand::Play,
                SystemMediaTransportControlsButton::Pause => DesktopCommand::Pause,
                SystemMediaTransportControlsButton::Stop => DesktopCommand::Stop,
                SystemMediaTransportControlsButton::Next => DesktopCommand::Next,
                SystemMediaTransportControlsButton::Previous => DesktopCommand::Previous,
                _ => return Ok(()),
            };
            let _ = sender.send(action);
            Ok(())
        });
        self.button_token = Some(controls.ButtonPressed(&handler)?);
        self.controls = Some(controls);
        Ok(())
    }

    pub fn update(&self, status: &PlaybackStatus, has_library: bool) -> windows::core::Result<()> {
        let Some(controls) = &self.controls else {
            return Ok(());
        };
        let active = status.station.is_some()
            && matches!(status.state_name, "playing" | "paused" | "loading");
        controls.SetIsEnabled(active)?;
        controls.SetIsNextEnabled(active && has_library)?;
        controls.SetIsPreviousEnabled(active && has_library)?;
        // Keep transport capabilities available throughout the active session.
        // PlaybackStatus tells Windows which play/pause action to display.
        controls.SetIsPlayEnabled(active)?;
        controls.SetIsPauseEnabled(active)?;
        controls.SetIsStopEnabled(active)?;
        controls.SetPlaybackStatus(match status.state_name {
            "playing" => MediaPlaybackStatus::Playing,
            "paused" => MediaPlaybackStatus::Paused,
            "loading" => MediaPlaybackStatus::Changing,
            _ => MediaPlaybackStatus::Stopped,
        })?;
        let updater = controls.DisplayUpdater()?;
        updater.SetType(MediaPlaybackType::Music)?;
        let music = updater.MusicProperties()?;
        let station = status
            .station
            .as_ref()
            .map(|station| station.metadata.name.as_str())
            .unwrap_or_default();
        music.SetTitle(&HSTRING::from(
            status.track_title.as_deref().unwrap_or(station),
        ))?;
        music.SetArtist(&HSTRING::from(station))?;
        music.SetAlbumTitle(&HSTRING::from("Shortwave · 在线广播"))?;
        updater.Update()?;
        Ok(())
    }

    pub fn notify(&mut self, title: &str, body: &str) -> Result<(), String> {
        self.notify_inner(title, body)
            .map_err(|error| format!("无法显示桌面通知：{error}"))
    }

    fn notify_inner(&mut self, title: &str, body: &str) -> windows::core::Result<()> {
        if !self.registered {
            register_notification_identity()?;
            self.registered = true;
        }
        let document = XmlDocument::new()?;
        document.LoadXml(&HSTRING::from(format!("<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual><audio silent=\"true\"/></toast>", escape_xml(title), escape_xml(body))))?;
        let toast = ToastNotification::CreateToastNotification(&document)?;
        // Replace the previous now-playing toast in Notification Center.
        toast.SetTag(&HSTRING::from("now-playing"))?;
        toast.SetGroup(&HSTRING::from("playback"))?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))?
            .Show(&toast)?;
        Ok(())
    }
}

impl Drop for WindowsDesktop {
    fn drop(&mut self) {
        if let Some(controls) = &self.controls {
            let _ = controls.SetPlaybackStatus(MediaPlaybackStatus::Stopped);
            let _ = controls.SetIsEnabled(false);
            if let Some(token) = self.button_token {
                let _ = controls.RemoveButtonPressed(token);
            }
        }
        unsafe {
            RoUninitialize();
        }
    }
}

fn register_notification_identity() -> windows::core::Result<()> {
    // Per-user registration lets a portable executable send toasts under its
    // own name, without borrowing PowerShell's identity or requiring admin.
    let mut key = HKEY::default();
    unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Classes\\AppUserModelId\\de.haeckerfelix.Shortwave"),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
        .ok()?;
    }
    let result = (|| {
        let value: Vec<u8> = "Shortwave\0"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        unsafe {
            RegSetValueExW(key, w!("DisplayName"), None, REG_SZ, Some(&value)).ok()?;
        }
        Ok(())
    })();
    unsafe {
        let _ = RegCloseKey(key);
    }
    result
}

fn escape_xml(input: &str) -> String {
    input
        .chars()
        .filter(|c| *c == '\t' || *c == '\n' || *c == '\r' || *c >= ' ')
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    #[test]
    fn broadcast_text_cannot_inject_toast_markup() {
        assert_eq!(
            super::escape_xml("A&B <song> \"x\" 'y'\0"),
            "A&amp;B &lt;song&gt; &quot;x&quot; &apos;y&apos;"
        );
    }
}
