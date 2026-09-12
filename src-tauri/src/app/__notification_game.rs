use super::*;

pub(crate) fn submit_game_notice(
    app: &tauri::AppHandle,
    take: impl FnOnce() -> Option<GameNotificationRequest>,
) -> Option<NotificationReceiptDto> {
    if !app
        .state::<SharedState>()
        .read(|current| current.settings.application.notifications.enabled)
    {
        let queue = app.state::<NotificationQueue>();
        let disabled =
            transaction::reserve_game_notice(&mut queue.active.lock(), false, take).err()?;
        publish_if_idle(app, disabled.clone());
        return Some(disabled);
    }
    let Some(window) = app.get_webview_window("notifications") else {
        let failed = receipt(
            None,
            NotificationReceiptStatus::Error,
            Some(NotificationReceiptReason::WindowUnavailable),
            None,
            false,
            false,
        );
        publish_if_idle(app, failed.clone());
        return Some(failed);
    };
    let queue = app.state::<NotificationQueue>();
    let reserved = transaction::reserve_game_notice(&mut queue.active.lock(), true, take);
    let (request, notification_id, receipt) = match reserved {
        Ok(Some(reserved)) => reserved,
        Ok(None) => return None,
        Err(failed) => {
            publish_if_idle(app, failed.clone());
            return Some(failed);
        }
    };
    Some(render_notice(
        app,
        &window,
        RenderedNotificationDto {
            notification_id,
            title: request.title,
            description: request.description,
            kind: request.kind,
            duration_ms: __notification_default_duration_ms,
        },
        receipt,
    ))
}
