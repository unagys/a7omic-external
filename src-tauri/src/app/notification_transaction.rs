use std::sync::Arc;

use serde::Serialize;
use tauri::{Emitter, Manager};

use crate::services::notification::{GameNotificationRequest, GameNotificationSourceKey};
use crate::state::SharedState;

use super::TestNotificationDto;

const __max_notification_id: u64 = 9_007_199_254_740_991;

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
    let Some(notification_id) = owner
        .next_id
        .checked_add(1)
        .filter(|value| *value <= __max_notification_id)
    else {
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
    owner.active = Some(ActiveNotification {
        id: notification_id,
        source,
        presented: false,
    });
    Ok((
        notification_id,
        receipt(
            Some(notification_id),
            NotificationReceiptStatus::Submitted,
            None,
            source,
            false,
            false,
        ),
    ))
}

pub(super) fn reserve_game_notice(
    owner: &mut NotificationOwner,
    enabled: bool,
    take: impl FnOnce() -> Option<GameNotificationRequest>,
) -> Result<Option<(GameNotificationRequest, u64, NotificationReceiptDto)>, NotificationReceiptDto>
{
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
    if owner.active.is_some() || owner.next_id >= __max_notification_id {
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
        source_key: source
            .map(|source| format!("{:016x}:{}", source.key.address, source.key.generation)),
        source_sequence: source.map(|source| source.sequence),
        observed_at_ms: source.map(|source| source.observed_at_ms),
        visible,
        focused,
    }
}

pub(super) fn mismatch_receipt(
    owner: &NotificationOwner,
    notification_id: u64,
) -> NotificationReceiptDto {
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
    if app
        .state::<NotificationQueue>()
        .active
        .lock()
        .active
        .is_none()
    {
        publish_receipt(app, receipt);
    }
}

pub(super) fn fail_render(app: &tauri::AppHandle, notification_id: u64) -> NotificationReceiptDto {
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
mod tests {
    use super::super::{NotificationKind, parse_test_notification};
    use super::*;

    #[test]
    fn bounded_payload_submission_has_one_backend_token() {
        let notice =
            parse_test_notification(br#"{"title":"Universal Aimbot","description":"Enabled"}"#)
                .expect("valid notification");
        assert_eq!(notice.title, "Universal Aimbot");
        assert_eq!(notice.description, "Enabled");
        assert_eq!(notice.kind, NotificationKind::Info);
        assert_eq!(notice.duration_ms, Some(4_500));

        let timed = parse_test_notification(
            br#"{"title":"LuaVM","description":"Script notice","duration_ms":1250}"#,
        )
        .expect("valid timed notification");
        assert_eq!(timed.duration_ms, Some(1_250));
        assert!(
            parse_test_notification(
                br#"{"title":"LuaVM","description":"Script notice","duration_ms":0}"#,
            )
            .is_none()
        );

        let mut owner = NotificationOwner::default();
        let (notification_id, submitted) = reserve_notice(&mut owner, None).unwrap();
        assert_eq!(submitted.status, NotificationReceiptStatus::Submitted);
        assert_eq!(submitted.notification_id, Some(notification_id));
        assert!(matches!(
            reserve_notice(&mut owner, None),
            Err(NotificationReceiptDto {
                status: NotificationReceiptStatus::Unavailable,
                reason: Some(NotificationReceiptReason::Busy),
                ..
            })
        ));
    }

    #[test]
    fn stale_id_does_not_mutate_the_active_token() {
        let mut owner = NotificationOwner::default();
        let (notification_id, _) = reserve_notice(&mut owner, None).unwrap();

        let rejected = mismatch_receipt(&owner, notification_id + 1);

        assert_eq!(rejected.reason, Some(NotificationReceiptReason::WrongToken));
        assert_eq!(
            owner.active.as_ref().map(|active| active.id),
            Some(notification_id)
        );
    }

    fn request() -> GameNotificationRequest {
        GameNotificationRequest {
            title: " Generator completed ",
            description: " A generator reached 100% repair progress ",
            kind: NotificationKind::Success,
            source_key: GameNotificationSourceKey {
                address: 0x1000,
                generation: 2,
            },
            source_sequence: 7,
            observed_at_ms: 1_000,
        }
    }

    #[test]
    fn busy_surface_preserves_the_game_event_until_a_slot_is_reserved() {
        let mut owner = NotificationOwner::default();
        let (active, _) = reserve_notice(&mut owner, None).unwrap();
        let mut pending = Some(request());
        let blocked = reserve_game_notice(&mut owner, true, || pending.take()).unwrap_err();
        assert_eq!(blocked.reason, Some(NotificationReceiptReason::Busy));
        assert!(pending.is_some());
        assert_eq!(owner.active.as_ref().unwrap().id, active);
        owner.active = None;
        let (notice, id, receipt) = reserve_game_notice(&mut owner, true, || pending.take())
            .unwrap()
            .unwrap();
        assert!(pending.is_none());
        assert!(id > active);
        assert_eq!(notice.title, "Generator completed");
        assert_eq!(receipt.observed_at_ms, Some(1_000));
        assert_eq!(owner.active.as_ref().unwrap().source.unwrap().sequence, 7);
        assert_eq!(receipt.status, NotificationReceiptStatus::Submitted);
    }

    #[test]
    fn absent_or_invalid_events_do_not_claim_a_notification_slot() {
        let mut owner = NotificationOwner::default();
        assert!(
            reserve_game_notice(&mut owner, true, || None)
                .unwrap()
                .is_none()
        );
        assert_eq!(owner.next_id, 0);
        let invalid = GameNotificationRequest {
            title: " ",
            ..request()
        };
        let failed = reserve_game_notice(&mut owner, true, || Some(invalid)).unwrap_err();
        assert_eq!(
            failed.reason,
            Some(NotificationReceiptReason::InvalidPayload)
        );
        assert_eq!(failed.observed_at_ms, Some(1_000));
        assert!(owner.active.is_none());
        owner.next_id = __max_notification_id;
        let mut pending = Some(request());
        assert!(reserve_game_notice(&mut owner, true, || pending.take()).is_err());
        assert!(pending.is_some());
    }

    #[test]
    fn muted_game_events_are_consumed_without_replacing_the_active_notice() {
        let mut owner = NotificationOwner::default();
        let (active, _) = reserve_notice(&mut owner, None).unwrap();
        let mut pending = Some(request());
        let disabled = reserve_game_notice(&mut owner, false, || pending.take()).unwrap_err();
        assert_eq!(disabled.reason, Some(NotificationReceiptReason::Disabled));
        assert!(pending.is_none());
        assert_eq!(owner.active.as_ref().unwrap().id, active);
        owner.active = None;
        assert!(
            reserve_game_notice(&mut owner, true, || pending.take())
                .unwrap()
                .is_none()
        );
    }
}
