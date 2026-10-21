use super::*;
use crate::games::bladeball::auto_parry::tests::FakeProcess;

fn attribute_table(process: &FakeProcess, listing: usize, real: bool, target: &[u8; 5]) {

    process.set(0x10038, 0x60000_usize);
    process.set(0x60000, 0x60100_usize);
    process.set(0x60008, 0x60110_usize);
    process.set(0x60100, 0x70000_usize);
    process.set(0x70000, listing);
    process.set(0x70008, listing + 0xb0);
    process.set(listing, 0x80000_usize);
    process.set(0x80008, *b"realBall");
    process.set(0x80018, 8_u64);
    process.set(listing + 0x18, u8::from(real));
    process.set(listing + 0x58, 0x80100_usize);
    process.set(0x80108, *b"target");
    process.set(0x80118, 6_u64);
    process.set(listing + 0x70, *target);
    process.set(listing + 0x80, 5_u64);

}

fn cached_fixture(now: Instant) -> (FakeProcess, CachedBall) {

    let process = FakeProcess::default();
    process.set(0x10000 + offsets::instance::parent(), 0x20000_usize);
    process.set(0x10000 + offsets::base_part::primitive(), 0x30000_usize);
    process.set(0x30000 + offsets::primitive::position(), Vec3 { x: 10.0, y: 0.0, z: 0.0 });
    process.set(0x30000 + offsets::primitive::assembly_linear_velocity(), Vec3 { x: -100.0, y: 0.0, z: 0.0 });
    attribute_table(&process, 0x40000, true, b"local");
    let instance = Instance::new(&process, 0x10000);
    let mut real_cache = None;
    let mut target_cache = None;
    let real_attribute = instance.cached_attribute_address("realBall", &mut real_cache).unwrap();
    let target_attribute = instance.cached_attribute_address("target", &mut target_cache).unwrap();
    assert_eq!(real_attribute, Some(0x40000));
    assert_eq!(target_attribute, Some(0x40058));
    let cached = CachedBall {
        folder: 0x20000,
        address: 0x10000,
        primitive: 0x30000,
        real_attribute,
        real_cache,
        target_attribute,
        target_cache,
        from_attribute: None,
        from_cache: None,
        target_resolved_at: now,
        linear_velocity: None,
        linear_velocity_scanned_at: now,
        name: "ball".into(),
        radius: 1.5,
        validated_at: now,
    };
    (process, cached)

}

#[test]
fn moved_real_marker_does_not_drop_a_still_real_ball() {

    let now = Instant::now();
    let (process, mut cached) = cached_fixture(now);
    attribute_table(&process, 0x50000, true, b"local");
    process.set(0x40018, 0_u8);
    let ball = read_cached_ball(&process, &mut cached, now + Duration::from_millis(1)).unwrap();
    assert!(ball.is_some(), "the retired false slot hid the current true marker");
    assert_eq!(cached.real_attribute, Some(0x50000));

}

#[test]
fn moved_false_marker_cannot_keep_a_decoy_real() {

    let now = Instant::now();
    let (process, mut cached) = cached_fixture(now);
    attribute_table(&process, 0x50000, false, b"local");
    assert!(
        read_cached_ball(&process, &mut cached, now + Duration::from_millis(1)).unwrap().is_none(),
        "the retired true slot kept a current false marker alive"
    );

}

#[test]
fn moved_target_uses_the_current_role_before_the_refresh_timer() {

    let now = Instant::now();
    let (process, mut cached) = cached_fixture(now);
    attribute_table(&process, 0x50000, true, b"enemy");
    let ball = read_cached_ball(&process, &mut cached, now).unwrap().unwrap();
    assert_eq!(ball.target, "enemy", "the old readable target slot was treated as current");
    assert_eq!(cached.target_attribute, Some(0x50058));

}

#[test]
fn current_false_marker_stays_excluded() {

    let now = Instant::now();
    let (process, mut cached) = cached_fixture(now);
    process.set(0x40018, 0_u8);
    assert!(read_cached_ball(&process, &mut cached, now).unwrap().is_none());

}

#[test]
fn detached_ball_is_rejected_before_the_validation_timer() {

    let now = Instant::now();
    let (process, mut cached) = cached_fixture(now);
    process.set(0x10000 + offsets::instance::parent(), 0x90000_usize);
    assert!(read_cached_ball(&process, &mut cached, now).unwrap().is_none());

}

#[test]
fn replaced_primitive_is_rejected_before_the_validation_timer() {

    let now = Instant::now();
    let (process, mut cached) = cached_fixture(now);
    process.set(0x10000 + offsets::base_part::primitive(), 0x90000_usize);
    assert!(read_cached_ball(&process, &mut cached, now).unwrap().is_none());

}

#[test]
fn a_marker_table_change_during_motion_cannot_publish_a_real_ball() {

    struct MovingTable {
        memory: FakeProcess,
        moved: std::sync::atomic::AtomicBool,
    }
    impl ProcessIo for MovingTable {
        fn read_bytes(&self, address: usize, bytes: &mut [u8]) -> Result<(), crate::process::ProcessError> {

            if address == 0x30000 + offsets::primitive::position()
                && !self.moved.swap(true, std::sync::atomic::Ordering::Relaxed)
            {
                attribute_table(&self.memory, 0x50000, false, b"enemy");
            }
            self.memory.read_bytes(address, bytes)

        }
    }
    let now = Instant::now();
    let (memory, mut cached) = cached_fixture(now);
    let process = MovingTable { memory, moved: std::sync::atomic::AtomicBool::new(false) };
    assert!(read_cached_ball(&process, &mut cached, now).unwrap().is_none());

}

#[test]
fn repeated_cached_ball_samples_do_not_enumerate_children() {

    struct Counting {
        memory: FakeProcess,
        children: std::sync::atomic::AtomicUsize,
    }
    impl ProcessIo for Counting {
        fn read_bytes(&self, address: usize, bytes: &mut [u8]) -> Result<(), crate::process::ProcessError> {

            if [0x10000, 0x20000].into_iter().any(|parent| address == parent + offsets::instance::children_start()) {
                self.children.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            self.memory.read_bytes(address, bytes)

        }
    }
    let now = Instant::now();
    let (memory, mut cached) = cached_fixture(now);
    let process = Counting { memory, children: std::sync::atomic::AtomicUsize::new(0) };
    for tick in 0..100 {
        assert!(read_cached_ball(&process, &mut cached, now + Duration::from_micros(tick)).unwrap().is_some());
    }
    assert_eq!(process.children.load(std::sync::atomic::Ordering::Relaxed), 0);

}
