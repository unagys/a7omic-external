use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::process::TargetProcess;
use crate::shared::latest_slot::LatestSlot;

#[path = "__input_menu.rs"]
mod menu;

const __max_age: Duration = Duration::from_millis(50);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Source {
    data_model: usize,
    input_service: usize,
    epoch: u64,
}

struct Sample {
    source: Source,
    started: Instant,
    reason: Result<Option<&'static str>, String>,
}

#[derive(Default)]
struct Mailbox {
    request: LatestSlot<Source>,
    result: LatestSlot<Sample>,
}

pub(super) struct Capture {
    mailbox: Arc<Mailbox>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    source: Option<Source>,
    sample: Option<Sample>,
    epoch: u64,
}

impl Capture {
    pub(super) fn spawn(process: TargetProcess) -> Result<Self, String> {
        let mailbox = Arc::new(Mailbox::default());
        let worker = Arc::clone(&mailbox);
        let running = Arc::new(AtomicBool::new(true));
        let alive = Arc::clone(&running);
        let thread = thread::Builder::new()
            .name("a7omic-input-capture".into())
            .spawn(move || {
                let mut source = None;
                let mut mapping = None;
                while alive.load(Ordering::Acquire) {
                    let Some(request) = worker.request.wait(Duration::from_millis(50)) else {
                        continue;
                    };
                    if !alive.load(Ordering::Acquire) {
                        break;
                    }
                    if source != Some(request) {
                        source = Some(request);
                        mapping = None;
                    }
                    let started = Instant::now();
                    let reason = read(&process, request, &mut mapping);
                    if reason.is_err() {
                        mapping = None;
                    }
                    worker.result.publish(Sample {
                        source: request,
                        started,
                        reason,
                    });
                }
            })
            .map_err(|error| error.to_string())?;
        Ok(Self {
            mailbox,
            running,
            thread: Some(thread),
            source: None,
            sample: None,
            epoch: 0,
        })
    }

    pub(super) fn refresh(
        &mut self,
        data_model: usize,
        input_service: usize,
        now: Instant,
    ) -> Option<String> {
        let source = Source {
            data_model,
            input_service,
            epoch: self.epoch,
        };
        if self.source != Some(source) {
            self.source = Some(source);
            self.sample = None;
        }
        if let Some(sample) = self.mailbox.result.take()
            && sample.source == source
        {
            self.sample = Some(sample);
        }
        self.mailbox.request.publish(source);
        if self.thread.as_ref().is_some_and(JoinHandle::is_finished) {
            return Some("Roblox input observation stopped".into());
        }
        let Some(sample) = self.sample.as_ref().filter(|sample| {
            now.checked_duration_since(sample.started)
                .is_some_and(|age| age <= __max_age)
        }) else {
            return Some("Waiting for current Roblox input state".into());
        };
        match &sample.reason {
            Ok(reason) => reason.map(str::to_owned),
            Err(error) => Some(error.clone()),
        }
    }

    pub(super) fn pause(&mut self) {
        if self.source.take().is_some() {
            self.epoch = self.epoch.wrapping_add(1);
        }
        self.sample = None;
        self.mailbox.request.take();
        self.mailbox.result.take();
    }
}

fn read(
    process: &dyn crate::process::ProcessIo,
    source: Source,
    mapping: &mut Option<menu::Mapping>,
) -> Result<Option<&'static str>, String> {
    if super::session_resolver::text_input(process, source.input_service)? {
        return Ok(Some("Roblox text input is active"));
    }
    if mapping.is_none() {
        *mapping = Some(menu::Mapping::find(process, source.data_model)?);
    }
    let blocked = mapping.as_ref().unwrap().open(process)?;
    // recheck focus after discovery so an arriving textbox cannot lose the race.
    if super::session_resolver::text_input(process, source.input_service)? {
        return Ok(Some("Roblox text input is active"));
    }
    Ok(blocked.then_some("Roblox menu is active"))
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        self.mailbox.request.wake();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
#[path = "__input_capture_tests.rs"]
mod tests;
