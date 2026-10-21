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
    let _outer = signal.connect(move |_| {

        let mut connection = nested_connection.lock();
        if connection.is_none() {
            *connection = Some(nested_signal.connect(|_| {}));
        }

    });

    signal.emit(&());
    signal.emit(&());

    assert_eq!(signal.subscriber_count(), 2);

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

#[test]
fn subscription_changes_apply_to_the_next_emission() {

    let signal = Signal::<()>::default();
    let values = Arc::new(Mutex::new(Vec::new()));
    let second = Arc::new(Mutex::new(None));
    let third = Arc::new(Mutex::new(None));
    let nested_signal = signal.clone();
    let first_values = Arc::clone(&values);
    let second_connection = Arc::clone(&second);
    let third_connection = Arc::clone(&third);
    let _first = signal.connect(move |_| {

        first_values.lock().push(1);
        second_connection.lock().take();
        let mut third = third_connection.lock();
        if third.is_none() {

            let values = Arc::clone(&first_values);
            *third = Some(nested_signal.connect(move |_| values.lock().push(3)));

        }

    });
    let second_values = Arc::clone(&values);
    *second.lock() = Some(signal.connect(move |_| second_values.lock().push(2)));

    signal.emit(&());
    assert_eq!(*values.lock(), vec![1, 2]);
    values.lock().clear();
    signal.emit(&());
    assert_eq!(*values.lock(), vec![1, 3]);
    assert_eq!(signal.subscriber_count(), 2);

}
