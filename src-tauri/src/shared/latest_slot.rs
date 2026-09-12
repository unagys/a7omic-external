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
        if current.replace(value).is_some() {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
        drop(current);
        self.ready.notify_one();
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
mod tests {
    use super::*;

    #[test]
    fn slot_keeps_the_latest_value_and_counts_replaced_values() {
        let slot = LatestSlot::default();
        slot.publish(1_u8);
        slot.publish(2_u8);

        assert_eq!(slot.take(), Some(2));
        assert_eq!(slot.dropped(), 1);
        assert_eq!(slot.take(), None);
    }

    #[test]
    fn wait_takes_a_published_value_without_sleeping() {
        let slot = LatestSlot::default();
        slot.publish("latest");

        assert_eq!(slot.wait(Duration::from_secs(1)), Some("latest"));
    }
}
