use super::*;
use crate::auth_services::AuthControl;
use crate::runtime::radar as __radar;
use serde::Deserialize;

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(crate) struct Metrics {
    #[serde(default)]
    pub received_at_ms: u64,
    pub observed_for_ms: f64,
    pub refresh_hz: Option<f64>,
    pub raf_fps: f64,
    pub interval_p50_us: f64,
    pub interval_p95_us: f64,
    pub render_p95_us: f64,
    pub request_p95_us: f64,
    pub present_fps: f64,
    pub present_p50_us: f64,
    pub present_p95_us: f64,
    pub control_p95_us: f64,
    pub maintenance_p95_us: f64,
    pub snapshot_age_p95_ms: f64,
    pub stale_frames: u32,
    pub dropped_frames: u32,
}

#[derive(Serialize)]
pub(crate) struct Packet {
    pub settings: ViolenceDistrictRadarSettings,
    pub window: Status,
    pub frame: __radar::Frame,
    pub refresh_hz: Option<f32>,
    pub metrics: Option<Metrics>,
}

#[tauri::command]
pub(crate) async fn get_vd_radar_frame(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
) -> Result<Packet, String> {
    packet(app, auth, state).await
}

#[tauri::command]
pub(crate) async fn get_vd_radar_frame_bytes(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    after_sequence: u64,
) -> Result<tauri::ipc::Response, String> {
    frame_bytes(app, auth, state, after_sequence)
        .await
        .map(tauri::ipc::Response::new)
}

pub(crate) async fn frame_bytes(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    after_sequence: u64,
) -> Result<Vec<u8>, String> {
    auth.require_active()?;
    tauri::async_runtime::spawn_blocking(move || __radar::wait_for_frame(after_sequence))
        .await
        .map_err(|error| error.to_string())?;
    let packet = packet(app, auth, state).await?;
    serde_json::to_vec(&packet).map_err(|error| error.to_string())
}

async fn packet(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
) -> Result<Packet, String> {
    auth.require_active()?;
    if let Some(window_state) = app.try_state::<Arc<WindowState>>() {
        flush_layout(&app, window_state.inner());
    }
    let settings = state.read(|current| current.settings.universal.radar.clone());
    let active = state.read(|current| {
        current
            .selected_game
            .is_some_and(GameProfile::uses_universal_runtime)
            && !current.panic_stopped
    });
    let window = app
        .try_state::<Arc<WindowState>>()
        .map(|state| state.status.lock().clone())
        .unwrap_or_default();
    let frame = if settings.enabled && active {
        __radar::frame()
    } else {
        __radar::Frame::default()
    };
    Ok(Packet {
        settings,
        window,
        frame,
        refresh_hz: app
            .try_state::<crate::runtime::RuntimeControl>()
            .and_then(|runtime| runtime.refresh_hz()),
        metrics: app
            .try_state::<Arc<WindowState>>()
            .and_then(|state| state.metrics.lock().clone()),
    })
}

#[tauri::command]
pub(crate) fn report_vd_radar_metrics(
    window: tauri::WebviewWindow,
    auth: tauri::State<'_, AuthControl>,
    mut metrics: Metrics,
) -> Result<(), String> {
    auth.require_active()?;
    if window.label() != __label || !window.is_visible().map_err(|error| error.to_string())? {
        return Err("Radar metrics require the visible radar window".into());
    }
    if !(10_000.0..=60_000.0).contains(&metrics.observed_for_ms)
        || !(0.0..=2_000.0).contains(&metrics.raf_fps)
        || metrics
            .refresh_hz
            .is_some_and(|hz| !hz.is_finite() || !(1.0..=2_000.0).contains(&hz))
        || [
            metrics.interval_p50_us,
            metrics.interval_p95_us,
            metrics.render_p95_us,
            metrics.request_p95_us,
            metrics.present_fps,
            metrics.present_p50_us,
            metrics.present_p95_us,
            metrics.control_p95_us,
            metrics.maintenance_p95_us,
            metrics.snapshot_age_p95_ms,
        ]
        .iter()
        .any(|value| !value.is_finite() || *value < 0.0)
        || (metrics.present_fps - metrics.raf_fps).abs() > 0.001
        || (metrics.present_p50_us - metrics.interval_p50_us).abs() > 0.001
        || (metrics.present_p95_us - metrics.interval_p95_us).abs() > 0.001
        || (metrics.control_p95_us - metrics.request_p95_us).abs() > 0.001
    {
        return Err("Radar frame metrics are invalid".into());
    }
    metrics.received_at_ms = crate::shared::time::unix_ms();
    *window
        .app_handle()
        .state::<Arc<WindowState>>()
        .metrics
        .lock() = Some(metrics);
    Ok(())
}

#[tauri::command]
pub(crate) async fn get_vd_radar_geometry(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    revision: u64,
) -> Result<Option<__radar::Geometry>, String> {
    auth.require_active()?;
    if !state.read(|current| {
        current.settings.universal.radar.enabled
            && current
                .selected_game
                .is_some_and(GameProfile::uses_universal_runtime)
            && !current.panic_stopped
    }) {
        return Ok(None);
    }
    tauri::async_runtime::spawn_blocking(move || __radar::geometry(revision))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) async fn get_vd_radar_map(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    revision: u64,
) -> Result<tauri::ipc::Response, String> {
    map_bytes(auth, state, revision)
        .await
        .map(tauri::ipc::Response::new)
}

#[tauri::command]
pub(crate) async fn get_vd_radar_avatar(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    user_id: String,
) -> Result<tauri::ipc::Response, String> {
    avatar_bytes(auth, state, user_id)
        .await
        .map(tauri::ipc::Response::new)
}

pub(crate) async fn avatar_bytes(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    user_id: String,
) -> Result<Vec<u8>, String> {
    auth.require_active()?;
    if !state.read(|current| {
        current.settings.universal.radar.enabled
            && current
                .selected_game
                .is_some_and(GameProfile::uses_universal_runtime)
            && !current.panic_stopped
    }) {
        return Ok(Vec::new());
    }
    let user_id = user_id
        .parse::<u64>()
        .ok()
        .filter(|user_id| *user_id != 0)
        .ok_or_else(|| "Radar avatar UserId is invalid".to_owned())?;
    if !__radar::has_actor(user_id) {
        return Ok(Vec::new());
    }
    let image = tauri::async_runtime::spawn_blocking(move || {
        crate::shared::avatar_cache::image(Some(user_id))
    })
    .await
    .map_err(|error| error.to_string())?;
    let Some(image) = image else {
        return Ok(Vec::new());
    };
    let mut bytes = Vec::with_capacity(8 + image.pixels.len());
    bytes.extend_from_slice(&image.width.to_le_bytes());
    bytes.extend_from_slice(&image.height.to_le_bytes());
    bytes.extend_from_slice(&image.pixels);
    Ok(bytes)
}

pub(crate) async fn map_bytes(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    revision: u64,
) -> Result<Vec<u8>, String> {
    auth.require_active()?;
    if !state.read(|current| {
        current.settings.universal.radar.enabled
            && current
                .selected_game
                .is_some_and(GameProfile::uses_universal_runtime)
            && !current.panic_stopped
    }) {
        return Ok(b"null".to_vec());
    }
    tauri::async_runtime::spawn_blocking(move || {
        serde_json::to_vec(&__radar::geometry(revision)).map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}
