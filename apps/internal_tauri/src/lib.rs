mod commands;
mod runtime;

pub use commands::{BackendStatus, internal_status};
pub use runtime::{RuntimeCheck, RuntimeError, check_runtime};

pub fn builder() -> tauri::Builder<tauri::Wry> {

    tauri::Builder::default().invoke_handler(tauri::generate_handler![commands::internal_status])

}

pub fn run() -> tauri::Result<()> {

    builder().run(tauri::generate_context!())

}
