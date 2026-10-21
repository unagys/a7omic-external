use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::Manager;

#[allow(non_upper_case_globals)]
const max_notification_id: u64 = 9_007_199_254_740_991;

pub(crate) const notification_min_duration_ms: u64 = 250;
pub(crate) const notification_max_duration_ms: u64 = 60_000;

mod receipt;
mod window;

use receipt::{emit_state, receipt, store_receipt};
#[cfg(test)]
use receipt::stale_receipt;
pub(crate) use receipt::NotificationReceiptDto;
pub(crate) use window::{hide_window, resize_window, show_window};

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct TestNotificationDto {
    pub(crate) title: String,
    pub(crate) description: String,
}

#[derive(Clone, Default)]
pub(crate) struct NotificationQueue {
    pub(crate) tests: Arc<parking_lot::Mutex<Vec<TestNotificationDto>>>,
    owner: Arc<parking_lot::Mutex<NotificationOwner>>,
}

#[derive(Default)]
struct NotificationOwner {
    next_id: u64,
    active_id: Option<u64>,
}

pub(crate) fn parse_test_notification(payload: &[u8]) -> Option<TestNotificationDto> {

    let notice = serde_json::from_slice::<TestNotificationDto>(payload).ok()?;
    let title = notice.title.trim();
    let description = notice.description.trim();

    if title.is_empty() || description.is_empty() || title.chars().count() > 80 || description.chars().count() > 160 {
        return None;
    }

    Some(TestNotificationDto {
        title: title.to_string(),
        description: description.to_string(),
    })

}

pub(crate) fn show_notice(app: &tauri::AppHandle, notice: TestNotificationDto) -> Result<(), String> {

    show_notice_for(app, notice, None).map(|_| ())

}

pub(crate) fn show_notice_for(
    app: &tauri::AppHandle,
    notice: TestNotificationDto,
    duration_ms: Option<u64>,
) -> Result<NotificationReceiptDto, String> {

    if duration_ms
        .is_some_and(|duration| !(notification_min_duration_ms..=notification_max_duration_ms).contains(&duration))
    {
        return Err("notification duration is outside the supported range".to_string());
    }
    let notice = parse_test_notification(&serde_json::to_vec(&notice).map_err(|error| error.to_string())?)
        .ok_or_else(|| "notification payload is invalid".to_string())?;
    let window = app
        .get_webview_window("notifications")
        .ok_or_else(|| "notification window is unavailable".to_string())?;

    let queue = app.state::<NotificationQueue>();
    let mut owner = queue.owner.lock();
    let notification_id = owner
        .next_id
        .checked_add(1)
        .filter(|id| *id <= max_notification_id)
        .ok_or_else(|| "notification id range is exhausted".to_string())?;

    let mut payload = serde_json::json!({
        "description": notice.description,
        "kind": "info",
        "notification_id": notification_id,
        "title": notice.title,
    });
    if let Some(duration_ms) = duration_ms {
        payload["duration_ms"] = duration_ms.into();
    }

    let script = format!(
        "(() => {{ \
            const root = document.documentElement; \
            const current = Number(root.getAttribute('data-a7mc-notification-id') || '0'); \
            if ({notification_id} > current) {{ \
                root.setAttribute('data-a7mc-notification-id', '{notification_id}'); \
                root.setAttribute('data-a7mc-notification', JSON.stringify({payload})); \
            }} \
        }})()"
    );

    window.eval(&script).map_err(|error| format!("notification render failed: {error}"))?;

    owner.next_id = notification_id;
    owner.active_id = Some(notification_id);
    let submitted = receipt(notification_id, "submitted", None, false);
    store_receipt(app, submitted.clone());

    drop(owner);

    emit_state(app);
    Ok(submitted)

}

#[cfg(test)]
#[path = "../../../tests/unit/app/notifications/inline_tests.rs"]
mod tests;

#[cfg(debug_assertions)]
mod test_server;
#[cfg(debug_assertions)]
pub(crate) use test_server::start_notification_test_server;
