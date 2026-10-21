use super::*;

impl Default for AutoParryTrace {
    fn default() -> Self {

        Self {
            revision: trace_revision.fetch_add(1, Ordering::Relaxed),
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
            clip: None,
        }

    }
}

impl AutoParryTrace {
    pub(crate) fn open_default() -> Result<Self, String> {

        let path = trace_restart_path(
            std::env::var_os("FATOMIC_TRACE_AUTO_PARRY_FILE").as_deref().map(Path::new),
            std::env::var_os("LOCALAPPDATA").as_deref().map(Path::new),
        )?;
        let mut trace = Self::open(&path)?;
        trace.record_provenance();
        trace.write("diagnostics_started", env!("CARGO_PKG_VERSION"), Instant::now(), true);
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

        if let Some(mut clip) = self.clip.take() {
            clip.close();
        }
        self.sender.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }

    }

    pub(crate) fn new() -> Self {

        let explicit = std::env::var_os("FATOMIC_TRACE_AUTO_PARRY_FILE");
        let rolling = std::env::var("FATOMIC_TRACE_AUTO_PARRY")
            .is_ok_and(|value| value == "1" || value.eq_ignore_ascii_case("true"));
        Self::startup(explicit.as_deref().map(Path::new), rolling)

    }

    fn startup(explicit: Option<&Path>, rolling: bool) -> Self {

        // ordinary gameplay must not start a per-tick disk recorder.
        if explicit.is_none() && !rolling {
            return Self::default();
        }

        let result = if let Some(path) = explicit {
            Self::open_explicit(path)
        } else {
            default_trace_directory().and_then(|directory| Self::open_rolling(&directory))
        };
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

    pub(super) fn open(path: &Path) -> Result<Self, String> {

        Self::open_with_mode(path, TraceMode::OneShot)

    }

    pub(super) fn open_explicit(path: &Path) -> Result<Self, String> {

        match Self::open(path) {

            Ok(trace) => Ok(trace),
            Err(_) if path.is_file() => {

                let restarted = trace_restart_path(Some(path), None)?;
                Self::open(&restarted)

            }
            Err(error) => Err(error),

        }

    }

    fn open_rolling(directory: &Path) -> Result<Self, String> {

        Self::open_with_mode(
            &rolling_trace_path(directory, 0),
            TraceMode::Rolling {
                directory: directory.to_path_buf(),
                segment_limit: trace_rolling_segment_limit,
                slots: trace_rolling_slots,
            },
        )

    }

    pub(super) fn open_with_mode(path: &Path, mode: TraceMode) -> Result<Self, String> {

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let file = match &mode {

            TraceMode::OneShot | TraceMode::Clip { .. } => OpenOptions::new().create_new(true).write(true).open(path),
            TraceMode::Rolling { .. } => OpenOptions::new().create(true).write(true).truncate(true).open(path),

        }
        .map_err(|error| error.to_string())?;
        let (sender, receiver) = mpsc::sync_channel::<TraceRecord>(trace_capacity);
        let health = Arc::new(TraceHealth::default());
        *health.current_file.lock() = Some(path.to_path_buf());
        let writer_health = health.clone();
        let origin = Instant::now();
        let worker = thread::Builder::new()
            .name("bladeball-diagnostics".to_string())
            .spawn(move || {

                let mut writer = BufWriter::new(file);
                let mut bytes = 0_u64;
                let mut last_flush = Instant::now();
                let mut dirty = false;
                let mut rolling_slot = 0;
                let mut metadata: [Option<Vec<u8>>; 2] = [None, None];
                let mut summary = matches!(mode, TraceMode::Clip { .. }).then(clip::ClipSummary::default);
                loop {

                    let mut record = match receiver.recv_timeout(Duration::from_millis(100)) {

                        Ok(record) => record,
                        Err(RecvTimeoutError::Timeout) => {

                            if dirty {

                                if let Err(error) = writer.flush() {

                                    *writer_health.error.lock() = Some(error.to_string());
                                    writer_health.failed.store(true, Ordering::Release);

                                }
                                dirty = false;
                                last_flush = Instant::now();

                            }
                            continue;

                        }
                        Err(RecvTimeoutError::Disconnected) => break,

                    };
                    if writer_health.failed.load(Ordering::Acquire) {

                        writer_health.dropped.fetch_add(1, Ordering::Relaxed);
                        continue;

                    }
                    record.redact(origin);
                    if let Some(summary) = &mut summary {
                        summary.observe(&record);
                    }
                    let result = serde_json::to_vec(&record)
                        .map_err(|error| error.to_string())
                        .and_then(|line| {

                            let line_bytes = line.len() as u64 + 1;
                            match &mode {

                                TraceMode::OneShot if bytes.saturating_add(line_bytes) > trace_limit => {
                                    return Err("diagnostics reached the 256 MiB limit".to_string());
                                }
                                TraceMode::Rolling { directory, segment_limit, slots }
                                    if bytes.saturating_add(line_bytes) > *segment_limit =>
                                {

                                    writer.flush().map_err(|error| error.to_string())?;
                                    rolling_slot = (rolling_slot + 1) % *slots;
                                    let next_path = rolling_trace_path(directory, rolling_slot);
                                    let next_file = OpenOptions::new()
                                        .create(true)
                                        .write(true)
                                        .truncate(true)
                                        .open(&next_path)
                                        .map_err(|error| error.to_string())?;
                                    writer = BufWriter::new(next_file);
                                    bytes = 0;
                                    for header in metadata.iter().flatten() {

                                        writer.write_all(header).map_err(|error| error.to_string())?;
                                        writer.write_all(b"\n").map_err(|error| error.to_string())?;
                                        bytes += header.len() as u64 + 1;

                                    }
                                    *writer_health.current_file.lock() = Some(next_path);

                                }
                                TraceMode::Clip { directory, segment_limit }
                                    if bytes.saturating_add(line_bytes) > *segment_limit =>
                                {

                                    writer.flush().map_err(|error| error.to_string())?;
                                    rolling_slot += 1;
                                    let next_path = directory.join(format!("diagnostics-{rolling_slot:04}.jsonl"));
                                    let next_file = OpenOptions::new().create_new(true).write(true).open(&next_path)
                                        .map_err(|error| error.to_string())?;
                                    writer = BufWriter::new(next_file);
                                    bytes = 0;
                                    *writer_health.current_file.lock() = Some(next_path);

                                }
                                _ => {}

                            }
                            if matches!(&mode, TraceMode::Rolling { segment_limit, .. } if bytes.saturating_add(line_bytes) > *segment_limit) {
                                return Err("diagnostic record exceeds rolling segment limit".to_string());
                            }
                            writer.write_all(&line).map_err(|error| error.to_string())?;
                            writer.write_all(b"\n").map_err(|error| error.to_string())?;
                            bytes = bytes.saturating_add(line_bytes);
                            match record.payload {

                                TracePayload::Provenance { .. } => metadata[0] = Some(line),
                                TracePayload::Configuration { .. } => metadata[1] = Some(line),
                                _ => {}

                            }
                            dirty = true;
                            if last_flush.elapsed() >= Duration::from_millis(100) {

                                writer.flush().map_err(|error| error.to_string())?;
                                dirty = false;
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
                if let (Some(summary), TraceMode::Clip { directory, .. }) = (summary, &mode)
                    && let Err(error) = summary.finish(directory, &writer_health)
                {

                    *writer_health.error.lock() = Some(error);
                    writer_health.failed.store(true, Ordering::Release);

                }

            })
            .map_err(|error| error.to_string())?;
        let mut trace = Self::default();
        trace.sender = Some(sender);
        trace.worker = Some(worker);
        trace.health = health;
        trace.file = Some(path.to_path_buf());
        trace.origin = origin;
        Ok(trace)

    }
}

pub(super) fn trace_restart_path(explicit: Option<&Path>, local_app_data: Option<&Path>) -> Result<PathBuf, String> {

    if let Some(path) = explicit {
        return Ok(path.with_extension(format!("{}.jsonl", uuid::Uuid::new_v4())));
    }
    Ok(local_app_data
        .ok_or_else(|| "diagnostics directory is unavailable".to_string())?
        .join("Fatomic")
        .join("diagnostics")
        .join(format!("auto-parry-{}.jsonl", uuid::Uuid::new_v4())))

}

pub(super) fn default_trace_directory() -> Result<PathBuf, String> {

    Ok(std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| "diagnostics directory is unavailable".to_string())?
        .join("Fatomic")
        .join("diagnostics"))

}

pub(super) fn rolling_trace_path(directory: &Path, slot: usize) -> PathBuf {

    directory.join(format!("auto-parry-live-{slot}.jsonl"))

}

impl Drop for AutoParryTrace {
    fn drop(&mut self) {

        self.close();

    }
}

#[cfg(test)]
#[path = "../../../tests/unit/runtime/trace/writer_tests.rs"]
mod tests;
