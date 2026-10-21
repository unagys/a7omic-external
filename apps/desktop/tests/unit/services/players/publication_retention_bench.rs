#![allow(non_upper_case_globals)]
use std::sync::Arc;

use super::*;

const player_count: usize = 64;

struct SnapshotCapture {
    snapshot: PlayerRosterSnapshot,
    sequence: u64,
    updated_at_ms: u64,
    players: Vec<PlayerSnapshot>,
}

impl SnapshotCapture {
    fn capture(service: &PlayerService) -> Self {

        let snapshot = service.snapshot();
        let sequence = snapshot.sequence;
        let updated_at_ms = snapshot.updated_at_ms;
        let players = snapshot.players.to_vec();

        Self { snapshot, sequence, updated_at_ms, players }

    }

    fn is_unchanged(&self) -> bool {

        self.snapshot.sequence == self.sequence
            && self.snapshot.updated_at_ms == self.updated_at_ms
            && self.snapshot.players.as_ref() == self.players.as_slice()

    }
}

#[test]
#[ignore = "manual PlayerService reader-retention benchmark"]
fn player_publish_retention_benchmark() {

    for scenario in [Scenario::ChangingMotion, Scenario::UnchangedValuedFreshMotion] {
        measure_retained_scenario(scenario);
    }

}

fn measure_retained_scenario(scenario: Scenario) {

    let (mut service, mut samples) = fixture(player_count);
    let mut retained = Vec::with_capacity(warmup_iterations + measured_iterations + 1);
    retained.push(SnapshotCapture::capture(&service));

    for iteration in 0..warmup_iterations {

        prepare_iteration(scenario, &mut samples, iteration);
        let updated_at_ms = timestamp_base_ms + iteration as u64 + 1;
        publish_once(&mut service, scenario, &samples, updated_at_ms);
        retained.push(SnapshotCapture::capture(&service));

    }

    let starting_sequence = service.sequence;
    let mut durations_ns = Vec::with_capacity(measured_iterations);
    let mut elapsed_ns = 0_u64;

    for iteration in 0..measured_iterations {

        let tick = warmup_iterations + iteration;
        prepare_iteration(scenario, &mut samples, tick);
        let updated_at_ms = timestamp_base_ms + tick as u64 + 1;
        let duration_ns = measure_publish(&mut service, scenario, &samples, updated_at_ms);
        elapsed_ns = elapsed_ns.saturating_add(duration_ns);
        durations_ns.push(duration_ns);
        retained.push(SnapshotCapture::capture(&service));

    }

    durations_ns.sort_unstable();
    let final_snapshot = service.snapshot();
    let expected_fresh_publications = measured_iterations as u64;
    let observed_fresh_publications = service.sequence.wrapping_sub(starting_sequence);
    let retained_snapshots_unchanged = retained.iter().all(SnapshotCapture::is_unchanged);
    let retained_generations_are_distinct =
        retained.windows(2).all(|pair| !Arc::ptr_eq(&pair[0].snapshot.players, &pair[1].snapshot.players));
    let expected_snapshot_count = warmup_iterations + measured_iterations + 1;
    let record = serde_json::json!({
        "schema_version": 1,
        "phase": "candidate_reader_retention",
        "scenario": scenario.name(),
        "player_count": player_count,
        "part_count": part_names.len(),
        "subscriber_count": 0,
        "warmup_iterations": warmup_iterations,
        "measured_iterations": measured_iterations,
        "elapsed_ns": elapsed_ns,
        "p50_ns": percentile(&durations_ns, 50),
        "p95_ns": percentile(&durations_ns, 95),
        "p99_ns": percentile(&durations_ns, 99),
        "retained_snapshot_count": retained.len(),
        "expected_retained_snapshot_count": expected_snapshot_count,
        "retained_snapshots_unchanged": retained_snapshots_unchanged,
        "retained_generations_are_distinct": retained_generations_are_distinct,
        "final_sequence": final_snapshot.sequence,
        "final_updated_at_ms": final_snapshot.updated_at_ms,
        "expected_fresh_publications": expected_fresh_publications,
        "observed_fresh_publications": observed_fresh_publications,
        "measured_clone_count": null,
        "measured_clone_count_reason": "clone operations are not instrumented",
        "measured_allocation_count": null,
        "measured_allocation_count_reason": "allocations are not instrumented",
        "measured_sort_count": null,
        "measured_sort_count_reason": "sort operations are not instrumented",
    });
    println!("A7OMIC_PLAYER_PUBLISH_RETENTION_BENCH {record}");

    assert_eq!(retained.len(), expected_snapshot_count);
    assert!(retained_snapshots_unchanged, "every retained snapshot must keep its captured payload and metadata");
    assert!(retained_generations_are_distinct, "each retained update must publish a distinct Arc generation");
    assert_eq!(observed_fresh_publications, expected_fresh_publications);
    assert_eq!(final_snapshot.sequence, warmup_iterations as u64 + measured_iterations as u64);
    assert_eq!(final_snapshot.updated_at_ms, timestamp_base_ms + (warmup_iterations + measured_iterations) as u64);

}
