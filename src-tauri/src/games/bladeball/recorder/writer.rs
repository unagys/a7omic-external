use std::fs::File;
use std::io::{BufWriter, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, TrySendError, sync_channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::*;

const __QUEUE_CAPACITY: usize = 2_048;

enum WriterJob {
    Sample(RecorderSample),
    Input(InputEvent),
    Death(DeathReport),
    Finish(SyncSender<Result<u64, String>>),
}

pub(super) struct RecorderWriter {
    jobs: SyncSender<WriterJob>,
    errors: Receiver<String>,
    bytes_written: Arc<AtomicU64>,
    dropped_samples: Arc<AtomicU64>,
    thread: Option<JoinHandle<()>>,
}

impl RecorderWriter {
    pub(super) fn start(telemetry: File, deaths: File) -> Result<Self, String> {
        let (jobs, receiver) = sync_channel(__QUEUE_CAPACITY);
        let (error_sender, errors) = sync_channel(1);
        let bytes_written = Arc::new(AtomicU64::new(0));
        let dropped_samples = Arc::new(AtomicU64::new(0));
        let worker_bytes = bytes_written.clone();
        let thread = thread::Builder::new()
            .name("fatomic-recorder-writer".to_string())
            .spawn(move || {
                if let Err(error) = writer_loop(receiver, telemetry, deaths, &worker_bytes) {
                    let _ = error_sender.try_send(error);
                }
            })
            .map_err(|error| error.to_string())?;
        Ok(Self {
            jobs,
            errors,
            bytes_written,
            dropped_samples,
            thread: Some(thread),
        })
    }

    pub(super) fn push_sample(&self, sample: RecorderSample) -> Result<(), String> {
        self.poll_error()?;
        match self.jobs.try_send(WriterJob::Sample(sample)) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => {
                self.dropped_samples.fetch_add(1, Ordering::Relaxed);
                Ok(())
            }
            Err(TrySendError::Disconnected(_)) => Err("recorder writer disconnected".to_string()),
        }
    }

    pub(super) fn push_input(&self, event: InputEvent) -> Result<(), String> {
        self.push_priority(WriterJob::Input(event))
    }

    pub(super) fn push_death(&self, report: DeathReport) -> Result<(), String> {
        self.push_priority(WriterJob::Death(report))
    }

    pub(super) fn bytes_written(&self) -> u64 {
        self.bytes_written.load(Ordering::Relaxed)
    }

    pub(super) fn dropped_samples(&self) -> u64 {
        self.dropped_samples.load(Ordering::Relaxed)
    }

    pub(super) fn poll_error(&self) -> Result<(), String> {
        match self.errors.try_recv() {
            Ok(error) => Err(error),
            Err(TryRecvError::Empty) => Ok(()),
            Err(TryRecvError::Disconnected) if self.thread.is_some() => Ok(()),
            Err(TryRecvError::Disconnected) => Ok(()),
        }
    }

    pub(super) fn finish(&mut self) -> Result<u64, String> {
        self.poll_error()?;
        let (reply, result) = sync_channel(1);
        self.jobs
            .send(WriterJob::Finish(reply))
            .map_err(|_| "recorder writer disconnected".to_string())?;
        let outcome = result
            .recv()
            .map_err(|_| "recorder writer stopped without a result".to_string())?;
        if let Some(thread) = self.thread.take() {
            thread
                .join()
                .map_err(|_| "recorder writer panicked".to_string())?;
        }
        outcome
    }

    fn push_priority(&self, job: WriterJob) -> Result<(), String> {
        self.poll_error()?;
        self.jobs.try_send(job).map_err(|error| match error {
            TrySendError::Full(_) => "recorder queue is full for a priority event".to_string(),
            TrySendError::Disconnected(_) => "recorder writer disconnected".to_string(),
        })
    }
}

fn writer_loop(
    jobs: Receiver<WriterJob>,
    telemetry: File,
    deaths: File,
    bytes_written: &AtomicU64,
) -> Result<(), String> {
    let mut telemetry = BufWriter::new(telemetry);
    let mut deaths = BufWriter::new(deaths);
    let mut bytes = 0_u64;
    let mut last_flush = Instant::now();
    let mut last_sync = Instant::now();
    while let Ok(job) = jobs.recv() {
        match job {
            WriterJob::Sample(data) => {
                write_row(
                    &mut telemetry,
                    &RecorderRow::Sample { data: &data },
                    &mut bytes,
                )?;
            }
            WriterJob::Input(data) => {
                write_row(
                    &mut telemetry,
                    &RecorderRow::Input { data: &data },
                    &mut bytes,
                )?;
            }
            WriterJob::Death(report) => {
                write_row(&mut deaths, &report, &mut bytes)?;
                flush(&mut telemetry, &mut deaths)?;
            }
            WriterJob::Finish(reply) => {
                let result = flush(&mut telemetry, &mut deaths)
                    .and_then(|()| sync(&mut telemetry, &mut deaths))
                    .map(|()| bytes);
                bytes_written.store(bytes, Ordering::Relaxed);
                let _ = reply.send(result);
                return Ok(());
            }
        }
        let now = Instant::now();
        if now.saturating_duration_since(last_flush) >= Duration::from_millis(__DISK_FLUSH_MS) {
            flush(&mut telemetry, &mut deaths)?;
            last_flush = now;
        }
        if now.saturating_duration_since(last_sync) >= Duration::from_millis(__DISK_SYNC_MS) {
            sync(&mut telemetry, &mut deaths)?;
            last_sync = now;
        }
        bytes_written.store(bytes, Ordering::Relaxed);
    }
    Err("recorder writer channel closed before finalization".to_string())
}

fn flush(telemetry: &mut BufWriter<File>, deaths: &mut BufWriter<File>) -> Result<(), String> {
    telemetry.flush().map_err(|error| error.to_string())?;
    deaths.flush().map_err(|error| error.to_string())
}

fn sync(telemetry: &mut BufWriter<File>, deaths: &mut BufWriter<File>) -> Result<(), String> {
    flush(telemetry, deaths)?;
    telemetry
        .get_ref()
        .sync_data()
        .map_err(|error| error.to_string())?;
    deaths
        .get_ref()
        .sync_data()
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    struct Cleanup([PathBuf; 2]);

    impl Drop for Cleanup {
        fn drop(&mut self) {
            for path in &self.0 {
                let _ = fs::remove_file(path);
            }
        }
    }

    #[test]
    fn bounded_writer_serializes_rows_off_the_caller() {
        let stamp = format!("{}-{}", std::process::id(), unix_ms());
        let telemetry = std::env::temp_dir().join(format!("fatomic-{stamp}-telemetry.jsonl"));
        let deaths = std::env::temp_dir().join(format!("fatomic-{stamp}-deaths.jsonl"));
        let _cleanup = Cleanup([telemetry.clone(), deaths.clone()]);
        let mut writer = RecorderWriter::start(
            File::create(&telemetry).unwrap(),
            File::create(&deaths).unwrap(),
        )
        .unwrap();
        writer
            .push_sample(RecorderSample {
                at_ms: 1,
                focused: true,
                ball: BallTelemetryDto::default(),
                world: RecorderWorldDto {
                    local_position: Vec3::default(),
                    ping_ms: None,
                    players: Vec::new(),
                },
            })
            .unwrap();
        writer
            .push_input(InputEvent {
                at_ms: 2,
                action: "parry".to_string(),
                down: true,
            })
            .unwrap();

        assert!(writer.finish().unwrap() > 0);
        let rows = fs::read_to_string(&telemetry).unwrap();
        assert!(rows.contains("\"kind\":\"sample\""));
        assert!(rows.contains("\"kind\":\"input\""));
    }
}
