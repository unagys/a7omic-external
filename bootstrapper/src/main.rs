#![windows_subsystem = "windows"]

use std::time::Duration;

use a7mc_client::credential::{CredentialStore, DpapiCredentialStore, validate_license};
use a7omic_bootstrapper::ui::{self, UiEvent, UiMode, UiUpdate};

fn main() {
    if a7omic_bootstrapper::launch::harden_dll_search().is_err() {
        std::process::exit(1);
    }
    match a7omic_bootstrapper::self_update::handle_swap_mode() {
        Ok(true) => return,
        Ok(false) => {}
        Err(_) => std::process::exit(1),
    }
    let _instance = match a7omic_bootstrapper::instance::InstanceLock::acquire() {
        Ok(Some(instance)) => instance,
        Ok(None) => return,
        Err(_) => std::process::exit(1),
    };
    match a7omic_bootstrapper::self_update::ensure_canonical() {
        Ok(true) => return,
        Ok(false) => {}
        Err(_) => std::process::exit(1),
    }
    let result = ui::run(run);
    if result.is_err() {
        std::process::exit(1);
    }
}

fn run(ui: a7omic_bootstrapper::ui::UiHandle) {
    if !require_webview(&ui) {
        return;
    }
    loop {
        ui.publish(UiUpdate::busy(
            "Checking session...",
            "Verifying this device before checking updates…",
        ));
        let store = match DpapiCredentialStore::for_current_user() {
            Ok(store) => store,
            Err(_) => {
                if !retry(&ui, "Saved login storage is unavailable.") {
                    return;
                }
                continue;
            }
        };
        let (license, new_login) = match store.load() {
            Ok(Some(license)) => (license, false),
            Ok(None) => match sign_in(&ui, &store) {
                Some(license) => (license, true),
                None => return,
            },
            Err(_) => {
                let _ = store.clear();
                match sign_in(&ui, &store) {
                    Some(license) => (license, true),
                    None => return,
                }
            }
        };

        ui.publish(UiUpdate::busy(
            "Checking session...",
            "Opening a device-bound A7MC session…",
        ));
        match a7omic_bootstrapper::bootstrap_runtime::run(&ui, &license, || {
            if new_login {
                store.save(&license).map_err(|_| ())
            } else {
                Ok(())
            }
        }) {
            Ok(()) => return,
            Err(error) => {
                if error.forget_login {
                    let _ = store.clear();
                }
                if !retry(&ui, error.message) {
                    return;
                }
            }
        }
    }
}

fn require_webview(ui: &a7omic_bootstrapper::ui::UiHandle) -> bool {
    loop {
        match a7omic_bootstrapper::webview::is_present() {
            Ok(true) => return true,
            Ok(false) => ui.publish(UiUpdate {
                status: "WebView2 required".to_string(),
                detail: "Download Microsoft WebView2, install it, then retry.".to_string(),
                progress: None,
                mode: UiMode::Prerequisite,
            }),
            Err(_) => ui.publish(UiUpdate {
                status: "WebView2 check failed".to_string(),
                detail: "The WebView2 registry state could not be verified.".to_string(),
                progress: None,
                mode: UiMode::Error,
            }),
        }
        match ui.wait_event() {
            Some(UiEvent::Retry) => {
                let _ = a7omic_bootstrapper::webview::open_download();
                std::thread::sleep(Duration::from_millis(250));
            }
            Some(UiEvent::Close) | None => return false,
            _ => {}
        }
    }
}

fn sign_in(
    ui: &a7omic_bootstrapper::ui::UiHandle,
    _store: &DpapiCredentialStore,
) -> Option<zeroize::Zeroizing<String>> {
    ui.publish(UiUpdate {
        status: "Sign in".to_string(),
        detail: "Enter your A7OMIC license to continue.".to_string(),
        progress: None,
        mode: UiMode::SignIn,
    });
    loop {
        match ui.wait_event()? {
            UiEvent::SubmitLicense(license) if validate_license(&license).is_ok() => {
                return Some(zeroize::Zeroizing::new(license));
            }
            UiEvent::SubmitLicense(_) => {
                ui.publish(UiUpdate {
                    status: "Invalid license".to_string(),
                    detail: "Use the 32-character license from your account.".to_string(),
                    progress: None,
                    mode: UiMode::SignIn,
                });
            }
            UiEvent::Close => return None,
            UiEvent::Retry => {}
        }
    }
}

fn retry(ui: &a7omic_bootstrapper::ui::UiHandle, detail: impl Into<String>) -> bool {
    ui.publish(UiUpdate {
        status: "Update paused".to_string(),
        detail: detail.into(),
        progress: None,
        mode: UiMode::Error,
    });
    loop {
        match ui.wait_event() {
            Some(UiEvent::Retry) => {
                std::thread::sleep(Duration::from_millis(150));
                return true;
            }
            Some(UiEvent::Close) | None => return false,
            _ => {}
        }
    }
}
