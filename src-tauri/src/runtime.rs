use std::collections::HashSet;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow, Window};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::WindowsAndMessaging::{
    ClipCursor, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, SW_RESTORE,
    SW_SHOWNOACTIVATE, SetForegroundWindow, ShowWindow,
};

use crate::auth_services::{AuthControl, AuthService};
use crate::diagnostics::{
    ExplorerRequestDto, ExplorerStateDto, OutputLevel, WorkspacePageDto, WorkspaceScanDto,
    WorkspaceSnapshot,
};
pub(crate) mod session;

pub use crate::games::game_observer::{GameObserverStartDto, GameObserverStatusDto};
use crate::games::game_runtime::{GameDemand, GameRuntime};
pub use crate::games::universal::engine::UniversalStateDto;
pub(crate) use crate::games::universal::engine::{MacroAction, MacroStateDto};
use crate::games::universal::engine::{UniversalActivity, ViewportAnchorMode};
use crate::process::WindowBounds;
use crate::services::external_luavm::ExternalLuaVmTarget;
use crate::services::fastflags::FastFlagStateDto;
use crate::services::player_mods::{MovementKeys, PlayerModsStateDto};
use crate::services::players::__roster_poll_interval;
use crate::settings::{
    AppSettings, BoundFeatureSettings, FastFlagSettings, FeatureMode, PlayerModsSettings,
};
use crate::shared::frame::RenderFrame;
use crate::shared::time::unix_ms;
use crate::shared::timer::HighResolutionTimer;
use crate::state::{
    AffinityStatus, AppStateDto, CleanupReceiptDto, CleanupStatus, ConnectionStatus, GameProfile,
    ProfileStatus, SharedState,
};

pub(crate) fn game_observer_receipt() -> impl Serialize {
    crate::games::bladeball::auto_parry::combat_receipt()
}

pub(crate) fn display_frame_interval() -> Duration {
    RuntimeCadence::for_system().render_interval()
}
use session::EngineSession;

pub(crate) use crate::games::violence_district::__radar as radar;
pub(crate) use crate::games::{GameProfileDescriptorDto, list_profiles};

const __focus_grace: Duration = Duration::from_millis(150);
const __live_metric_interval: Duration = Duration::from_millis(100);

mod alerts;
mod cadence;
mod control;
mod gameplay;
mod gates;
mod hotkeys;
#[path = "runtime/__input_pause.rs"]
mod input_pause;
mod keys;
#[path = "runtime/lifecycle.services.rs"]
mod lifecycle;
mod metrics;
mod modifiers;
mod presentation;
mod presentation_worker;
mod requests;
mod run;
#[cfg(test)]
#[path = "runtime/runtime_tests.rs"]
mod runtime_tests;
mod system_telemetry;
mod transition;
mod window;

use cadence::*;
pub use control::RuntimeControl;
use control::*;
use gameplay::*;
use gates::*;
use hotkeys::*;
use input_pause::InputPause;
use keys::*;
use lifecycle::*;
use metrics::*;
pub use metrics::{RuntimePerfDto, RuntimeTraceEventDto};
use modifiers::*;
use presentation::*;
use presentation_worker::*;
use requests::*;
use run::*;
use transition::*;
use window::*;

fn emit_feature_notice(app: &AppHandle, state: &SharedState, notice: FeatureNoticeDto) {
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
                kind: if notice.enabled {
                    crate::app::notifications::NotificationKind::Success
                } else {
                    crate::app::notifications::NotificationKind::Info
                },
                duration_ms: None,
            },
        );
    }
}

pub(crate) fn emit_menu_notice(app: &AppHandle, state: &SharedState, enabled: bool) {
    emit_feature_notice(
        app,
        state,
        FeatureNoticeDto {
            label: "Menu".to_string(),
            enabled,
        },
    );
}

fn emit_client_notice(app: &AppHandle, state: &SharedState, connected: bool) {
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
                kind: if connected {
                    crate::app::notifications::NotificationKind::Success
                } else {
                    crate::app::notifications::NotificationKind::Warning
                },
                duration_ms: None,
            },
        );
    }
}
