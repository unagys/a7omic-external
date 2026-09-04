use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};

#[cfg(test)]
use std::sync::mpsc::Sender;

use parking_lot::Mutex;

use crate::games::game_observer::{GameObserverStart, GameObserverStatusDto};

use super::AutoParryDecisionReceipt;
use super::capture_schema::CaptureRecord;
use super::capture_writer::{CaptureWriter, WriterResult};
use super::reader::BallGeneration;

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
        self.poll();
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
            stopping: false,
        });
        Ok(self.status())
    }

    #[cfg(test)]
    pub(super) fn start_paused(
        &mut self,
        start: GameObserverStart,
        capacity: usize,
        before_start: bool,
    ) -> Result<Sender<()>, String> {
        self.poll();
        if self.session.is_some() {
            return Err("game observer is already active".to_string());
        }
        validate_run_id(&start.request.run_id)?;
        let counters = Arc::new(CaptureCounters::default());
        let accepting = Arc::new(AtomicBool::new(true));
        let (sender, receiver) = sync_channel(capacity);
        let (writer, artifact_path, resume) = CaptureWriter::start_paused(
            &start,
            receiver,
            counters.clone(),
            accepting.clone(),
            before_start,
        )?;
        self.session = Some(CaptureSession {
            run_id: start.request.run_id,
            artifact_path,
            publisher: CapturePublisher {
                sender,
                counters,
                accepting,
            },
            writer,
            stopping: false,
        });
        Ok(resume)
    }

    pub(super) fn publisher(&self) -> Option<CapturePublisher> {
        self.session
            .as_ref()
            .filter(|session| !session.stopping && session.writer.ready())
            .map(|session| session.publisher.clone())
    }

    pub(super) fn is_active(&self) -> bool {
        self.session.is_some()
    }

    pub(super) fn stop(&mut self, explicit: bool) -> Result<GameObserverStatusDto, String> {
        let Some(session) = self.session.as_mut() else {
            return Err("game observer is not active".to_string());
        };
        if !session.stopping {
            session.publisher.accepting.store(false, Ordering::SeqCst);
            session.stopping = true;
            session.writer.request_stop(explicit);
        }
        self.poll();
        Ok(self.status())
    }

    pub(super) fn poll(&mut self) {
        if self
            .session
            .as_ref()
            .is_some_and(|session| session.stopping && session.writer.result().is_some())
        {
            self.last_status = self
                .session
                .take()
                .expect("completed observer session")
                .status();
        }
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
    stopping: bool,
}

impl CaptureSession {
    fn status(&self) -> GameObserverStatusDto {
        let mut status = self.publisher.counters.status(
            !self.stopping,
            Some(self.run_id.clone()),
            Some(self.artifact_path.clone()),
        );
        let ready = self.writer.ready();
        status.starting = !self.stopping && !ready;
        status.accepting =
            !self.stopping && ready && self.publisher.accepting.load(Ordering::Acquire);
        status.stopping = self.stopping;
        if let Some(result) = self.writer.result() {
            apply_writer_result(&mut status, result);
            status.active = !self.stopping;
        }
        status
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
        if !self.accepting.load(Ordering::SeqCst) {
            return;
        }
        self.counters.publishing.fetch_add(1, Ordering::SeqCst);
        let _publishing = PublicationGuard(&self.counters);
        if !self.accepting.load(Ordering::SeqCst) {
            return;
        }
        let sequence = self.counters.attempted.fetch_add(1, Ordering::Relaxed) + 1;
        let record = CaptureRecord::new(sequence, generation, receipt);
        let bytes = match serde_json::to_vec(&record) {
            Ok(bytes) => bytes,
            Err(_) => {
                self.counters.writer_error("record_serialization_failed");
                self.accepting.store(false, Ordering::Release);
                return;
            }
        };
        if bytes.len() > __MAX_RECORD_BYTES {
            self.counters.oversize.fetch_add(1, Ordering::Relaxed);
            self.counters.set_error("record_oversize");
            self.accepting.store(false, Ordering::Release);
            return;
        }
        match self.sender.try_send(bytes) {
            Ok(()) => {
                self.counters.enqueued.fetch_add(1, Ordering::Relaxed);
            }
            Err(TrySendError::Full(_)) => {
                self.counters.dropped.fetch_add(1, Ordering::Relaxed);
                self.counters.set_error("capture_queue_full");
                self.accepting.store(false, Ordering::Release);
            }
            Err(TrySendError::Disconnected(_)) => {
                self.counters.writer_error("capture_writer_unavailable");
                self.accepting.store(false, Ordering::Release);
            }
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct CaptureCounters {
    publishing: AtomicU64,
    attempted: AtomicU64,
    enqueued: AtomicU64,
    written: AtomicU64,
    dropped: AtomicU64,
    oversize: AtomicU64,
    writer_errors: AtomicU64,
    last_error: Mutex<Option<String>>,
}

impl CaptureCounters {
    pub(super) fn publishing(&self) -> bool {
        self.publishing.load(Ordering::SeqCst) != 0
    }

    pub(super) fn wrote(&self) {
        self.written.fetch_add(1, Ordering::Relaxed);
    }

    pub(super) fn writer_error(&self, error: &str) {
        self.writer_errors.fetch_add(1, Ordering::Relaxed);
        self.set_error(error);
    }

    fn set_error(&self, error: &str) {
        *self.last_error.lock() = Some(error.to_string());
    }

    pub(super) fn status(
        &self,
        active: bool,
        run_id: Option<String>,
        artifact_path: Option<String>,
    ) -> GameObserverStatusDto {
        GameObserverStatusDto {
            active,
            run_id,
            artifact_path,
            attempted: self.attempted.load(Ordering::Relaxed),
            enqueued: self.enqueued.load(Ordering::Relaxed),
            written: self.written.load(Ordering::Relaxed),
            dropped: self.dropped.load(Ordering::Relaxed),
            oversize: self.oversize.load(Ordering::Relaxed),
            writer_errors: self.writer_errors.load(Ordering::Relaxed),
            last_error: self.last_error.lock().clone(),
            ..Default::default()
        }
    }
}

struct PublicationGuard<'a>(&'a CaptureCounters);

impl Drop for PublicationGuard<'_> {
    fn drop(&mut self) {
        self.0.publishing.fetch_sub(1, Ordering::SeqCst);
    }
}

fn apply_writer_result(status: &mut GameObserverStatusDto, result: WriterResult) {
    status.active = false;
    status.starting = false;
    status.accepting = false;
    status.stopping = false;
    status.complete = result.complete;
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
