use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Read, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use parking_lot::Mutex;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::games::game_observer::{GameObserverProvenance, GameObserverStart};

use super::capture::CaptureCounters;

const __SCHEMA_VERSION: u16 = 1;

pub(super) struct CaptureWriter {
    stop: Sender<bool>,
    thread: Option<JoinHandle<WriterResult>>,
    result: Arc<Mutex<Option<WriterResult>>>,
    ready: Arc<AtomicBool>,
}

impl CaptureWriter {
    pub(super) fn start(
        start: &GameObserverStart,
        records: Receiver<Vec<u8>>,
        counters: Arc<CaptureCounters>,
        accepting: Arc<AtomicBool>,
    ) -> Result<(Self, String), String> {
        Self::start_with(start, records, counters, accepting, |_| {})
    }

    #[cfg(test)]
    pub(super) fn start_paused(
        start: &GameObserverStart,
        records: Receiver<Vec<u8>>,
        counters: Arc<CaptureCounters>,
        accepting: Arc<AtomicBool>,
        before_start: bool,
    ) -> Result<(Self, String, Sender<()>), String> {
        let (resume, pause) = channel();
        let (writer, relative) =
            Self::start_with(start, records, counters, accepting, move |ready| {
                if ready != before_start {
                    let _ = pause.recv();
                }
            })?;
        Ok((writer, relative, resume))
    }

    fn start_with(
        start: &GameObserverStart,
        records: Receiver<Vec<u8>>,
        counters: Arc<CaptureCounters>,
        accepting: Arc<AtomicBool>,
        mut at_stage: impl FnMut(bool) + Send + 'static,
    ) -> Result<(Self, String), String> {
        let start = start.clone();
        let relative = format!("work/bladeball_observer/{}", start.request.run_id);
        let artifact = start.workspace_root.join(&relative);
        let (stop, stop_rx) = channel();
        let result = Arc::new(Mutex::new(None));
        let worker_result = result.clone();
        let ready = Arc::new(AtomicBool::new(false));
        let worker_ready = ready.clone();
        let thread = thread::Builder::new()
            .name("a7omic-blade-observer-writer".to_string())
            .spawn(move || {
                at_stage(false);
                let result = match open_artifact(&start, &artifact) {
                    Ok(data) => {
                        worker_ready.store(true, Ordering::Release);
                        at_stage(true);
                        run_writer(
                            &artifact,
                            data,
                            records,
                            stop_rx,
                            counters.clone(),
                            accepting.clone(),
                        )
                    }
                    Err(error) => {
                        counters.writer_error(&error);
                        WriterResult {
                            complete: false,
                            publication_sha256: None,
                            error: Some(error),
                        }
                    }
                };
                accepting.store(false, Ordering::SeqCst);
                worker_ready.store(false, Ordering::Release);
                *worker_result.lock() = Some(result.clone());
                result
            })
            .map_err(|_| "observer writer could not start".to_string())?;
        Ok((
            Self {
                stop,
                thread: Some(thread),
                result,
                ready,
            },
            relative,
        ))
    }

    pub(super) fn request_stop(&self, explicit: bool) {
        let _ = self.stop.send(explicit);
    }

    pub(super) fn ready(&self) -> bool {
        self.ready.load(Ordering::Acquire)
    }

    pub(super) fn result(&self) -> Option<WriterResult> {
        self.result.lock().clone().or_else(|| {
            self.thread
                .as_ref()
                .is_some_and(JoinHandle::is_finished)
                .then(|| WriterResult {
                    complete: false,
                    publication_sha256: None,
                    error: Some("capture_writer_panicked".to_string()),
                })
        })
    }
}

impl Drop for CaptureWriter {
    fn drop(&mut self) {
        self.request_stop(false);
        if let Some(thread) = self.thread.take().filter(JoinHandle::is_finished) {
            let _ = thread.join();
        }
    }
}

#[derive(Clone)]
pub(super) struct WriterResult {
    pub(super) complete: bool,
    pub(super) publication_sha256: Option<String>,
    pub(super) error: Option<String>,
}

fn open_artifact(start: &GameObserverStart, artifact: &Path) -> Result<File, String> {
    let sha256 = file_sha256(&start.target_path)?;
    if !sha256.eq_ignore_ascii_case(&start.provenance.target_sha256) {
        return Err("game observer target SHA-256 changed during provenance capture".to_string());
    }
    validate_workspace(&start.workspace_root)?;
    let parent = artifact
        .parent()
        .ok_or_else(|| "observer artifact parent is unavailable".to_string())?;
    fs::create_dir_all(parent).map_err(|_| "observer artifact parent could not be created")?;
    fs::create_dir(artifact).map_err(|error| match error.kind() {
        std::io::ErrorKind::AlreadyExists => "observer run already exists",
        _ => "observer artifact could not be created",
    })?;
    if let Err(error) = write_json_create_new(
        &artifact.join("manifest.start.json"),
        &StartManifest {
            schema_version: __SCHEMA_VERSION,
            run_id: &start.request.run_id,
            started_at_unix_ms: crate::shared::time::unix_ms(),
            provenance: &start.provenance,
        },
    ) {
        let _ = fs::remove_dir_all(artifact);
        return Err(error);
    }
    match OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(artifact.join("publications.v1.jsonl"))
    {
        Ok(data) => Ok(data),
        Err(_) => {
            let _ = fs::remove_dir_all(artifact);
            Err("observer publication file could not be created".to_string())
        }
    }
}

fn file_sha256(path: &Path) -> Result<String, String> {
    let mut file = File::open(path)
        .map_err(|_| "game observer target executable could not be opened".to_string())?;
    let mut hash = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|_| "game observer target executable could not be read".to_string())?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn run_writer(
    artifact: &Path,
    data: File,
    records: Receiver<Vec<u8>>,
    stop: Receiver<bool>,
    counters: Arc<CaptureCounters>,
    accepting: Arc<AtomicBool>,
) -> WriterResult {
    let mut output = BufWriter::new(data);
    let mut hash = Sha256::new();
    let mut explicit_stop = false;
    let mut closing = false;
    let mut error = None;
    loop {
        if let Ok(explicit) = stop.try_recv() {
            if !closing {
                explicit_stop = explicit;
                closing = true;
            }
        }
        if closing && !counters.publishing() {
            break;
        }
        match records.recv_timeout(Duration::from_millis(10)) {
            Ok(bytes) => {
                if write_record(&mut output, &mut hash, &bytes).is_err() {
                    counters.writer_error("publication_write_failed");
                    accepting.store(false, Ordering::Release);
                    error = Some("publication_write_failed".to_string());
                    break;
                }
                counters.wrote();
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    if error.is_none() {
        while let Ok(bytes) = records.try_recv() {
            if write_record(&mut output, &mut hash, &bytes).is_err() {
                counters.writer_error("publication_write_failed");
                error = Some("publication_write_failed".to_string());
                break;
            }
            counters.wrote();
        }
    }
    if error.is_none() && (output.flush().is_err() || output.get_ref().sync_all().is_err()) {
        counters.writer_error("publication_sync_failed");
        error = Some("publication_sync_failed".to_string());
    }
    let publication_sha256 = (error.is_none()).then(|| format!("{:x}", hash.finalize()));
    let status = counters.status(false, None, None);
    let complete = explicit_stop
        && error.is_none()
        && status.attempted == status.enqueued
        && status.enqueued == status.written
        && status.dropped == 0
        && status.oversize == 0
        && status.writer_errors == 0;
    let end = EndManifest {
        schema_version: __SCHEMA_VERSION,
        ended_at_unix_ms: crate::shared::time::unix_ms(),
        explicit_stop,
        complete,
        attempted: status.attempted,
        enqueued: status.enqueued,
        written: status.written,
        dropped: status.dropped,
        oversize: status.oversize,
        writer_errors: status.writer_errors,
        publication_sha256: publication_sha256.as_deref(),
        error: error.as_deref().or(status.last_error.as_deref()),
    };
    if write_json_create_new(&artifact.join("manifest.end.json"), &end).is_err() {
        counters.writer_error("end_manifest_write_failed");
        return WriterResult {
            complete: false,
            publication_sha256,
            error: Some("end_manifest_write_failed".to_string()),
        };
    }
    WriterResult {
        complete,
        publication_sha256,
        error,
    }
}

fn write_record(
    output: &mut BufWriter<File>,
    hash: &mut Sha256,
    bytes: &[u8],
) -> std::io::Result<()> {
    output.write_all(bytes)?;
    output.write_all(b"\n")?;
    hash.update(bytes);
    hash.update(b"\n");
    Ok(())
}

fn write_json_create_new(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|_| "observer manifest could not be created".to_string())?;
    serde_json::to_writer_pretty(&mut file, value)
        .map_err(|_| "observer manifest could not be serialized".to_string())?;
    file.write_all(b"\n")
        .map_err(|_| "observer manifest could not be written".to_string())?;
    file.flush()
        .and_then(|_| file.sync_all())
        .map_err(|_| "observer manifest could not be synced".to_string())
}

fn validate_workspace(root: &Path) -> Result<(), String> {
    root.join("src-tauri")
        .join("Cargo.toml")
        .is_file()
        .then_some(())
        .ok_or_else(|| "observer workspace root is invalid".to_string())
}

#[derive(Serialize)]
struct StartManifest<'a> {
    schema_version: u16,
    run_id: &'a str,
    started_at_unix_ms: u64,
    provenance: &'a GameObserverProvenance,
}

#[derive(Serialize)]
struct EndManifest<'a> {
    schema_version: u16,
    ended_at_unix_ms: u64,
    explicit_stop: bool,
    complete: bool,
    attempted: u64,
    enqueued: u64,
    written: u64,
    dropped: u64,
    oversize: u64,
    writer_errors: u64,
    publication_sha256: Option<&'a str>,
    error: Option<&'a str>,
}
