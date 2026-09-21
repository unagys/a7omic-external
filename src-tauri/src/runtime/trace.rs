use std::fs::{self, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::{BallTelemetryDto, CombatStateDto, unix_ms};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

const __TRACE_CAPACITY: usize = 2048;
const __TRACE_LIMIT: u64 = 256 * 1024 * 1024;
static __TRACE_REVISION: AtomicU64 = AtomicU64::new(0);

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
}

#[derive(Serialize)]
struct TraceRecord {
    schema_version: u8,
    sequence: u64,
    at_us: u64,
    wall_ms: u64,
    clock_reversed: bool,
    #[serde(flatten)]
    payload: TracePayload,
}

#[derive(Serialize)]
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
        diagnostics: crate::games::bladeball::auto_parry::InputDiagnostics,
    },
    RuntimeStage {
        stage: &'static str,
        elapsed_us: u64,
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
        ball: Box<BallTelemetryDto>,
        combat: Box<CombatStateDto>,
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
}

impl Default for AutoParryTrace {
    fn default() -> Self {
        Self {
            revision: __TRACE_REVISION.fetch_add(1, Ordering::Relaxed),
            binary_sha256: None,
            settings_sha256: None,
            sender: None,
            worker: None,
            health: Arc::new(TraceHealth::default()),
            file: None,
            origin: Instant::now(),
            sequence: 0,
            last_state: String::new(),
            last_write: None,
            last_settings_revision: None,
        }
    }
}

impl AutoParryTrace {
    pub(crate) fn open_default() -> Result<Self, String> {
        let path = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .ok_or_else(|| "diagnostics directory is unavailable".to_string())?
            .join("Fatomic")
            .join("diagnostics")
            .join(format!("auto-parry-{}.jsonl", uuid::Uuid::new_v4()));
        let mut trace = Self::open(&path)?;
        trace.record_provenance();
        trace.write(
            "diagnostics_started",
            env!("CARGO_PKG_VERSION"),
            Instant::now(),
            true,
        );
        Ok(trace)
    }

    pub(crate) fn idle(&self) -> Self {
        let mut idle = Self::default();
        idle.health = self.health.clone();
        idle.file = self.file.clone();
        idle.sequence = self.sequence;
        idle.binary_sha256 = self.binary_sha256.clone();
        idle.settings_sha256 = self.settings_sha256.clone();
        idle.last_settings_revision = self.last_settings_revision;
        idle
    }

    pub(crate) fn close(&mut self) {
        self.sender.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }

    pub(crate) fn new() -> Self {
        let explicit = std::env::var_os("FATOMIC_TRACE_AUTO_PARRY_FILE");
        if explicit.is_none() && std::env::var_os("FATOMIC_TRACE_AUTO_PARRY").is_none() {
            return Self::default();
        }
        let path = explicit.map(PathBuf::from).or_else(|| {
            std::env::var_os("LOCALAPPDATA").map(|root| {
                PathBuf::from(root)
                    .join("Fatomic")
                    .join("diagnostics")
                    .join(format!(
                        "auto-parry-{}-{}.jsonl",
                        unix_ms(),
                        std::process::id()
                    ))
            })
        });
        let result = path
            .ok_or_else(|| "diagnostics directory is unavailable".to_string())
            .and_then(|path| Self::open(&path));
        match result {
            Ok(mut trace) => {
                trace.record_provenance();
                trace.write("runtime_started", "runtime_started", Instant::now(), true);
                trace
            }
            Err(error) => {
                let trace = Self::default();
                *trace.health.error.lock() = Some(error);
                trace
            }
        }
    }

    fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)
            .map_err(|error| error.to_string())?;
        let (sender, receiver) = mpsc::sync_channel(__TRACE_CAPACITY);
        let health = Arc::new(TraceHealth::default());
        let writer_health = health.clone();
        let worker = thread::Builder::new()
            .name("bladeball-diagnostics".to_string())
            .spawn(move || {
                let mut writer = BufWriter::new(file);
                let mut bytes = 0_u64;
                let mut last_flush = Instant::now();
                for record in receiver {
                    if writer_health.failed.load(Ordering::Acquire) {
                        writer_health.dropped.fetch_add(1, Ordering::Relaxed);
                        continue;
                    }
                    let result = serde_json::to_vec(&record)
                        .map_err(|error| error.to_string())
                        .and_then(|line| {
                            bytes = bytes.saturating_add(line.len() as u64 + 1);
                            if bytes > __TRACE_LIMIT {
                                return Err("diagnostics reached the 256 MiB limit".to_string());
                            }
                            writer.write_all(&line).map_err(|error| error.to_string())?;
                            writer.write_all(b"\n").map_err(|error| error.to_string())?;
                            if last_flush.elapsed() >= Duration::from_millis(100) {
                                writer.flush().map_err(|error| error.to_string())?;
                                last_flush = Instant::now();
                            }
                            Ok(())
                        });
                    if let Err(error) = result {
                        *writer_health.error.lock() = Some(error);
                        writer_health.failed.store(true, Ordering::Release);
                        writer_health.dropped.fetch_add(1, Ordering::Relaxed);
                    } else {
                        writer_health.written.fetch_add(1, Ordering::Relaxed);
                    }
                }
                if let Err(error) = writer.flush() {
                    *writer_health.error.lock() = Some(error.to_string());
                    writer_health.failed.store(true, Ordering::Release);
                }
            })
            .map_err(|error| error.to_string())?;
        let mut trace = Self::default();
        trace.sender = Some(sender);
        trace.worker = Some(worker);
        trace.health = health;
        trace.file = Some(path.to_path_buf());
        Ok(trace)
    }

    pub(crate) fn enabled(&self) -> bool {
        self.sender.is_some()
    }

    pub(crate) fn status(&self) -> AutoParryTraceStatus {
        AutoParryTraceStatus {
            revision: self.revision,
            version: Some(env!("CARGO_PKG_VERSION").to_string()),
            binary_sha256: self.binary_sha256.clone(),
            settings_revision: self.last_settings_revision,
            settings_sha256: self.settings_sha256.clone(),
            enabled: self.enabled(),
            file: self
                .file
                .as_ref()
                .map(|path| path.to_string_lossy().into_owned()),
            submitted: self.sequence,
            written: self.health.written.load(Ordering::Relaxed),
            dropped: self.health.dropped.load(Ordering::Relaxed),
            error: self.health.error.lock().clone(),
        }
    }

    fn submit(&mut self, now: Instant, payload: TracePayload) {
        let Some(sender) = self.sender.as_ref() else {
            return;
        };
        self.sequence = self.sequence.saturating_add(1);
        let elapsed = now.checked_duration_since(self.origin);
        let record = TraceRecord {
            schema_version: 1,
            sequence: self.sequence,
            at_us: elapsed.map_or(0, |value| value.as_micros().min(u64::MAX as u128) as u64),
            wall_ms: unix_ms(),
            clock_reversed: elapsed.is_none(),
            payload,
        };
        if let Err(error) = sender.try_send(record) {
            self.health.dropped.fetch_add(1, Ordering::Relaxed);
            if matches!(error, TrySendError::Disconnected(_)) {
                *self.health.error.lock() = Some("diagnostics writer disconnected".to_string());
                self.health.failed.store(true, Ordering::Release);
            }
        }
        if self.health.failed.load(Ordering::Acquire) {
            self.sender = None;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_combat(
        &mut self,
        started: Instant,
        target_pid: u32,
        settings_revision: u64,
        focused: bool,
        menu_focused: bool,
        input_allowed: bool,
        ball: &BallTelemetryDto,
        combat: &CombatStateDto,
    ) {
        if !self.enabled() {
            return;
        }
        let mut ball = ball.clone();
        let mut combat = combat.clone();
        let from = ball.from.take();
        let from_role = from.as_deref().map(|name| {
            if Some(name) == ball.local_player.as_deref() {
                "local"
            } else {
                "other"
            }
        });
        for name in [ball.local_player.take(), ball.target.take(), from]
            .into_iter()
            .flatten()
        {
            if !name.is_empty() {
                ball.last_input_result = ball
                    .last_input_result
                    .map(|text| text.replace(&name, "[player]"));
                combat.last_input_result = combat
                    .last_input_result
                    .map(|text| text.replace(&name, "[player]"));
            }
        }
        ball.from = from_role.map(str::to_string);
        ball.ball_name = None;
        ball.ball_id = ball.ball_id.map(|id| {
            use std::hash::{Hash, Hasher};
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            self.origin.hash(&mut hash);
            id.hash(&mut hash);
            format!("ball-{:016x}", hash.finish())
        });
        self.submit(
            started,
            TracePayload::Combat {
                update_us: started.elapsed().as_micros().min(u64::MAX as u128) as u64,
                target_pid,
                settings_revision,
                focused,
                menu_focused,
                input_allowed,
                ball: Box::new(ball),
                combat: Box::new(combat),
            },
        );
    }

    pub(crate) fn write(&mut self, state: &str, details: &str, now: Instant, force: bool) {
        let heartbeat_due = self.last_write.is_none_or(|last| {
            now.checked_duration_since(last)
                .is_none_or(|elapsed| elapsed >= Duration::from_secs(1))
        });
        if !self.enabled() || (!force && state == self.last_state && !heartbeat_due) {
            return;
        }
        self.submit(
            now,
            TracePayload::Lifecycle {
                state: state.to_string(),
                details: details.to_string(),
            },
        );
        self.last_state.clear();
        self.last_state.push_str(state);
        self.last_write = Some(now);
    }
}

impl Drop for AutoParryTrace {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
#[path = "__trace_tests.rs"]
mod tests;

#[path = "__trace_context.rs"]
mod context;
