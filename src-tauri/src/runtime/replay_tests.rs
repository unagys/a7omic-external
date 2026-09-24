use std::time::Duration;

use super::RuntimeCadence;

#[derive(Clone, Copy, Debug, Default)]
struct FakeClock {
    now: Duration,
}

impl FakeClock {
    fn advance_to(&mut self, deadline: Duration) {
        self.now = deadline.max(self.now);
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct ViewportReplaySample {
    generation: u64,
    captured_at: Duration,
    cursor_x: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct WorldReplaySample {
    generation: u64,
    captured_at: Duration,
}

#[derive(Debug, Default)]
struct ReplayGameHost {
    viewport: ViewportReplaySample,
    world: WorldReplaySample,
}

impl ReplayGameHost {
    fn sample_viewport(&mut self, now: Duration) {
        self.viewport.generation = self.viewport.generation.wrapping_add(1).max(1);
        self.viewport.captured_at = now;
        self.viewport.cursor_x += 1.0;
    }

    fn sample_world(&mut self, now: Duration) {
        self.world.generation = self.world.generation.wrapping_add(1).max(1);
        self.world.captured_at = now;
    }
}

#[derive(Debug, Default)]
struct FakeInputDispatcher {
    ages: Vec<Duration>,
}

impl FakeInputDispatcher {
    fn dispatch(&mut self, created_at: Duration, now: Duration) {
        self.ages.push(now.saturating_sub(created_at));
    }
}

#[derive(Debug, Default)]
struct FakeRenderer {
    presents: Vec<Duration>,
}

impl FakeRenderer {
    fn present(&mut self, now: Duration) {
        self.presents.push(now);
    }
}

#[derive(Debug)]
struct ReplayResult {
    frame: Duration,
    presents: Vec<Duration>,
    intent_ages: Vec<Duration>,
    world_ages: Vec<Duration>,
    final_aim_error: f64,
}

fn run_all_features(refresh_hz: f32) -> ReplayResult {
    let cadence = RuntimeCadence::for_refresh_hz(refresh_hz);
    let frame = cadence.render_interval();
    let mut clock = FakeClock::default();
    let mut host = ReplayGameHost::default();
    let mut input = FakeInputDispatcher::default();
    let mut renderer = FakeRenderer::default();
    let end = Duration::from_secs(2);
    let mut next_render = Duration::ZERO;
    let mut next_control = Duration::ZERO;
    let mut next_world = Duration::ZERO;
    let mut world_ages = Vec::new();
    let mut aim_error = 1_000.0_f64;

    while clock.now < end {
        let next = next_render.min(next_control).min(next_world);
        clock.advance_to(next);
        if clock.now >= next_world {
            host.sample_world(clock.now);
            next_world += cadence.control_interval(false, true, false, None);
        }
        if clock.now >= next_control {
            let created_at = clock.now;
            let age = clock.now.saturating_sub(host.world.captured_at);
            world_ages.push(age);
            input.dispatch(created_at, clock.now);
            let dt = cadence
                .control_interval(false, true, false, None)
                .as_secs_f64();
            let alpha = 1.0 - (1.0 - 0.08_f64).powf(dt / 0.004);
            aim_error *= 1.0 - alpha;
            next_control += cadence.control_interval(false, true, false, None);
        }
        if clock.now >= next_render {
            host.sample_viewport(clock.now);
            renderer.present(clock.now);
            next_render += frame;
        }
    }

    ReplayResult {
        frame,
        presents: renderer.presents,
        intent_ages: input.ages,
        world_ages,
        final_aim_error: aim_error,
    }
}

#[test]
fn fake_clock_all_features_matrix_has_no_frame_plateau_or_stale_intent() {
    let mut final_errors = Vec::new();
    for refresh_hz in [60.0, 144.0, 240.0, 479.0] {
        let replay = run_all_features(refresh_hz);
        let maximum_gap = replay
            .presents
            .windows(2)
            .map(|frames| frames[1].saturating_sub(frames[0]))
            .max()
            .unwrap_or_default();
        assert!(maximum_gap <= replay.frame.saturating_mul(2));
        assert!(
            replay
                .intent_ages
                .iter()
                .all(|age| *age <= replay.frame.saturating_mul(2))
        );
        assert!(
            replay
                .world_ages
                .iter()
                .all(|age| *age <= replay.frame.saturating_mul(4))
        );
        final_errors.push(replay.final_aim_error);
    }

    let minimum = final_errors.iter().copied().fold(f64::INFINITY, f64::min);
    let maximum = final_errors.iter().copied().fold(0.0_f64, f64::max);
    assert!(maximum - minimum < 0.02);
}

#[test]
fn urgent_bladeball_replay_queue_latency_stays_below_one_millisecond() {
    let cadence = RuntimeCadence::for_refresh_hz(479.0);
    let urgent = cadence.control_interval(true, false, false, Some(20.0));
    let edges = [
        Duration::from_micros(1),
        Duration::from_micros(249),
        Duration::from_micros(501),
        Duration::from_micros(999),
    ];
    let mut latencies = edges
        .into_iter()
        .map(|edge| {
            let ticks = edge.as_nanos().div_ceil(urgent.as_nanos());
            urgent.saturating_mul(ticks.min(u32::MAX as u128) as u32) - edge
        })
        .collect::<Vec<_>>();
    latencies.sort_unstable();

    assert!(latencies[latencies.len() - 1] <= Duration::from_millis(1));
}

#[test]
fn roster_scan_never_runs_inside_the_present_loop() {
    let presentation = include_str!("presentation.rs");

    assert!(presentation.contains("active.request_player_scan(settings.as_ref())"));
    assert!(!presentation.contains("active.update_players(settings.as_ref())"));
}

#[test]
fn realtime_esp_motion_is_worker_backed_and_not_round_robin() {
    let cache = [
        include_str!("session/player_cache/cache.rs"),
        include_str!("session/player_cache/cache/workers.rs"),
        include_str!("session/player_cache/cache/motion.rs"),
    ]
    .join("\n");

    assert!(cache.contains("struct MotionWorker"));
    assert!(cache.contains("motion_worker.request"));
    assert!(!cache.contains("next_motion_player"));
    assert!(!cache.contains("fn refresh_positions_with"));
}

#[test]
fn realtime_esp_motion_reuses_primitive_addresses_for_every_target() {
    let cache = [
        include_str!("session/player_cache/cache.rs"),
        include_str!("session/player_cache/cache/workers.rs"),
        include_str!("session/player_cache/cache/motion.rs"),
    ]
    .join("\n");

    assert!(cache.contains("struct MotionPrimitiveCache"));
    assert!(cache.contains("struct PrimitiveMotion"));
    assert!(!cache.contains("Instance::new(process, *address).position()"));
}
