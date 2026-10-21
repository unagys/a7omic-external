use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use parking_lot::{Condvar, Mutex, RwLock};

use super::AppStateDto;
use crate::settings::AppSettings;

struct SaveJob {
    revision: u64,
    settings: AppSettings,
    attempts: u8,
}

#[derive(Default)]
struct SaveState {
    pending: Option<SaveJob>,
    latest_revision: u64,
    saved_revision: u64,
    failed: Option<(u64, String)>,
    closing: bool,
    finished: bool,
}

#[derive(Default)]
struct SaveMailbox {
    state: Mutex<SaveState>,
    ready: Condvar,
    status_dirty: AtomicBool,
}

pub(super) struct SettingsPersistence {
    mailbox: Arc<SaveMailbox>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl SettingsPersistence {
    pub(super) fn new(
        state: Weak<RwLock<AppStateDto>>,
        save: impl Fn(&AppSettings) -> Result<(), String> + Send + 'static,
    ) -> Self {

        let mailbox = Arc::new(SaveMailbox::default());
        let worker_mailbox = mailbox.clone();
        let thread = thread::Builder::new()
            .name("a7omic-settings-save".to_string())
            .spawn(move || run(worker_mailbox, state, save))
            .expect("failed to start settings save worker");

        Self { mailbox, thread: Mutex::new(Some(thread)) }

    }

    pub(super) fn publish(&self, revision: u64, settings: AppSettings) {

        let mut state = self.mailbox.state.lock();
        if revision <= state.latest_revision {
            return;
        }

        state.latest_revision = revision;
        let old = state.pending.replace(SaveJob { revision, settings, attempts: 0 });

        drop(state);
        self.mailbox.ready.notify_all();
        drop(old);

    }

    pub(super) fn wait(&self, revision: u64) -> Result<(), String> {

        let mut state = self.mailbox.state.lock();
        loop {

            if state.saved_revision >= revision {
                return Ok(());
            }
            if let Some((failed_revision, error)) = &state.failed
                && *failed_revision >= revision
            {
                return Err(error.clone());
            }
            if state.finished {
                return Err("settings save worker stopped before this revision was saved".to_string());
            }
            self.mailbox.ready.wait(&mut state);

        }

    }

    pub(super) fn take_status_change(&self) -> bool {

        self.mailbox.status_dirty.swap(false, Ordering::AcqRel)

    }
}

impl Drop for SettingsPersistence {
    fn drop(&mut self) {

        let mut state = self.mailbox.state.lock();
        state.closing = true;
        self.mailbox.ready.notify_all();

        let deadline = Instant::now() + Duration::from_secs(3);
        while !state.finished {

            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            self.mailbox.ready.wait_for(&mut state, remaining);

        }
        let finished = state.finished;
        let unsaved = state.latest_revision.saturating_sub(state.saved_revision);
        drop(state);

        if let Some(thread) = self.thread.lock().take() {
            if finished {

                let _ = thread.join();
                if unsaved != 0 {
                    eprintln!("settings save worker stopped with {unsaved} unsaved revisions");
                }

            } else {
                eprintln!("settings save worker did not stop within three seconds; unsaved revisions: {unsaved}");
            }
        }

    }
}

fn run(mailbox: Arc<SaveMailbox>, state: Weak<RwLock<AppStateDto>>, save: impl Fn(&AppSettings) -> Result<(), String>) {

    loop {

        let mut current = mailbox.state.lock();
        while current.pending.is_none() && !current.closing {
            mailbox.ready.wait(&mut current);
        }
        let Some(mut job) = current.pending.take() else {
            break;
        };
        drop(current);

        let revision = job.revision;
        let result = save(&job.settings);

        let mut current = mailbox.state.lock();
        let superseded = current.pending.is_some();
        let mut retry = false;
        let mut status = None;
        match result {

            Ok(()) => {

                current.saved_revision = revision;
                current.failed = None;
                status = Some(None);

            }
            Err(error) => {
                if !superseded && job.attempts < 2 {

                    job.attempts += 1;
                    current.pending = Some(job);
                    retry = true;

                } else if !superseded {

                    current.failed = Some((revision, error.clone()));
                    status = Some(Some(error));

                }
            }

        }

        let closing = current.closing;
        // settings edits release the app state lock before publishing here.
        if let Some(status) = status {
            if report_status(&state, status.as_deref()) {
                mailbox.status_dirty.store(true, Ordering::Release);
            }
        }
        drop(current);
        mailbox.ready.notify_all();

        if retry && !closing {

            let mut current = mailbox.state.lock();
            if current.pending.as_ref().is_some_and(|pending| pending.revision == revision) && !current.closing {
                mailbox.ready.wait_for(&mut current, Duration::from_millis(500));
            }

        }

    }

    let mut current = mailbox.state.lock();
    current.finished = true;
    mailbox.ready.notify_all();

}

fn report_status(state: &Weak<RwLock<AppStateDto>>, error: Option<&str>) -> bool {

    let Some(state) = state.upgrade() else {
        return false;
    };

    let mut current = state.write();
    match error {

        Some(error) => {

            let message = format!("failed to save settings: {error}");
            if current.error.as_deref() != Some(message.as_str()) {

                current.error = Some(message);
                current.state_revision = current.state_revision.saturating_add(1);
                return true;

            }

        }
        None if current.error.as_deref().is_some_and(|value| value.starts_with("failed to save settings:")) => {

            current.error = None;
            current.state_revision = current.state_revision.saturating_add(1);
            return true;

        }
        None => {}

    }

    false

}
