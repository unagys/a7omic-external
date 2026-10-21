use super::*;
use crate::process::{ProcessError, ProcessIo};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

fn receive<T>(receiver: &Receiver<T>) -> T {

    receiver.recv_timeout(Duration::from_secs(3)).expect("worker handshake timed out")

}

struct CountReads(Arc<AtomicUsize>);

impl ProcessIo for CountReads {
    fn read_bytes(&self, _address: usize, _buffer: &mut [u8]) -> Result<(), ProcessError> {

        self.0.fetch_add(1, Ordering::Relaxed);
        Err(ProcessError::NotFound)

    }
}

#[test]
fn disabled_sampling_rejects_retries_and_old_owner_results() {

    let mailbox = Arc::new(ScanMailbox::new());
    let reads = Arc::new(AtomicUsize::new(0));
    let process = CountReads(reads.clone());
    let (started, observed) = mpsc::channel();
    let (resume, paused) = mpsc::channel();

    assert!(mailbox.set_active(false));
    let epoch = mailbox.state.lock().epoch;
    for address in 0..500 {

        assert!(!mailbox.set_active(false));
        mailbox.request(address);

    }
    assert_eq!(mailbox.state.lock().epoch, epoch);
    assert!(mailbox.state.lock().request.is_none());
    assert_eq!(reads.load(Ordering::Relaxed), 0);

    let worker_mailbox = mailbox.clone();
    let worker = thread::spawn(move || {
        run_scans::<_, _, (), _>(&worker_mailbox, |address, _| {

            let result = crate::process::read_value::<usize>(&process, address);
            started.send(address).unwrap();
            receive(&paused);
            result

        });
    });
    assert!(mailbox.set_active(true));
    mailbox.request(0x1000);
    assert_eq!(receive(&observed), 0x1000);
    mailbox.request(0xdead);
    assert!(mailbox.set_active(false));
    for address in 0..500 {
        mailbox.request(address);
    }
    assert!(mailbox.state.lock().request.is_none());
    assert_eq!(reads.load(Ordering::Relaxed), 1);

    assert!(mailbox.set_active(true));
    mailbox.request(0x2000);
    resume.send(()).unwrap();
    assert_eq!(receive(&observed), 0x2000);
    assert!(mailbox.poll().is_none());
    assert_eq!(reads.load(Ordering::Relaxed), 2);

    mailbox.stop();
    resume.send(()).unwrap();
    worker.join().unwrap();
    assert!(mailbox.poll().is_none());

}

fn motion_request(id: f32) -> MotionScanRequest {

    MotionScanRequest {
        local_player_address: 0,
        local_character_address: 0,
        local_root_address: id as usize,
        local_generation: 1,
        players: PlayerMotionRoster::default(),
        selection: MotionSelection {
            locked: None,
            full: false,
            full_target: None,
            full_marked: Vec::new(),
        },
    }

}

#[test]
fn motion_reset_rejects_inflight_scan_and_replaces_pending_request() {

    let (started, observed) = mpsc::channel();
    let (resume, paused) = mpsc::channel();
    let worker = MotionWorker::start(move |request| {

        let id = request.local_root_address as f32;
        let sample_time = SampleTime::capture().unwrap();
        started.send(id).unwrap();
        receive(&paused);
        Ok(MotionScan {
            sample_time,
            local_root_address: request.local_root_address,
            local_generation: request.local_generation,
            local_position: Some(crate::shared::math::Vec3 { x: id, y: 0.0, z: 0.0 }),
            samples: Vec::new(),
        })

    })
    .unwrap();

    worker.request(motion_request(1.0));
    assert_eq!(receive(&observed), 1.0);
    worker.request(motion_request(99.0));
    worker.clear();
    worker.request(motion_request(2.0));
    resume.send(()).unwrap();
    assert_eq!(receive(&observed), 2.0);
    assert!(worker.poll().is_none());

    worker.request(motion_request(3.0));
    resume.send(()).unwrap();
    assert_eq!(receive(&observed), 3.0);
    assert_eq!(worker.poll().unwrap().unwrap().local_position.unwrap().x, 2.0);

    let mailbox = worker.mailbox.clone();
    mailbox.stop();
    resume.send(()).unwrap();
    drop(worker);
    assert!(mailbox.poll().is_none());

}

#[test]
fn newer_motion_request_keeps_valid_completion_and_replaces_pending_work() {

    let (started, observed) = mpsc::channel();
    let (resume, paused) = mpsc::channel();
    let worker = MotionWorker::start(move |request| {

        let id = request.local_root_address as f32;
        let sample_time = SampleTime {
            id: request.local_root_address as u64,
            at: std::time::Instant::now(),
            unix_ms: request.local_root_address as u64,
        };
        started.send((id, sample_time)).unwrap();
        receive(&paused);
        Ok(MotionScan {
            sample_time,
            local_root_address: request.local_root_address,
            local_generation: request.local_generation,
            local_position: Some(crate::shared::math::Vec3 { x: id, y: 0.0, z: 0.0 }),
            samples: Vec::new(),
        })

    })
    .unwrap();

    worker.request(motion_request(1.0));
    let first = receive(&observed);
    assert_eq!(first.0, 1.0);
    worker.request(motion_request(2.0));
    resume.send(()).unwrap();
    let second = receive(&observed);
    assert_eq!(second.0, 2.0);
    let completed = worker.poll().unwrap().unwrap();
    assert_eq!(completed.local_position.unwrap().x, 1.0);
    assert_eq!(completed.sample_time.unix_ms, 1);
    assert_eq!(completed.sample_time, first.1);

    worker.request(motion_request(3.0));
    worker.request(motion_request(4.0));
    resume.send(()).unwrap();
    let fourth = receive(&observed);
    assert_eq!(fourth.0, 4.0);
    let completed = worker.poll().unwrap().unwrap();
    assert_eq!(completed.local_position.unwrap().x, 2.0);
    assert_eq!(completed.sample_time.unix_ms, 2);
    assert_eq!(completed.sample_time, second.1);

    worker.mailbox.stop();
    resume.send(()).unwrap();
    drop(worker);

}

#[test]
fn motion_worker_preserves_capture_failure_as_an_error() {

    let (started, observed) = mpsc::channel();
    let (resume, paused) = mpsc::channel();
    let worker = MotionWorker::start(move |request| {

        started.send(request.local_root_address).unwrap();
        receive(&paused);
        Err("player capture sequence space exhausted".to_string())

    })
    .unwrap();
    worker.request(motion_request(1.0));
    assert_eq!(receive(&observed), 1);

    worker.request(motion_request(2.0));
    resume.send(()).unwrap();
    assert_eq!(receive(&observed), 2);
    assert_eq!(worker.poll().unwrap().unwrap_err(), "player capture sequence space exhausted");

    worker.mailbox.stop();
    resume.send(()).unwrap();
    drop(worker);

}

struct MissingHead {
    parent_reads: Arc<AtomicUsize>,
}

impl ProcessIo for MissingHead {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        let value: usize = if address == 0x1000 + offsets::player::model_instance() {
            0x2000
        } else if address == 0x2000 + offsets::instance::parent() {

            self.parent_reads.fetch_add(1, Ordering::Relaxed);
            0

        } else {
            return Err(ProcessError::NotFound);
        };
        buffer.copy_from_slice(&value.to_le_bytes());
        Ok(())

    }
}

#[test]
fn roster_reset_clears_head_retry_cache_and_suppresses_stale_completion() {

    let (started, observed) = mpsc::channel();
    let (resume, paused) = mpsc::channel();
    let parent_reads = Arc::new(AtomicUsize::new(0));
    let process = MissingHead { parent_reads: parent_reads.clone() };
    let now = std::time::Instant::now();
    let worker = RosterWorker::start(move |request, cache| {

        assert!(cache.head.resolve(&process, 0x1000, 0x3000, true, now).unwrap().is_none());
        started.send((request.addresses.data_model, process.parent_reads.load(Ordering::Relaxed))).unwrap();
        receive(&paused);
        Err(request.addresses.data_model.to_string())

    })
    .unwrap();
    let addresses = |id| ResolvedAddresses { data_model: id, ..Default::default() };

    worker.request(addresses(1), RosterScanOptions::default());
    assert_eq!(receive(&observed), (1, 1));
    worker.request(addresses(2), RosterScanOptions::default());
    resume.send(()).unwrap();
    assert_eq!(receive(&observed), (2, 1));
    assert_eq!(worker.poll().unwrap().unwrap_err(), "1");

    worker.request(addresses(99), RosterScanOptions::default());
    worker.clear();
    worker.request(addresses(3), RosterScanOptions::default());
    resume.send(()).unwrap();
    assert_eq!(receive(&observed), (3, 2));
    assert!(worker.poll().is_none());

    let mailbox = worker.mailbox.clone();
    mailbox.stop();
    resume.send(()).unwrap();
    drop(worker);
    assert!(mailbox.poll().is_none());

}

#[test]
fn idle_workers_wake_and_join_on_drop() {

    let motion = MotionWorker::start(|_| panic!("idle motion worker scanned")).unwrap();
    let roster = RosterWorker::start(|_, _| panic!("idle roster worker scanned")).unwrap();
    let (finished, joined) = mpsc::channel();
    let drop_thread = thread::spawn(move || {

        drop(motion);
        drop(roster);
        finished.send(()).unwrap();

    });

    receive(&joined);
    drop_thread.join().unwrap();

}
