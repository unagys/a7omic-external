#[cfg(debug_assertions)]
use tauri::PhysicalPosition;
use tauri::webview::Color;
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder, WindowBuilder};

use super::commands::*;
use super::notifications::NotificationQueue;
#[cfg(debug_assertions)]
use super::notifications::start_notification_test_server;
use super::windows::{
    SingleInstance, V2DockState, apply_stealth, apply_streamproof, is_v2_dock,
    start_v2_dock_visibility,
};
use crate::auth_services::{AuthControl, AuthService};
use crate::runtime::RuntimeControl;
use crate::state::SharedState;

pub(crate) fn run() {
    let Some(single_instance) = SingleInstance::acquire() else {
        return;
    };
    let state = SharedState::with_settings(crate::configs::load_startup());
    let auth = AuthControl::default();
    let auth_service = AuthService::new(auth.clone());
    let notification_queue = NotificationQueue::default();
    let v2_dock_state = V2DockState::default();
    tauri::Builder::default()
        .manage(single_instance)
        .manage(state.clone())
        .manage(auth.clone())
        .manage(auth_service.clone())
        .manage(notification_queue.clone())
        .manage(v2_dock_state.clone())
        .setup(move |app| {
            let notification_width = 275.0;
            let notification_height = 62.0;
            let (notification_x, notification_y, notification_scale) = app
                .primary_monitor()?
                .map(|monitor| {
                    let work_area = monitor.work_area();
                    let scale = monitor.scale_factor();
                    (
                        (work_area.position.x as f64 + work_area.size.width as f64) / scale
                            - notification_width
                            - 20.0,
                        work_area.position.y as f64 / scale + 20.0,
                        scale,
                    )
                })
                .unwrap_or((20.0, 20.0, 1.0));
            let notifications = WebviewWindowBuilder::new(
                app,
                "notifications",
                WebviewUrl::App("index.html?view=notifications".into()),
            )
            .title("Fatomic Notifications")
            .inner_size(notification_width, notification_height)
            .position(notification_x, notification_y)
            .decorations(false)
            .transparent(true)
            .background_color(Color(0, 0, 0, 0))
            .always_on_top(true)
            .focusable(false)
            .skip_taskbar(true)
            .shadow(false)
            .visible(false)
            .build()?;
            notifications
                .set_ignore_cursor_events(true)
                .map_err(|error| format!("notification cursor setup failed: {error}"))?;
            let notification_affinity = crate::platform::streamproof::apply(&notifications, true);
            if !notification_affinity.applied {
                return Err(format!(
                    "notification capture exclusion failed: {}",
                    notification_affinity
                        .error
                        .unwrap_or_else(|| "Windows rejected the display affinity".to_string())
                )
                .into());
            }
            #[cfg(debug_assertions)]
            let notification_position = PhysicalPosition::new(
                (notification_x * notification_scale).round() as i32,
                (notification_y * notification_scale).round() as i32,
            );
            #[cfg(debug_assertions)]
            start_notification_test_server(
                app.handle().clone(),
                notification_queue.clone(),
                notification_position,
            );
            let overlay = WindowBuilder::new(app, "overlay")
                .title("Fatomic Overlay")
                .inner_size(1.0, 1.0)
                .decorations(false)
                .transparent(true)
                .always_on_top(true)
                .focusable(false)
                .skip_taskbar(true)
                .visible(false)
                .build()?;
            overlay
                .set_ignore_cursor_events(true)
                .map_err(|error| format!("overlay cursor setup failed: {error}"))?;
            let menu = app.get_webview_window("main");
            let v2_dock = menu.as_ref().is_some_and(is_v2_dock);
            apply_streamproof(app.handle(), &state);
            apply_stealth(&state);
            if v2_dock && let Some(menu) = menu {
                start_v2_dock_visibility(menu, state.clone(), v2_dock_state.clone());
            }
            app.manage(RuntimeControl::start(
                app.handle().clone(),
                state.clone(),
                auth.clone(),
                auth_service.clone(),
                overlay,
                !v2_dock,
            ));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_app_state,
            get_v2_home_state,
            get_auth_state,
            login_with_license,
            sign_out,
            update_settings,
            set_menu_open,
            list_game_profiles,
            select_game_profile,
            rescan_game,
            eject_game,
            list_configs,
            save_config,
            load_config,
            delete_config,
            set_config_auto_load,
            scan_workspace,
            get_workspace_nodes,
            export_workspace_dump,
            start_gameplay_recording,
            stop_gameplay_recording,
            get_gameplay_recorder_state,
            take_test_notifications,
            finish_v2_loading,
            shutdown,
        ])
        .on_window_event(|window, event| {
            if window.label() == "main"
                && let tauri::WindowEvent::CloseRequested { api, .. } = event
            {
                api.prevent_close();
                if let Some(state) = window.app_handle().try_state::<SharedState>() {
                    state.update(|current| current.menu_open = false);
                }
                let _ = window.set_ignore_cursor_events(true);
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("failed to run Fatomic");
}
