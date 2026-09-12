use std::collections::VecDeque;
use std::sync::Arc;

use parking_lot::Mutex;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::shared::time::unix_ms;

const __output_capacity: usize = 512;
const __output_message_limit: usize = 2_048;
const __output_source_limit: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum OutputLevel {
    Debug,
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OutputEntryDto {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub level: OutputLevel,
    pub source: String,
    pub message: String,
    pub repeat_count: u32,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OutputSnapshotDto {
    pub entries: Vec<OutputEntryDto>,
    pub dropped: u64,
    pub updated_at_ms: u64,
}

#[derive(Debug)]
struct OutputState {
    entries: VecDeque<OutputEntryDto>,
    capacity: usize,
    sequence: u64,
    dropped: u64,
    updated_at_ms: u64,
}

impl OutputState {
    fn new(capacity: usize) -> Self {
        Self {
            entries: VecDeque::with_capacity(capacity),
            capacity,
            sequence: 0,
            dropped: 0,
            updated_at_ms: 0,
        }
    }

    fn record(
        &mut self,
        level: OutputLevel,
        source: String,
        message: String,
        timestamp_ms: u64,
    ) -> OutputEntryDto {
        self.updated_at_ms = timestamp_ms;
        if let Some(last) = self.entries.back_mut()
            && last.level == level
            && last.source == source
            && last.message == message
        {
            last.timestamp_ms = timestamp_ms;
            last.repeat_count = last.repeat_count.saturating_add(1);
            return last.clone();
        }
        self.sequence = self.sequence.wrapping_add(1).max(1);
        if self.capacity > 0 && self.entries.len() == self.capacity {
            self.entries.pop_front();
            self.dropped = self.dropped.saturating_add(1);
        }
        let entry = OutputEntryDto {
            sequence: self.sequence,
            timestamp_ms,
            level,
            source,
            message,
            repeat_count: 1,
        };
        if self.capacity > 0 {
            self.entries.push_back(entry.clone());
        }

        entry
    }

    fn snapshot(&self) -> OutputSnapshotDto {
        OutputSnapshotDto {
            entries: self.entries.iter().cloned().collect(),
            dropped: self.dropped,
            updated_at_ms: self.updated_at_ms,
        }
    }

    fn clear(&mut self, timestamp_ms: u64) -> OutputSnapshotDto {
        self.entries.clear();
        self.dropped = 0;
        self.updated_at_ms = timestamp_ms;

        self.snapshot()
    }
}

#[derive(Clone, Debug)]
pub(crate) struct OutputLog {
    state: Arc<Mutex<OutputState>>,
}

impl Default for OutputLog {
    fn default() -> Self {
        Self::new(__output_capacity)
    }
}

impl OutputLog {
    fn new(capacity: usize) -> Self {
        Self {
            state: Arc::new(Mutex::new(OutputState::new(capacity))),
        }
    }

    pub(crate) fn record(
        &self,
        level: OutputLevel,
        source: impl AsRef<str>,
        message: impl AsRef<str>,
    ) -> OutputEntryDto {
        let source = clean_text(source.as_ref(), __output_source_limit, "app");
        let message = clean_text(
            message.as_ref(),
            __output_message_limit,
            "empty log message",
        );

        self.state.lock().record(level, source, message, unix_ms())
    }

    pub(crate) fn snapshot(&self) -> OutputSnapshotDto {
        self.state.lock().snapshot()
    }

    pub(crate) fn clear(&self) -> OutputSnapshotDto {
        self.state.lock().clear(unix_ms())
    }

    pub(crate) fn text(&self) -> String {
        let snapshot = self.snapshot();
        let mut text = String::new();
        for entry in snapshot.entries {
            let repeats = if entry.repeat_count > 1 {
                format!(" x{}", entry.repeat_count)
            } else {
                String::new()
            };
            text.push_str(&format!(
                "{} [{:?}] [{}] {}{}\n",
                entry.timestamp_ms, entry.level, entry.source, entry.message, repeats
            ));
        }
        if snapshot.dropped > 0 {
            text.push_str(&format!(
                "{} earlier entries were dropped\n",
                snapshot.dropped
            ));
        }

        text
    }
}

pub(crate) fn record_output(
    app: &AppHandle,
    level: OutputLevel,
    source: impl AsRef<str>,
    message: impl AsRef<str>,
) {
    let Some(output) = app.try_state::<OutputLog>() else {
        return;
    };
    let entry = output.record(level, source, message);
    let _ = app.emit("app://output-log", entry);
}

fn clean_text(value: &str, limit: usize, fallback: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        return fallback.to_string();
    }

    value.chars().take(limit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_entries_coalesce_without_hiding_the_repeat_count() {
        let output = OutputLog::new(4);
        let first = output.record(OutputLevel::Warning, "runtime", "retrying");
        let repeated = output.record(OutputLevel::Warning, "runtime", "retrying");
        let snapshot = output.snapshot();

        assert_eq!(first.sequence, repeated.sequence);
        assert_eq!(snapshot.entries.len(), 1);
        assert_eq!(snapshot.entries[0].repeat_count, 2);
    }

    #[test]
    fn capacity_and_clear_are_bounded() {
        let output = OutputLog::new(2);
        output.record(OutputLevel::Info, "app", "one");
        output.record(OutputLevel::Info, "app", "two");
        output.record(OutputLevel::Error, "runtime", "three");
        let snapshot = output.snapshot();

        assert_eq!(snapshot.entries.len(), 2);
        assert_eq!(snapshot.entries[0].message, "two");
        assert_eq!(snapshot.dropped, 1);
        assert!(output.clear().entries.is_empty());
        assert_eq!(output.snapshot().dropped, 0);
    }

    #[test]
    fn text_export_includes_level_source_and_repeats() {
        let output = OutputLog::new(2);
        output.record(OutputLevel::Debug, "runtime", "attached");
        output.record(OutputLevel::Debug, "runtime", "attached");
        let text = output.text();

        assert!(text.contains("[Debug] [runtime] attached x2"));
    }
}
