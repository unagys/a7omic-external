use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Weak};

use parking_lot::RwLock;

type Callback<T> = Arc<dyn Fn(&T) + Send + Sync + 'static>;
type Callbacks<T> = Vec<(u64, Callback<T>)>;

struct SignalInner<T> {
    callbacks: RwLock<Arc<Callbacks<T>>>,
    next_id: AtomicU64,
    subscriber_count: AtomicUsize,
}

impl<T> Default for SignalInner<T> {
    fn default() -> Self {

        Self {
            callbacks: RwLock::new(Arc::new(Vec::new())),
            next_id: AtomicU64::new(1),
            subscriber_count: AtomicUsize::new(0),
        }

    }
}

pub(crate) struct Signal<T> {
    inner: Arc<SignalInner<T>>,
}

impl<T> Clone for Signal<T> {
    fn clone(&self) -> Self {

        Self { inner: Arc::clone(&self.inner) }

    }
}

impl<T> Default for Signal<T> {
    fn default() -> Self {

        Self { inner: Arc::new(SignalInner::default()) }

    }
}

impl<T: 'static> Signal<T> {
    pub(crate) fn connect(&self, callback: impl Fn(&T) + Send + Sync + 'static) -> Connection<T> {

        let id = self.inner.next_id.fetch_add(1, Ordering::Relaxed);
        Arc::make_mut(&mut self.inner.callbacks.write()).push((id, Arc::new(callback)));
        self.inner.subscriber_count.fetch_add(1, Ordering::Release);

        Connection { inner: Arc::downgrade(&self.inner), id }

    }

    pub(crate) fn emit(&self, event: &T) {

        if self.inner.subscriber_count.load(Ordering::Acquire) == 0 {
            return;
        }

        // subscription changes copy the registry; emission retains one immutable generation.
        let callbacks = Arc::clone(&self.inner.callbacks.read());

        for (_, callback) in callbacks.iter() {
            callback(event);
        }

    }

    #[cfg(test)]
    fn subscriber_count(&self) -> usize {

        self.inner.subscriber_count.load(Ordering::Acquire)

    }
}

pub(crate) struct Connection<T> {
    inner: Weak<SignalInner<T>>,
    id: u64,
}

impl<T> Drop for Connection<T> {
    fn drop(&mut self) {

        let Some(inner) = self.inner.upgrade() else {
            return;
        };

        let mut callbacks = inner.callbacks.write();
        let before = callbacks.len();
        Arc::make_mut(&mut callbacks).retain(|(id, _)| *id != self.id);

        if callbacks.len() != before {
            inner.subscriber_count.fetch_sub(1, Ordering::Release);
        }

    }
}

#[cfg(test)]
#[path = "../../tests/unit/services/signal/inline_tests.rs"]
mod tests;
