#[cfg(debug_assertions)]
use std::io::{Read, Write};
#[cfg(debug_assertions)]
use std::net::TcpListener;
use std::sync::Arc;
#[cfg(debug_assertions)]
use std::thread;
#[cfg(debug_assertions)]
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::Manager;

#[cfg(debug_assertions)]
const __NOTIFICATION_TEST_ADDRESS: &str = "127.0.0.1:47631";

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct TestNotificationDto {
    pub(crate) title: String,
    pub(crate) description: String,
}

#[derive(Clone, Default)]
pub(crate) struct NotificationQueue(pub(crate) Arc<parking_lot::Mutex<Vec<TestNotificationDto>>>);

pub(crate) fn parse_test_notification(payload: &[u8]) -> Option<TestNotificationDto> {
    let notice = serde_json::from_slice::<TestNotificationDto>(payload).ok()?;
    let title = notice.title.trim();
    let description = notice.description.trim();
    if title.is_empty()
        || description.is_empty()
        || title.chars().count() > 80
        || description.chars().count() > 160
    {
        return None;
    }
    Some(TestNotificationDto {
        title: title.to_string(),
        description: description.to_string(),
    })
}

pub(crate) fn show_notice(
    app: &tauri::AppHandle,
    notice: TestNotificationDto,
) -> Result<(), String> {
    let notice =
        parse_test_notification(&serde_json::to_vec(&notice).map_err(|error| error.to_string())?)
            .ok_or_else(|| "notification payload is invalid".to_string())?;
    let window = app
        .get_webview_window("notifications")
        .ok_or_else(|| "notification window is unavailable".to_string())?;
    let payload = serde_json::to_string(&notice).map_err(|error| error.to_string())?;
    let script = format!(
        "document.documentElement.setAttribute('data-a7mc-notification', JSON.stringify({{ ...{payload}, nonce: Date.now() }}));"
    );
    window
        .eval(&script)
        .map_err(|error| format!("notification render failed: {error}"))?;
    show_window(app.clone())
}

#[cfg(debug_assertions)]
pub(crate) fn start_notification_test_server(app: tauri::AppHandle, queue: NotificationQueue) {
    let _ = thread::Builder::new()
        .name("a7mc-notifications".to_string())
        .spawn(move || {
            let Ok(listener) = TcpListener::bind(__NOTIFICATION_TEST_ADDRESS) else {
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
                queue.0.lock().push(notice.clone());
                if show_notice(&app, notice).is_err() {
                    let _ = stream.write_all(b"unavailable\n");
                    continue;
                }
                let _ = stream.write_all(b"ok\n");
            }
        });
}

pub(crate) fn show_window(app: tauri::AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window("notifications")
        .ok_or_else(|| "notification window is unavailable".to_string())?;

    window
        .set_always_on_top(true)
        .map_err(|error| format!("notification topmost setup failed: {error}"))?;
    window
        .set_ignore_cursor_events(true)
        .map_err(|error| format!("notification cursor setup failed: {error}"))?;
    window
        .show()
        .map_err(|error| format!("notification show failed: {error}"))
}

pub(crate) fn hide_window(app: tauri::AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window("notifications")
        .ok_or_else(|| "notification window is unavailable".to_string())?;

    window
        .hide()
        .map_err(|error| format!("notification hide failed: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bounded_notification_payloads() {
        let notice = parse_test_notification(br#"{"title":"Auto Parry","description":"Enabled"}"#)
            .expect("valid notification");
        assert_eq!(notice.title, "Auto Parry");
        assert_eq!(notice.description, "Enabled");
        assert!(parse_test_notification(br#"{"title":"","description":"Enabled"}"#).is_none());
        assert!(parse_test_notification(b"not-json").is_none());
    }
}
