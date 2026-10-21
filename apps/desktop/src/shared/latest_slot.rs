use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use parking_lot::{Condvar, Mutex};

#[derive(Debug)]
pub(crate) struct LatestSlot<T> {
    value: Mutex<Option<T>>,
    ready: Condvar,
    dropped: AtomicU64,
}

impl<T> Default for LatestSlot<T> {
    fn default() -> Self {

        Self {
            value: Mutex::new(None),
            ready: Condvar::new(),
            dropped: AtomicU64::new(0),
        }

    }
}

impl<T> LatestSlot<T> {
    pub(crate) fn publish(&self, value: T) {

        let mut current = self.value.lock();
        let replaced = current.replace(value);

        if replaced.is_some() {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }

        drop(current);
        self.ready.notify_one();
        drop(replaced);

    }

    pub(crate) fn take(&self) -> Option<T> {

        self.value.lock().take()

    }

    pub(crate) fn wait(&self, timeout: Duration) -> Option<T> {

        let mut current = self.value.lock();
        if current.is_none() {
            self.ready.wait_for(&mut current, timeout);
        }

        current.take()

    }

    pub(crate) fn wait_blocking(&self) -> T {

        let mut current = self.value.lock();
        while current.is_none() {
            self.ready.wait(&mut current);
        }

        current.take().expect("latest slot wake lost its value")

    }

    pub(crate) fn wake(&self) {

        self.ready.notify_one();

    }

    pub(crate) fn dropped(&self) -> u64 {

        self.dropped.load(Ordering::Relaxed)

    }
}

#[cfg(test)]
#[path = "../../tests/unit/shared/latest_slot/inline_tests.rs"]
mod tests;
