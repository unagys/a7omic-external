use super::*;
use crate::games::bladeball::auto_parry::tests::{FakeProcess, generation::return_fixture};
use crate::process::ProcessError;
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Default)]
struct CountReads {
    memory: FakeProcess,
    reads: Mutex<HashMap<usize, usize>>,
}

impl ProcessIo for CountReads {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        *self.reads.lock().unwrap().entry(address).or_default() += 1;
        self.memory.read_bytes(address, buffer)

    }
}

impl CountReads {
    fn count(&self, address: usize) -> usize {

        self.reads.lock().unwrap().get(&address).copied().unwrap_or_default()

    }

    fn child(&self, parent: usize, child: usize) {

        self.memory.set(parent + offsets::instance::children_start(), parent + 0x1000);
        self.memory.set(parent + 0x1000, parent + 0x1100);
        self.memory.set(parent + 0x1000 + offsets::instance::children_end(), parent + 0x1110);
        self.memory.set(parent + 0x1100, child);
        self.memory.set(child + offsets::instance::parent(), parent);
        self.memory.set(child + offsets::instance::name_container(), child + 0x2000);
        self.memory.set(child + 0x2000 + offsets::instance::name(), *b"Runtime");
        self.memory.set(child + 0x2000 + offsets::instance::name() + offsets::misc::string_length(), 7_u64);

    }
}

#[test]
fn missing_ball_parent_waits_before_retrying_workspace() {

    let process = CountReads::default();
    let now = Instant::now();
    let mut cache = ReadCache::default();
    for tick in 0..2_000 {
        assert!(
            cache
                .read_ball(
                    &process,
                    0x10000,
                    Some("local"),
                    now + Duration::from_micros(tick * 100)
                )
                .unwrap()
                .is_none()
        );
    }
    assert_eq!(
        process.count(0x10000 + offsets::instance::children_start()),
        1
    );
    cache.read_ball(&process, 0x10000, Some("local"), now + cache_validation).unwrap();
    assert_eq!(
        process.count(0x10000 + offsets::instance::children_start()),
        2
    );

}

#[test]
fn empty_ball_parent_does_not_enumerate_on_every_control_tick() {

    let process = CountReads::default();
    process.memory.set(0x20000 + offsets::instance::parent(), 0x10000_usize);
    let now = Instant::now();
    let mut cache = ReadCache {
        workspace: 0x10000,
        balls_folder: Some(0x20000),
        ..Default::default()
    };
    for tick in 0..160 {
        assert!(
            cache
                .read_ball(
                    &process,
                    0x10000,
                    Some("local"),
                    now + Duration::from_micros(tick * 100)
                )
                .unwrap()
                .is_none()
        );
    }
    assert_eq!(
        process.count(0x20000 + offsets::instance::children_start()),
        1
    );
    cache.read_ball(&process, 0x10000, Some("local"), now + other_target_scan).unwrap();
    assert_eq!(
        process.count(0x20000 + offsets::instance::children_start()),
        2
    );

}

#[test]
fn cached_parent_uses_parent_reads_and_recovers_after_replacement() {

    let process = CountReads::default();
    process.child(0x10000, 0x20000);
    let now = Instant::now();
    let mut cached = CachedChild::default();
    for tick in 0..2_000 {
        assert_eq!(
            cached
                .resolve(
                    &process,
                    0x10000,
                    "Runtime",
                    now + Duration::from_micros(tick * 100)
                )
                .unwrap()
                .address,
            0x20000
        );
    }
    assert_eq!(
        process.count(0x10000 + offsets::instance::children_start()),
        1
    );
    process.memory.set(0x20000 + offsets::instance::parent(), 0_usize);
    process.child(0x10000, 0x30000);
    assert_eq!(
        cached
            .resolve(
                &process,
                0x10000,
                "Runtime",
                now + Duration::from_millis(200)
            )
            .unwrap()
            .address,
        0x30000
    );
    assert_eq!(
        process.count(0x10000 + offsets::instance::children_start()),
        2
    );
    assert!(cached.resolve(&process, 0, "Runtime", now).is_none());

}

#[test]
fn missing_phantom_marker_waits_before_reading_runtime_children_again() {

    let process = CountReads::default();
    let now = Instant::now();
    let runtime = Instance::new(&process, 0x20000);
    let mut cache = PhantomCache::default();
    for tick in 0..2_000 {
        assert!(!phantom_active(
            &process,
            Some(runtime),
            &mut cache,
            now + Duration::from_micros(tick * 100),
        ));
    }
    assert_eq!(process.count(0x20000 + offsets::instance::children_start()), 1);
    assert!(!phantom_active(&process, Some(runtime), &mut cache, now + cache_validation));
    assert_eq!(process.count(0x20000 + offsets::instance::children_start()), 2);

}

#[test]
fn disabled_signals_do_not_read_any_hierarchy() {

    let process = CountReads::default();
    let mut cache = ReadCache::default();
    cache.read_signals(&process, 0x10000, 0x20000, 0x30000, FeatureActivity::default(), Instant::now());
    assert!(process.reads.lock().unwrap().is_empty());

}

#[test]
fn singularity_only_does_not_scan_workspace_runtime_or_alive() {

    let process = CountReads::default();
    let mut cache = ReadCache::default();
    cache.read_signals(
        &process,
        0x10000,
        0x20000,
        0x30000,
        FeatureActivity { singularity_detection: true, ..Default::default() },
        Instant::now(),
    );
    assert_eq!(
        process.count(0x10000 + offsets::instance::children_start()),
        0
    );
    assert_eq!(
        process.count(0x20000 + offsets::instance::children_start()),
        1
    );
    assert_eq!(
        process.count(0x30000 + offsets::instance::children_start()),
        0
    );

}

#[test]
fn missing_cooldown_parent_waits_instead_of_resolving_every_tick() {

    let process = CountReads::default();
    let now = Instant::now();
    let mut cache = CooldownCache::default();
    for tick in 0..2_000 {
        assert_eq!(
            cache
                .read(&process, 0x10000, now + Duration::from_micros(tick * 100))
                .0,
            CooldownState::Unknown
        );
    }
    assert_eq!(
        process.count(0x10000 + offsets::instance::children_start()),
        1
    );
    cache.read(&process, 0x10000, now + cooldown_cache_validation);
    assert_eq!(
        process.count(0x10000 + offsets::instance::children_start()),
        2
    );

}

#[test]
fn pulse_reads_only_the_selected_character_without_roster_traversal() {

    let process = CountReads::default();
    process.child(0x10000, 0x20000);
    process.memory.set(0x22000 + offsets::instance::name(), *b"Alive");
    process.memory.set(0x22000 + offsets::instance::name() + offsets::misc::string_length(), 5_u64);
    process.child(0x20000, 0x30000);
    process.child(0x30000, 0x40000);
    process.memory.set(0x42000 + offsets::instance::name(), *b"Pulsed");
    process.memory.set(0x42000 + offsets::instance::name() + offsets::misc::string_length(), 6_u64);
    let mut cache = ReadCache::default();
    let signals = cache.read_signals(
        &process,
        0x10000,
        0x50000,
        0x60000,
        FeatureActivity {
            pulse_detection: true,
            pulse_model: Some(0x30000),
            ..Default::default()
        },
        Instant::now(),
    );
    assert!(signals.pulse);
    assert_eq!(
        process.count(0x10000 + offsets::instance::children_start()),
        0
    );
    assert_eq!(
        process.count(0x20000 + offsets::instance::children_start()),
        0
    );
    assert_eq!(
        process.count(0x30000 + offsets::instance::children_start()),
        1
    );

}

#[test]
fn multiple_balls_share_one_child_list_per_scan() {

    let now = Instant::now();
    let (memory, mut engine) = return_fixture(now, 30.0, 1, 1.0);
    let process = CountReads { memory, ..Default::default() };
    process.memory.set(0xa000 + 0x18, *b"other");
    process.memory.set(0x6000 + offsets::instance::children_start(), 0x21000_usize);
    process.memory.set(0x21000, 0x22000_usize);
    process.memory.set(0x21000 + offsets::instance::children_end(), 0x22020_usize);
    process.memory.set(0x22000, 0x7000_usize);
    process.memory.set(0x22010, 0x30000_usize);
    engine.cache.ball_candidates.insert(0x7000, engine.cache.ball.clone().unwrap());
    assert_eq!(
        engine
            .cache
            .read_ball(&process, 0x1000, Some("local"), now)
            .unwrap()
            .unwrap()
            .address,
        0x7000
    );
    assert_eq!(
        process.count(0x6000 + offsets::instance::children_start()),
        1
    );

}
