use super::*;

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    fn matrix() -> Mat4 {

        let mut matrix = Mat4::default();
        matrix.data[0] = 1.0;
        matrix.data[5] = 1.0;
        matrix.data[14] = 1.0;
        matrix

    }

    fn identity_rotation() -> Mat3 {

        Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] }

    }

    fn player(address: usize, generation: u64, position: Vec3, velocity: Vec3) -> PlayerData {

        let mut player = PlayerData {
            key: PlayerKey { player_address: address, generation },
            address,
            character_address: address + 1_000,
            health: 100.0,
            max_health: 100.0,
            visible: Some(true),
            distance: position.distance(Vec3::default()),
            position: Some(position),
            root_velocity: Some(velocity),
            updated_at_ms: 1_000,
            sequence: generation,
            ..Default::default()
        };
        player.parts.insert("HumanoidRootPart".to_string(), position);
        player.parts.insert("Head".to_string(), position);
        player.part_addresses.insert("Head".to_string(), address + 100);
        player.part_sizes.insert("Head".to_string(), Vec3 { x: 2.0, y: 1.0, z: 1.0 });
        player.part_rotations.insert("Head".to_string(), identity_rotation());
        player.part_visibility.insert("Head".to_string(), true);
        player

    }

    fn frame(at_ms: u64, players: Vec<PlayerData>) -> CombatFrame {

        let now = Duration::from_millis(at_ms);
        CombatFrame {
            frame_id: at_ms,
            timestamp_qpc: now,
            process: CombatProcessIdentity { pid: 77, generation: 4, image_identity: 9 },
            settings_revision: 3,
            world_sequence: at_ms,
            world_timestamp_qpc: now,
            viewport_generation: 2,
            viewport_anchor_mode: ViewportAnchorMode::Free,
            viewport_timestamp_qpc: now,
            visibility_generation: 4,
            visibility_timestamp_qpc: now,
            render_interval: Duration::from_micros(2_088),
            control_interval: Duration::from_micros(2_088),
            matrix: matrix(),
            bounds: WindowBounds { width: 1_000, height: 1_000, ..Default::default() },
            anchor: Vec2 { x: 500.0, y: 500.0 },
            crosshair_anchor: Vec2 { x: 500.0, y: 500.0 },
            cursor_anchor: Some(Vec2 { x: 500.0, y: 500.0 }),
            camera_position: Vec3::default(),
            camera_forward: Vec3 { x: 0.0, y: 0.0, z: 1.0 },
            camera_address: 500,
            camera_rotation: look_at_rotation(Vec3::default(), Vec3 { x: 0.0, y: 0.0, z: 1.0 }).unwrap(),
            local_position: Vec3::default(),
            ping_ms: Some(40.0),
            ping_timestamp_qpc: Some(now),
            physical_mouse_down: false,
            capabilities: CombatCapabilities::all(),
            physical_events: Arc::from([]),
            players: Arc::from(players),
            target_allowed: None,
            screen_targets_only: false,
            aim_mouse: None,
        }

    }

    fn active() -> ActivationState {

        ActivationState {
            focused: true,
            authenticated: true,
            input_allowed: true,
            menu_open: false,
            aimbot_active: true,
            trigger_active: false,
            silent_active: false,
            activation_epoch: 1,
        }

    }

    #[test]
    fn hypershot_aim_and_silent_skip_lobby_players_in_ffa() {

        let mut lobby = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3::default());
        lobby.control.in_lobby = Some(true);
        let mut enemy = player(20, 1, Vec3 { x: 1.0, y: 0.0, z: 10.0 }, Vec3::default());
        enemy.control.in_lobby = Some(false);
        let sample = frame(1_000, vec![lobby, enemy]);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.team_check = true;
        settings.silent.targeting.team_check = false;
        let aim = TargetingEngine::default().evaluate(&sample, &settings, active());
        assert_eq!(aim.aim.unwrap().key.player_address, 20);
        let silent = TargetingEngine::default().evaluate(
            &sample,
            &settings,
            ActivationState { aimbot_active: false, silent_active: true, ..active() },
        );
        assert_eq!(silent.silent.unwrap().key.player_address, 20);

    }

    #[test]
    fn friend_filter_reaches_every_combat_channel() {

        let mut friend = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3::default());
        friend.control.friend = true;
        let enemy = player(20, 1, Vec3 { x: 1.0, y: 0.0, z: 10.0 }, Vec3::default());
        let sample = frame(1_000, vec![friend, enemy]);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.ignore_friends = true;
        settings.silent.targeting.ignore_friends = true;
        settings.trigger.targeting.ignore_friends = true;

        let aim = TargetingEngine::default().evaluate(&sample, &settings, active());
        assert_eq!(aim.aim.unwrap().key.player_address, 20);

        let silent = TargetingEngine::default().evaluate(
            &sample,
            &settings,
            ActivationState { aimbot_active: false, silent_active: true, ..active() },
        );
        assert_eq!(silent.silent.unwrap().key.player_address, 20);

        let trigger = TargetingEngine::default().evaluate(
            &sample,
            &settings,
            ActivationState { aimbot_active: false, trigger_active: true, ..active() },
        );
        assert_eq!(trigger.trigger.unwrap().key.player_address, 20);

        settings.aimbot.targeting.ignore_friends = false;
        let unfiltered = TargetingEngine::default().evaluate(&sample, &settings, active());
        assert_eq!(unfiltered.aim.unwrap().key.player_address, 10);

    }

    #[test]
    fn hypershot_profile_actor_reaches_every_combat_channel() {

        let mut actor = player(20, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3::default());
        actor.bot = true;
        actor.teammate = true;
        actor.control.profile_actor = true;
        let sample = frame(1_000, vec![actor]);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.render_bots = false;
        settings.aimbot.targeting.team_check = true;
        settings.silent.targeting.render_bots = false;
        settings.silent.targeting.team_check = true;
        settings.trigger.targeting.render_bots = false;
        settings.trigger.targeting.team_check = true;

        let aim = TargetingEngine::default().evaluate(&sample, &settings, active());
        assert_eq!(aim.aim.unwrap().key.player_address, 20);

        let silent = TargetingEngine::default().evaluate(
            &sample,
            &settings,
            ActivationState { aimbot_active: false, silent_active: true, ..active() },
        );
        assert_eq!(silent.silent.unwrap().key.player_address, 20);

        let trigger = TargetingEngine::default().evaluate(
            &sample,
            &settings,
            ActivationState { aimbot_active: false, trigger_active: true, ..active() },
        );
        assert_eq!(trigger.trigger.unwrap().key.player_address, 20);

    }

    #[test]
    fn district_silent_target_skips_a_closer_spectator() {

        let mut spectator = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3::default());
        spectator.team_name = Some("Spectator".to_string());
        let mut killer = player(20, 1, Vec3 { x: 1.0, y: 0.0, z: 10.0 }, Vec3::default());
        killer.team_name = Some("Killer".to_string());
        let mut sample = frame(1_000, vec![spectator, killer]);
        sample.target_allowed = Some(crate::games::violence_district::player_role::can_act);
        let activation = ActivationState { aimbot_active: false, silent_active: true, ..active() };
        let settings = UniversalCombatSettingsV2::default();

        let decision = TargetingEngine::default().evaluate(&sample, &settings, activation);

        assert_eq!(decision.silent.unwrap().key.player_address, 20);
        sample.target_allowed = None;
        let generic = TargetingEngine::default().evaluate(&sample, &settings, activation);
        assert_eq!(generic.silent.unwrap().key.player_address, 10);

    }

    #[test]
    fn vd_aim_keeps_a_valid_target_then_replaces_it_when_it_leaves_the_screen() {

        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.fov.gate_enabled = false;
        let mut engine = TargetingEngine::default();
        for (at, first_x, second_x, expected) in [(1000, 1.0, 2.0, 10), (1200, 2.0, 0.0, 10), (1210, 20.0, 0.0, 20)] {

            let mut sample = frame(
                at,
                vec![
                    player(
                        10,
                        1,
                        Vec3 {
                            x: first_x,
                            y: 0.0,
                            z: 10.0,
                        },
                        Vec3::default(),
                    ),
                    player(
                        20,
                        1,
                        Vec3 {
                            x: second_x,
                            y: 0.0,
                            z: 10.0,
                        },
                        Vec3::default(),
                    ),
                ],
            );
            sample.screen_targets_only = true;
            assert_eq!(
                engine
                    .evaluate(&sample, &settings, active())
                    .aim
                    .unwrap()
                    .key
                    .player_address,
                expected
            );

        }

    }

    #[test]
    fn district_silent_target_rechecks_a_locked_survivor() {

        use crate::services::players::PlayerLifeState;

        for state in [
            PlayerLifeState::Downed,
            PlayerLifeState::Carried,
            PlayerLifeState::Hooked,
            PlayerLifeState::Unknown,
        ] {

            let mut survivor = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3::default());
            survivor.team_name = Some("Survivors".to_string());
            survivor.life_state = PlayerLifeState::Alive;
            let mut sample = frame(1_000, vec![survivor.clone()]);
            sample.target_allowed = Some(crate::games::violence_district::player_role::can_act);
            let activation = ActivationState { aimbot_active: false, silent_active: true, ..active() };
            let settings = UniversalCombatSettingsV2::default();
            let mut engine = TargetingEngine::default();
            assert!(
                engine
                    .evaluate(&sample, &settings, activation)
                    .silent
                    .is_some()
            );

            survivor.life_state = state;
            let mut next = frame(1_010, vec![survivor]);
            next.target_allowed = sample.target_allowed;
            let decision = engine.evaluate(&next, &settings, activation);

            assert!(
                decision.silent.is_none(),
                "retained invalid survivor: {state:?}"
            );
            assert_eq!(decision.drop_reason, Some(CombatDropReason::NoTarget));

        }

    }

    #[test]
    fn prediction_never_changes_current_pose_acquisition() {

        let moving = player(10, 1, Vec3 { x: 0.1, y: 0.0, z: 10.0 }, Vec3 { x: 2.0, y: 0.0, z: 0.0 });
        let still = player(20, 1, Vec3 { x: 1.0, y: 0.0, z: 10.0 }, Vec3::default());
        let frame = frame(1_000, vec![still, moving]);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.fov.radius = 300.0;
        settings.aimbot.targeting.wallcheck = false;
        settings.aimbot.targeting.prediction.enabled = false;
        let mut engine = TargetingEngine::default();

        let base = engine.evaluate(&frame, &settings, active());
        settings.aimbot.targeting.prediction.enabled = true;
        settings.aimbot.targeting.prediction.lead_mode = UniversalLeadMode::ManualTime;
        settings.aimbot.targeting.motion.source = UniversalMotionSource::ReportedVelocity;
        settings.aimbot.targeting.prediction.manual_horizontal_ms = 200.0;
        settings.aimbot.targeting.prediction.manual_vertical_ms = 200.0;
        let predicted = engine.evaluate(&frame, &settings, active());

        assert_eq!(base.target_key(), predicted.target_key());
        assert_eq!(base.target_key().unwrap().player_address, 10);
        assert_ne!(
            base.aim.unwrap().world_point,
            predicted.aim.unwrap().world_point
        );

    }

    #[test]
    fn wallcheck_does_not_aim_past_the_verified_current_point() {

        let target = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3 { x: 20.0, y: 0.0, z: 0.0 });
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.wallcheck = true;
        settings.aimbot.targeting.prediction.enabled = true;
        settings.aimbot.targeting.prediction.lead_mode = UniversalLeadMode::ManualTime;
        settings.aimbot.targeting.prediction.manual_horizontal_ms = 200.0;
        settings.aimbot.targeting.motion.source = UniversalMotionSource::ReportedVelocity;

        let decision = TargetingEngine::default().evaluate(&frame(1_000, vec![target]), &settings, active());
        let aim = decision.aim.unwrap();

        assert_eq!(aim.world_point, aim.current_world_point);
        assert_eq!(decision.telemetry.effective_lead_ms, Some(0.0));

    }

    #[test]
    fn mouse_aim_does_not_follow_prediction_offscreen() {

        let target = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3 { x: 100.0, y: 0.0, z: 0.0 });
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.wallcheck = false;
        settings.aimbot.targeting.motion.source = UniversalMotionSource::ReportedVelocity;
        settings.aimbot.targeting.prediction.enabled = true;
        settings.aimbot.targeting.prediction.lead_mode = UniversalLeadMode::ManualTime;
        settings.aimbot.targeting.prediction.manual_horizontal_ms = 200.0;

        let decision = TargetingEngine::default().evaluate(&frame(1_000, vec![target]), &settings, active());
        let aim = decision.aim.unwrap();

        assert_eq!(aim.world_point, aim.current_world_point);
        assert_eq!(decision.telemetry.effective_lead_ms, Some(0.0));

    }

    #[test]
    fn manual_prediction_uses_milliseconds_exactly() {

        let target = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3 { x: 16.0, y: 4.0, z: 0.0 });
        let base_frame = frame(1_000, vec![target]);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.prediction.enabled = true;
        settings.aimbot.targeting.prediction.lead_mode = UniversalLeadMode::ManualTime;
        settings.aimbot.targeting.motion.source = UniversalMotionSource::ReportedVelocity;
        settings.aimbot.targeting.prediction.manual_horizontal_ms = 200.0;
        settings.aimbot.targeting.prediction.manual_vertical_ms = 100.0;

        let decision = TargetingEngine::default().evaluate(&base_frame, &settings, active());
        let aim = decision.aim.unwrap();

        assert!((aim.world_point.x - 3.2).abs() < 0.0001);
        assert!((aim.world_point.y - 0.4).abs() < 0.0001);
        assert_eq!(decision.telemetry.effective_lead_ms, Some(200.0));

        settings.aimbot.targeting.prediction.motion_model = UniversalMotionModel::Current;
        let current = TargetingEngine::default().evaluate(&base_frame, &settings, active());
        assert_eq!(
            current.aim.unwrap().world_point,
            base_frame.players[0].parts["Head"]
        );

    }

    #[test]
    fn resolver_requires_history_span_ignores_duplicates_and_resets_teleports() {

        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.prediction.enabled = true;
        settings.aimbot.targeting.motion.source = UniversalMotionSource::AutoResolver;
        let mut engine = TargetingEngine::default();
        let mut last = None;

        for index in 0..8u64 {

            let at_ms = 1_000 + index * 12;
            let mut target = player(
                10,
                1,
                Vec3 { x: 16.0 * index as f32 * 0.012, y: 0.0, z: 10.0 },
                Vec3 { x: 16.0, y: 0.0, z: 0.0 },
            );
            target.sequence = index + 1;
            last = Some(engine.evaluate(&frame(at_ms, vec![target]), &settings, active()));
            if index == 0 {

                assert!(last.as_ref().unwrap().telemetry.history_velocity.is_none());
                assert!(last.as_ref().unwrap().telemetry.acceleration.is_none());

            }
            if index == 3 {
                assert!(last.as_ref().unwrap().telemetry.motion_confidence.unwrap() < 0.5);
            }

        }
        let resolved = last.unwrap();
        assert!(resolved.telemetry.motion_confidence.unwrap() >= 0.85);
        assert!(
            (resolved.telemetry.history_velocity.unwrap().x - 16.0).abs() < 0.01,
            "history fit must recover the timestamped velocity"
        );
        assert!(resolved.telemetry.acceleration.is_some());

        let key = resolved.target_key().unwrap();
        let before_duplicate = engine.histories[&key].samples.len();
        let mut duplicate = player(10, 1, Vec3 { x: 500.0, y: 0.0, z: 10.0 }, Vec3::default());
        duplicate.sequence = 8;
        engine.evaluate(&frame(1_090, vec![duplicate]), &settings, active());
        assert_eq!(engine.histories[&key].samples.len(), before_duplicate);

        let mut teleported = player(10, 1, Vec3 { x: 100.0, y: 0.0, z: 10.0 }, Vec3::default());
        teleported.sequence = 9;
        engine.evaluate(&frame(1_100, vec![teleported]), &settings, active());
        assert_eq!(engine.histories[&key].samples.len(), 1);

    }

    #[test]
    fn resolver_recovers_acceleration_rejects_bad_raw_velocity_and_resets_on_respawn() {

        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.prediction.enabled = true;
        settings.aimbot.targeting.prediction.motion_model = UniversalMotionModel::ConstantAcceleration;
        settings.aimbot.targeting.motion.source = UniversalMotionSource::AutoResolver;
        let mut engine = TargetingEngine::default();
        let mut resolved = CombatDecision::default();

        for index in 0..9u64 {

            let seconds = index as f32 * 0.012;
            let mut target = player(
                10,
                1,
                Vec3 { x: 0.5 * 200.0 * seconds * seconds, y: 0.0, z: 10.0 },
                Vec3 { x: -20.0, y: 0.0, z: 0.0 },
            );
            target.sequence = index + 1;
            resolved = engine.evaluate(&frame(1_000 + index * 12, vec![target]), &settings, active());

        }

        assert!(resolved.telemetry.motion_confidence.unwrap() >= 0.85);
        assert!(resolved.telemetry.raw_velocity_rejected);
        assert!(resolved.telemetry.history_velocity.unwrap().x > 0.0);
        assert!(
            (resolved.telemetry.acceleration.unwrap().x - 200.0).abs() < 1.0,
            "quadratic history fit must recover acceleration"
        );

        let old_key = resolved.target_key().unwrap();
        let mut respawned = player(10, 2, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3::default());
        respawned.sequence = 1;
        let fresh = engine.evaluate(&frame(1_120, vec![respawned]), &settings, active());

        assert!(!engine.histories.contains_key(&old_key));
        assert!(fresh.telemetry.history_velocity.is_none());
        assert_eq!(fresh.target_key().unwrap().generation, 2);

    }

    #[test]
    fn projectile_prediction_returns_gravity_compensated_aim_point_or_no_solution() {

        let target = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 100.0 }, Vec3::default());
        let base_frame = frame(1_000, vec![target]);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.fov.gate_enabled = false;
        settings.aimbot.targeting.prediction.enabled = true;
        settings.aimbot.targeting.prediction.motion_model = UniversalMotionModel::Projectile;
        settings.aimbot.targeting.prediction.projectile.available = true;
        settings.aimbot.targeting.prediction.projectile.launch_speed = 100.0;
        settings.aimbot.targeting.prediction.projectile.gravity = 50.0;
        settings.aimbot.targeting.prediction.projectile.max_flight_ms = 2_000.0;
        settings.aimbot.targeting.motion.source = UniversalMotionSource::ReportedVelocity;

        let solved = TargetingEngine::default().evaluate(&base_frame, &settings, active());
        assert!(solved.aim.unwrap().world_point.y > 0.0);
        assert!(solved.telemetry.trajectory_screen_points.len() >= 2);

        settings.aimbot.targeting.prediction.projectile.launch_speed = 1.0;
        let impossible = TargetingEngine::default().evaluate(&base_frame, &settings, active());
        assert_eq!(
            impossible.drop_reason,
            Some(CombatDropReason::ProjectileNoSolution)
        );
        assert!(impossible.aim.is_none());

        settings.aimbot.targeting.prediction.projectile.radius = 101.0;
        let radius_intercept = TargetingEngine::default().evaluate(&base_frame, &settings, active());
        assert!(radius_intercept.aim.is_some());

        let moving = player(20, 1, Vec3 { x: 0.0, y: 0.0, z: 100.0 }, Vec3 { x: 16.0, y: 0.0, z: 0.0 });
        let moving_frame = frame(1_000, vec![moving]);
        settings.aimbot.targeting.prediction.projectile.launch_speed = 200.0;
        settings.aimbot.targeting.prediction.projectile.radius = 0.0;
        settings.aimbot.targeting.prediction.lead_mode = UniversalLeadMode::SnapshotOnly;
        let snapshot = TargetingEngine::default().evaluate(&moving_frame, &settings, active()).aim.unwrap().world_point;
        settings.aimbot.targeting.prediction.lead_mode = UniversalLeadMode::ManualTime;
        settings.aimbot.targeting.prediction.manual_horizontal_ms = 200.0;
        let preled = TargetingEngine::default().evaluate(&moving_frame, &settings, active()).aim.unwrap().world_point;
        assert!(preled.x - snapshot.x > 3.0);

        settings.aimbot.targeting.prediction.projectile.launch_speed = 100.0;
        settings.aimbot.targeting.prediction.projectile.radius = 0.0;
        settings.aimbot.targeting.wallcheck = true;
        let mut unverified_frame = base_frame.clone();
        unverified_frame.capabilities.trajectory = false;
        let unverified = TargetingEngine::default().evaluate(&unverified_frame, &settings, active());
        assert_eq!(
            unverified.drop_reason,
            Some(CombatDropReason::TrajectoryUnverified)
        );

    }

    #[test]
    fn auto_latency_uses_only_verified_network_model_and_fresh_ping() {

        let target = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3 { x: 16.0, y: 0.0, z: 0.0 });
        let frame = frame(2_000, vec![target]);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.prediction.enabled = true;
        settings.aimbot.targeting.prediction.lead_mode = UniversalLeadMode::AutoLatency;
        settings.aimbot.targeting.prediction.network_model = UniversalNetworkModel::ClientEvaluated;
        settings.aimbot.targeting.motion.source = UniversalMotionSource::ReportedVelocity;

        let client = TargetingEngine::default().evaluate(&frame, &settings, active());
        assert!((client.aim.unwrap().world_point.x - 0.32).abs() < 0.0001);
        assert_eq!(client.telemetry.network_ms, Some(20.0));

        settings.aimbot.targeting.prediction.network_model = UniversalNetworkModel::ServerRewind;
        let rewind = TargetingEngine::default().evaluate(&frame, &settings, active());
        assert_eq!(rewind.aim.unwrap().world_point.x, 0.0);
        assert_eq!(rewind.telemetry.network_ms, Some(0.0));

        settings.aimbot.targeting.prediction.network_model = UniversalNetworkModel::ClientEvaluated;
        let mut stale = frame.clone();
        stale.ping_timestamp_qpc = Some(Duration::from_millis(999));
        let stale_ping = TargetingEngine::default().evaluate(&stale, &settings, active());
        assert_eq!(stale_ping.aim.unwrap().world_point.x, 0.0);
        assert_eq!(stale_ping.telemetry.network_ms, Some(0.0));

    }

    #[test]
    fn degree_fov_is_resolution_independent() {

        let target = player(10, 1, Vec3 { x: 1.0, y: 0.0, z: 10.0 }, Vec3::default());
        let mut low = frame(1_000, vec![target.clone()]);
        low.bounds.width = 800;
        low.bounds.height = 600;
        low.anchor = Vec2 { x: 400.0, y: 300.0 };
        let mut high = frame(1_000, vec![target]);
        high.bounds.width = 3_840;
        high.bounds.height = 2_160;
        high.anchor = Vec2 { x: 1_920.0, y: 1_080.0 };
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.fov.unit = UniversalFovUnit::Degrees;
        settings.aimbot.targeting.fov.radius = 6.0;

        let low_decision = TargetingEngine::default().evaluate(&low, &settings, active());
        let high_decision = TargetingEngine::default().evaluate(&high, &settings, active());

        assert_eq!(low_decision.target_key(), high_decision.target_key());
        assert_eq!(
            low_decision.telemetry.fov_metric,
            high_decision.telemetry.fov_metric
        );

    }

    #[test]
    fn each_fov_anchor_selects_from_its_own_screen_origin() {

        let near_crosshair = player(10, 1, Vec3 { x: 1.0, y: 0.0, z: 10.0 }, Vec3::default());
        let near_cursor = player(20, 1, Vec3 { x: 3.0, y: 0.0, z: 10.0 }, Vec3::default());
        let mut frame = frame(1_000, vec![near_cursor, near_crosshair]);
        frame.crosshair_anchor = Vec2 { x: 500.0, y: 500.0 };
        frame.cursor_anchor = Some(Vec2 { x: 650.0, y: 500.0 });
        frame.anchor = frame.cursor_anchor.unwrap();
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.sticky = false;
        settings.aimbot.targeting.fov.radius = 500.0;

        settings.aimbot.targeting.fov.anchor = UniversalFovAnchor::Crosshair;
        let crosshair = TargetingEngine::default().evaluate(&frame, &settings, active());
        settings.aimbot.targeting.fov.anchor = UniversalFovAnchor::Cursor;
        let cursor = TargetingEngine::default().evaluate(&frame, &settings, active());
        settings.aimbot.targeting.fov.anchor = UniversalFovAnchor::Auto;
        let automatic = TargetingEngine::default().evaluate(&frame, &settings, active());

        assert_eq!(crosshair.target_key().unwrap().player_address, 10);
        assert_eq!(cursor.target_key().unwrap().player_address, 20);
        assert_eq!(automatic.target_key(), cursor.target_key());
        assert_eq!(cursor.telemetry.anchor_point, frame.cursor_anchor);

    }

    #[test]
    fn sticky_challenger_uses_margin_and_time_not_frame_count() {

        let first = player(10, 1, Vec3 { x: 0.5, y: 0.0, z: 10.0 }, Vec3::default());
        let challenger = player(20, 1, Vec3 { x: 0.1, y: 0.0, z: 10.0 }, Vec3::default());
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.fov.radius = 500.0;
        let mut engine = TargetingEngine::default();
        let acquired = engine.evaluate(&frame(1_000, vec![first.clone()]), &settings, active());
        assert_eq!(acquired.target_key().unwrap().player_address, 10);

        for at_ms in [1_001, 1_004, 1_008, 1_016, 1_032, 1_064, 1_074] {

            let decision = engine.evaluate(&frame(at_ms, vec![first.clone(), challenger.clone()]), &settings, active());
            assert_eq!(decision.target_key().unwrap().player_address, 10);

        }
        let switched = engine.evaluate(&frame(1_076, vec![first, challenger]), &settings, active());
        assert_eq!(switched.target_key().unwrap().player_address, 20);

    }

    #[test]
    fn non_sticky_physical_mouse_motion_hands_aim_to_the_new_crosshair_target() {

        let near_crosshair = player(10, 1, Vec3 { x: 0.1, y: 0.0, z: 10.0 }, Vec3::default());
        let away_from_crosshair = player(20, 1, Vec3 { x: 5.0, y: 0.0, z: 10.0 }, Vec3::default());
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.fov.radius = 500.0;
        settings.aimbot.targeting.sticky = false;
        let mut engine = TargetingEngine::default();

        let acquired = engine.evaluate(
            &frame(1_000, vec![near_crosshair.clone(), away_from_crosshair.clone()]),
            &settings,
            active(),
        );
        assert_eq!(acquired.target_key().unwrap().player_address, 10);

        let mut moving = frame(1_004, vec![near_crosshair.clone(), away_from_crosshair.clone()]);
        moving.aim_mouse = Some(AimMouse { sequence: 4, moved: true, count_limit: None });
        let handed_off = engine.evaluate(&moving, &settings, active());
        assert!(handed_off.aim.is_none());
        assert!(engine.aim_state.target_lock.is_none());

        let moved_away = player(10, 1, Vec3 { x: 5.0, y: 0.0, z: 10.0 }, Vec3::default());
        let moved_to = player(20, 1, Vec3 { x: 0.1, y: 0.0, z: 10.0 }, Vec3::default());
        let reacquired = engine.evaluate(&frame(1_008, vec![moved_away, moved_to]), &settings, active());
        assert_eq!(reacquired.target_key().unwrap().player_address, 20);

    }

    #[test]
    fn sticky_aim_keeps_its_target_through_physical_mouse_motion() {

        let target = player(10, 1, Vec3 { x: 0.1, y: 0.0, z: 10.0 }, Vec3::default());
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.fov.radius = 500.0;
        settings.aimbot.targeting.sticky = true;
        let mut engine = TargetingEngine::default();

        let acquired = engine.evaluate(&frame(1_000, vec![target.clone()]), &settings, active());
        assert_eq!(acquired.target_key().unwrap().player_address, 10);

        let mut moving = frame(1_004, vec![target]);
        moving.aim_mouse = Some(AimMouse { sequence: 4, moved: true, count_limit: None });
        let retained = engine.evaluate(&moving, &settings, active());

        assert_eq!(retained.target_key().unwrap().player_address, 10);
        assert_eq!(engine.locked_target().unwrap().0.player_address, 10);

    }

    #[test]
    fn stale_snapshot_does_not_forget_the_sticky_target() {

        let locked = player(10, 1, Vec3 { x: 0.1, y: 0.0, z: 10.0 }, Vec3::default());
        let challenger = player(20, 1, Vec3 { x: 0.01, y: 0.0, z: 10.0 }, Vec3::default());
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.fov.radius = 500.0;
        let mut engine = TargetingEngine::default();

        let acquired = engine.evaluate(&frame(1_000, vec![locked.clone()]), &settings, active());
        assert_eq!(acquired.target_key().unwrap().player_address, 10);

        let mut stale = frame(1_100, vec![locked.clone(), challenger.clone()]);
        stale.world_timestamp_qpc = Duration::from_millis(1_000);
        assert_eq!(
            engine.evaluate(&stale, &settings, active()).drop_reason,
            Some(CombatDropReason::WorldStale)
        );

        let resumed = engine.evaluate(&frame(1_104, vec![locked, challenger]), &settings, active());
        assert_eq!(resumed.target_key().unwrap().player_address, 10);

    }

    #[test]
    fn stale_wallcheck_blocks_only_the_channel_that_requires_it() {

        let target = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3::default());
        let mut stale = frame(1_100, vec![target]);
        stale.visibility_timestamp_qpc = Duration::from_millis(1_000);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.wallcheck = true;
        settings.silent.targeting.wallcheck = false;
        let mut engine = TargetingEngine::default();

        assert!(matches!(
            engine.evaluate_channel(
                TargetChannel::Aim,
                &stale,
                &settings.aimbot.targeting,
                1,
                true,
            ),
            Err(CombatDropReason::VisibilityStale)
        ));
        assert!(
            engine
                .evaluate_channel(
                    TargetChannel::Silent,
                    &stale,
                    &settings.silent.targeting,
                    1,
                    false,
                )
                .unwrap()
                .is_some()
        );

    }

    #[test]
    fn wallcheck_acquires_a_visibility_probe_before_aiming() {

        let mut unknown = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3::default());
        unknown.visible = None;
        unknown.part_visibility.clear();
        let mut first_frame = frame(1_000, vec![unknown.clone()]);
        first_frame.visibility_generation = 0;
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.wallcheck = true;
        let mut engine = TargetingEngine::default();

        let first = engine.evaluate(&first_frame, &settings, active());

        assert!(first.aim.is_none());
        assert_eq!(
            engine.locked_target().map(|(key, _)| key.player_address),
            Some(10)
        );

        let mut hidden = unknown;
        hidden.visible = Some(false);
        hidden.part_visibility.insert("Head".to_string(), false);
        let visible = player(20, 1, Vec3 { x: 1.0, y: 0.0, z: 10.0 }, Vec3::default());
        let mut second_frame = frame(1_004, vec![hidden, visible]);
        second_frame.visibility_generation = 1;
        let second = engine.evaluate(&second_frame, &settings, active());

        assert_eq!(second.aim.unwrap().key.player_address, 20);

    }

    #[test]
    fn mouse_aim_does_not_acquire_an_offscreen_target_without_a_fov_gate() {

        let offscreen = player(10, 1, Vec3 { x: 20.0, y: 0.0, z: 10.0 }, Vec3::default());
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.sticky = false;
        settings.aimbot.targeting.fov.gate_enabled = false;

        let decision = TargetingEngine::default().evaluate(&frame(1_000, vec![offscreen]), &settings, active());

        assert!(decision.aim.is_none());

    }

    #[test]
    fn sticky_occlusion_counts_unique_visibility_samples() {

        let visible = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3::default());
        let mut hidden = visible.clone();
        hidden.visible = Some(false);
        hidden.part_visibility.insert("Head".to_string(), false);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.wallcheck = true;
        settings.aimbot.targeting.occlusion_break_ms = 50;
        let mut engine = TargetingEngine::default();

        engine.evaluate(&frame(1_000, vec![visible]), &settings, active());
        assert!(engine.aim_state.target_lock.is_some());

        let mut first_hidden = frame(1_004, vec![hidden.clone()]);
        first_hidden.visibility_generation = 5;
        engine.evaluate(&first_hidden, &settings, active());
        assert!(engine.aim_state.target_lock.is_some());

        let mut repeated_sample = frame(1_008, vec![hidden.clone()]);
        repeated_sample.visibility_generation = 5;
        engine.evaluate(&repeated_sample, &settings, active());
        assert!(engine.aim_state.target_lock.is_some());

        let mut second_sample = frame(1_012, vec![hidden]);
        second_sample.visibility_generation = 6;
        engine.evaluate(&second_sample, &settings, active());
        assert!(engine.aim_state.target_lock.is_none());

    }

    #[test]
    fn sticky_fov_break_timing_is_stable_across_refresh_rates() {

        let inside = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3::default());
        let outside = player(10, 1, Vec3 { x: 1.0, y: 0.0, z: 10.0 }, Vec3::default());
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.fov.radius = 20.0;
        settings.aimbot.targeting.fov.break_scale = 1.25;
        settings.aimbot.targeting.break_dwell_ms = 100;
        let mut observed = Vec::new();

        for rate in [60_u64, 144, 240, 479, 1_000] {

            let mut engine = TargetingEngine::default();
            engine.evaluate(&frame(1_000, vec![inside.clone()]), &settings, active());
            let step_ms = (1_000.0 / rate as f64).ceil() as u64;
            let mut elapsed = 0;
            loop {

                let mut current = frame(1_000 + elapsed, vec![outside.clone()]);
                current.render_interval = Duration::from_secs_f64(1.0 / rate as f64);
                current.control_interval = current.render_interval;
                engine.evaluate(&current, &settings, active());
                if engine.aim_state.target_lock.is_none() {

                    observed.push(elapsed);
                    break;

                }
                elapsed += step_ms;
                assert!(elapsed < 200);

            }

        }
        let minimum = observed.iter().copied().min().unwrap();
        let maximum = observed.iter().copied().max().unwrap();
        assert!(maximum - minimum <= 8, "break timing drift: {observed:?}");

    }

    #[test]
    fn dont_reacquire_waits_for_a_new_activation_epoch() {

        let target = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3::default());
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.dont_reacquire = true;
        let mut engine = TargetingEngine::default();
        let activation = active();

        engine.evaluate(&frame(1_000, vec![target.clone()]), &settings, activation);
        engine.evaluate(&frame(1_004, Vec::new()), &settings, activation);
        let blocked = engine.evaluate(&frame(1_008, vec![target.clone()]), &settings, activation);
        assert!(blocked.aim.is_none());
        assert_eq!(
            engine.aim_state.lock_event,
            Some(CombatLockEvent::ReacquireBlocked)
        );

        let reacquired = engine.evaluate(
            &frame(1_012, vec![target]),
            &settings,
            ActivationState { activation_epoch: 2, ..activation },
        );
        assert!(reacquired.aim.is_some());

    }

    #[test]
    fn stale_or_skewed_frame_fails_closed() {

        let target = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3::default());
        let mut stale = frame(1_000, vec![target]);
        stale.world_timestamp_qpc = Duration::from_millis(900);

        let decision = TargetingEngine::default().evaluate(&stale, &UniversalCombatSettingsV2::default(), active());

        assert!(decision.aim.is_none());
        assert_eq!(decision.drop_reason, Some(CombatDropReason::WorldStale));

    }

    #[test]
    fn completed_world_snapshot_remains_usable_between_roster_scans() {

        let target = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3::default());
        let mut latest = frame(1_000, vec![target]);
        latest.world_timestamp_qpc = Duration::from_millis(940);

        let decision = TargetingEngine::default().evaluate(&latest, &UniversalCombatSettingsV2::default(), active());

        assert!(decision.aim.is_some());
        assert_eq!(decision.drop_reason, None);

    }

    #[test]
    fn deterministic_tie_break_uses_player_key() {

        let high = player(20, 2, Vec3 { x: 0.5, y: 0.0, z: 10.0 }, Vec3::default());
        let low = player(10, 1, Vec3 { x: -0.5, y: 0.0, z: 10.0 }, Vec3::default());
        let frame = frame(1_000, vec![high, low]);

        let decision = TargetingEngine::default().evaluate(&frame, &UniversalCombatSettingsV2::default(), active());

        assert_eq!(decision.target_key().unwrap().player_address, 10);

    }

    #[test]
    fn alive_is_a_hard_gate_even_for_a_legacy_disabled_health_setting() {

        let mut dead = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3::default());
        dead.health = 0.0;
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.health_check = false;

        let decision = TargetingEngine::default().evaluate(&frame(1_000, vec![dead]), &settings, active());

        assert!(decision.aim.is_none());
        assert_eq!(decision.drop_reason, Some(CombatDropReason::NoTarget));

    }

    #[test]
    fn every_target_priority_uses_its_declared_score() {

        let crosshair = player(10, 1, Vec3 { x: 0.1, y: 0.0, z: 20.0 }, Vec3::default());
        let close = player(20, 1, Vec3 { x: 1.0, y: 0.0, z: 5.0 }, Vec3::default());
        let mut low_health = player(30, 1, Vec3 { x: 2.0, y: 0.0, z: 15.0 }, Vec3::default());
        low_health.health = 10.0;
        let players = vec![crosshair, close, low_health];
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.sticky = false;
        settings.aimbot.targeting.fov.gate_enabled = false;
        settings.aimbot.targeting.weights =
            crate::settings::UniversalScoreWeights { fov: 0.0, distance: 1.0, health: 0.0 };

        for (priority, expected) in [
            (UniversalTargetPriority::ClosestToCrosshair, 10),
            (UniversalTargetPriority::ClosestDistance, 20),
            (UniversalTargetPriority::LowestHealth, 30),
            (UniversalTargetPriority::Composite, 20),
        ] {

            settings.aimbot.targeting.priority = priority;
            let decision = TargetingEngine::default().evaluate(&frame(1_000, players.clone()), &settings, active());
            assert_eq!(decision.target_key().unwrap().player_address, expected);

        }

    }

    #[test]
    fn manual_priority_wins_and_manual_ignore_is_a_hard_gate() {

        let close = player(10, 1, Vec3 { x: 0.1, y: 0.0, z: 10.0 }, Vec3::default());
        let mut marked = player(20, 1, Vec3 { x: 3.0, y: 0.0, z: 20.0 }, Vec3::default());
        marked.control.priority = true;
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.sticky = false;
        settings.aimbot.targeting.fov.gate_enabled = false;

        let priority = TargetingEngine::default().evaluate(
            &frame(1_000, vec![close.clone(), marked.clone()]),
            &settings,
            active(),
        );
        assert_eq!(priority.target_key().unwrap().player_address, 20);

        marked.control.priority = false;
        marked.control.ignored = true;
        let ignored = TargetingEngine::default().evaluate(&frame(1_000, vec![close, marked]), &settings, active());
        assert_eq!(ignored.target_key().unwrap().player_address, 10);

    }

    #[test]
    fn hit_part_methods_are_exact_visible_and_activation_locked() {

        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.sticky = false;
        let mut target = player(10, 1, Vec3 { x: 0.5, y: 0.0, z: 10.0 }, Vec3::default());
        target.parts.insert("Head".to_string(), Vec3 { x: 2.0, y: 0.0, z: 10.0 });

        let mut missing = target.clone();
        missing.parts.remove("Head");
        let rejected = TargetingEngine::default().evaluate(&frame(1_000, vec![missing]), &settings, active());
        assert!(rejected.aim.is_none());

        settings.aimbot.targeting.hit_part_mode = UniversalHitPartMode::ClosestPart;
        let closest = TargetingEngine::default().evaluate(&frame(1_000, vec![target.clone()]), &settings, active());
        assert_eq!(
            closest.aim.unwrap().part,
            UniversalAimPart::HumanoidRootPart
        );

        settings.aimbot.targeting.hit_part_mode = UniversalHitPartMode::ClosestVisiblePart;
        target.part_visibility.insert("HumanoidRootPart".to_string(), false);
        target.part_visibility.insert("Head".to_string(), true);
        let visible = TargetingEngine::default().evaluate(&frame(1_000, vec![target.clone()]), &settings, active());
        assert_eq!(visible.aim.unwrap().part, UniversalAimPart::Head);

        settings.aimbot.targeting.hit_part_mode = UniversalHitPartMode::RandomLocked;
        let mut engine = TargetingEngine::default();
        let first = engine.evaluate(&frame(1_000, vec![target.clone()]), &settings, active()).aim.unwrap().part;
        let second = engine.evaluate(&frame(1_004, vec![target]), &settings, active()).aim.unwrap().part;
        assert_eq!(first, second);

    }

    #[test]
    fn fixed_parts_accept_r6_aliases_without_changing_the_logical_part() {

        let mut target = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3::default());
        target.parts.insert("Torso".to_string(), Vec3 { x: 0.0, y: 0.0, z: 10.0 });
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.fixed_part = UniversalAimPart::UpperTorso;

        let decision = TargetingEngine::default().evaluate(&frame(1_000, vec![target]), &settings, active());

        assert_eq!(decision.aim.unwrap().part, UniversalAimPart::UpperTorso);

    }

    #[test]
    fn exponential_smoothing_is_refresh_rate_invariant() {

        let error = 20.0;
        let once = smooth_scalar(error, Duration::from_millis(16), UniversalSmoothingMethod::Exponential, 90.0, 720.0);
        let mut remaining = error;
        for _ in 0..4 {
            remaining -=
                smooth_scalar(remaining, Duration::from_millis(4), UniversalSmoothingMethod::Exponential, 90.0, 720.0);
        }

        assert!((once - (error - remaining)).abs() < 0.0001);

    }

    #[test]
    fn every_smoothing_contract_is_stable_from_sixty_to_one_thousand_hertz() {

        let rates = [60u32, 144, 240, 479, 1_000];
        let mut exponential_results = Vec::new();
        let mut spring_results = Vec::new();
        let mut constant_results = Vec::new();
        for rate in rates {

            let interval = Duration::from_secs_f64(1.0 / f64::from(rate));
            assert_eq!(
                smooth_scalar(20.0, interval, UniversalSmoothingMethod::Snap, 90.0, 720.0,),
                20.0
            );

            let mut exponential_error = 20.0;
            let mut spring_error = 20.0;
            let mut spring_velocity = 0.0;
            let mut constant_error = 1_000.0;
            for _ in 0..rate {

                exponential_error -=
                    smooth_scalar(exponential_error, interval, UniversalSmoothingMethod::Exponential, 90.0, 720.0);
                let spring_step = critical_spring_step(spring_error, &mut spring_velocity, interval, 90.0);
                assert!(spring_step.signum() == spring_error.signum() || spring_step == 0.0);
                assert!(spring_step.abs() <= spring_error.abs());
                spring_error -= spring_step;
                constant_error -=
                    smooth_scalar(constant_error, interval, UniversalSmoothingMethod::ConstantRate, 90.0, 720.0);

            }
            exponential_results.push(20.0 - exponential_error);
            spring_results.push(20.0 - spring_error);
            constant_results.push(1_000.0 - constant_error);

        }
        for results in [exponential_results, spring_results, constant_results] {

            let minimum = results.iter().copied().fold(f32::INFINITY, f32::min);
            let maximum = results.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            assert!(maximum - minimum < 0.05, "refresh-rate drift: {results:?}");

        }

    }

    #[test]
    fn precise_trigger_shape_uses_part_rotation() {

        let target = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3::default());
        let mut straight = frame(1_000, vec![target.clone()]);
        straight.anchor = Vec2 { x: 540.0, y: 500.0 };
        let straight_hit = predicted_shape_test(
            &straight.players[0],
            UniversalAimPart::Head,
            Vec3 { x: 0.0, y: 0.0, z: 10.0 },
            &straight,
            UniversalTriggerHitTest::SelectedPart,
            UniversalTriggerPrecision::PreciseOnly,
            straight.anchor,
            1.0,
            0.0,
        )
        .unwrap();
        assert!(straight_hit.contains);
        assert!(!straight_hit.approximate);

        let mut rotated_target = target;
        rotated_target
            .part_rotations
            .insert("Head".to_string(), Mat3 { data: [0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0] });
        let mut rotated = frame(1_000, vec![rotated_target]);
        rotated.anchor = straight.anchor;
        let rotated_hit = predicted_shape_test(
            &rotated.players[0],
            UniversalAimPart::Head,
            Vec3 { x: 0.0, y: 0.0, z: 10.0 },
            &rotated,
            UniversalTriggerHitTest::SelectedPart,
            UniversalTriggerPrecision::PreciseOnly,
            rotated.anchor,
            1.0,
            0.0,
        )
        .unwrap();
        assert!(!rotated_hit.contains);
        assert!(!rotated_hit.approximate);

    }

    #[test]
    fn projected_obb_rejects_empty_corners_of_its_screen_aabb() {

        let mut target = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3::default());
        let diagonal = std::f32::consts::FRAC_1_SQRT_2;
        target.part_rotations.insert(
            "Head".to_string(),
            Mat3 {
                data: [diagonal, -diagonal, 0.0, diagonal, diagonal, 0.0, 0.0, 0.0, 1.0],
            },
        );
        let mut frame = frame(1_000, vec![target]);
        let shape = projected_part_bounds(
            &frame.players[0],
            "Head",
            frame.players[0].parts["Head"],
            &frame,
            1.0,
            UniversalTriggerPrecision::PreciseOnly,
        )
        .unwrap();
        frame.anchor = shape.minimum;

        let tested = predicted_shape_test(
            &frame.players[0],
            UniversalAimPart::Head,
            frame.players[0].parts["Head"],
            &frame,
            UniversalTriggerHitTest::SelectedPart,
            UniversalTriggerPrecision::PreciseOnly,
            frame.anchor,
            1.0,
            0.0,
        )
        .unwrap();

        assert!(shape.hull_len >= 4);
        assert!(!tested.contains);
        assert!(
            screen_distance(
                frame.anchor,
                closest_point_on_projected_shape(frame.anchor, &shape).unwrap()
            ) > 1.0
        );

    }

    #[test]
    fn trigger_precision_fails_closed_or_marks_fallback() {

        let mut target = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3::default());
        target.part_rotations.clear();
        let frame = frame(1_000, vec![target]);
        let strict = predicted_shape_test(
            &frame.players[0],
            UniversalAimPart::Head,
            frame.players[0].parts["Head"],
            &frame,
            UniversalTriggerHitTest::SelectedPart,
            UniversalTriggerPrecision::PreciseOnly,
            frame.anchor,
            1.0,
            0.0,
        );
        let fallback = predicted_shape_test(
            &frame.players[0],
            UniversalAimPart::Head,
            frame.players[0].parts["Head"],
            &frame,
            UniversalTriggerHitTest::SelectedPart,
            UniversalTriggerPrecision::AllowApproximate,
            frame.anchor,
            1.0,
            0.0,
        )
        .unwrap();

        assert!(strict.is_none());
        assert!(fallback.contains);
        assert!(fallback.approximate);
        assert!(!has_precise_parts(&frame.players));

    }

    #[test]
    fn telemetry_exposes_the_predicted_selected_shape() {

        let frame = frame(1_000, vec![player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            )]);

        let decision = TargetingEngine::default().evaluate(&frame, &UniversalCombatSettingsV2::default(), active());

        let minimum = decision.telemetry.selected_shape_min.unwrap();
        let maximum = decision.telemetry.selected_shape_max.unwrap();
        assert!(minimum.x < maximum.x);
        assert!(minimum.y < maximum.y);
        assert!(decision.telemetry.selected_shape_points.len() >= 4);
        assert!(!decision.telemetry.approximate_shape);

    }

    #[test]
    fn trigger_fov_uses_the_closest_point_on_the_current_shape() {

        let target = player(10, 1, Vec3 { x: 1.2, y: 0.0, z: 10.0 }, Vec3::default());
        let mut settings = UniversalCombatSettingsV2::default();
        settings.trigger.targeting.fov.radius = 20.0;
        let mut activation = active();
        activation.aimbot_active = false;
        activation.trigger_active = true;

        let decision = TargetingEngine::default().evaluate(&frame(1_000, vec![target]), &settings, activation);

        assert_eq!(decision.telemetry.target_player_address, Some(10));
        assert!(decision.telemetry.fov_metric.unwrap() <= 20.0);

    }

    #[test]
    fn air_override_survives_apex_and_exits_after_stable_landing() {

        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.fixed_part = UniversalAimPart::Head;
        settings.aimbot.targeting.air_part_enabled = true;
        settings.aimbot.targeting.air_part = UniversalAimPart::HumanoidRootPart;
        let mut engine = TargetingEngine::default();

        let jumping = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3 { x: 0.0, y: 7.0, z: 0.0 });
        let airborne = engine.evaluate(&frame(1_000, vec![jumping]), &settings, active());
        assert_eq!(
            airborne.aim.unwrap().part,
            UniversalAimPart::HumanoidRootPart
        );

        let apex = player(10, 1, Vec3 { x: 0.0, y: 1.0, z: 10.0 }, Vec3::default());
        let apex_decision = engine.evaluate(&frame(1_050, vec![apex]), &settings, active());
        assert_eq!(
            apex_decision.aim.unwrap().part,
            UniversalAimPart::HumanoidRootPart
        );

        for at_ms in [1_100, 1_199] {

            let landing = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3::default());
            let decision = engine.evaluate(&frame(at_ms, vec![landing]), &settings, active());
            assert_eq!(
                decision.aim.unwrap().part,
                UniversalAimPart::HumanoidRootPart
            );

        }
        let landed = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3::default());
        let grounded = engine.evaluate(&frame(1_200, vec![landed]), &settings, active());
        assert_eq!(grounded.aim.unwrap().part, UniversalAimPart::Head);

    }

    #[test]
    fn adapter_grounded_state_overrides_velocity_fallback() {

        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.fixed_part = UniversalAimPart::Head;
        settings.aimbot.targeting.air_part_enabled = true;
        settings.aimbot.targeting.air_part = UniversalAimPart::HumanoidRootPart;
        let mut target = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3 { x: 0.0, y: 100.0, z: 0.0 });
        target.grounded = Some(true);

        let decision = TargetingEngine::default().evaluate(&frame(1_000, vec![target]), &settings, active());

        assert_eq!(decision.aim.unwrap().part, UniversalAimPart::Head);

    }

    #[test]
    fn trigger_phase_advances_only_after_trigger_dispatch_receipt() {

        let target = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3::default());
        let frame = frame(1_000, vec![target]);
        let settings = UniversalCombatSettingsV2::default();
        let activation = ActivationState {
            focused: true,
            authenticated: true,
            input_allowed: true,
            trigger_active: true,
            activation_epoch: 1,
            ..Default::default()
        };
        let mut engine = TargetingEngine::default();

        let ready = engine.evaluate(&frame, &settings, activation);
        assert_eq!(
            ready.telemetry.trigger_phase,
            Some(UniversalTriggerPhase::Ready)
        );
        assert_eq!(ready.trigger.unwrap().action, TriggerAction::Press);
        engine.record_dispatch(&ready, Some(CombatInputOwner::PhysicalReplay), true, 0.1);
        assert_eq!(engine.trigger_runtime.phase, UniversalTriggerPhase::Ready);
        engine.record_dispatch(&ready, Some(CombatInputOwner::Trigger), true, 0.1);
        assert_eq!(engine.trigger_runtime.phase, UniversalTriggerPhase::Fired);

        let mut release_frame = frame.clone();
        release_frame.frame_id = 2;
        release_frame.world_sequence = 2;
        release_frame.timestamp_qpc = Duration::from_millis(1_004);
        release_frame.world_timestamp_qpc = release_frame.timestamp_qpc;
        release_frame.viewport_timestamp_qpc = release_frame.timestamp_qpc;
        release_frame.visibility_timestamp_qpc = release_frame.timestamp_qpc;
        let release = engine.evaluate(&release_frame, &settings, activation);
        assert_eq!(release.trigger.unwrap().action, TriggerAction::Release);
        engine.record_dispatch(&release, Some(CombatInputOwner::Trigger), true, 0.1);
        assert_eq!(
            engine.trigger_runtime.phase,
            UniversalTriggerPhase::Cooldown
        );

    }

    #[test]
    fn trigger_dwell_restarts_when_the_projected_shape_changes() {

        let mut settings = UniversalCombatSettingsV2::default();
        settings.trigger.delay_min_ms = 100;
        settings.trigger.delay_max_ms = 100;
        let activation = ActivationState {
            focused: true,
            authenticated: true,
            input_allowed: true,
            trigger_active: true,
            activation_epoch: 1,
            ..Default::default()
        };
        let mut engine = TargetingEngine::default();
        let target = player(10, 1, Vec3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3::default());

        let first = engine.evaluate(&frame(1_000, vec![target.clone()]), &settings, activation);
        assert!(first.trigger.is_none());
        assert_eq!(engine.trigger_phase(), UniversalTriggerPhase::Dwelling);

        let mut changed = target;
        changed.part_sizes.insert("Head".to_string(), Vec3 { x: 2.5, y: 1.0, z: 1.0 });
        let changed_frame = engine.evaluate(&frame(1_050, vec![changed.clone()]), &settings, activation);
        assert!(changed_frame.trigger.is_none());

        let too_soon = engine.evaluate(&frame(1_101, vec![changed.clone()]), &settings, activation);
        assert!(too_soon.trigger.is_none());
        let ready = engine.evaluate(&frame(1_151, vec![changed]), &settings, activation);
        assert_eq!(ready.trigger.unwrap().action, TriggerAction::Press);

    }

    #[test]
    fn random_trigger_delay_is_bounded_and_seeded_per_acquisition() {

        let settings = crate::settings::UniversalTriggerSettings {
            delay_mode: UniversalTriggerDelayMode::RandomRange,
            delay_min_ms: 20,
            delay_max_ms: 80,
            ..Default::default()
        };
        let key = PlayerKey { player_address: 10, generation: 3 };
        let first = trigger_delay_ms(&settings, key, 9, 1);
        let repeated = trigger_delay_ms(&settings, key, 9, 1);
        let second = trigger_delay_ms(&settings, key, 9, 2);

        assert_eq!(first, repeated);
        assert!((20..=80).contains(&first));
        assert!((20..=80).contains(&second));
        assert_ne!(first, second);

    }

    #[test]
    fn hot_path_budget_for_thirty_two_players_and_eighteen_parts() {

        const __parts: [&str; 18] = [
            "Head",
            "HumanoidRootPart",
            "UpperTorso",
            "LowerTorso",
            "LeftUpperArm",
            "LeftLowerArm",
            "LeftHand",
            "RightUpperArm",
            "RightLowerArm",
            "RightHand",
            "LeftUpperLeg",
            "LeftLowerLeg",
            "LeftFoot",
            "RightUpperLeg",
            "RightLowerLeg",
            "RightFoot",
            "Torso",
            "Left Arm",
        ];

        let players = (0..32usize)
            .map(|index| {

                let position = Vec3 {
                    x: (index as f32 - 15.5) * 0.12,
                    y: 0.0,
                    z: 30.0 + index as f32 * 0.05,
                };
                let mut target = player(10_000 + index * 1_000, 1, position, Vec3::default());
                for (part_index, name) in __parts.iter().enumerate() {

                    let part_position = Vec3 {
                        x: position.x + (part_index % 3) as f32 * 0.04,
                        y: position.y + part_index as f32 * 0.07,
                        z: position.z,
                    };
                    target.parts.insert((*name).to_string(), part_position);
                    target.part_addresses.insert((*name).to_string(), target.address + 100 + part_index);
                    target.part_sizes.insert((*name).to_string(), Vec3 { x: 1.0, y: 1.0, z: 1.0 });
                    target.part_rotations.insert((*name).to_string(), identity_rotation());
                    target.part_visibility.insert((*name).to_string(), true);

                }
                target

            })
            .collect::<Vec<_>>();
        let mut frame = frame(1_000, players);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.sticky = false;
        settings.aimbot.targeting.fov.gate_enabled = false;
        settings.aimbot.targeting.wallcheck = false;
        settings.silent.targeting.sticky = false;
        settings.silent.targeting.fov.gate_enabled = false;
        settings.silent.targeting.wallcheck = false;
        settings.trigger.targeting.sticky = false;
        settings.trigger.targeting.fov.gate_enabled = false;
        settings.trigger.targeting.wallcheck = false;
        settings.trigger.hit_test = UniversalTriggerHitTest::WholeAvatar;
        settings.trigger.precision = UniversalTriggerPrecision::PreciseOnly;
        settings.trigger.delay_min_ms = 1_000;
        settings.trigger.delay_max_ms = 1_000;
        let activation = ActivationState {
            focused: true,
            authenticated: true,
            input_allowed: true,
            aimbot_active: true,
            trigger_active: true,
            silent_active: true,
            activation_epoch: 1,
            ..Default::default()
        };
        let mut engine = TargetingEngine::default();

        let mut samples = Vec::with_capacity(2_000);
        for index in 0..2_128u64 {

            let now = Duration::from_micros(1_000_000 + index * 2_088);
            frame.frame_id = index + 1;
            frame.world_sequence = index + 1;
            frame.timestamp_qpc = now;
            frame.world_timestamp_qpc = now;
            frame.viewport_timestamp_qpc = now;
            frame.visibility_timestamp_qpc = now;
            frame.visibility_generation = index + 1;
            let started = std::time::Instant::now();
            let decision = engine.evaluate(&frame, &settings, activation);
            std::hint::black_box(decision);
            if index >= 128 {
                samples.push(started.elapsed().as_secs_f64() * 1_000.0);
            }

        }
        samples.sort_by(f64::total_cmp);
        let p95 = samples[samples.len() * 95 / 100];
        let p99 = samples[samples.len() * 99 / 100];
        let maximum = *samples.last().unwrap();
        let p95_budget = 0.5;
        let p99_budget = 1.0;

        eprintln!("combat hot path: p95={p95:.3}ms p99={p99:.3}ms max={maximum:.3}ms");
        assert!(
            p95 <= p95_budget,
            "p95 {p95:.3} ms exceeded {p95_budget} ms"
        );
        assert!(
            p99 <= p99_budget,
            "p99 {p99:.3} ms exceeded {p99_budget} ms"
        );
        assert!(p99 < 16.0, "p99 {p99:.3} ms exposed a cadence plateau");

    }

    #[test]
    fn one_hundred_thousand_extreme_frames_never_emit_non_finite_output() {

        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.sticky = false;
        settings.aimbot.targeting.fov.gate_enabled = false;
        settings.aimbot.targeting.range = 2_000_000.0;
        settings.aimbot.targeting.prediction.enabled = true;
        settings.aimbot.targeting.prediction.lead_mode = UniversalLeadMode::AutoLatency;
        settings.aimbot.targeting.motion.source = UniversalMotionSource::AutoResolver;
        let mut engine = TargetingEngine::default();
        let mut seed = 0xA70C_1C5E_D15C_A11Eu64;

        for index in 0..100_000u64 {

            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let signed = |bits: u64, scale: f32| {

                let unit = ((bits >> 16) as u32) as f32 / u32::MAX as f32;
                (unit * 2.0 - 1.0) * scale

            };
            let position = Vec3 {
                x: signed(seed, 1_000_000.0),
                y: signed(seed.rotate_left(21), 1_000_000.0),
                z: 1.0 + signed(seed.rotate_left(42), 999_999.0).abs(),
            };
            let velocity = Vec3 {
                x: signed(seed.rotate_left(7), 300.0),
                y: signed(seed.rotate_left(29), 300.0),
                z: signed(seed.rotate_left(51), 300.0),
            };
            let at_ms = 1_000 + index.saturating_mul(2);
            let mut generated = frame(at_ms, vec![player(10, 1, position, velocity)]);
            generated.world_sequence = index + 1;
            generated.frame_id = index + 1;
            let decision = engine.evaluate(&generated, &settings, active());
            if let Some(aim) = decision.aim {

                assert!(finite_vec3(aim.world_point));
                assert!(finite_vec2(aim.screen_point));

            }
            for value in [
                decision.telemetry.fov_metric,
                decision.telemetry.capture_age_ms,
                decision.telemetry.dispatch_ms,
                decision.telemetry.network_ms,
                decision.telemetry.effective_lead_ms,
                decision.telemetry.motion_confidence,
            ]
            .into_iter()
            .flatten()
            {
                assert!(value.is_finite());
            }

        }

    }
}
