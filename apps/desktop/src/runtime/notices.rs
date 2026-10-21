use super::*;

pub(super) fn emit_feature_notice(app: &AppHandle, state: &SharedState, notice: FeatureNoticeDto) {

    let _ = app.emit("app://feature-notice", &notice);

    let enabled = state.read(|current| {

        let notifications = &current.settings.application.notifications;
        notifications.enabled && notifications.feature_status

    });

    if enabled {
        let _ = crate::app::notifications::show_notice(
            app,
            crate::app::notifications::TestNotificationDto {
                title: notice.label,
                description: if notice.enabled {
                    "Enabled".to_string()
                } else {
                    "Disabled".to_string()
                },
            },
        );
    }

}

pub(super) fn emit_client_notice(app: &AppHandle, state: &SharedState, connected: bool) {

    let enabled = state.read(|current| {

        let notifications = &current.settings.application.notifications;
        notifications.enabled && notifications.client_connection

    });

    if enabled {
        let _ = crate::app::notifications::show_notice(
            app,
            crate::app::notifications::TestNotificationDto {
                title: if connected {
                    "Roblox connected".to_string()
                } else {
                    "Roblox disconnected".to_string()
                },
                description: if connected {
                    "Verified target attached".to_string()
                } else {
                    "Verified target stopped".to_string()
                },
            },
        );
    }

}
