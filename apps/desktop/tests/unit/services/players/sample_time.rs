use super::*;

#[test]
fn capture_ids_increase_independently_of_wall_time() {

    let clock = AtomicU64::new(0);
    let first = SampleTime::capture_from(&clock).unwrap();
    let second = SampleTime::capture_from(&clock).unwrap();

    assert_eq!((first.id, second.id), (1, 2));
    assert!(second.at >= first.at);

}

#[test]
fn reset_barrier_fences_existing_captures_without_requiring_a_new_sample() {

    let first = SampleTime::capture().unwrap();
    let barrier = SampleTime::barrier(50);
    let next = SampleTime::capture().unwrap();

    assert!(first.id <= barrier.id);
    assert!(next.id > barrier.id);
    assert_eq!(barrier.unix_ms, 50);

}

#[test]
fn exhausted_capture_ids_fail_without_wrapping() {

    let clock = AtomicU64::new(u64::MAX - 1);

    assert_eq!(SampleTime::capture_from(&clock).unwrap().id, u64::MAX);
    assert_eq!(SampleTime::capture_from(&clock).unwrap_err(), "player capture sequence space exhausted");
    assert_eq!(clock.load(Ordering::Relaxed), u64::MAX);

}

#[test]
fn concurrent_captures_share_one_ordering_domain() {

    let clock = Arc::new(AtomicU64::new(0));
    let workers: Vec<_> = (0..4)
        .map(|_| {

            let clock = clock.clone();
            std::thread::spawn(move || {
                (0..32).map(|_| SampleTime::capture_from(&clock).unwrap().id).collect::<Vec<_>>()
            })

        })
        .collect();
    let mut ids: Vec<_> = workers.into_iter().flat_map(|worker| worker.join().unwrap()).collect();
    ids.sort_unstable();

    assert_eq!(ids, (1..=128).collect::<Vec<_>>());

}
