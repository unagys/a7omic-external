use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Weak};

use parking_lot::RwLock;

type Callback<T> = Arc<dyn Fn(&T) + Send + Sync + 'static>;

struct SignalInner<T> {
    callbacks: RwLock<Arc<[(u64, Callback<T>)]>>,
    next_id: AtomicU64,
    subscriber_count: AtomicUsize,
}

impl<T> Default for SignalInner<T> {
    fn default() -> Self {
        Self {
            callbacks: RwLock::new(Arc::from([])),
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
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<T> Default for Signal<T> {
    fn default() -> Self {
        Self {
            inner: Arc::new(SignalInner::default()),
        }
    }
}

impl<T: 'static> Signal<T> {
    pub(crate) fn connect(&self, callback: impl Fn(&T) + Send + Sync + 'static) -> Connection<T> {
        let id = self.inner.next_id.fetch_add(1, Ordering::Relaxed);
        let mut callbacks = self.inner.callbacks.write();
        let mut next = Vec::with_capacity(callbacks.len() + 1);
        next.extend(callbacks.iter().cloned());
        next.push((id, Arc::new(callback)));
        *callbacks = next.into();
        self.inner.subscriber_count.fetch_add(1, Ordering::Release);

        Connection {
            inner: Arc::downgrade(&self.inner),
            id,
        }
    }

    pub(crate) fn emit(&self, event: &T) {
        if self.inner.subscriber_count.load(Ordering::Acquire) == 0 {
            return;
        }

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
        if callbacks.iter().any(|(id, _)| *id == self.id) {
            let next = callbacks
                .iter()
                .filter(|(id, _)| *id != self.id)
                .cloned()
                .collect::<Vec<_>>()
                .into();
            *callbacks = next;
            inner.subscriber_count.fetch_sub(1, Ordering::Release);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Barrier;
    use std::sync::atomic::AtomicUsize;
    use std::thread;

    use parking_lot::Mutex;

    use super::*;

    #[test]
    fn subscriptions_run_in_registration_order() {
        let signal = Signal::<()>::default();
        let values = Arc::new(Mutex::new(Vec::new()));
        let first_values = Arc::clone(&values);
        let _first = signal.connect(move |_| first_values.lock().push(1));
        let second_values = Arc::clone(&values);
        let _second = signal.connect(move |_| second_values.lock().push(2));

        signal.emit(&());

        assert_eq!(*values.lock(), vec![1, 2]);
    }

    #[test]
    fn dropping_a_connection_unsubscribes_immediately() {
        let signal = Signal::default();
        let calls = Arc::new(AtomicUsize::new(0));
        let callback_calls = Arc::clone(&calls);
        let connection = signal.connect(move |_| {
            callback_calls.fetch_add(1, Ordering::Relaxed);
        });

        signal.emit(&());
        drop(connection);
        signal.emit(&());

        assert_eq!(calls.load(Ordering::Relaxed), 1);
        assert_eq!(signal.subscriber_count(), 0);
    }

    #[test]
    fn callbacks_can_connect_without_deadlocking() {
        let signal = Signal::default();
        let nested_signal = signal.clone();
        let nested = Arc::new(Mutex::new(None));
        let nested_connection = Arc::clone(&nested);
        let calls = Arc::new(AtomicUsize::new(0));
        let nested_calls = Arc::clone(&calls);
        let _outer = signal.connect(move |_| {
            let mut connection = nested_connection.lock();
            if connection.is_none() {
                let calls = Arc::clone(&nested_calls);
                *connection = Some(nested_signal.connect(move |_| {
                    calls.fetch_add(1, Ordering::Relaxed);
                }));
            }
        });

        signal.emit(&());
        assert_eq!(calls.load(Ordering::Relaxed), 0);
        signal.emit(&());

        assert_eq!(calls.load(Ordering::Relaxed), 1);
        assert_eq!(signal.subscriber_count(), 2);
    }

    #[test]
    fn emission_uses_one_registry_snapshot() {
        let signal = Signal::default();
        let calls = Arc::new(Mutex::new(Vec::new()));
        let second = Arc::new(Mutex::new(None));

        let first_calls = Arc::clone(&calls);
        let second_connection = Arc::clone(&second);
        let _first = signal.connect(move |_| {
            first_calls.lock().push(1);
            drop(second_connection.lock().take());
        });
        let next_calls = Arc::clone(&calls);
        *second.lock() = Some(signal.connect(move |_| next_calls.lock().push(2)));

        signal.emit(&());
        signal.emit(&());

        assert_eq!(*calls.lock(), vec![1, 2, 1]);
        assert_eq!(signal.subscriber_count(), 1);
    }

    #[test]
    fn concurrent_connect_and_drop_keeps_the_registry_consistent() {
        let signal = Signal::<()>::default();
        let barrier = Arc::new(Barrier::new(5));
        let mut workers = Vec::new();

        for _ in 0..4 {
            let worker_signal = signal.clone();
            let worker_barrier = Arc::clone(&barrier);
            workers.push(thread::spawn(move || {
                worker_barrier.wait();
                for _ in 0..100 {
                    let connection = worker_signal.connect(|_| {});
                    drop(connection);
                }
            }));
        }

        barrier.wait();
        for worker in workers {
            worker.join().unwrap();
        }

        assert_eq!(signal.subscriber_count(), 0);
    }
}
