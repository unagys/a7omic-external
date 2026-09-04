use super::*;

const __PUBLIC_WORKER_ERROR: &str = "runtime worker stopped unexpectedly";

pub(super) fn report_worker_panic(
    app: &AppHandle,
    state: &SharedState,
    universal_state: &Arc<RwLock<UniversalStateDto>>,
    payload: &(dyn std::any::Any + Send),
) {
    eprintln!("runtime worker panic: {}", worker_panic_reason(payload));
    let error = __PUBLIC_WORKER_ERROR.to_string();
    state.update(|current| {
        current.profile_status = ProfileStatus::Error;
        current.profile_error = Some(error.clone());
        current.error = Some(error.clone());
    });
    let universal = UniversalStateDto {
        aimbot_status: "runtime_crashed".to_string(),
        silent_aim_status: "runtime_crashed".to_string(),
        triggerbot_status: "runtime_crashed".to_string(),
        esp_status: "runtime_crashed".to_string(),
        updated_at_ms: unix_ms(),
        ..Default::default()
    };
    *universal_state.write() = universal.clone();
    emit(app, state);
    let _ = app.emit("app://universal-state", universal);
}

pub(super) fn worker_panic_reason(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| {
            payload
                .downcast_ref::<&str>()
                .map(|value| (*value).to_string())
        })
        .unwrap_or_else(|| "unknown panic".to_string())
}

pub(super) fn default_profile_allowed(state: &SharedState) -> bool {
    state.read(|current| {
        !current.panic_stopped
            && !matches!(
                current.profile_status,
                ProfileStatus::Error | ProfileStatus::Switching
            )
    })
}
