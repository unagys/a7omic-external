use tauri::Manager;

use super::receipt::{emit_state, receipt, stale_receipt, store_receipt, NotificationReceiptDto};
use super::NotificationQueue;

pub(crate) fn show_window(app: &tauri::AppHandle, notification_id: u64) -> Result<NotificationReceiptDto, String> {

    let queue = app.state::<NotificationQueue>();
    let owner = queue.owner.lock();

    if owner.active_id != Some(notification_id) {
        return Ok(stale_receipt(&owner, notification_id));
    }

    let window = app.get_webview_window("notifications");
    let failure_reason = if window.is_some() {
        "render_unavailable"
    } else {
        "window_unavailable"
    };

    let shown = window.as_ref().ok_or_else(|| "notification window is unavailable".to_string()).and_then(|window| {

        window
            .set_always_on_top(true)
            .map_err(|error| format!("notification topmost setup failed: {error}"))?;
        window
            .set_ignore_cursor_events(false)
            .map_err(|error| format!("notification cursor setup failed: {error}"))?;
        window
            .set_size(tauri::LogicalSize::new(275.0, 62.0))
            .map_err(|error| format!("notification size reset failed: {error}"))?;
        window.show().map_err(|error| format!("notification show failed: {error}"))

    });

    if let Err(error) = shown {

        // keep the token so the frontend exit path can finish hiding a partially shown window.
        store_receipt(app, receipt(notification_id, "error", Some(failure_reason), false));
        drop(owner);
        emit_state(app);
        return Err(error);

    }

    drop(owner);

    let visibility = window
        .as_ref()
        .ok_or_else(|| "notification window is unavailable".to_string())?
        .is_visible()
        .map_err(|error| format!("notification visibility check failed: {error}"))
        .and_then(|visible| {
            if visible {
                Ok(())
            } else {
                Err("notification window did not become visible".to_string())
            }
        });

    let owner = queue.owner.lock();
    if owner.active_id != Some(notification_id) {
        return Ok(stale_receipt(&owner, notification_id));
    }
    if let Err(error) = visibility {

        store_receipt(app, receipt(notification_id, "error", Some("render_unavailable"), false));
        drop(owner);
        emit_state(app);
        return Err(error);

    }

    let presented = receipt(notification_id, "presented", None, true);
    store_receipt(app, presented.clone());
    drop(owner);
    emit_state(app);
    Ok(presented)

}

pub(crate) fn hide_window(app: &tauri::AppHandle, notification_id: u64) -> Result<NotificationReceiptDto, String> {

    let queue = app.state::<NotificationQueue>();
    let mut owner = queue.owner.lock();

    if owner.active_id != Some(notification_id) {
        return Ok(stale_receipt(&owner, notification_id));
    }

    let window = app
        .get_webview_window("notifications")
        .ok_or_else(|| "notification window is unavailable".to_string())?;

    window.hide().map_err(|error| format!("notification hide failed: {error}"))?;
    window
        .set_ignore_cursor_events(true)
        .map_err(|error| format!("notification cursor reset failed: {error}"))?;

    owner.active_id = None;
    let dismissed = receipt(notification_id, "unavailable", Some("cancelled"), false);
    store_receipt(app, dismissed.clone());
    drop(owner);
    emit_state(app);
    Ok(dismissed)

}

pub(crate) fn resize_window(app: &tauri::AppHandle, notification_id: u64, height: f64) -> Result<(), String> {

    if !height.is_finite() || !(62.0..=600.0).contains(&height) {
        return Err("notification height is invalid".to_string());
    }

    let queue = app.state::<NotificationQueue>();
    let owner = queue.owner.lock();

    if owner.active_id != Some(notification_id) {
        return Err("notification id is stale".to_string());
    }

    let window = app
        .get_webview_window("notifications")
        .ok_or_else(|| "notification window is unavailable".to_string())?;
    window
        .set_size(tauri::LogicalSize::new(275.0, height))
        .map_err(|error| format!("notification resize failed: {error}"))

}
