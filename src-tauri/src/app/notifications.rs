use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::Manager;
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::UI::WindowsAndMessaging::MB_ICONINFORMATION;

use crate::services::notification::GameNotificationRequest;
use crate::state::SharedState;

#[path = "notification_transaction.rs"]
mod transaction;

pub(crate) use transaction::NotificationQueue;
pub use transaction::{
    NotificationReceiptDto, NotificationReceiptReason, NotificationReceiptStatus,
};
use transaction::{
    NotificationSource, fail_render, mismatch_receipt, publish_if_idle, publish_receipt, receipt,
    reserve_notice,
};

const __notification_test_address: &str = "127.0.0.1:47631";
const __notification_width: f64 = 275.0;
const __notification_height: f64 = 62.0;
const __notification_max_height: f64 = 240.0;
pub(crate) const __notification_default_duration_ms: u64 = 4_500;
pub(crate) const __notification_min_duration_ms: u64 = 250;
pub(crate) const __notification_max_duration_ms: u64 = 60_000;

pub(crate) use crate::services::notification::GameNotificationKind as NotificationKind;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub(crate) struct TestNotificationDto {
    pub(crate) title: String,
    pub(crate) description: String,
    #[serde(default)]
    pub(crate) kind: NotificationKind,
    #[serde(default)]
    pub(crate) duration_ms: Option<u64>,
}

#[derive(Serialize)]
struct RenderedNotificationDto<'a> {
    notification_id: u64,
    title: &'a str,
    description: &'a str,
    kind: NotificationKind,
    duration_ms: u64,
}

pub(crate) fn parse_test_notification(payload: &[u8]) -> Option<TestNotificationDto> {
    let notice = serde_json::from_slice::<TestNotificationDto>(payload).ok()?;
    let title = notice.title.trim();
    let description = notice.description.trim();
    if title.is_empty()
        || description.is_empty()
        || title.chars().count() > 80
        || description.chars().count() > 160
        || notice.duration_ms.is_some_and(|duration| {
            !(__notification_min_duration_ms..=__notification_max_duration_ms).contains(&duration)
        })
    {
        return None;
    }
    Some(TestNotificationDto {
        title: title.to_string(),
        description: description.to_string(),
        kind: notice.kind,
        duration_ms: Some(
            notice
                .duration_ms
                .unwrap_or(__notification_default_duration_ms),
        ),
    })
}

pub(crate) fn show_notice(
    app: &tauri::AppHandle,
    notice: TestNotificationDto,
) -> Result<NotificationReceiptDto, String> {
    let notice =
        parse_test_notification(&serde_json::to_vec(&notice).map_err(|error| error.to_string())?)
            .ok_or_else(|| "notification payload is invalid".to_string())?;
    Ok(submit_notice(app, notice, None))
}

#[path = "__notification_game.rs"]
mod game;
pub(crate) use game::submit_game_notice;

fn submit_notice(
    app: &tauri::AppHandle,
    notice: TestNotificationDto,
    source: Option<NotificationSource>,
) -> NotificationReceiptDto {
    let Some(window) = app.get_webview_window("notifications") else {
        let receipt = receipt(
            None,
            NotificationReceiptStatus::Error,
            Some(NotificationReceiptReason::WindowUnavailable),
            source,
            false,
            false,
        );
        publish_if_idle(app, receipt.clone());
        return receipt;
    };
    let queue = app.state::<NotificationQueue>();
    let (notification_id, receipt) = {
        let mut owner = queue.active.lock();
        match reserve_notice(&mut owner, source) {
            Ok(value) => value,
            Err(receipt) => return receipt,
        }
    };
    let payload = RenderedNotificationDto {
        notification_id,
        title: &notice.title,
        description: &notice.description,
        kind: notice.kind,
        duration_ms: notice
            .duration_ms
            .unwrap_or(__notification_default_duration_ms),
    };
    render_notice(app, &window, payload, receipt)
}

fn render_notice(
    app: &tauri::AppHandle,
    window: &tauri::WebviewWindow,
    payload: RenderedNotificationDto<'_>,
    receipt: NotificationReceiptDto,
) -> NotificationReceiptDto {
    let notification_id = payload.notification_id;
    let Ok(payload) = serde_json::to_string(&payload) else {
        return fail_render(app, notification_id);
    };
    let script = format!(
        "document.documentElement.setAttribute('data-a7mc-notification', JSON.stringify({payload}));"
    );
    publish_receipt(app, receipt.clone());
    if let Err(error) = window.eval(&script) {
        eprintln!("notification render failed: {error}");
        return fail_render(app, notification_id);
    }
    receipt
}

#[cfg(debug_assertions)]
pub(crate) fn start_notification_test_server(app: tauri::AppHandle, queue: NotificationQueue) {
    let _ = thread::Builder::new()
        .name("a7mc-notifications".to_string())
        .spawn(move || {
            let Ok(listener) = TcpListener::bind(__notification_test_address) else {
                return;
            };
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else {
                    continue;
                };
                let _ = stream.set_read_timeout(Some(Duration::from_millis(1_500)));
                let _ = stream.set_write_timeout(Some(Duration::from_millis(1_500)));
                let mut payload = [0_u8; 4096];
                let Ok(length) = stream.read(&mut payload) else {
                    continue;
                };
                let Some(notice) = parse_test_notification(&payload[..length]) else {
                    let _ = stream.write_all(b"invalid\n");
                    continue;
                };
                queue.tests.lock().push(notice.clone());
                if show_notice(&app, notice).is_err() {
                    let _ = stream.write_all(b"unavailable\n");
                    continue;
                }
                let _ = stream.write_all(b"ok\n");
            }
        });
}

fn show_window(window: &tauri::WebviewWindow) -> Result<(bool, bool), String> {
    resize_window(window, __notification_height)?;
    window
        .set_always_on_top(true)
        .map_err(|error| format!("notification topmost setup failed: {error}"))?;
    window
        .set_ignore_cursor_events(false)
        .map_err(|error| format!("notification cursor setup failed: {error}"))?;
    window
        .show()
        .map_err(|error| format!("notification show failed: {error}"))?;
    let visible = window
        .is_visible()
        .map_err(|error| format!("notification visibility read failed: {error}"))?;
    let focused = window
        .is_focused()
        .map_err(|error| format!("notification focus read failed: {error}"))?;
    if !visible || focused {
        let _ = window.hide();
        return Err(
            "notification window did not reach the required presentation state".to_string(),
        );
    }
    Ok((visible, focused))
}

fn hide_window(window: &tauri::WebviewWindow) -> Result<(), String> {
    window
        .hide()
        .map_err(|error| format!("notification hide failed: {error}"))?;
    if window
        .is_visible()
        .map_err(|error| format!("notification visibility read failed: {error}"))?
    {
        return Err("notification window remained visible after hide".to_string());
    }
    Ok(())
}

fn resize_window(window: &tauri::WebviewWindow, height: f64) -> Result<(), String> {
    if !height.is_finite() {
        return Err("notification height must be finite".to_string());
    }
    let height = height.clamp(__notification_height, __notification_max_height);
    window
        .set_size(tauri::LogicalSize::new(__notification_width, height))
        .map_err(|error| format!("notification resize failed: {error}"))
}

pub(crate) fn present_notice(
    app: &tauri::AppHandle,
    notification_id: u64,
) -> NotificationReceiptDto {
    let window = app.get_webview_window("notifications");
    let queue = app.state::<NotificationQueue>();
    let sounds_enabled = app
        .state::<SharedState>()
        .snapshot()
        .settings
        .application
        .notifications
        .sounds;
    let (receipt, play_sound) = {
        let mut owner = queue.active.lock();
        if owner.active.as_ref().map(|active| active.id) != Some(notification_id) {
            return mismatch_receipt(&owner, notification_id);
        }
        let active = owner.active.as_mut().expect("active token was checked");
        if active.presented {
            return receipt(
                Some(notification_id),
                NotificationReceiptStatus::Presented,
                None,
                active.source,
                true,
                false,
            );
        }
        match window
            .as_ref()
            .ok_or_else(|| "notification window is unavailable".to_string())
            .and_then(show_window)
        {
            Ok((visible, focused)) => {
                active.presented = true;
                (
                    receipt(
                        Some(notification_id),
                        NotificationReceiptStatus::Presented,
                        None,
                        active.source,
                        visible,
                        focused,
                    ),
                    true,
                )
            }
            Err(error) => {
                eprintln!("notification presentation failed: {error}");
                (
                    receipt(
                        Some(notification_id),
                        NotificationReceiptStatus::Error,
                        Some(NotificationReceiptReason::WindowUnavailable),
                        active.source,
                        false,
                        false,
                    ),
                    false,
                )
            }
        }
    };
    if play_sound && sounds_enabled {
        // MessageBeep receives no borrowed buffers or handles.
        if let Err(error) = unsafe { MessageBeep(MB_ICONINFORMATION) } {
            eprintln!("notification sound failed: {error}");
        }
    }
    publish_receipt(app, receipt.clone());
    receipt
}

pub(crate) fn dismiss_notice(
    app: &tauri::AppHandle,
    notification_id: u64,
) -> NotificationReceiptDto {
    let window = app.get_webview_window("notifications");
    let queue = app.state::<NotificationQueue>();
    let receipt = {
        let mut owner = queue.active.lock();
        let Some(active) = owner
            .active
            .as_ref()
            .filter(|active| active.id == notification_id)
        else {
            return mismatch_receipt(&owner, notification_id);
        };
        let source = active.source;
        match window
            .as_ref()
            .ok_or_else(|| "notification window is unavailable".to_string())
            .and_then(hide_window)
        {
            Ok(()) => {
                owner.active = None;
                receipt(
                    Some(notification_id),
                    NotificationReceiptStatus::Unavailable,
                    Some(NotificationReceiptReason::Cancelled),
                    source,
                    false,
                    false,
                )
            }
            Err(error) => {
                eprintln!("notification hide failed: {error}");
                receipt(
                    Some(notification_id),
                    NotificationReceiptStatus::Error,
                    Some(NotificationReceiptReason::WindowUnavailable),
                    source,
                    true,
                    false,
                )
            }
        }
    };
    publish_receipt(app, receipt.clone());
    receipt
}

pub(crate) fn resize_notice(
    app: &tauri::AppHandle,
    notification_id: u64,
    height: f64,
) -> Result<(), String> {
    let queue = app.state::<NotificationQueue>();
    let owner = queue.active.lock();
    if owner.active.as_ref().map(|active| active.id) != Some(notification_id) {
        return Err("notification token is stale".to_string());
    }
    let window = app
        .get_webview_window("notifications")
        .ok_or_else(|| "notification window is unavailable".to_string())?;
    resize_window(&window, height).map_err(|error| {
        eprintln!("notification resize failed: {error}");
        "notification resize is unavailable".to_string()
    })
}
