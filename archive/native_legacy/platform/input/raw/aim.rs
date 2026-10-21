use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::{self, Thread};

use super::{__capture, __enabled, __lost, CaptureMode, start_aim, stop_capture};

static __request: AtomicUsize = AtomicUsize::new(0);
static __target: AtomicUsize = AtomicUsize::new(0);
static __thread: OnceLock<Thread> = OnceLock::new();

pub(super) fn install() -> Result<(), String> {

    if __thread.get().is_some() {
        return Ok(());
    }
    let worker = thread::Builder::new()
        .name("aim-input".into())
        .spawn(run)
        .map_err(|error| format!("aim input worker could not start: {error}"))?;
    let _ = __thread.set(worker.thread().clone());
    wake();
    Ok(())

}

/**begin latest aim input ownership */
pub(crate) fn request_aim(target: Option<usize>) {

    let target = target.unwrap_or_default();
    if __request.swap(target, Ordering::AcqRel) != target {
        wake();
    }

}

pub(super) fn requested() -> bool {

    let target = __target.load(Ordering::Acquire);
    target != 0 && __request.load(Ordering::Acquire) == target

}

pub(super) fn wake() {

    if let Some(worker) = __thread.get() {
        worker.unpark();
    }

}

pub(super) fn set_target(target: usize) {
    __target.store(target, Ordering::Release);
}

fn run() {

    loop {
        let target = __request.load(Ordering::Acquire);
        {
            let mut capture = __capture.lock();
            if capture.mode == CaptureMode::Aim
                && capture.started.is_some()
                && (capture.target != target
                    || !__enabled.load(Ordering::Acquire)
                    || __lost.load(Ordering::Acquire))
            {
                __target.store(0, Ordering::Release);
                if let Err(error) = stop_capture(&mut capture) {
                    capture.error = Some(error);
                }
            }
        }
        if target != 0
            && __request.load(Ordering::Acquire) == target
            && __target.load(Ordering::Acquire) != target
        {
            let _ = start_aim(target);
        }
        if __request.load(Ordering::Acquire) != target {
            continue;
        }
        thread::park();
    }

}
