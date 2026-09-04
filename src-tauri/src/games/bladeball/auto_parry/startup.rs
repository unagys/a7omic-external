use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};

use crate::games::game_runtime::GameModifierHost;
use crate::process::{ProcessError, ProcessStart, TargetProcess};
use crate::settings::BladeBallSettings;

use super::{AntiPhantomRuntime, AutoParryRuntime, AutoParryWorker, ManualWorker};

#[derive(Default)]
struct Readers {
    manual: Option<TargetProcess>,
    parry: Option<(TargetProcess, TargetProcess)>,
    anti_phantom: Option<TargetProcess>,
}

impl Readers {
    fn matches(&self, source: &ProcessStart) -> bool {
        self.manual
            .as_ref()
            .is_none_or(|reader| source.matches_reader(reader))
            && self.parry.as_ref().is_none_or(|(reader, ability)| {
                source.matches_reader(reader) && source.matches_reader(ability)
            })
            && self
                .anti_phantom
                .as_ref()
                .is_none_or(|reader| source.matches_reader(reader))
    }
}

#[derive(Default)]
pub(super) struct Startup {
    thread: Option<JoinHandle<Result<Readers, String>>>,
    cancelled: Arc<AtomicBool>,
    error: Option<String>,
}

impl Startup {
    fn poll(&mut self) -> Result<Option<Readers>, String> {
        if let Some(error) = &self.error {
            return Err(error.clone());
        }
        if self
            .thread
            .as_ref()
            .is_none_or(|thread| !thread.is_finished())
        {
            return Ok(None);
        }
        let result = self
            .thread
            .take()
            .expect("reader preparation is finished")
            .join()
            .map_err(|_| "Blade Ball reader preparation panicked".to_string())
            .and_then(|result| result);
        match result {
            Ok(readers) => Ok(Some(readers)),
            Err(error) => {
                self.error = Some(error.clone());
                Err(error)
            }
        }
    }

    fn start(
        &mut self,
        source: ProcessStart,
        manual: bool,
        parry: bool,
        anti_phantom: bool,
    ) -> Result<(), String> {
        let cancelled = self.cancelled.clone();
        let thread = thread::Builder::new()
            .name("a7omic-bladeball-startup".to_string())
            .spawn(move || {
                prepare(source, &cancelled, manual, parry, anti_phantom)
                    .map_err(|error| format!("Blade Ball reader preparation failed: {error}"))
            });
        match thread {
            Ok(thread) => {
                self.thread = Some(thread);
                Ok(())
            }
            Err(error) => {
                let error = format!("Blade Ball reader preparation could not start: {error}");
                self.error = Some(error.clone());
                Err(error)
            }
        }
    }
}

impl Drop for Startup {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take().filter(JoinHandle::is_finished) {
            let _ = thread.join();
        }
    }
}

fn check_cancelled(cancelled: &AtomicBool) -> Result<(), ProcessError> {
    if cancelled.load(Ordering::Acquire) {
        return Err(ProcessError::Identity(
            "reader preparation was cancelled".to_string(),
        ));
    }
    Ok(())
}

fn prepare(
    source: ProcessStart,
    cancelled: &AtomicBool,
    manual: bool,
    parry: bool,
    anti_phantom: bool,
) -> Result<Readers, ProcessError> {
    let read = || {
        check_cancelled(cancelled)?;
        source.open_reader()
    };
    let manual = manual.then(read).transpose()?;
    let parry = if parry {
        Some((read()?, read()?))
    } else {
        None
    };
    check_cancelled(cancelled)?;
    let anti_phantom = anti_phantom.then(|| source.open()).transpose()?;
    check_cancelled(cancelled)?;
    Ok(Readers {
        manual,
        parry,
        anti_phantom,
    })
}

impl AutoParryRuntime {
    pub(super) fn start_workers(
        &mut self,
        host: &dyn GameModifierHost,
        settings: &BladeBallSettings,
        capture_active: bool,
    ) -> Result<(), String> {
        let parry_needed = capture_active
            || settings.auto_parry.enabled
            || settings.auto_spam.binding.enabled
            || settings.triggerbot.binding.enabled
            || settings.ability_triggerbot.binding.enabled
            || settings.ball_stats.any_enabled();
        if let Some(readers) = self.startup.poll()? {
            if !readers.matches(&host.prepare_process(false)?) {
                return Err("Blade Ball target changed during reader preparation".to_string());
            }
            // only accepted readers may create input owners or receive current settings.
            if self.manual.is_none()
                && settings.manual_spam.binding.enabled
                && let Some(process) = readers.manual
            {
                self.manual = Some(ManualWorker::spawn(
                    process,
                    settings.manual_spam.target_cps,
                )?);
            }
            if self.worker.is_none()
                && parry_needed
                && let Some((process, ability)) = readers.parry
            {
                self.worker = Some(AutoParryWorker::spawn(process, ability)?);
            }
            if self.anti_phantom.is_none()
                && settings.auto_parry.anti_phantom.binding.enabled
                && !capture_active
                && let Some(process) = readers.anti_phantom
            {
                self.anti_phantom = Some(AntiPhantomRuntime::spawn(process)?);
            }
        }
        if self.startup.thread.is_none() {
            let manual = self.manual.is_none() && settings.manual_spam.binding.enabled;
            let parry = self.worker.is_none() && parry_needed;
            let anti_phantom = self.anti_phantom.is_none()
                && settings.auto_parry.anti_phantom.binding.enabled
                && !capture_active;
            if manual || parry || anti_phantom {
                self.startup.start(
                    host.prepare_process(anti_phantom)?,
                    manual,
                    parry,
                    anti_phantom,
                )?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn slow_preparation_polls_without_waiting_and_is_cancelled_on_drop() {
        let (release, wait) = mpsc::channel();
        let (finished, result) = mpsc::channel();
        let mut startup = Startup::default();
        let cancelled = startup.cancelled.clone();
        startup.thread = Some(thread::spawn(move || {
            wait.recv_timeout(Duration::from_secs(1)).unwrap();
            finished.send(cancelled.load(Ordering::Acquire)).unwrap();
            Ok(Readers::default())
        }));
        assert!(startup.poll().unwrap().is_none());
        drop(startup);
        release.send(()).unwrap();
        assert!(result.recv_timeout(Duration::from_secs(1)).unwrap());
    }

    #[test]
    fn failed_preparation_keeps_its_error() {
        let mut startup = Startup {
            thread: Some(thread::spawn(|| Err("target identity changed".to_string()))),
            cancelled: Arc::default(),
            error: None,
        };
        let deadline = Instant::now() + Duration::from_secs(1);
        while !startup.thread.as_ref().unwrap().is_finished() {
            assert!(Instant::now() < deadline);
            thread::yield_now();
        }
        assert_eq!(
            startup.poll().err().as_deref(),
            Some("target identity changed")
        );
        assert_eq!(
            startup.poll().err().as_deref(),
            Some("target identity changed")
        );
        assert!(startup.thread.is_none());
    }
}
