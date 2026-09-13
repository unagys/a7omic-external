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
    Error as LuaError, IntoLua, LightUserData, Lua, LuaString, MetaMethod, MultiValue, Thread,
    UserData, UserDataFields, UserDataMethods, UserDataRef, Value, Variadic, VmState,
};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::auth_services::{AuthControl, AuthService};
use crate::diagnostics::OutputLevel;
use crate::offsets;
use crate::platform::platform_input::{RecordedInput, WindowsInput, physical_key};
use crate::platform::process_session::ResolvedAddresses;
use crate::process::{ProcessError, ProcessIo, ProcessWrite, TargetProcess, WindowBounds};
use crate::sdk::{AttributeValue, AttributeWriteTarget, Instance, read_string};
use crate::services::luau_decompiler::{
    self, LuauBytecode, LuauScript, LuauScriptDto, LuauScriptScanDto,
};
use crate::shared::shared_math::{Mat3, Mat4, Vec2, Vec3, world_to_screen};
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

#[path = "external_luavm/data_types/__cframe.rs"]
mod __cframe;
#[path = "external_luavm/__clipboard.rs"]
mod __clipboard;
#[path = "external_luavm/__console.rs"]
mod __console;
#[path = "external_luavm/__control.rs"]
mod __control;
#[path = "external_luavm/__data_types.rs"]
mod __data_types;
#[path = "external_luavm/__drawing.rs"]
mod __drawing;
#[path = "external_luavm/__environment.rs"]
mod __environment;
#[path = "external_luavm/__fastflags.rs"]
mod __fastflags;
#[path = "external_luavm/__filesystem.rs"]
mod __filesystem;
#[path = "external_luavm/__gc.rs"]
mod __gc;
#[path = "external_luavm/__globals.rs"]
mod __globals;
#[path = "external_luavm/__http.rs"]
mod __http;
#[path = "external_luavm/__input.rs"]
mod __input;
#[path = "external_luavm/__instance.rs"]
mod __instance;
#[path = "external_luavm/__json.rs"]
mod __json;
#[path = "external_luavm/data_types/__layout.rs"]
mod __layout;
#[path = "external_luavm/__memory.rs"]
mod __memory;
#[path = "external_luavm/__model.rs"]
mod __model;
#[path = "external_luavm/__mouse.rs"]
mod __mouse;
#[path = "external_luavm/__notification.rs"]
mod __notification;
#[path = "external_luavm/__players.rs"]
mod __players;
#[path = "external_luavm/__raycast.rs"]
mod __raycast;
#[path = "external_luavm/__run_service.rs"]
mod __run_service;
#[path = "external_luavm/__scheduler.rs"]
mod __scheduler;
#[path = "external_luavm/__signals.rs"]
mod __signals;
#[path = "external_luavm/__target.rs"]
mod __target;
#[path = "external_luavm/__types.rs"]
mod __types;
#[path = "external_luavm/__ui.rs"]
mod __ui;
#[path = "external_luavm/data_types/__vector3.rs"]
mod __vector3;

use __cframe::LuaCFrame;
use __clipboard::{__clipboard_limit, install_clipboard};
use __console::install_console;
pub(crate) use __control::ExternalLuaVmControl;
#[cfg(test)]
use __control::{normalize_request, run_script};
use __data_types::{LuaColor3, LuaVector2, color_from_hex, color_from_hsv, install_data_types};
pub(crate) use __drawing::append_external_drawings;
use __drawing::{
    DrawingState, LuaDrawingObject, begin_drawing_state, has_drawings, install_drawing,
};
use __environment::install_environment;
use __fastflags::install_fastflags;
use __filesystem::{
    __workspace_file_limit, __workspace_total_limit, install_filesystem, luavm_workspace_root,
};
use __gc::install_gc;
use __globals::install_globals;
use __http::{__http_response_limit, install_http};
use __input::install_input;
use __instance::{LuaInstance, class_is_a, instance_table};
use __json::{install_json, json_decode, json_encode};
use __layout::{LuaRay, LuaUDim, LuaUDim2};
use __memory::install_memory;
use __model::model_extents;
use __mouse::LuaMouse;
use __notification::install_notification;
use __players::{
    LuaPlayerSignal, PlayerSignalKind, PlayerSignals, dispatch_player_signals, has_player_signals,
};
use __raycast::{
    LuaRaycastFilterType, LuaRaycastParams, LuaRaycastResult, install_raycast, raycast_workspace,
};
use __run_service::{
    FrameSignalKind, FrameSignals, LuaFrameSignal, dispatch_frame_signals, has_frame_signals,
};
pub(crate) use __scheduler::tick_scheduler_frame;
use __scheduler::{SchedulerState, install_scheduler, run_scheduler};
use __signals::{InputSignals, LuaSignal, SignalKind, dispatch_input_signals, has_input_signals};
pub(crate) use __target::ExternalLuaVmTarget;
use __target::{LuaVmHost, LuaVmProcess, RunGuard};
pub(crate) use __types::*;
pub(crate) use __ui::{
    ExternalLuaVmUiPoll, ExternalLuaVmUiRequest, ExternalLuaVmUiSnapshot, set_external_luavm_ui,
    wait_external_luavm_ui,
};
use __ui::{UiState, begin_ui, dispatch_ui, has_ui, install_ui};
use __vector3::LuaVector3;

#[cfg(test)]
#[path = "external_luavm/__tests.rs"]
mod tests;
