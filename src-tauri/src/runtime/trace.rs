use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::time::{Duration, Instant};

use super::unix_ms;

#[derive(Default)]
pub(crate) struct AutoParryTrace {
    file: Option<File>,
    last_state: String,
    last_write: Option<Instant>,
}

impl AutoParryTrace {
    pub(crate) fn new() -> Self {
        if std::env::var_os("FATOMIC_TRACE_AUTO_PARRY").is_none() {
            return Self::default();
        }
        let Some(root) = std::env::var_os("LOCALAPPDATA") else {
            return Self::default();
        };
        let directory = std::path::PathBuf::from(root)
            .join("Fatomic")
            .join("diagnostics");
        if fs::create_dir_all(&directory).is_err() {
            return Self::default();
        }
        let file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(directory.join("auto_parry_runtime.log"))
            .ok();
        let mut trace = Self {
            file,
            last_state: String::new(),
            last_write: None,
        };
        trace.write("runtime_started", "runtime_started", Instant::now(), true);
        trace
    }

    pub(crate) fn enabled(&self) -> bool {
        self.file.is_some()
    }

    pub(crate) fn write(&mut self, state: &str, details: &str, now: Instant, force: bool) {
        let heartbeat_due = self
            .last_write
            .is_none_or(|last| now.duration_since(last) >= Duration::from_secs(1));
        if !force && state == self.last_state && !heartbeat_due {
            return;
        }
        let Some(file) = self.file.as_mut() else {
            return;
        };
        let _ = writeln!(file, "{} {details}", unix_ms());
        let _ = file.flush();
        self.last_state.clear();
        self.last_state.push_str(state);
        self.last_write = Some(now);
    }
}
