#![allow(non_upper_case_globals)]

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow, Window};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
use windows::Win32::UI::WindowsAndMessaging::{
    ClipCursor, GetForegroundWindow, GetWindowThreadProcessId, SW_RESTORE, SW_SHOWNOACTIVATE, SetForegroundWindow,
    ShowWindow,
};

use crate::auth_services::{AuthControl, AuthService};
use crate::diagnostics::{ExplorerRequestDto, ExplorerStateDto, WorkspacePageDto, WorkspaceScanDto, WorkspaceSnapshot};

use crate::games::bladeball::auto_parry::BallTelemetryDto;
use crate::games::bladeball::ball::{
    BallConnection, SignalConnection, TargetChangedEvent, TargetLostEvent, TargetTriggerEvent,
};
use crate::games::bladeball::combat::{
    AutoParryGuards, AutoSpamGuards, CombatActivity, CombatGuards, CombatOwner, CombatStateDto, TriggerbotGuards,
};
use crate::games::runtime::{GameCapabilities, GameDemand, GameRuntime};
pub use crate::games::universal::engine::UniversalStateDto;
use crate::games::universal::engine::{UniversalActivity, ViewportAnchorMode};
use crate::services::input::output::key_down;
use crate::process::WindowBounds;
use crate::recorder::{GameplayRecorder, RecorderStateDto};
use crate::services::fastflags::FastFlagStateDto;
use crate::services::player_mods::{MovementKeys, PlayerModsStateDto};
use crate::services::players::roster_poll_interval;
use crate::settings::{AppSettings, BoundFeatureSettings, FastFlagSettings, FeatureMode, PlayerModsSettings};
use crate::settings::{AutoParrySettings, ParryType};
use crate::shared::ball_pos_heartbeat::BallPosHeartbeat;
use crate::shared::frame::RenderFrame;
use crate::shared::timer::HighResolutionTimer;
use crate::state::{AffinityStatus, AppStateDto, ConnectionStatus, GameProfile, ProfileStatus, SharedState};
use session::EngineSession;

pub(crate) use crate::games::{GameProfileDescriptorDto, list_profiles, profile_label};

const focus_grace: Duration = Duration::from_millis(150);
const live_metric_interval: Duration = Duration::from_millis(100);

mod alerts;
mod attachment;
mod ball_events;
#[path = "presentation/cadence.rs"]
mod cadence;
mod control;
mod fastflags;
mod gameplay;
mod gates;
mod keys;
mod metrics;
mod modifiers;
mod notices;
mod presentation;
#[path = "presentation/worker.rs"]
mod presentation_worker;
#[cfg(test)]
#[path = "../../tests/unit/runtime/replay_tests.rs"]
mod replay_tests;
mod requests;
mod run;
pub(crate) mod session;
mod shutdown;
mod system_telemetry;
#[cfg(test)]
#[path = "../../tests/unit/runtime/tests.rs"]
mod tests;
mod trace;
mod window;
mod worker_panic;

use attachment::*;
use ball_events::*;
use cadence::*;

pub(crate) fn display_frame_interval() -> Duration {

    RuntimeCadence::for_system().render_interval()

}

pub(crate) use control::MenuKey;
pub use control::RuntimeControl;
use control::*;
pub(crate) use fastflags::configured_fastflag_values;
use gameplay::*;
use gates::*;
use keys::*;
use metrics::*;
pub use metrics::{RuntimePerfDto, RuntimeTraceEventDto};
use modifiers::*;
use notices::*;
use presentation::*;
use presentation_worker::*;
use requests::*;
use run::*;
use shutdown::*;
use trace::AutoParryTrace;
pub use trace::AutoParryTraceStatus;
pub(crate) use window::toggle_menu;
use window::*;
use worker_panic::*;
