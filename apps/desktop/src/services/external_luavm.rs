#![allow(non_upper_case_globals)]

use std::collections::{HashSet, VecDeque};
use std::panic::AssertUnwindSafe;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use base64::Engine as _;
use mlua::chunk::ChunkMode;
use mlua::{
    Error as LuaError, IntoLua, LightUserData, Lua, LuaString, MetaMethod, MultiValue, Thread, UserData,
    UserDataFields, UserDataMethods, UserDataRef, Value, Variadic, VmState,
};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::auth_services::{AuthControl, AuthService};
use crate::diagnostics::OutputLevel;
use crate::offsets;
use crate::services::input::output::{RecordedInput, WindowsInput, physical_key};
use crate::platform::process_session::ResolvedAddresses;
use crate::process::{ProcessError, ProcessIo, ProcessWrite, TargetProcess, WindowBounds};
use crate::sdk::{AttributeValue, AttributeWriteTarget, Instance, read_string};
use crate::services::luau_decompiler::{self, LuauBytecode, LuauScript, LuauScriptDto, LuauScriptScanDto};
use crate::shared::math::{Mat3, Mat4, Vec2, Vec3, world_to_screen};
use crate::shared::time::unix_ms;
use crate::state::SharedState;

const __source_limit: usize = 1_024 * 1_024;
const __name_limit: usize = 64;
const __generation_limit: usize = 96;
const __minimum_timeout_ms: u64 = 50;
const __maximum_timeout_ms: u64 = 86_400_000;
const __memory_limit: usize = 32 * 1_024 * 1_024;
const __output_line_limit: usize = 2_048;
const __output_capacity: usize = 256;
const __run_capacity: usize = 4;
const __history_capacity: usize = 24;
const __descendant_limit: usize = 4_096;
const __descendant_depth: u16 = 48;
const __host_call_limit: u32 = 20_000;
const __vm_slice_limit: Duration = Duration::from_millis(1);
const __continuous_vm_slice_limit: u32 = 128;
const __script_scan_timeout: Duration = Duration::from_secs(15);
const __decompile_timeout: Duration = Duration::from_secs(20);
const __cancelled: &str = "__a7omic_external_luavm_cancelled";
const __timed_out: &str = "__a7omic_external_luavm_timed_out";

type OutputSink = Arc<dyn Fn(ExternalLuaVmOutputLevel, String) + Send + Sync>;

fn lua_error(error: impl ToString) -> LuaError {

    LuaError::RuntimeError(error.to_string())

}

#[path = "external_luavm/data_types/cframe.rs"]
mod cframe;
#[path = "external_luavm/clipboard.rs"]
mod clipboard;
#[path = "external_luavm/console.rs"]
mod console;
#[path = "external_luavm/control.rs"]
mod control;
#[path = "external_luavm/data_types.rs"]
mod data_types;
#[path = "external_luavm/drawing.rs"]
mod drawing;
#[path = "external_luavm/environment.rs"]
mod environment;
#[path = "external_luavm/fastflags.rs"]
mod fastflags;
#[path = "external_luavm/filesystem.rs"]
mod filesystem;
#[path = "external_luavm/gc.rs"]
mod gc;
#[path = "external_luavm/globals.rs"]
mod globals;
#[path = "external_luavm/http.rs"]
mod http;
#[path = "external_luavm/input.rs"]
mod input;
#[path = "external_luavm/instance.rs"]
mod instance;
#[path = "external_luavm/json.rs"]
mod json;
#[path = "external_luavm/data_types/layout.rs"]
mod layout;
#[path = "external_luavm/memory.rs"]
mod memory;
#[path = "external_luavm/model.rs"]
mod model;
#[path = "external_luavm/mouse.rs"]
mod mouse;
#[path = "external_luavm/notification.rs"]
mod notification;
#[path = "external_luavm/players.rs"]
mod players;
#[path = "external_luavm/raycast.rs"]
mod raycast;
#[path = "external_luavm/run_service.rs"]
mod run_service;
#[path = "external_luavm/scheduler.rs"]
mod scheduler;
#[path = "external_luavm/signals.rs"]
mod signals;
#[path = "external_luavm/target.rs"]
mod target;
#[path = "external_luavm/types.rs"]
mod types;
#[path = "external_luavm/ui.rs"]
mod ui;
#[path = "external_luavm/data_types/vector3.rs"]
mod vector3;

use cframe::LuaCFrame;
use clipboard::{__clipboard_limit, install_clipboard};
use console::install_console;
pub(crate) use control::ExternalLuaVmControl;
#[cfg(test)]
use control::{normalize_request, run_script};
use data_types::{LuaColor3, LuaVector2, color_from_hex, color_from_hsv, install_data_types};
pub(crate) use drawing::append_external_drawings;
use drawing::{DrawingState, LuaDrawingObject, begin_drawing_state, has_drawings, install_drawing};
use environment::install_environment;
use fastflags::install_fastflags;
use filesystem::{__workspace_file_limit, __workspace_total_limit, install_filesystem, luavm_workspace_root};
use gc::install_gc;
use globals::install_globals;
use http::{__http_response_limit, install_http};
use input::install_input;
use instance::{LuaInstance, class_is_a, instance_table};
use json::{install_json, json_decode, json_encode};
use layout::{LuaRay, LuaUDim, LuaUDim2};
use memory::install_memory;
use model::model_extents;
use mouse::LuaMouse;
use notification::install_notification;
use players::{LuaPlayerSignal, PlayerSignalKind, PlayerSignals, dispatch_player_signals, has_player_signals};
use raycast::{LuaRaycastFilterType, LuaRaycastParams, LuaRaycastResult, install_raycast, raycast_workspace};
use run_service::{FrameSignalKind, FrameSignals, LuaFrameSignal, dispatch_frame_signals, has_frame_signals};
pub(crate) use scheduler::tick_scheduler_frame;
use scheduler::{SchedulerState, install_scheduler, run_scheduler};
use signals::{InputSignals, LuaSignal, SignalKind, dispatch_input_signals, has_input_signals};
pub(crate) use target::ExternalLuaVmTarget;
use target::{LuaVmHost, LuaVmProcess, RunGuard};
pub(crate) use types::*;
pub(crate) use ui::{
    ExternalLuaVmUiPoll, ExternalLuaVmUiRequest, ExternalLuaVmUiSnapshot, set_external_luavm_ui, wait_external_luavm_ui,
};
use ui::{UiState, begin_ui, dispatch_ui, has_ui, install_ui};
use vector3::LuaVector3;

#[cfg(test)]
#[path = "../../tests/unit/services/external_luavm/tests.rs"]
mod tests;
