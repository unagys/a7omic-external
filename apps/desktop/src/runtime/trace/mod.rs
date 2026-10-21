#![allow(non_upper_case_globals)]

use std::fs::{self, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender, TrySendError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::{BallTelemetryDto, CombatStateDto, unix_ms};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

const trace_capacity: usize = 2048;
const trace_limit: u64 = 256 * 1024 * 1024;
const trace_rolling_slots: usize = 8;
const trace_rolling_segment_limit: u64 = trace_limit / trace_rolling_slots as u64;
static trace_revision: AtomicU64 = AtomicU64::new(0);

enum TraceMode {
    OneShot,
    Clip {
        directory: PathBuf,
        segment_limit: u64,
    },
    Rolling {
        directory: PathBuf,
        segment_limit: u64,
        slots: usize,
    },
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct AutoParryTraceStatus {
    #[serde(default)]
    pub revision: u64,
    pub version: Option<String>,
    pub binary_sha256: Option<String>,
    pub settings_revision: Option<u64>,
    pub settings_sha256: Option<String>,
    pub enabled: bool,
    pub file: Option<String>,
    pub submitted: u64,
    pub written: u64,
    pub dropped: u64,
    pub error: Option<String>,
}

#[derive(Default)]
struct TraceHealth {
    written: AtomicU64,
    dropped: AtomicU64,
    failed: AtomicBool,
    error: Mutex<Option<String>>,
    current_file: Mutex<Option<PathBuf>>,
}

#[derive(Clone, Serialize)]
struct TraceRecord {
    schema_version: u8,
    sequence: u64,
    at_us: u64,
    wall_ms: u64,
    clock_reversed: bool,
    #[serde(flatten)]
    payload: TracePayload,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum TracePayload {
    Provenance {
        run_id: String,
        version: String,
        binary_sha256: Option<String>,
        debug: bool,
        source_mode: &'static str,
    },
    Configuration {
        revision: u64,
        sha256: String,
        effective: serde_json::Value,
    },
    Input {
        reason: String,
        diagnostics: crate::services::input::InputDiagnostics,
    },
    RuntimeStage {
        stage: &'static str,
        elapsed_us: u64,
    },
    Gameplay {
        motion_us: u64,
        keys_us: u64,
        combat_us: u64,
        input_us: u64,
        universal_us: u64,
        events_us: u64,
    },
    Lifecycle {
        state: String,
        details: String,
    },
    Combat {
        update_us: u64,
        target_pid: u32,
        settings_revision: u64,
        focused: bool,
        menu_focused: bool,
        input_allowed: bool,
        input_gate_reason: &'static str,
        ball: Box<BallTelemetryDto>,
        combat: Box<CombatStateDto>,
        balls: Vec<BallTelemetryDto>,
    },
}

pub(crate) struct AutoParryTrace {
    revision: u64,
    binary_sha256: Option<String>,
    settings_sha256: Option<String>,
    sender: Option<SyncSender<TraceRecord>>,
    worker: Option<JoinHandle<()>>,
    health: Arc<TraceHealth>,
    file: Option<PathBuf>,
    origin: Instant,
    sequence: u64,
    last_state: String,
    last_write: Option<Instant>,
    last_settings_revision: Option<u64>,
    clip: Option<clip::DiagnosticClip>,
}

mod clip;
mod writer;
mod events;
#[cfg(debug_assertions)]
mod debug;
#[cfg(debug_assertions)]
pub(super) use debug::{input_pause_remaining_ms, pause_input};
#[cfg(test)]
use writer::{rolling_trace_path, trace_restart_path};
#[cfg(test)]
#[path = "../../../tests/unit/runtime/trace/tests.rs"]
mod tests;

#[path = "context.rs"]
mod context;
