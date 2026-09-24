use std::collections::HashMap;
use std::sync::Mutex;

use bytemuck::bytes_of;

use super::*;

struct FakeProcess {
    bytes: Mutex<HashMap<usize, u8>>,
}

impl FakeProcess {
    fn set<T: bytemuck::Pod>(&self, address: usize, value: T) {
        let mut memory = self.bytes.lock().unwrap();
        for (index, byte) in bytes_of(&value).iter().enumerate() {
            memory.insert(address + index, *byte);
        }
    }
}

impl ProcessIo for FakeProcess {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
        let memory = self.bytes.lock().unwrap();
        for (index, byte) in buffer.iter_mut().enumerate() {
            *byte = *memory.get(&(address + index)).unwrap_or(&0);
        }
        Ok(())
    }
}

#[test]
fn resolves_direct_visual_engine_chain_until_services() {
    let fake = FakeProcess {
        bytes: Mutex::new(HashMap::new()),
    };
    let base = 0x100;
    fake.set(base + offsets::fake_data_model::pointer(), 0x200usize);
    fake.set(
        0x200 + offsets::fake_data_model::real_data_model(),
        0x400usize,
    );
    fake.set(base + offsets::visual_engine::pointer(), 0x800usize);

    let result = resolve_addresses(&fake, base);
    assert!(result.is_err());
}

#[test]
fn reads_stats_item_metric_value() {
    let fake = FakeProcess {
        bytes: Mutex::new(HashMap::new()),
    };
    let item = 0x1000;
    fake.set(item + offsets::stats_item::value(), 42.5_f64);

    assert_eq!(read_metric(&fake, item), Some(42.5));
    assert_eq!(read_metric(&fake, 0), None);

    fake.set(item + offsets::stats_item::value(), 15_u64);
    assert_eq!(read_metric(&fake, item), Some(15.0));

    fake.set(item + offsets::stats_item::value(), 239.75_f32);
    assert_eq!(read_metric(&fake, item), Some(239.75));
}

#[test]
fn normalizes_local_player_ping_to_milliseconds() {
    assert!((normalize_ping_ms(0.081).unwrap() - 81.0).abs() < 0.001);
    assert!((normalize_ping_ms(81.0).unwrap() - 81.0).abs() < 0.001);
    assert_eq!(normalize_ping_ms(0.0), None);
}

#[test]
fn disabled_ranked_tracking_does_not_scan_player_attributes() {
    struct UnreadableProcess;
    impl ProcessIo for UnreadableProcess {
        fn read_bytes(&self, _: usize, _: &mut [u8]) -> Result<(), ProcessError> {
            panic!("disabled ranked tracking must not read the process");
        }
    }
    let process = UnreadableProcess;
    assert_eq!(
        read_ranked_elo(&process, Instance::new(&process, 0x1000), false),
        None
    );
}

#[test]
fn anti_phantom_destination_stops_one_and_a_half_studs_from_the_ball() {
    assert_eq!(
        engine::anti_phantom_destination(
            Vec3 {
                x: 10.0,
                y: 5.0,
                z: 0.0,
            },
            Vec3 {
                x: 14.0,
                y: 5.0,
                z: 0.0,
            },
        ),
        Some(Vec3 {
            x: 11.5,
            y: 5.0,
            z: 0.0,
        })
    );
    assert_eq!(
        engine::anti_phantom_destination(Vec3::default(), Vec3::default()),
        None
    );
}

#[test]
fn frame_counter_tracks_a_drop_within_half_a_second() {
    let started = std::time::Instant::now();
    let mut tracker = engine::FrameRateTracker::default();

    assert_eq!(tracker.update(0x100, 1_000, started), None);
    for sample in 1..=4 {
        let fps = tracker.update(
            0x100,
            1_000 + sample * 12,
            started + std::time::Duration::from_millis(sample as u64 * 100),
        );
        if sample < 4 {
            assert_eq!(fps, None);
        } else {
            assert!((fps.unwrap() - 120.0).abs() < 0.01);
        }
    }

    for sample in 5..=9 {
        let counter = 1_048 + (sample - 4) * 6;
        let fps = tracker
            .update(
                0x100,
                counter,
                started + std::time::Duration::from_millis(sample as u64 * 100),
            )
            .unwrap();
        if sample == 9 {
            assert!((fps - 60.0).abs() < 0.01);
        }
    }
}

#[test]
fn frame_counter_stays_available_when_sampling_jitters() {
    let started = std::time::Instant::now();
    let mut tracker = engine::FrameRateTracker::default();

    assert_eq!(tracker.update(0x100, 10_000, started), None);
    for (millis, counter) in [(125, 10_015), (250, 10_030), (375, 10_045)] {
        assert_eq!(
            tracker.update(
                0x100,
                counter,
                started + std::time::Duration::from_millis(millis)
            ),
            None,
        );
    }
    assert!(
        tracker
            .update(
                0x100,
                10_061,
                started + std::time::Duration::from_millis(510)
            )
            .is_some()
    );
}

#[test]
#[ignore = "requires one live authorized Roblox target"]
fn attaches_live_target_and_resolves_offsets() {
    let mut session = EngineSession::attach(crate::auth_services::AuthService::new(
        crate::auth_services::AuthControl::default(),
    ))
    .expect("live target should attach");
    let mut settings = AppSettings::default();
    settings.esp.enabled = true;
    settings.esp.ability_esp = true;

    session
        .update_players(&settings)
        .expect("live player cache should update");
    let bounds = session
        .process
        .client_bounds()
        .expect("live target should have client bounds");
    let frame = session
        .build_frame(&settings, bounds)
        .expect("live ESP frame should build");

    assert_eq!(frame.width, bounds.width);
    assert_eq!(frame.height, bounds.height);
    assert!(
        !session.services.players.snapshot().players.is_empty(),
        "live player cache is empty"
    );
    assert!(
        !frame.commands.is_empty(),
        "live ESP frame has no draw commands"
    );
}

#[test]
#[ignore = "requires one live authorized Roblox target"]
fn reports_the_live_foreground_gate() {
    let session = EngineSession::attach(crate::auth_services::AuthService::new(
        crate::auth_services::AuthControl::default(),
    ))
    .expect("live target should attach");
    println!(
        "live focus gate: focused={}, pid={}",
        session.process.should_show_overlay(),
        session.process.pid,
    );
}

#[test]
#[ignore = "requires one live authorized Blade Ball target"]
fn reads_live_ball_and_workspace_without_input() {
    let mut session = EngineSession::attach(crate::auth_services::AuthService::new(
        crate::auth_services::AuthControl::default(),
    ))
    .expect("live target should attach");
    session.update_metrics();
    let settings = AutoParrySettings::default();
    let telemetry = session
        .update_auto_parry(
            &settings,
            FeatureActivity::default(),
            false,
            4.0,
            std::time::Instant::now(),
        )
        .expect("live ball state should be readable");
    let workspace = session
        .scan_workspace()
        .expect("live workspace should be readable");
    let frame_settings = AppSettings {
        ball_stats: BallStatsSettings {
            targeting: true,
            speed: true,
            peak_speed: true,
            distance: true,
            dot: true,
            curve_check: true,
            ..Default::default()
        },
        ..Default::default()
    };
    let bounds = session
        .process
        .client_bounds()
        .expect("live target should have client bounds");
    let frame = session
        .build_frame(&frame_settings, bounds)
        .expect("live Ball Stats frame should build");

    println!("telemetry: {telemetry:#?}");
    println!("workspace: {:#?}", workspace.summary);
    for node in workspace
        .nodes
        .iter()
        .filter(|node| node.path.starts_with("Workspace/Balls"))
    {
        println!("ball node: {node:#?}");
    }
    assert!(telemetry.real_ball, "real ball was not selected");
    assert!(telemetry.ball_name.is_some(), "ball name is missing");
    assert!(workspace.summary.total_nodes > 1_000);
    assert!(workspace.summary.real_balls >= 1);
    assert_eq!(frame.commands.len(), 6);
}

#[test]
#[ignore = "requires one live authorized Blade Ball target"]
fn traces_live_auto_parry_without_input() {
    let mut session = EngineSession::attach(crate::auth_services::AuthService::new(
        crate::auth_services::AuthControl::default(),
    ))
    .expect("live target should attach");
    let settings = AutoParrySettings {
        enabled: true,
        accuracy: 1.050_707,
        ..Default::default()
    };
    let activity = FeatureActivity {
        auto_parry: true,
        humanizer: false,
        auto_curve: false,
        ..Default::default()
    };
    let started = std::time::Instant::now();
    let mut last = String::new();
    let mut real_ball_samples = 0_u64;
    let mut local_target_samples = 0_u64;
    let mut hard_deadlines = 0_u64;

    while started.elapsed() < std::time::Duration::from_secs(15) {
        session.update_metrics();
        let telemetry = session
            .update_auto_parry(&settings, activity, false, 5.0, std::time::Instant::now())
            .expect("live telemetry should remain readable");
        real_ball_samples += u64::from(telemetry.real_ball);
        local_target_samples += u64::from(telemetry.local_target);
        hard_deadlines += u64::from(telemetry.would_fire);
        let state = format!(
            "{}|{}",
            telemetry.target.as_deref().unwrap_or("none"),
            telemetry.decision,
        );
        if state != last && (telemetry.local_target || telemetry.decision == "input_blocked") {
            println!("live parry trace: {telemetry:#?}");
            last = state;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    println!(
        "live shadow summary: {real_ball_samples} real-ball samples, {local_target_samples} local-target samples, {hard_deadlines} hard deadlines"
    );
}

#[test]
#[ignore = "requires one live authorized Blade Ball target and sends one parry input"]
fn fires_one_live_auto_parry() {
    let mut session = EngineSession::attach(crate::auth_services::AuthService::new(
        crate::auth_services::AuthControl::default(),
    ))
    .expect("live target should attach");
    let settings = AutoParrySettings {
        enabled: true,
        accuracy: 1.050_707,
        parry_type: crate::settings::ParryType::Keyboard,
        game_parry_key: 70,
        ..Default::default()
    };
    let activity = FeatureActivity {
        auto_parry: true,
        humanizer: false,
        auto_curve: false,
        ..Default::default()
    };
    let started = std::time::Instant::now();

    while started.elapsed() < std::time::Duration::from_secs(10) {
        session.update_metrics();
        let telemetry = session
            .update_auto_parry(&settings, activity, true, 4.0, std::time::Instant::now())
            .expect("live auto parry should remain readable");
        if telemetry.decision == "fired" {
            println!("live input receipt: {telemetry:#?}");
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(4));
    }

    panic!("live predictor did not dispatch a parry within ten seconds");
}
