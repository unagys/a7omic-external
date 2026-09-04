mod app;
#[cfg(test)]
mod architecture_contract;
mod configs;
mod diagnostics;
mod games;
mod platform;
mod runtime;
mod security;
#[cfg(test)]
mod security_contract;
mod services;
mod settings;
mod shared;

pub(crate) use app::app_state as state;
pub(crate) use app::windows::{apply_stealth, apply_streamproof};
pub(crate) use platform::{offsets, overlay, process, roblox as sdk};
pub(crate) use security::{
    auth, auth_clock, auth_envelope, auth_service, auth_services, auth_transport, core_crypto,
    core_runtime, device, protocol, protocol_body, saved_license,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {

    let _ = shared::time::started();

    if platform::dll_search::lock().is_err() {
        return;
    }

    app::bootstrap::run();

}
