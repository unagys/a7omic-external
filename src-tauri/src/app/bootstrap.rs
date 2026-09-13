use tauri::webview::Color;
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder, WindowBuilder};
use windows::Win32::Foundation::COLORREF;
use windows::Win32::UI::WindowsAndMessaging::{LWA_ALPHA, SetLayeredWindowAttributes};

use super::bootstrap_health::BootstrapHealth;
use super::commands::*;
use super::notifications::{NotificationQueue, start_notification_test_server};
use super::single_instance::SingleInstance;
use super::v2_home::*;
use super::web_bridge::start_web_bridge;
use super::windows::{
    V2DockState, apply_stealth, apply_streamproof, is_v2_dock, start_v2_dock_visibility,
};
use crate::auth_services::{AuthControl, AuthService};
use crate::diagnostics::{OutputLevel, OutputLog};
use crate::runtime::RuntimeControl;
use crate::services::external_luavm::ExternalLuaVmControl;
use crate::state::SharedState;

fn auth_service(auth: &AuthControl) -> AuthService {
    #[cfg(debug_assertions)]
    if std::env::var("A7MC_DEV_NO_AUTH").as_deref() == Ok("1") {
        return AuthService::development(auth.clone());
    }

    AuthService::new(auth.clone())
}

pub(crate) fn run() {
    let Ok(bootstrap_health) = BootstrapHealth::from_env() else {
        return;
    };
    let Some(single_instance) = SingleInstance::acquire() else {
        return;
    };
    let state = SharedState::with_settings(crate::configs::load_startup());
    let auth = AuthControl::default();
    let auth_service = auth_service(&auth);
    let notification_queue = NotificationQueue::default();
    let v2_dock_state = V2DockState::default();
    let output_log = OutputLog::default();
    output_log.record(OutputLevel::Info, "app", "A7OMIC is starting");
    tauri::Builder::default()
        .manage(single_instance)
        .manage(state.clone())
        .manage(auth.clone())
        .manage(auth_service.clone())
        .manage(bootstrap_health)
        .manage(notification_queue.clone())
        .manage(v2_dock_state.clone())
        .manage(output_log.clone())
        .on_page_load(|webview, _| {
            let app = webview.app_handle();
            if let Some(state) = app.try_state::<SharedState>() {
                apply_streamproof(app, state.inner());
            }
        })
        .setup(move |app| {
            let notification_width = 275.0;
            let notification_height = 62.0;
            let (notification_x, notification_y) = app
                .primary_monitor()?
                .map(|monitor| {
                    let work_area = monitor.work_area();
                    let scale = monitor.scale_factor();
                    (
                        (work_area.position.x as f64 + work_area.size.width as f64) / scale
                            - notification_width
                            - 20.0,
                        work_area.position.y as f64 / scale + 20.0,
                    )
                })
                .unwrap_or((20.0, 20.0));
            let notifications = WebviewWindowBuilder::new(
                app,
                "notifications",
                WebviewUrl::App("index.html?view=notifications".into()),
            )
            .title("A7OMIC Notifications")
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
                .set_ignore_cursor_events(false)
                .map_err(|error| format!("notification cursor setup failed: {error}"))?;
            let notification_affinity = crate::platform::streamproof::apply(&notifications, true);
            if !notification_affinity.applied {
                eprintln!(
                    "notification capture exclusion failed: {}",
                    notification_affinity
                        .error
                        .unwrap_or_else(|| "Windows rejected the display affinity".to_string())
                );
            }
            #[cfg(debug_assertions)]
            start_notification_test_server(app.handle().clone(), notification_queue.clone());
            let overlay = WindowBuilder::new(app, "overlay")
                .title("A7OMIC Overlay")
                .inner_size(1.0, 1.0)
                .decorations(false)
                .shadow(false)
                .transparent(true)
                .always_on_top(true)
                .focusable(false)
                .skip_taskbar(true)
                .visible(false)
                .build()?;
            overlay
                .set_ignore_cursor_events(true)
                .map_err(|error| format!("overlay cursor setup failed: {error}"))?;
            unsafe { SetLayeredWindowAttributes(overlay.hwnd()?, COLORREF(0), 255, LWA_ALPHA) }
                .map_err(|error| format!("overlay layered window setup failed: {error}"))?;
            let menu = app.get_webview_window("main");
            let v2_dock = menu.as_ref().is_some_and(is_v2_dock);
            apply_streamproof(app.handle(), &state);
            super::radar_window::install(app.handle())?;
            apply_stealth(&state);
            if let Err(error) = crate::platform::raw_input::install() {
                eprintln!("raw input unavailable: {error}");
            }
            if v2_dock && let Some(menu) = menu {
                menu.set_ignore_cursor_events(true)
                    .map_err(|error| format!("v2 cursor setup failed: {error}"))?;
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
            app.manage(ExternalLuaVmControl::start(app.handle().clone()));
            start_web_bridge(app.handle().clone())?;
            crate::diagnostics::record_output(
                app.handle(),
                OutputLevel::Info,
                "app",
                "application services are ready",
            );
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_app_state,
            get_esp_preview_scene,
            get_esp_preview_frame,
            super::radar_window::get_vd_radar_frame,
            super::radar_window::get_vd_radar_frame_bytes,
            super::radar_window::get_vd_radar_geometry,
            super::radar_window::get_vd_radar_map,
            super::radar_window::get_vd_radar_avatar,
            super::radar_window::report_vd_radar_metrics,
            get_fastflag_values,
            get_universal_state,
            get_runtime_performance,
            get_runtime_trace,
            get_output_log,
            clear_output_log,
            get_external_luavm_capabilities,
            get_external_luavm_state,
            get_external_luavm_ui,
            set_external_luavm_ui,
            list_external_luavm_scripts,
            get_external_luavm_script_bytecode,
            get_external_luavm_script_hash,
            decompile_external_luavm_script,
            submit_external_luavm_script,
            cancel_external_luavm_script,
            clear_external_luavm_history,
            get_v2_boot_state,
            get_v2_home_state,
            get_v2_server_list,
            launch_v2_server,
            get_v2_waypoints,
            save_v2_waypoint,
            delete_v2_waypoint,
            set_v2_waypoint_teleport,
            get_v2_custom_teams,
            save_v2_custom_team,
            delete_v2_custom_team,
            set_v2_custom_team_member,
            get_v2_overlay_data,
            get_v2_explorer_state,
            set_v2_player_action,
            update_v2_home_mods,
            get_auth_state,
            get_profile_state,
            report_launch_ready,
            restore_saved_login,
            login_with_license,
            sign_out,
            clear_saved_login,
            clear_private_data,
            update_settings,
            reset_settings,
            set_menu_open,
            list_game_profiles,
            select_game_profile,
            rescan_game,
            eject_game,
            panic_stop,
            set_macro_action,
            set_camera_teleport,
            set_input_capture,
            list_configs,
            save_config,
            preview_config,
            load_config,
            delete_config,
            set_config_auto_load,
            import_config,
            export_config,
            scan_workspace,
            get_workspace_nodes,
            export_workspace_dump,
            take_test_notifications,
            show_notification_window,
            hide_notification_window,
            resize_notification_window,
            finish_v2_loading,
            sync_v2_window,
            sync_v2_hit_regions,
            shutdown,
        ])
        .on_window_event(|window, event| {
            if window.label() == "main"
                && let tauri::WindowEvent::CloseRequested { api, .. } = event
            {
                api.prevent_close();
                if window
                    .app_handle()
                    .try_state::<V2DockState>()
                    .is_some_and(|state| state.locks_login_window())
                {
                    return;
                }
                if let Some(state) = window.app_handle().try_state::<SharedState>() {
                    state.update(|current| current.menu_open = false);
                }
                if window
                    .app_handle()
                    .get_webview_window("main")
                    .is_none_or(|view| !crate::app::windows::is_v2_dock(&view))
                {
                    let _ = window.set_ignore_cursor_events(true);
                    let _ = window.hide();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("failed to run A7OMIC");
}
