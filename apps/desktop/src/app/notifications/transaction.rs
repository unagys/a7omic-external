use std::sync::Arc;

use serde::Serialize;
use tauri::{Emitter, Manager};

use crate::services::notification::{GameNotificationRequest, GameNotificationSourceKey};
use crate::state::SharedState;

use super::TestNotificationDto;

const max_notification_id: u64 = 9_007_199_254_740_991;

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NotificationReceiptStatus {
    Error,
    #[default]
    Idle,
    Presented,
    Submitted,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NotificationReceiptReason {
    Busy,
    Cancelled,
    Disabled,
    InvalidPayload,
    RenderUnavailable,
    StaleToken,
    WindowUnavailable,
    WrongToken,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct NotificationReceiptDto {
    pub notification_id: Option<u64>,
    pub status: NotificationReceiptStatus,
    pub reason: Option<NotificationReceiptReason>,

    pub source_key: Option<String>,
    pub source_sequence: Option<u64>,
    pub observed_at_ms: Option<u64>,

    pub visible: bool,
    pub focused: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct NotificationSource {
    pub(super) key: GameNotificationSourceKey,
    pub(super) sequence: u64,
    pub(super) observed_at_ms: u64,
}

#[derive(Clone, Debug)]
pub(super) struct ActiveNotification {
    pub(super) id: u64,
    pub(super) source: Option<NotificationSource>,
    pub(super) presented: bool,
}

#[derive(Default)]
pub(super) struct NotificationOwner {
    pub(super) active: Option<ActiveNotification>,
    next_id: u64,
}

#[derive(Clone, Default)]
pub(crate) struct NotificationQueue {
    pub(super) active: Arc<parking_lot::Mutex<NotificationOwner>>,
    pub(super) tests: Arc<parking_lot::Mutex<Vec<TestNotificationDto>>>,
}

impl NotificationQueue {
    pub(crate) fn take_tests(&self) -> Vec<TestNotificationDto> {

        std::mem::take(&mut *self.tests.lock())

    }
}

pub(super) fn reserve_notice(
    owner: &mut NotificationOwner,
    source: Option<NotificationSource>,
) -> Result<(u64, NotificationReceiptDto), NotificationReceiptDto> {

    if owner.active.is_some() {
        return Err(receipt(
            None,
            NotificationReceiptStatus::Unavailable,
            Some(NotificationReceiptReason::Busy),
            source,
            false,
            false,
        ));
    }
    let Some(notification_id) = owner.next_id.checked_add(1).filter(|value| *value <= max_notification_id) else {
        return Err(receipt(
            None,
            NotificationReceiptStatus::Error,
            Some(NotificationReceiptReason::RenderUnavailable),
            source,
            false,
            false,
        ));
    };
    owner.next_id = notification_id;
    owner.active = Some(ActiveNotification { id: notification_id, source, presented: false });
    Ok((
        notification_id,
        receipt(Some(notification_id), NotificationReceiptStatus::Submitted, None, source, false, false),
    ))

}

pub(super) fn reserve_game_notice(
    owner: &mut NotificationOwner,
    enabled: bool,
    take: impl FnOnce() -> Option<GameNotificationRequest>,
) -> Result<Option<(GameNotificationRequest, u64, NotificationReceiptDto)>, NotificationReceiptDto> {

    if !enabled {

        let Some(request) = take() else {
            return Ok(None);
        };
        return Err(receipt(
            None,
            NotificationReceiptStatus::Unavailable,
            Some(NotificationReceiptReason::Disabled),
            Some(NotificationSource {
                key: request.source_key,
                sequence: request.source_sequence,
                observed_at_ms: request.observed_at_ms,
            }),
            false,
            false,
        ));

    }
    if owner.active.is_some() || owner.next_id >= max_notification_id {
        return Err(receipt(
            None,
            NotificationReceiptStatus::Unavailable,
            Some(if owner.active.is_some() {
                NotificationReceiptReason::Busy
            } else {
                NotificationReceiptReason::RenderUnavailable
            }),
            None,
            false,
            false,
        ));
    }
    let Some(mut request) = take() else {
        return Ok(None);
    };
    let source = NotificationSource {
        key: request.source_key,
        sequence: request.source_sequence,
        observed_at_ms: request.observed_at_ms,
    };
    request.title = request.title.trim();
    request.description = request.description.trim();
    if request.title.is_empty()
        || request.description.is_empty()
        || request.title.chars().count() > 80
        || request.description.chars().count() > 160
    {
        return Err(receipt(
            None,
            NotificationReceiptStatus::Error,
            Some(NotificationReceiptReason::InvalidPayload),
            Some(source),
            false,
            false,
        ));
    }
    let (id, receipt) = reserve_notice(owner, Some(source))?;
    Ok(Some((request, id, receipt)))

}

pub(super) fn receipt(
    notification_id: Option<u64>,
    status: NotificationReceiptStatus,
    reason: Option<NotificationReceiptReason>,
    source: Option<NotificationSource>,
    visible: bool,
    focused: bool,
) -> NotificationReceiptDto {

    NotificationReceiptDto {
        notification_id,
        status,
        reason,
        source_key: source.map(|source| format!("{:016x}:{}", source.key.address, source.key.generation)),
        source_sequence: source.map(|source| source.sequence),
        observed_at_ms: source.map(|source| source.observed_at_ms),
        visible,
        focused,
    }

}

pub(super) fn mismatch_receipt(owner: &NotificationOwner, notification_id: u64) -> NotificationReceiptDto {

    receipt(
        Some(notification_id),
        NotificationReceiptStatus::Unavailable,
        Some(if owner.active.is_some() {
            NotificationReceiptReason::WrongToken
        } else {
            NotificationReceiptReason::StaleToken
        }),
        None,
        false,
        false,
    )

}

pub(super) fn publish_receipt(app: &tauri::AppHandle, receipt: NotificationReceiptDto) {

    let state = app.state::<SharedState>();
    state.update(|current| current.notification_receipt = receipt);
    let _ = app.emit("app://state", state.snapshot());

}

pub(super) fn publish_if_idle(app: &tauri::AppHandle, receipt: NotificationReceiptDto) {

    if app.state::<NotificationQueue>().active.lock().active.is_none() {
        publish_receipt(app, receipt);
    }

}

pub(super) fn fail_render(app: &tauri::AppHandle, notification_id: u64) -> NotificationReceiptDto {

    let queue = app.state::<NotificationQueue>();
    let receipt = {

        let mut owner = queue.active.lock();
        let Some(active) = owner.active.as_ref().filter(|active| active.id == notification_id) else {
            return mismatch_receipt(&owner, notification_id);
        };
        let source = active.source;
        owner.active = None;
        receipt(
            Some(notification_id),
            NotificationReceiptStatus::Error,
            Some(NotificationReceiptReason::RenderUnavailable),
            source,
            false,
            false,
        )

    };
    publish_receipt(app, receipt.clone());
    receipt

}

#[cfg(test)]
#[path = "../../../tests/unit/app/notifications/transaction/inline_tests.rs"]
mod tests;
