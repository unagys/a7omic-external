#![allow(non_upper_case_globals)]
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use crate::shared::math::{Mat3, Vec3};

use super::*;

fn sample_time(id: u64) -> SampleTime {

    static base: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let at = *base.get_or_init(Instant::now) + std::time::Duration::from_nanos(id);

    SampleTime { id, at, unix_ms: id }

}

const player_counts: [usize; 5] = [1, 8, 16, 32, 64];
const scenarios: [Scenario; 3] = [
    Scenario::DirectPublication,
    Scenario::ChangingMotion,
    Scenario::UnchangedValuedFreshMotion,
];
const part_names: [&str; 6] = [
    "head",
    "humanoid_root_part",
    "upper_torso",
    "lower_torso",
    "left_foot",
    "right_foot",
];
const warmup_iterations: usize = 32;
const measured_iterations: usize = 128;
const timestamp_base_ms: u64 = 1_000_000;

#[path = "publication_retention_bench.rs"]
mod retention;

#[derive(Clone, Copy)]
enum Scenario {
    DirectPublication,
    ChangingMotion,
    UnchangedValuedFreshMotion,
}

impl Scenario {
    fn name(self) -> &'static str {

        match self {

            Self::DirectPublication => "direct_publication",
            Self::ChangingMotion => "changing_motion",
            Self::UnchangedValuedFreshMotion => "unchanged_valued_fresh_motion",

        }

    }
}

#[test]
#[ignore = "manual PlayerService publication benchmark"]
fn player_publish_benchmark() {

    for scenario in scenarios {
        for player_count in player_counts {
            measure_scenario(scenario, player_count);
        }
    }

}

fn measure_scenario(scenario: Scenario, player_count: usize) {

    let (mut service, mut samples) = fixture(player_count);
    for iteration in 0..warmup_iterations {

        prepare_iteration(scenario, &mut samples, iteration);
        publish_once(&mut service, scenario, &samples, timestamp_base_ms + iteration as u64 + 1);

    }

    let old_snapshot = service.snapshot();
    let old_snapshot_sequence = old_snapshot.sequence;
    let old_snapshot_updated_at_ms = old_snapshot.updated_at_ms;
    let old_snapshot_players = old_snapshot.players.to_vec();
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

    }

    durations_ns.sort_unstable();
    let final_snapshot = service.snapshot();
    let expected_sampled_at_ms = if matches!(scenario, Scenario::DirectPublication) {
        old_snapshot_updated_at_ms
    } else {
        timestamp_base_ms + (warmup_iterations + measured_iterations) as u64
    };
    let expected_fresh_publications = measured_iterations as u64;
    let observed_fresh_publications = service.sequence.wrapping_sub(starting_sequence);
    let old_snapshot_unchanged = old_snapshot.sequence == old_snapshot_sequence
        && old_snapshot.updated_at_ms == old_snapshot_updated_at_ms
        && old_snapshot.players.as_ref() == old_snapshot_players.as_slice();
    let new_snapshot_replaced_old = !Arc::ptr_eq(&old_snapshot.players, &final_snapshot.players);
    let record = serde_json::json!({
        "schema_version": 1,
        "scenario": scenario.name(),
        "player_count": player_count,
        "part_count": part_names.len(),
        "payload_description": concat!(
            "parts=[head,humanoid_root_part,upper_torso,lower_torso,left_foot,right_foot]; ",
            "maps=visibility(true),position(i,i+0.25,-i),address(character+0x100+i),rotation(zero),size(1,1,1); ",
            "name=player-{index:02} (9 bytes),display_name=Player {index:02} (9 bytes),",
            "ability=dash (4 bytes),tool=training_sword (14 bytes)"
        ),
        "subscriber_count": 0,
        "warmup_iterations": warmup_iterations,
        "measured_iterations": measured_iterations,
        "elapsed_ns": elapsed_ns,
        "p50_ns": percentile(&durations_ns, 50),
        "p95_ns": percentile(&durations_ns, 95),
        "p99_ns": percentile(&durations_ns, 99),
        "final_sequence": final_snapshot.sequence,
        "final_updated_at_ms": final_snapshot.updated_at_ms,
        "expected_fresh_publications": expected_fresh_publications,
        "observed_fresh_publications": observed_fresh_publications,
        "publication_count_basis": "PlayerService sequence delta during measured iterations",
        "sampling_age_basis": "oldest tracked player capture time; publication alone does not resample",
        "changing_motion_basis": "all six part positions change; root position matches its part entry; rotations stay fixed",
        "old_snapshot_unchanged": old_snapshot_unchanged,
        "new_snapshot_replaced_old": new_snapshot_replaced_old,
        "measured_clone_count": null,
        "measured_clone_count_reason": "clone operations are not instrumented",
        "measured_sort_count": null,
        "measured_sort_count_reason": "sort operations are not instrumented",
        "measured_allocation_count": null,
        "measured_allocation_count_reason": "allocations are not instrumented",
    });
    println!("A7OMIC_PLAYER_PUBLISH_BENCH {record}");

    assert_eq!(
        observed_fresh_publications,
        expected_fresh_publications,
        "each measured iteration must publish one fresh snapshot"
    );
    assert!(old_snapshot_unchanged, "a retained snapshot must remain immutable");
    assert_eq!(final_snapshot.sequence, service.sequence);
    assert_eq!(final_snapshot.updated_at_ms, expected_sampled_at_ms);
    if !matches!(scenario, Scenario::DirectPublication) {
        assert!(new_snapshot_replaced_old, "fresh motion must preserve the retained payload");
    }

}

fn fixture(player_count: usize) -> (PlayerService, Vec<PlayerMotionSample>) {

    let mut service = PlayerService::default();
    service.indices = HashMap::with_capacity(player_count);
    let mut players = Vec::with_capacity(player_count);
    let mut samples = Vec::with_capacity(player_count);

    for player_index in 0..player_count {

        let player = player_snapshot(player_index);
        samples.push(motion_sample(&player));
        service.indices.insert(player.key.player_address, player_index);
        players.push(player);

    }
    service.snapshot.players = Arc::from(players);

    (service, samples)

}

fn player_snapshot(player_index: usize) -> PlayerSnapshot {

    let player_address = 0x1_0000 + player_index;
    let character_address = 0x2_0000 + player_index;
    let parts = part_positions();
    let position = parts.get("humanoid_root_part").copied();

    PlayerSnapshot {
        key: PlayerKey { player_address, generation: 1 },
        user_id: Some(player_index as u64 + 1_000),
        address: character_address,
        character_address,
        parts_generation: 1,
        name: format!("player-{player_index:02}"),
        display_name: format!("Player {player_index:02}"),

        teammate: player_index % 2 == 0,
        bot: false,

        health: 100.0,
        max_health: 100.0,
        forcefield: false,
        grounded: Some(false),
        visible: Some(true),
        part_visibility: part_names.iter().map(|name| ((*name).to_string(), true)).collect(),

        staff_signal: false,
        equipped_ability: Some("dash".to_string()),
        ability_ready: true,
        parry_ready: true,
        equipped_tool: Some("training_sword".to_string()),

        distance: Some(25.0),
        position,
        root_velocity: Some(Vec3::default()),

        parts,
        part_addresses: part_names
            .iter()
            .enumerate()
            .map(|(part_index, name)| {

                (
                    (*name).to_string(),
                    character_address + 0x100 + part_index,
                )

            })
            .collect(),
        part_rotations: part_rotations(),
        part_sizes: part_names.iter().map(|name| {

                (
                    (*name).to_string(),
                    Vec3 {
                        x: 1.0,
                        y: 1.0,
                        z: 1.0,
                    },
                )

            }).collect(),
        updated_at_ms: 0,
        sample_time: Some(sample_time(0)),
        sequence: 0,
    }

}

fn motion_sample(player: &PlayerSnapshot) -> PlayerMotionSample {

    let parts = player
        .parts
        .iter()
        .map(|(name, position)| {

            let rotation = player.part_rotations.get(name).copied();
            (name.clone(), PlayerPartMotion { position: Some(*position), rotation })

        })
        .collect();

    PlayerMotionSample {
        key: player.key,
        character_address: player.character_address,
        parts_generation: player.parts_generation,
        position: player.position,
        root_velocity: player.root_velocity,
        distance: player.distance,
        parts,
        rotations_requested: true,
    }

}

fn part_positions() -> HashMap<String, Vec3> {

    part_names
        .iter()
        .enumerate()
        .map(|(index, name)| {

            let value = index as f32;
            ((*name).to_string(), Vec3 { x: value, y: value + 0.25, z: -value })

        })
        .collect()

}

fn part_rotations() -> HashMap<String, Mat3> {

    part_names.iter().map(|name| ((*name).to_string(), Mat3::default())).collect()

}

fn prepare_iteration(scenario: Scenario, samples: &mut [PlayerMotionSample], tick: usize) {

    if !matches!(scenario, Scenario::ChangingMotion) {
        return;
    }

    for (player_index, sample) in samples.iter_mut().enumerate() {

        let value = (tick + player_index) as f32;
        sample.root_velocity = Some(Vec3 { x: value * 0.01, y: 0.0, z: 0.0 });
        for (part_index, name) in part_names.iter().enumerate() {
            sample.parts.get_mut(*name).expect("fixture contains every benchmark part").position =
                Some(Vec3 { x: value + part_index as f32, y: value * 0.5, z: -value });
        }
        sample.position = sample.parts["humanoid_root_part"].position;

    }

}

fn publish_once(service: &mut PlayerService, scenario: Scenario, samples: &[PlayerMotionSample], updated_at_ms: u64) {

    let updated_at_ms = std::hint::black_box(updated_at_ms);
    match scenario {

        Scenario::DirectPublication => {

            service.sequence = service.sequence.wrapping_add(1);
            service.publish(updated_at_ms);

        }
        Scenario::ChangingMotion | Scenario::UnchangedValuedFreshMotion => {
            service.commit_motion(std::hint::black_box(samples), sample_time(updated_at_ms));
        }

    }
    std::hint::black_box(service.sequence);

}

fn measure_publish(
    service: &mut PlayerService,
    scenario: Scenario,
    samples: &[PlayerMotionSample],
    updated_at_ms: u64,
) -> u64 {

    let updated_at_ms = std::hint::black_box(updated_at_ms);
    let samples = std::hint::black_box(samples);
    let sample_time = sample_time(updated_at_ms);
    let duration_ns = match scenario {

        Scenario::DirectPublication => {

            let started_at = Instant::now();
            service.sequence = service.sequence.wrapping_add(1);
            service.publish(updated_at_ms);
            started_at.elapsed().as_nanos()

        }
        Scenario::ChangingMotion | Scenario::UnchangedValuedFreshMotion => {

            let started_at = Instant::now();
            service.commit_motion(samples, sample_time);
            started_at.elapsed().as_nanos()

        }

    };
    std::hint::black_box(service.sequence);
    u64::try_from(duration_ns).expect("one publication duration must fit in u64 nanoseconds")

}

fn percentile(sorted_durations_ns: &[u64], percentage: usize) -> u64 {

    let rank = (sorted_durations_ns.len() * percentage).div_ceil(100);
    sorted_durations_ns[rank.saturating_sub(1)]

}
