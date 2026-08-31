use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};

#[cfg(test)]
use std::sync::mpsc::Sender;

use parking_lot::Mutex;

use crate::games::game_observer::{
    GameObserverErrorCode, GameObserverPhase, GameObserverStart, GameObserverStatusDto,
    GameObserverStopReason,
};

use super::AutoParryDecisionReceipt;
use super::capture_schema::CaptureRecord;
use super::capture_writer::{CaptureWriter, WriterResult};
use super::reader_types::BallGeneration;

const __CAPACITY: usize = 512;
const __MAX_RECORD_BYTES: usize = 64 * 1024;

#[derive(Default)]
pub(super) struct CaptureRuntime {
    session: Option<CaptureSession>,
    last_status: GameObserverStatusDto,
}

impl CaptureRuntime {
    pub(super) fn start(
        &mut self,
        start: GameObserverStart,
    ) -> Result<GameObserverStatusDto, String> {
        if self.session.is_some() {
            return Err("game observer is already active".to_string());
        }
        validate_run_id(&start.request.run_id)?;
        let counters = Arc::new(CaptureCounters::default());
        let accepting = Arc::new(AtomicBool::new(true));
        let (sender, receiver) = sync_channel(__CAPACITY);
        let (writer, artifact_path) =
            CaptureWriter::start(&start, receiver, counters.clone(), accepting.clone())?;
        self.session = Some(CaptureSession {
            run_id: start.request.run_id,
            artifact_path,
            publisher: CapturePublisher {
                sender,
                counters,
                accepting,
            },
            writer,
        });
        Ok(self.status())
    }

    #[cfg(test)]
    pub(super) fn start_paused(
        &mut self,
        start: GameObserverStart,
        capacity: usize,
    ) -> Result<Sender<()>, String> {
        if self.session.is_some() {
            return Err("game observer is already active".to_string());
        }
        validate_run_id(&start.request.run_id)?;
        let counters = Arc::new(CaptureCounters::default());
        let accepting = Arc::new(AtomicBool::new(true));
        let (sender, receiver) = sync_channel(capacity);
        let (writer, artifact_path, resume) =
            CaptureWriter::start_paused(&start, receiver, counters.clone(), accepting.clone())?;
        self.session = Some(CaptureSession {
            run_id: start.request.run_id,
            artifact_path,
            publisher: CapturePublisher {
                sender,
                counters,
                accepting,
            },
            writer,
        });
        Ok(resume)
    }

    pub(super) fn publisher(&self) -> Option<CapturePublisher> {
        self.session
            .as_ref()
            .map(|session| session.publisher.clone())
    }

    pub(super) fn is_active(&self) -> bool {
        self.session.is_some()
    }

    pub(super) fn stop(&mut self, explicit: bool) -> Result<GameObserverStatusDto, String> {
        let Some(session) = self.session.take() else {
            return Err("game observer is not active".to_string());
        };
        let CaptureSession {
            run_id,
            artifact_path,
            publisher,
            writer,
        } = session;
        publisher.accepting.store(false, Ordering::Release);
        let result = writer.stop(explicit);
        let mut status = publisher.counters.status(
            GameObserverPhase::Failed,
            Some(run_id),
            Some(artifact_path),
            explicit.then_some(GameObserverStopReason::Explicit),
        );
        apply_writer_result(&mut status, result);
        self.last_status = status.clone();
        Ok(status)
    }

    pub(super) fn status(&self) -> GameObserverStatusDto {
        self.session
            .as_ref()
            .map(CaptureSession::status)
            .unwrap_or_else(|| self.last_status.clone())
    }
}

impl Drop for CaptureRuntime {
    fn drop(&mut self) {
        if self.session.is_some() {
            let _ = self.stop(false);
        }
    }
}

struct CaptureSession {
    run_id: String,
    artifact_path: String,
    publisher: CapturePublisher,
    writer: CaptureWriter,
}

impl CaptureSession {
    fn status(&self) -> GameObserverStatusDto {
        let phase = if self.publisher.accepting.load(Ordering::Acquire) {
            GameObserverPhase::Active
        } else {
            GameObserverPhase::Failed
        };
        self.publisher.counters.status(
            phase,
            Some(self.run_id.clone()),
            Some(self.artifact_path.clone()),
            None,
        )
    }
}

#[derive(Clone, Debug)]
pub(super) struct CapturePublisher {
    sender: SyncSender<Vec<u8>>,
    counters: Arc<CaptureCounters>,
    accepting: Arc<AtomicBool>,
}

impl CapturePublisher {
    pub(super) fn publish(
        &self,
        generation: Option<&BallGeneration>,
        receipt: &AutoParryDecisionReceipt,
    ) {
        if !self.accepting.load(Ordering::Acquire) {
            return;
        }
        let sequence = self.counters.attempted.fetch_add(1, Ordering::Relaxed) + 1;
        let record = CaptureRecord::new(sequence, generation, receipt);
        let bytes = match serde_json::to_vec(&record) {
            Ok(bytes) => bytes,
            Err(_) => {
                self.counters
                    .writer_error(GameObserverErrorCode::RecordSerializationFailed);
                self.accepting.store(false, Ordering::Release);
                return;
            }
        };
        if bytes.len() > __MAX_RECORD_BYTES {
            self.counters.oversize.fetch_add(1, Ordering::Relaxed);
            self.counters
                .set_error(GameObserverErrorCode::RecordOversize);
            return;
        }
        match self.sender.try_send(bytes) {
            Ok(()) => {
                self.counters.enqueued.fetch_add(1, Ordering::Relaxed);
            }
            Err(TrySendError::Full(_)) => {
                self.counters.dropped.fetch_add(1, Ordering::Relaxed);
                self.counters
                    .set_error(GameObserverErrorCode::CaptureQueueFull);
                self.accepting.store(false, Ordering::Release);
            }
            Err(TrySendError::Disconnected(_)) => {
                self.counters
                    .writer_error(GameObserverErrorCode::CaptureWriterUnavailable);
                self.accepting.store(false, Ordering::Release);
            }
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct CaptureCounters {
    attempted: AtomicU64,
    enqueued: AtomicU64,
    written: AtomicU64,
    dropped: AtomicU64,
    oversize: AtomicU64,
    writer_errors: AtomicU64,
    last_error: Mutex<Option<GameObserverErrorCode>>,
}

impl CaptureCounters {
    pub(super) fn wrote(&self) {
        self.written.fetch_add(1, Ordering::Relaxed);
    }

    pub(super) fn writer_error(&self, error: GameObserverErrorCode) {
        self.writer_errors.fetch_add(1, Ordering::Relaxed);
        self.set_error(error);
    }

    fn set_error(&self, error: GameObserverErrorCode) {
        *self.last_error.lock() = Some(error);
    }

    pub(super) fn status(
        &self,
        phase: GameObserverPhase,
        run_id: Option<String>,
        artifact_path: Option<String>,
        stop_reason: Option<GameObserverStopReason>,
    ) -> GameObserverStatusDto {
        GameObserverStatusDto {
            phase,
            run_id,
            artifact_path,
            attempted: self.attempted.load(Ordering::Relaxed),
            enqueued: self.enqueued.load(Ordering::Relaxed),
            written: self.written.load(Ordering::Relaxed),
            dropped: self.dropped.load(Ordering::Relaxed),
            oversize: self.oversize.load(Ordering::Relaxed),
            writer_errors: self.writer_errors.load(Ordering::Relaxed),
            stop_reason,
            last_error: self.last_error.lock().clone(),
            ..Default::default()
        }
    }
}

fn apply_writer_result(status: &mut GameObserverStatusDto, result: WriterResult) {
    status.phase = if result.complete {
        GameObserverPhase::Finished
    } else {
        GameObserverPhase::Failed
    };
    status.publication_sha256 = result.publication_sha256;
    if result.error.is_some() {
        status.last_error = result.error;
    }
}

fn validate_run_id(run_id: &str) -> Result<(), String> {
    let valid = !run_id.is_empty()
        && run_id.len() <= 64
        && run_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'));
    valid
        .then_some(())
        .ok_or_else(|| "observer run id is invalid".to_string())
}
