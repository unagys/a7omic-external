use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow, Window};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::WindowsAndMessaging::{
    ClipCursor, GetForegroundWindow, GetWindowThreadProcessId, SW_RESTORE, SW_SHOWNOACTIVATE,
    SetForegroundWindow, ShowWindow,
};

use crate::auth_services::{AuthControl, AuthService};
use crate::diagnostics::{WorkspacePageDto, WorkspaceScanDto, WorkspaceSnapshot};
pub(crate) mod session;

use crate::games::bladeball::auto_parry::BallTelemetryDto;
use crate::games::bladeball::ball::{
    BallConnection, SignalConnection, TargetChangedEvent, TargetLostEvent, TargetTriggerEvent,
};
use crate::games::bladeball::combat::{
    AutoParryGuards, AutoSpamGuards, CombatActivity, CombatGuards, CombatOwner, CombatStateDto,
    TriggerbotGuards,
};
use crate::games::runtime::{GameCapabilities, GameRuntime};
use crate::games::universal::engine::{UniversalActivity, UniversalStateDto};
use crate::overlay::OverlayRenderer;
use crate::process::WindowBounds;
use crate::recorder::{GameplayRecorder, RecorderStateDto};
use crate::services::fastflags::FastFlagStateDto;
use crate::services::player_mods::{MovementKeys, PlayerModsStateDto};
use crate::services::players::{MOTION_POLL_INTERVAL, ROSTER_POLL_INTERVAL};
use crate::settings::{AppSettings, BoundFeatureSettings, FeatureMode, PlayerModsSettings};
use crate::settings::{AutoParrySettings, ParryType};
use crate::shared::ball_pos_heartbeat::BallPosHeartbeat;
use crate::shared::frame::RenderFrame;
use crate::shared::timer::HighResolutionTimer;
use crate::state::{
    AffinityStatus, AppStateDto, ConnectionStatus, GameProfile, ProfileStatus, SharedState,
};
use session::EngineSession;

pub(crate) use crate::games::{GameProfileDescriptorDto, list_profiles};

const __FOCUS_GRACE: Duration = Duration::from_millis(150);

mod ball_events;
mod control;
mod gameplay;
mod gates;
mod keys;
mod modifiers;
mod presentation;
mod requests;
mod run;
mod shutdown;
#[cfg(test)]
mod tests;
mod window;

use ball_events::*;
pub use control::RuntimeControl;
use control::*;
use gameplay::*;
use gates::*;
use keys::*;
use modifiers::*;
use presentation::*;
use requests::*;
use run::*;
use shutdown::*;
use window::*;
