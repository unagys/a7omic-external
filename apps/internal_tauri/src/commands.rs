use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct BackendStatus {
    pub backend: &'static str,
    pub version: &'static str,
    pub runtime_connected: bool,
    pub injection_available: bool,
    pub game_features_available: bool,
}

#[tauri::command]
pub fn internal_status() -> BackendStatus {

    BackendStatus {
        backend: "internal",
        version: env!("CARGO_PKG_VERSION"),
        runtime_connected: false,
        injection_available: false,
        game_features_available: false,
    }

}
