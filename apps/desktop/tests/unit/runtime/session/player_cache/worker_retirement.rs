use super::*;
use std::sync::Weak;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

type TestMailbox = ScanMailbox<Probe, Probe>;

#[derive(Debug, PartialEq)]
struct DropRecord {
    id: usize,
    unlocked: bool,
    epoch: u64,
    running: bool,
    active: bool,
    request: Option<usize>,
    result: Option<usize>,
}

struct Probe {
    id: usize,
    mailbox: Weak<TestMailbox>,
    dropped: Arc<Mutex<Vec<DropRecord>>>,
    hold: Option<(Sender<()>, Receiver<()>)>,
    payload: Vec<Vec<String>>,
}

impl Drop for Probe {
    fn drop(&mut self) {

        if let Some(mailbox) = self.mailbox.upgrade() {

            let state = mailbox.state.try_lock();
            let record = state.as_ref().map_or(
                DropRecord {
                    id: self.id,
                    unlocked: false,
                    epoch: 0,
                    running: false,
                    active: false,
                    request: None,
                    result: None,
                },
                |state| DropRecord {
                    id: self.id,
                    unlocked: true,
                    epoch: state.epoch,
                    running: state.running,
                    active: state.active,
                    request: state.request.as_ref().map(|value| value.id),
                    result: state.result.as_ref().map(|value| value.id),
                },
            );
            drop(state);
            self.dropped.lock().push(record);

        }
        if let Some((started, resume)) = self.hold.take() {

            started.send(()).unwrap();
            receive(&resume);

        }
        assert_eq!(self.payload.len(), 16);

    }
}

fn receive<T>(receiver: &Receiver<T>) -> T {

    receiver.recv_timeout(Duration::from_secs(3)).expect("retirement handshake timed out")

}

fn probe(mailbox: &Arc<TestMailbox>, dropped: &Arc<Mutex<Vec<DropRecord>>>, id: usize) -> Probe {

    Probe {
        id,
        mailbox: Arc::downgrade(mailbox),
        dropped: dropped.clone(),
        hold: None,
        payload: (0..16).map(|part| vec![format!("player-{id}-part-{part}"), "metadata".repeat(32)]).collect(),
    }

}

fn fixture() -> (Arc<TestMailbox>, Arc<Mutex<Vec<DropRecord>>>) {

    (Arc::new(ScanMailbox::new()), Arc::new(Mutex::new(Vec::new())))

}

fn seed(mailbox: &Arc<TestMailbox>, dropped: &Arc<Mutex<Vec<DropRecord>>>) {

    let mut state = mailbox.state.lock();
    state.request = Some(probe(mailbox, dropped, 1));
    state.result = Some(probe(mailbox, dropped, 2));

}

#[test]
fn replaced_request_drops_after_latest_request_is_installed_and_unlocked() {

    let (mailbox, dropped) = fixture();
    mailbox.request(probe(&mailbox, &dropped, 1));
    mailbox.request(probe(&mailbox, &dropped, 3));
    assert_eq!(*dropped.lock(), vec![DropRecord { id: 1, unlocked: true, epoch: 0, running: true,
        active: true, request: Some(3), result: None }]);
    mailbox.stop();

}

#[test]
fn clear_retires_both_payloads_after_epoch_and_empty_slots_are_visible() {

    let (mailbox, dropped) = fixture();
    seed(&mailbox, &dropped);
    mailbox.clear();
    let records = dropped.lock();
    assert_eq!(records.iter().map(|value| value.id).collect::<Vec<_>>(), vec![1, 2]);
    assert!(records.iter().all(|value| value.unlocked && value.epoch == 1 && value.running && value.active
        && value.request.is_none() && value.result.is_none()));

}

#[test]
fn activity_change_retires_unlocked_and_unchanged_activity_keeps_the_epoch() {

    let (mailbox, dropped) = fixture();
    seed(&mailbox, &dropped);
    assert!(mailbox.set_active(false));
    assert!(!mailbox.set_active(false));
    assert_eq!(mailbox.state.lock().epoch, 1);
    assert_eq!(dropped.lock().len(), 2);
    assert!(dropped.lock().iter().all(|value| value.unlocked && !value.active && value.epoch == 1
        && value.request.is_none() && value.result.is_none()));
    assert!(mailbox.set_active(true));
    assert_eq!(mailbox.state.lock().epoch, 2);

}

#[test]
fn stop_retires_unlocked_after_stopped_empty_state_is_visible() {

    let (mailbox, dropped) = fixture();
    seed(&mailbox, &dropped);
    mailbox.stop();
    assert_eq!(dropped.lock().len(), 2);
    assert!(dropped.lock().iter().all(|value| value.unlocked && !value.running && value.epoch == 0
        && value.request.is_none() && value.result.is_none()));

}

#[test]
fn rejected_requests_drop_unlocked_without_repopulating_inactive_or_stopped_slots() {

    let (mailbox, dropped) = fixture();
    assert!(mailbox.set_active(false));
    mailbox.request(probe(&mailbox, &dropped, 1));
    mailbox.stop();
    mailbox.request(probe(&mailbox, &dropped, 2));
    let records = dropped.lock();
    assert_eq!(records.len(), 2);
    assert!(records.iter().all(|value| value.unlocked && value.request.is_none() && value.result.is_none()));
    assert!(!records[0].active);
    assert!(!records[1].running);

}

#[test]
fn publication_retires_old_result_unlocked_and_keeps_latest_completion() {

    let (mailbox, dropped) = fixture();
    mailbox.state.lock().result = Some(probe(&mailbox, &dropped, 1));
    let (started, observed) = mpsc::channel();
    let (resume, paused) = mpsc::channel();
    let worker_mailbox = mailbox.clone();
    let worker = thread::spawn(move || run_scans::<_, _, (), _>(&worker_mailbox, |request: Probe, _| {

        started.send(request.id).unwrap();
        receive(&paused);
        request

    }));
    mailbox.request(probe(&mailbox, &dropped, 2));
    assert_eq!(receive(&observed), 2);
    mailbox.request(probe(&mailbox, &dropped, 3));
    resume.send(()).unwrap();
    assert_eq!(receive(&observed), 3);
    assert_eq!(dropped.lock()[0], DropRecord { id: 1, unlocked: true, epoch: 0, running: true,
        active: true, request: Some(3), result: Some(2) });
    let result = mailbox.poll().unwrap();
    assert_eq!(result.id, 2);
    drop(result);
    mailbox.stop();
    resume.send(()).unwrap();
    worker.join().unwrap();
    assert!(dropped.lock().iter().all(|value| value.unlocked));

}

#[test]
fn stale_epoch_result_drops_unlocked_without_overwriting_new_session_result() {

    let (mailbox, dropped) = fixture();
    let (started, observed) = mpsc::channel();
    let (resume, paused) = mpsc::channel();
    let worker_mailbox = mailbox.clone();
    let worker = thread::spawn(move || run_scans::<_, _, (), _>(&worker_mailbox, |request: Probe, _| {

        started.send(request.id).unwrap();
        receive(&paused);
        request

    }));
    mailbox.request(probe(&mailbox, &dropped, 1));
    assert_eq!(receive(&observed), 1);
    mailbox.clear();
    mailbox.state.lock().result = Some(probe(&mailbox, &dropped, 9));
    mailbox.request(probe(&mailbox, &dropped, 2));
    resume.send(()).unwrap();
    assert_eq!(receive(&observed), 2);
    assert_eq!(dropped.lock()[0], DropRecord { id: 1, unlocked: true, epoch: 1, running: true,
        active: true, request: Some(2), result: Some(9) });
    let result = mailbox.poll().unwrap();
    assert_eq!(result.id, 9);
    drop(result);
    mailbox.stop();
    resume.send(()).unwrap();
    worker.join().unwrap();
    assert!(dropped.lock().iter().all(|value| value.unlocked));

}

#[test]
fn stopped_worker_rejects_inflight_result_and_joins_after_unlocked_drop() {

    let (mailbox, dropped) = fixture();
    let (started, observed) = mpsc::channel();
    let (resume, paused) = mpsc::channel();
    let worker_mailbox = mailbox.clone();
    let worker = thread::spawn(move || run_scans::<_, _, (), _>(&worker_mailbox, |request: Probe, _| {

        started.send(request.id).unwrap();
        receive(&paused);
        request

    }));
    mailbox.request(probe(&mailbox, &dropped, 1));
    assert_eq!(receive(&observed), 1);
    mailbox.stop();
    resume.send(()).unwrap();
    worker.join().unwrap();
    assert_eq!(dropped.lock().len(), 1);
    let records = dropped.lock();
    assert!(records[0].unlocked && !records[0].running);
    drop(records);
    assert!(mailbox.poll().is_none());

}

#[test]
fn slow_retired_result_does_not_hold_the_mailbox_while_control_requests_and_polls() {

    let (mailbox, dropped) = fixture();
    let (destroying, destroyed) = mpsc::channel();
    let (release, held) = mpsc::channel();
    let mut old = probe(&mailbox, &dropped, 1);
    old.hold = Some((destroying, held));
    mailbox.state.lock().result = Some(old);
    let (started, observed) = mpsc::channel();
    let (resume, paused) = mpsc::channel();
    let worker_mailbox = mailbox.clone();
    let worker = thread::spawn(move || run_scans::<_, _, (), _>(&worker_mailbox, |request: Probe, _| {

        started.send(request.id).unwrap();
        receive(&paused);
        request

    }));
    mailbox.request(probe(&mailbox, &dropped, 2));
    assert_eq!(receive(&observed), 2);
    resume.send(()).unwrap();
    receive(&destroyed);
    assert!(dropped.lock()[0].unlocked);
    assert!(mailbox.state.try_lock().is_some());
    mailbox.request(probe(&mailbox, &dropped, 3));
    let result = mailbox.poll().unwrap();
    assert_eq!(result.id, 2);
    drop(result);
    release.send(()).unwrap();
    assert_eq!(receive(&observed), 3);
    mailbox.stop();
    resume.send(()).unwrap();
    worker.join().unwrap();

}
