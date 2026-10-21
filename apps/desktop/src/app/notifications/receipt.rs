use serde::Serialize;
use tauri::{Emitter, Manager};

use crate::state::SharedState;

use super::NotificationOwner;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct NotificationReceiptDto {
    pub(crate) notification_id: Option<u64>,
    pub(crate) status: &'static str,
    pub(crate) reason: Option<&'static str>,

    pub(crate) source_key: Option<String>,
    pub(crate) source_sequence: Option<u64>,
    pub(crate) observed_at_ms: Option<u64>,

    pub(crate) visible: bool,
    pub(crate) focused: bool,
}

impl Default for NotificationReceiptDto {
    fn default() -> Self {

        Self {
            notification_id: None,
            status: "idle",
            reason: None,

            source_key: None,
            source_sequence: None,
            observed_at_ms: None,

            visible: false,
            focused: false,
        }

    }
}

pub(super) fn store_receipt(app: &tauri::AppHandle, receipt: NotificationReceiptDto) {

    app.state::<SharedState>().update(|state| state.notification_receipt = receipt);

}

pub(super) fn emit_state(app: &tauri::AppHandle) {

    let _ = app.emit("app://state", app.state::<SharedState>().snapshot());

}

pub(super) fn receipt(
    notification_id: u64,
    status: &'static str,
    reason: Option<&'static str>,
    visible: bool,
) -> NotificationReceiptDto {

    NotificationReceiptDto {
        notification_id: Some(notification_id),
        status,
        reason,
        visible,
        ..Default::default()
    }

}

pub(super) fn stale_receipt(owner: &NotificationOwner, notification_id: u64) -> NotificationReceiptDto {

    let reason = if owner.active_id.is_some() {
        "wrong_token"
    } else {
        "stale_token"
    };
    receipt(notification_id, "unavailable", Some(reason), false)

}
