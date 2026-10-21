use std::cell::Cell;

use super::*;

fn count(counter: &Cell<usize>) {

    counter.set(counter.get() + 1);

}

#[test]
fn repeated_empty_ids_share_one_negative_discovery() {

    let now = Instant::now();
    let scans = Cell::new(0);
    let mut state = ResidentMeshState::default();
    state.refresh_roots(
        now,
        |_| true,
        || {

            count(&scans);
            Vec::new()

        },
    );
    state.refresh_roots(
        now + Duration::from_secs(1),
        |_| true,
        || {

            count(&scans);
            Vec::new()

        },
    );

    assert_eq!(scans.get(), 1);

}

#[test]
fn negative_discovery_retries_after_the_deadline() {

    let now = Instant::now();
    let scans = Cell::new(0);
    let mut state = ResidentMeshState::default();
    for at in [now, now + __resident_retry_delay] {
        state.refresh_roots(
            at,
            |_| true,
            || {

                count(&scans);
                Vec::new()

            },
        );
    }

    assert_eq!(scans.get(), 2);

}

#[test]
fn binding_reset_allows_immediate_discovery() {

    let now = Instant::now();
    let scans = Cell::new(0);
    let mut state = ResidentMeshState::default();
    state.refresh_roots(
        now,
        |_| true,
        || {

            count(&scans);
            Vec::new()

        },
    );
    state.reset();
    state.refresh_roots(
        now + Duration::from_millis(1),
        |_| true,
        || {

            count(&scans);
            Vec::new()

        },
    );

    assert_eq!(scans.get(), 2);

}

#[test]
fn invalidated_roots_trigger_immediate_discovery() {

    let now = Instant::now();
    let scans = Cell::new(0);
    let mut state = ResidentMeshState::default();
    state.refresh_roots(
        now,
        |_| true,
        || {

            count(&scans);
            vec![mesh_lru::fixture_root(1, 2)]

        },
    );
    state.refresh_roots(
        now + Duration::from_millis(1),
        |_| false,
        || {

            count(&scans);
            Vec::new()

        },
    );

    assert_eq!(scans.get(), 2);
    assert!(state.roots.is_empty());

}
