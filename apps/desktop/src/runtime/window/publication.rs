use super::*;

pub(crate) fn sync_staff_notices(
    app: &AppHandle,
    state: &SharedState,
    session: &EngineSession,
    enabled: bool,
    announced: &mut HashSet<String>,
) {

    if !enabled {

        announced.clear();
        return;

    }

    let current = session.staff_names().into_iter().collect::<HashSet<_>>();
    for name in current.difference(announced) {

        let hide_identity = state.read(|current| {

            let security = &current.settings.application.security;
            security.streamer_mode || security.hide_player_identity || !security.sensitive_notification_previews

        });

        emit_feature_notice(
            app,
            state,
            FeatureNoticeDto {
                label: if hide_identity {
                    "Staff signal detected".to_string()
                } else {
                    format!("Staff signal detected: {name}")
                },
                enabled: true,
            },
        );

    }

    *announced = current;

}

pub(crate) fn record_runtime_result(app: &AppHandle, state: &SharedState, result: Result<(), String>) {

    match result {

        Ok(()) => {

            let changed = state.update(|current| {

                let changed = current.connection != ConnectionStatus::Attached
                    || current.error.is_some()
                    || current.panic_stopped;

                current.connection = ConnectionStatus::Attached;
                current.panic_stopped = false;
                current.error = None;

                changed

            });

            if changed {
                emit(app, state);
            }

        }
        Err(error) => {

            let changed = state.update(|current| {

                let changed = current.error.as_deref() != Some(&error);

                current.connection = ConnectionStatus::Error;
                current.error = Some(error);

                changed

            });

            if changed {
                emit(app, state);
            }

        }

    }

}

pub(crate) fn emit(app: &AppHandle, state: &SharedState) {

    let _ = app.emit("app://state", state.snapshot());

}
