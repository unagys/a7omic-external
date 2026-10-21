use super::*;

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::collections::HashMap;
    use std::sync::Arc;

    use super::*;
    use crate::settings::{UniversalCombatOutputMode, UniversalCombatSettingsV2, UniversalRedirectHoldMode};

    #[derive(Clone, Debug, PartialEq)]
    enum Operation {
        Move(i32, i32),
        Button(bool),
        WriteVec3(usize, Vec3),
        WriteMat3(usize, Mat3),
    }

    struct FakeBackend {
        identity: CombatProcessIdentity,
        revision: u64,
        now: Duration,
        operations: Vec<Operation>,
        usize_values: HashMap<usize, usize>,
        vec3_values: HashMap<usize, Vec3>,
        mat3_values: HashMap<usize, Mat3>,
        fail_write: bool,
        vec3_write_attempts: usize,
        vec3_read_failures_after_write: Cell<usize>,
        fail_button: bool,
        button_failures_remaining: usize,
        button_attempts: usize,
    }

    impl Default for FakeBackend {
        fn default() -> Self {

            Self {
                identity: CombatProcessIdentity { pid: 77, generation: 4, image_identity: 9 },
                revision: 3,
                now: Duration::from_millis(1_000),
                operations: Vec::new(),
                usize_values: HashMap::new(),
                vec3_values: HashMap::new(),
                mat3_values: HashMap::new(),
                fail_write: false,
                vec3_write_attempts: 0,
                vec3_read_failures_after_write: Cell::new(0),
                fail_button: false,
                button_failures_remaining: 0,
                button_attempts: 0,
            }

        }
    }

    impl CombatDispatchBackend for FakeBackend {
        fn process_identity(&self) -> CombatProcessIdentity {

            self.identity

        }

        fn settings_revision(&self) -> u64 {

            self.revision

        }

        fn now_qpc(&self) -> Duration {

            self.now

        }

        fn send_mouse_move(&mut self, x: i32, y: i32) -> Result<(), String> {

            self.operations.push(Operation::Move(x, y));
            Ok(())

        }

        fn send_mouse_button(&mut self, pressed: bool) -> Result<(), String> {

            self.button_attempts = self.button_attempts.saturating_add(1);
            if self.button_failures_remaining > 0 {

                self.button_failures_remaining -= 1;
                return Err("button failed".to_string());

            }
            if self.fail_button {
                return Err("button failed".to_string());
            }
            self.operations.push(Operation::Button(pressed));
            Ok(())

        }

        fn read_usize(&self, address: usize) -> Result<usize, String> {

            self.usize_values.get(&address).copied().ok_or_else(|| "missing usize".to_string())

        }

        fn read_vec3(&self, address: usize) -> Result<Vec3, String> {

            let remaining = self.vec3_read_failures_after_write.get();
            if self.vec3_write_attempts > 0 && remaining > 0 {

                self.vec3_read_failures_after_write.set(remaining - 1);
                return Err("vec3 read failed".to_string());

            }
            self.vec3_values.get(&address).copied().ok_or_else(|| "missing vec3".to_string())

        }

        fn write_vec3(&mut self, address: usize, value: Vec3) -> Result<(), String> {

            self.vec3_write_attempts = self.vec3_write_attempts.saturating_add(1);
            if self.fail_write {
                return Err("write failed".to_string());
            }
            self.vec3_values.insert(address, value);
            self.operations.push(Operation::WriteVec3(address, value));
            Ok(())

        }

        fn read_mat3(&self, address: usize) -> Result<Mat3, String> {

            self.mat3_values.get(&address).copied().ok_or_else(|| "missing mat3".to_string())

        }

        fn write_mat3(&mut self, address: usize, value: Mat3) -> Result<(), String> {

            if self.fail_write {
                return Err("write failed".to_string());
            }
            self.mat3_values.insert(address, value);
            self.operations.push(Operation::WriteMat3(address, value));
            Ok(())

        }
    }

    fn frame(events: &[PhysicalButtonEvent]) -> CombatFrame {

        let mut player = PlayerData {
            key: PlayerKey { player_address: 10, generation: 1 },
            address: 10,
            character_address: 20,
            health: 100.0,
            max_health: 100.0,
            visible: Some(true),
            ..Default::default()
        };
        player.parts.insert("HumanoidRootPart".to_string(), Vec3 { x: 0.0, y: 0.0, z: 10.0 });
        player.parts.insert("Head".to_string(), Vec3 { x: 0.0, y: 0.0, z: 10.0 });
        player.part_addresses.insert("Head".to_string(), 30);
        CombatFrame {
            frame_id: 1,
            timestamp_qpc: Duration::from_millis(1_000),
            process: CombatProcessIdentity { pid: 77, generation: 4, image_identity: 9 },
            settings_revision: 3,
            world_sequence: 1,
            world_timestamp_qpc: Duration::from_millis(1_000),
            viewport_generation: 1,
            viewport_anchor_mode: ViewportAnchorMode::Free,
            viewport_timestamp_qpc: Duration::from_millis(1_000),
            visibility_generation: 1,
            visibility_timestamp_qpc: Duration::from_millis(1_000),
            render_interval: Duration::from_millis(4),
            control_interval: Duration::from_millis(4),
            matrix: Mat4::default(),
            bounds: WindowBounds { width: 1_000, height: 1_000, ..Default::default() },
            anchor: Vec2 { x: 500.0, y: 500.0 },
            crosshair_anchor: Vec2 { x: 500.0, y: 500.0 },
            cursor_anchor: Some(Vec2 { x: 500.0, y: 500.0 }),
            camera_position: Vec3::default(),
            camera_forward: Vec3 { x: 0.0, y: 0.0, z: 1.0 },
            camera_address: 100,
            camera_rotation: Mat3::default(),
            local_position: Vec3::default(),
            ping_ms: None,
            ping_timestamp_qpc: None,
            physical_mouse_down: false,
            physical_events: Arc::from(events),
            capabilities: CombatCapabilities::all(),
            players: Arc::from([player]),
        }

    }

    fn silent_decision(frame: &CombatFrame) -> CombatDecision {

        CombatDecision {
            silent: Some(SilentDecision {
                key: frame.players[0].key,
                part: UniversalAimPart::Head,
                character_address: frame.players[0].character_address,
                part_address: frame.players[0].part_addresses["Head"],
                settings_revision: frame.settings_revision,
                world_point: Vec3 { x: 0.0, y: 0.0, z: 10.0 },
            }),
            owner: Some(CombatInputOwner::Silent),
            ..Default::default()
        }

    }

    fn silent_backend(frame: &CombatFrame) -> (FakeBackend, usize, Vec3) {

        let mut backend = FakeBackend::default();
        let primitive_address = 1_000usize;
        let primitive_pointer =
            frame.players[0].part_addresses["Head"].checked_add(offsets::base_part::primitive()).unwrap();
        let position_address = primitive_address.checked_add(offsets::primitive::position()).unwrap();
        let rotation_address = frame.camera_address.checked_add(offsets::camera::rotation()).unwrap();
        let original = Vec3 { x: 1.0, y: 2.0, z: 3.0 };
        backend.usize_values.insert(primitive_pointer, primitive_address);
        backend.vec3_values.insert(position_address, original);
        backend
            .mat3_values
            .insert(rotation_address, look_at_rotation(Vec3::default(), Vec3 { x: 0.0, y: 0.0, z: 1.0 }).unwrap());
        (backend, position_address, original)

    }

    #[test]
    fn failed_emergency_restore_keeps_the_original_for_a_validated_retry() {

        let frame = frame(&[PhysicalButtonEvent::Down]);
        let settings = UniversalCombatSettingsV2::default();
        let (mut backend, position_address, original) = silent_backend(&frame);
        let mut dispatcher = CombatDispatcher::default();
        assert!(dispatcher.dispatch(&silent_decision(&frame), &frame, &settings, &mut backend).silent_redirected);

        backend.fail_write = true;
        let failed = dispatcher.emergency_restore(&frame.players, &mut backend);

        assert!(failed.blocked);
        assert!(failed.error.is_some());
        assert_eq!(dispatcher.silent.unwrap().original_position, original);
        assert_eq!(backend.vec3_write_attempts, 4);
        assert!(backend.operations.contains(&Operation::Button(false)));

        backend.fail_write = false;
        let recovered = dispatcher.emergency_restore(&frame.players, &mut backend);

        assert!(recovered.silent_restored);
        assert!(!recovered.blocked);
        assert!(recovered.error.is_none());
        assert!(dispatcher.silent.is_none());
        assert_eq!(backend.vec3_values[&position_address], original);
        assert_eq!(backend.vec3_write_attempts, 5);

    }

    #[test]
    fn emergency_readback_failure_retains_the_restore_value_until_confirmation() {

        let frame = frame(&[PhysicalButtonEvent::Down]);
        let settings = UniversalCombatSettingsV2::default();
        let (mut backend, position_address, original) = silent_backend(&frame);
        let mut dispatcher = CombatDispatcher::default();
        assert!(dispatcher.dispatch(&silent_decision(&frame), &frame, &settings, &mut backend).silent_redirected);

        backend.vec3_read_failures_after_write.set(3);
        let failed = dispatcher.emergency_restore(&frame.players, &mut backend);

        assert!(failed.blocked);
        assert_eq!(dispatcher.silent.unwrap().original_position, original);
        assert_eq!(backend.vec3_values[&position_address], original);

        let recovered = dispatcher.emergency_restore(&frame.players, &mut backend);

        assert!(recovered.silent_restored);
        assert!(!recovered.blocked);
        assert!(dispatcher.silent.is_none());
        assert_eq!(backend.vec3_write_attempts, 5);

    }

    #[test]
    fn a_retained_emergency_restore_never_writes_after_character_replacement() {

        let frame = frame(&[PhysicalButtonEvent::Down]);
        let settings = UniversalCombatSettingsV2::default();
        let (mut backend, _, _) = silent_backend(&frame);
        let mut dispatcher = CombatDispatcher::default();
        assert!(dispatcher.dispatch(&silent_decision(&frame), &frame, &settings, &mut backend).silent_redirected);
        backend.fail_write = true;
        assert!(dispatcher.emergency_restore(&frame.players, &mut backend).blocked);
        let writes = backend.vec3_write_attempts;

        let mut players = frame.players.to_vec();
        players[0].character_address += 1;
        backend.fail_write = false;
        let stale = dispatcher.emergency_restore(&players, &mut backend);

        assert!(stale.blocked);
        assert!(stale.error.as_deref().unwrap().contains("stale generation"));
        assert!(dispatcher.silent.is_none());
        assert_eq!(backend.vec3_write_attempts, writes);

        let repeated = dispatcher.emergency_restore(&players, &mut backend);

        assert!(repeated.blocked);
        assert!(repeated.error.is_some());
        assert!(!repeated.silent_restored);
        assert_eq!(backend.vec3_write_attempts, writes);

    }

    #[test]
    fn a_retained_emergency_restore_never_writes_after_process_replacement() {

        let frame = frame(&[PhysicalButtonEvent::Down]);
        let settings = UniversalCombatSettingsV2::default();
        let (mut backend, _, _) = silent_backend(&frame);
        let mut dispatcher = CombatDispatcher::default();
        assert!(dispatcher.dispatch(&silent_decision(&frame), &frame, &settings, &mut backend).silent_redirected);
        backend.fail_write = true;
        assert!(dispatcher.emergency_restore(&frame.players, &mut backend).blocked);
        let writes = backend.vec3_write_attempts;

        backend.identity.generation += 1;
        backend.fail_write = false;
        let stale = dispatcher.emergency_restore(&frame.players, &mut backend);

        assert!(stale.blocked);
        assert!(stale.error.is_some());
        assert!(dispatcher.silent.is_none());
        assert_eq!(backend.vec3_write_attempts, writes);

        let repeated = dispatcher.emergency_restore(&frame.players, &mut backend);

        assert!(repeated.blocked);
        assert!(repeated.error.is_some());
        assert!(!repeated.silent_restored);
        assert_eq!(backend.vec3_write_attempts, writes);

    }

    #[test]
    fn an_abandoned_rollback_reports_failure_until_explicit_reset() {

        let frame = frame(&[]);
        let mut backend = FakeBackend::default();
        let mut dispatcher = CombatDispatcher { silent_blocked: true, ..Default::default() };

        let blocked = dispatcher.emergency_restore(&frame.players, &mut backend);

        assert!(blocked.blocked);
        assert!(blocked.error.is_some());
        assert!(!blocked.silent_restored);
        assert!(backend.operations.is_empty());

        dispatcher.reset();
        let reset = dispatcher.emergency_restore(&frame.players, &mut backend);

        assert!(!reset.blocked);
        assert!(reset.error.is_none());
        assert!(backend.operations.is_empty());

    }

    #[test]
    fn emergency_mouse_release_failure_can_retry_without_another_part_write() {

        let frame = frame(&[PhysicalButtonEvent::Down]);
        let settings = UniversalCombatSettingsV2::default();
        let (mut backend, _, _) = silent_backend(&frame);
        let mut dispatcher = CombatDispatcher::default();
        assert!(dispatcher.dispatch(&silent_decision(&frame), &frame, &settings, &mut backend).silent_redirected);

        backend.fail_button = true;
        let failed = dispatcher.emergency_restore(&frame.players, &mut backend);
        let writes = backend.vec3_write_attempts;

        assert!(failed.silent_restored);
        assert!(failed.error.is_some());
        assert!(dispatcher.release_pending);
        assert!(dispatcher.silent.is_none());

        backend.fail_button = false;
        let released = dispatcher.emergency_restore(&frame.players, &mut backend);

        assert!(released.error.is_none());
        assert!(!dispatcher.release_pending);
        assert!(!dispatcher.physical_down);
        assert_eq!(backend.vec3_write_attempts, writes);
        assert_eq!(backend.button_attempts, 3);

    }

    #[test]
    fn trigger_owns_tick_and_suppresses_aim_output() {

        let frame = frame(&[]);
        let aim = AimDecision {
            key: frame.players[0].key,
            part: UniversalAimPart::Head,
            current_world_point: Vec3 { x: 0.0, y: 0.0, z: 10.0 },
            world_point: Vec3 { x: 0.0, y: 0.0, z: 10.0 },
            screen_point: Vec2 { x: 510.0, y: 500.0 },
            output: UniversalCombatOutputMode::MouseRelative,
        };
        let trigger = TriggerDecision {
            action: TriggerAction::Press,
            key: frame.players[0].key,
            part: UniversalAimPart::Head,
            character_generation: 1,
            settings_revision: 3,
            world_point: aim.world_point,
            roll: 1,
            approximate_shape: false,
        };
        let decision = CombatDecision {
            aim: Some(aim),
            trigger: Some(trigger),
            owner: Some(CombatInputOwner::Trigger),
            ..Default::default()
        };
        let mut backend = FakeBackend::default();

        let receipt = CombatDispatcher::default().dispatch(
            &decision,
            &frame,
            &UniversalCombatSettingsV2::default(),
            &mut backend,
        );

        assert!(receipt.applied);
        assert_eq!(receipt.owner, Some(CombatInputOwner::Trigger));
        assert_eq!(backend.operations, vec![Operation::Button(true)]);

    }

    #[test]
    fn r6_part_alias_survives_dispatch_revalidation() {

        let mut frame = frame(&[]);
        let mut player = frame.players[0].clone();
        let torso = Vec3 { x: 0.0, y: 0.0, z: 10.0 };
        player.parts.insert("Torso".to_string(), torso);
        frame.players = Arc::from([player]);
        let aim = AimDecision {
            key: frame.players[0].key,
            part: UniversalAimPart::UpperTorso,
            current_world_point: torso,
            world_point: torso,
            screen_point: frame.anchor,
            output: UniversalCombatOutputMode::MouseRelative,
        };
        let trigger = TriggerDecision {
            action: TriggerAction::Press,
            key: frame.players[0].key,
            part: UniversalAimPart::UpperTorso,
            character_generation: frame.players[0].key.generation,
            settings_revision: frame.settings_revision,
            world_point: torso,
            roll: 1,
            approximate_shape: false,
        };

        assert_eq!(validate_aim(&frame, aim), Ok(()));
        assert_eq!(validate_trigger(&frame, trigger), Ok(()));

    }

    #[test]
    fn stale_generation_never_writes_silent_target() {

        let mut frame = frame(&[PhysicalButtonEvent::Down]);
        let stale = PlayerKey { player_address: 10, generation: 2 };
        let decision = CombatDecision {
            silent: Some(SilentDecision {
                key: stale,
                part: UniversalAimPart::Head,
                character_address: 20,
                part_address: 30,
                settings_revision: 3,
                world_point: Vec3 { x: 0.0, y: 0.0, z: 10.0 },
            }),
            owner: Some(CombatInputOwner::Silent),
            ..Default::default()
        };
        frame.physical_mouse_down = true;
        let mut backend = FakeBackend::default();

        let receipt = CombatDispatcher::default().dispatch(
            &decision,
            &frame,
            &UniversalCombatSettingsV2::default(),
            &mut backend,
        );

        assert!(receipt.applied);
        assert_eq!(backend.operations, vec![Operation::Button(true)]);
        assert!(
            !backend
                .operations
                .iter()
                .any(|operation| matches!(operation, Operation::WriteVec3(_, _)))
        );

    }

    #[test]
    fn failed_redirect_replays_physical_click_once() {

        let frame = frame(&[PhysicalButtonEvent::Down]);
        let decision = CombatDecision {
            silent: Some(SilentDecision {
                key: frame.players[0].key,
                part: UniversalAimPart::Head,
                character_address: 20,
                part_address: 30,
                settings_revision: 3,
                world_point: Vec3 { x: 0.0, y: 0.0, z: 10.0 },
            }),
            owner: Some(CombatInputOwner::Silent),
            ..Default::default()
        };
        let mut settings = UniversalCombatSettingsV2::default();
        settings.silent.hold_mode = UniversalRedirectHoldMode::Manual;
        let mut backend = FakeBackend::default();

        let receipt = CombatDispatcher::default().dispatch(&decision, &frame, &settings, &mut backend);

        assert!(receipt.applied);
        assert_eq!(backend.operations, vec![Operation::Button(true)]);

    }

    #[test]
    fn redirect_readback_failure_restores_before_replaying_the_click() {

        let frame = frame(&[PhysicalButtonEvent::Down]);
        let decision = silent_decision(&frame);
        let (mut backend, position_address, original) = silent_backend(&frame);
        backend.vec3_read_failures_after_write.set(1);

        let receipt = CombatDispatcher::default().dispatch(
            &decision,
            &frame,
            &UniversalCombatSettingsV2::default(),
            &mut backend,
        );

        assert!(receipt.applied);
        assert!(receipt.physical_replayed);
        assert!(!receipt.blocked);
        assert_eq!(backend.vec3_values[&position_address], original);
        assert_eq!(backend.operations.last(), Some(&Operation::Button(true)));
        assert_eq!(
            backend
                .operations
                .iter()
                .filter(|operation| matches!(operation, Operation::WriteVec3(_, _)))
                .count(),
            2
        );

    }

    #[test]
    fn redirected_click_failure_restores_before_the_single_replay() {

        let frame = frame(&[PhysicalButtonEvent::Down]);
        let decision = silent_decision(&frame);
        let (mut backend, position_address, original) = silent_backend(&frame);
        backend.button_failures_remaining = 1;

        let receipt = CombatDispatcher::default().dispatch(
            &decision,
            &frame,
            &UniversalCombatSettingsV2::default(),
            &mut backend,
        );

        assert!(receipt.applied);
        assert!(receipt.physical_replayed);
        assert!(!receipt.blocked);
        assert_eq!(receipt.silent_phase, SilentDispatchPhase::Restored);
        assert_eq!(backend.vec3_values[&position_address], original);
        assert_eq!(backend.button_attempts, 2);
        assert_eq!(backend.operations.last(), Some(&Operation::Button(true)));

    }

    #[test]
    fn physical_release_waits_until_silent_restore_finishes() {

        let first = frame(&[PhysicalButtonEvent::Down]);
        let decision = silent_decision(&first);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.silent.hold_mode = UniversalRedirectHoldMode::Manual;
        settings.silent.redirect_hold_ms = 10;
        let (mut backend, position_address, original) = silent_backend(&first);
        let mut dispatcher = CombatDispatcher::default();

        let redirected = dispatcher.dispatch(&decision, &first, &settings, &mut backend);
        assert!(redirected.silent_redirected);
        assert_eq!(backend.operations.last(), Some(&Operation::Button(true)));

        let mut release_frame = frame(&[PhysicalButtonEvent::Up]);
        release_frame.frame_id = 2;
        release_frame.timestamp_qpc = Duration::from_millis(1_001);
        backend.now = release_frame.timestamp_qpc;
        let restored = dispatcher.dispatch(&CombatDecision::default(), &release_frame, &settings, &mut backend);
        assert_eq!(restored.owner, Some(CombatInputOwner::EmergencyRestore));
        assert!(restored.silent_restored);
        assert_eq!(backend.vec3_values[&position_address], original);
        assert_eq!(
            backend.operations.last(),
            Some(&Operation::WriteVec3(position_address, original))
        );

        let mut replay_frame = frame(&[]);
        replay_frame.frame_id = 3;
        replay_frame.timestamp_qpc = Duration::from_millis(1_002);
        backend.now = replay_frame.timestamp_qpc;
        let replayed = dispatcher.dispatch(&CombatDecision::default(), &replay_frame, &settings, &mut backend);
        assert_eq!(replayed.owner, Some(CombatInputOwner::PhysicalReplay));
        assert!(replayed.physical_replayed);
        assert_eq!(backend.operations.last(), Some(&Operation::Button(false)));

    }

    #[test]
    fn settings_change_restores_before_any_new_output() {

        let first = frame(&[PhysicalButtonEvent::Down]);
        let decision = silent_decision(&first);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.silent.hold_mode = UniversalRedirectHoldMode::Manual;
        settings.silent.redirect_hold_ms = 16;
        let (mut backend, position_address, original) = silent_backend(&first);
        let mut dispatcher = CombatDispatcher::default();
        assert!(
            dispatcher
                .dispatch(&decision, &first, &settings, &mut backend)
                .silent_redirected
        );

        let mut changed = frame(&[]);
        changed.frame_id = 2;
        changed.settings_revision = 4;
        changed.timestamp_qpc = Duration::from_millis(1_001);
        backend.revision = 4;
        backend.now = changed.timestamp_qpc;
        let receipt = dispatcher.dispatch(&CombatDecision::default(), &changed, &settings, &mut backend);

        assert_eq!(receipt.owner, Some(CombatInputOwner::EmergencyRestore));
        assert!(receipt.silent_restored);
        assert_eq!(backend.vec3_values[&position_address], original);
        assert!(!backend.operations.iter().any(|operation| matches!(
            operation,
            Operation::Move(_, _) | Operation::WriteMat3(_, _)
        )));

    }

    #[test]
    fn exhausted_restore_keeps_the_original_without_more_tick_writes() {

        let first = frame(&[PhysicalButtonEvent::Down]);
        let decision = silent_decision(&first);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.silent.hold_mode = UniversalRedirectHoldMode::Manual;
        settings.silent.redirect_hold_ms = 0;
        let (mut backend, position_address, original) = silent_backend(&first);
        let mut dispatcher = CombatDispatcher::default();
        assert!(
            dispatcher
                .dispatch(&decision, &first, &settings, &mut backend)
                .silent_redirected
        );
        let writes_before_restore = backend.vec3_write_attempts;
        backend.fail_write = true;

        for frame_id in 2..4 {

            let mut retry = frame(&[]);
            retry.frame_id = frame_id;
            retry.timestamp_qpc = Duration::from_millis(1_000 + frame_id);
            backend.now = retry.timestamp_qpc;
            let receipt = dispatcher.dispatch(&CombatDecision::default(), &retry, &settings, &mut backend);
            assert_eq!(receipt.silent_phase, SilentDispatchPhase::Restoring);
            assert!(!receipt.blocked);

        }
        let mut final_retry = frame(&[]);
        final_retry.frame_id = 4;
        final_retry.timestamp_qpc = Duration::from_millis(1_004);
        backend.now = final_retry.timestamp_qpc;
        let blocked = dispatcher.dispatch(&CombatDecision::default(), &final_retry, &settings, &mut backend);

        assert!(blocked.blocked);
        assert_eq!(blocked.silent_phase, SilentDispatchPhase::Blocked);
        assert_eq!(backend.vec3_write_attempts - writes_before_restore, 3);
        assert!(dispatcher.blocked());
        assert_eq!(dispatcher.silent.unwrap().original_position, original);
        assert!(!dispatcher.physical_down);
        assert!(backend.operations.contains(&Operation::Button(false)));

        backend.fail_write = false;
        let writes = backend.vec3_write_attempts;
        for frame_id in 5..9 {

            let mut idle = frame(&[]);
            idle.frame_id = frame_id;
            idle.timestamp_qpc += Duration::from_millis(frame_id);
            backend.now = idle.timestamp_qpc;
            let receipt = dispatcher.dispatch(&CombatDecision::default(), &idle, &settings, &mut backend);

            assert!(receipt.blocked);
            assert!(receipt.error.is_some());
            assert_eq!(backend.vec3_write_attempts, writes);

        }

        let recovered = dispatcher.emergency_restore(&first.players, &mut backend);

        assert!(recovered.silent_restored);
        assert!(!recovered.blocked);
        assert!(dispatcher.silent.is_none());
        assert_eq!(backend.vec3_values[&position_address], original);
        assert_eq!(backend.vec3_write_attempts, writes + 1);

    }

    #[test]
    fn expired_restore_keeps_a_cleanup_lease_and_replays_manual_events() {

        let first = frame(&[PhysicalButtonEvent::Down]);
        let settings = UniversalCombatSettingsV2::default();
        let (mut backend, _, original) = silent_backend(&first);
        let mut dispatcher = CombatDispatcher::default();
        assert!(dispatcher.dispatch(&silent_decision(&first), &first, &settings, &mut backend).silent_redirected);

        let mut expired = frame(&[]);
        expired.frame_id = 2;
        expired.timestamp_qpc += Duration::from_millis(26);
        backend.now = expired.timestamp_qpc;
        backend.fail_write = true;
        let blocked = dispatcher.dispatch(&CombatDecision::default(), &expired, &settings, &mut backend);

        assert!(blocked.blocked);
        assert_eq!(dispatcher.silent.unwrap().original_position, original);
        assert_eq!(backend.vec3_write_attempts, 2);
        assert!(!dispatcher.physical_down);

        let writes = backend.vec3_write_attempts;
        backend.fail_write = false;
        for (frame_id, event, pressed) in [(3, PhysicalButtonEvent::Down, true), (4, PhysicalButtonEvent::Up, false)] {

            let mut manual = frame(&[event]);
            manual.frame_id = frame_id;
            manual.timestamp_qpc = backend.now;
            let receipt = dispatcher.dispatch(&CombatDecision::default(), &manual, &settings, &mut backend);

            assert!(receipt.blocked);
            assert!(receipt.error.is_some());
            assert!(receipt.physical_replayed);
            assert_eq!(dispatcher.physical_down, pressed);
            assert!(dispatcher.pending_events.is_empty());
            assert_eq!(backend.operations.last(), Some(&Operation::Button(pressed)));
            assert_eq!(backend.vec3_write_attempts, writes);

        }

    }

    #[test]
    fn stale_normal_restore_releases_the_button_without_a_part_write() {

        let first = frame(&[PhysicalButtonEvent::Down]);
        let settings = UniversalCombatSettingsV2::default();
        let (mut backend, _, _) = silent_backend(&first);
        let mut dispatcher = CombatDispatcher::default();
        assert!(dispatcher.dispatch(&silent_decision(&first), &first, &settings, &mut backend).silent_redirected);

        let mut stale = frame(&[]);
        stale.frame_id = 2;
        stale.timestamp_qpc += Duration::from_millis(10);
        let mut players = stale.players.to_vec();
        players[0].character_address += 1;
        stale.players = Arc::from(players);
        backend.now = stale.timestamp_qpc;
        let writes = backend.vec3_write_attempts;
        let blocked = dispatcher.dispatch(&CombatDecision::default(), &stale, &settings, &mut backend);

        assert!(blocked.blocked);
        assert!(blocked.error.is_some());
        assert!(dispatcher.silent.is_none());
        assert!(!dispatcher.physical_down);
        assert_eq!(backend.operations.last(), Some(&Operation::Button(false)));
        assert_eq!(backend.vec3_write_attempts, writes);

    }

    #[test]
    fn repeated_frame_replays_physical_event_exactly_once() {

        let frame = frame(&[PhysicalButtonEvent::Down]);
        let mut backend = FakeBackend::default();
        let mut dispatcher = CombatDispatcher::default();

        let first = dispatcher.dispatch(
            &CombatDecision::default(),
            &frame,
            &UniversalCombatSettingsV2::default(),
            &mut backend,
        );
        let repeated = dispatcher.dispatch(
            &CombatDecision::default(),
            &frame,
            &UniversalCombatSettingsV2::default(),
            &mut backend,
        );

        assert!(first.physical_replayed);
        assert!(!repeated.physical_replayed);
        assert_eq!(backend.operations, vec![Operation::Button(true)]);

    }

    #[test]
    fn process_change_never_restores_through_stale_address() {

        let first = frame(&[PhysicalButtonEvent::Down]);
        let decision = silent_decision(&first);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.silent.hold_mode = UniversalRedirectHoldMode::Manual;
        settings.silent.redirect_hold_ms = 16;
        let (mut backend, _, _) = silent_backend(&first);
        let mut dispatcher = CombatDispatcher::default();
        assert!(
            dispatcher
                .dispatch(&decision, &first, &settings, &mut backend)
                .silent_redirected
        );
        let writes_before_change = backend.vec3_write_attempts;

        let mut replaced = frame(&[]);
        replaced.frame_id = 2;
        replaced.process.generation = 5;
        replaced.process.image_identity = 10;
        backend.identity = replaced.process;
        backend.now = Duration::from_millis(1_001);
        let receipt = dispatcher.dispatch(&CombatDecision::default(), &replaced, &settings, &mut backend);

        assert!(receipt.blocked);
        assert_eq!(receipt.owner, Some(CombatInputOwner::EmergencyRestore));
        assert_eq!(backend.vec3_write_attempts, writes_before_change);
        assert_eq!(backend.operations.last(), Some(&Operation::Button(false)));

    }

    #[test]
    fn camera_replacement_resets_mouse_calibration() {

        let initial = frame(&[]);
        let mut dispatcher = CombatDispatcher {
            process: Some(initial.process),
            settings_revision: Some(initial.settings_revision),
            camera_address: initial.camera_address,
            calibration_ready: true,
            degrees_per_count: Vec2 { x: 0.7, y: 0.8 },
            ..Default::default()
        };
        let mut replaced = initial.clone();
        replaced.frame_id = 2;
        replaced.camera_address = 200;
        let mut backend = FakeBackend::default();

        dispatcher.dispatch(&CombatDecision::default(), &replaced, &UniversalCombatSettingsV2::default(), &mut backend);

        assert!(!dispatcher.calibration_ready);
        assert_eq!(
            dispatcher.degrees_per_count,
            Vec2 {
                x: initial_degrees_per_count,
                y: initial_degrees_per_count,
            }
        );

    }

    #[test]
    fn viewport_mode_focus_and_sensitivity_changes_reset_mouse_calibration() {

        let initial = frame(&[]);
        let mut dispatcher = CombatDispatcher {
            process: Some(initial.process),
            settings_revision: Some(initial.settings_revision),
            camera_address: initial.camera_address,
            viewport_anchor_mode: Some(ViewportAnchorMode::Free),
            calibration_ready: true,
            degrees_per_count: Vec2 { x: 0.7, y: 0.8 },
            ..Default::default()
        };
        let mut captured = initial.clone();
        captured.frame_id = 2;
        captured.viewport_anchor_mode = ViewportAnchorMode::Captured;
        let mut backend = FakeBackend::default();

        dispatcher.dispatch(&CombatDecision::default(), &captured, &UniversalCombatSettingsV2::default(), &mut backend);
        assert!(!dispatcher.calibration_ready);

        dispatcher.calibration_ready = true;
        let lost_focus = CombatDecision {
            drop_reason: Some(CombatDropReason::FocusLost),
            ..Default::default()
        };
        let mut focused_frame = captured.clone();
        focused_frame.frame_id = 3;
        dispatcher.dispatch(&lost_focus, &focused_frame, &UniversalCombatSettingsV2::default(), &mut backend);
        assert!(!dispatcher.calibration_ready);

        dispatcher.calibration_ready = true;
        let mut sensitive = UniversalCombatSettingsV2::default();
        sensitive.aimbot.output.sensitivity = 2.0;
        focused_frame.frame_id = 4;
        dispatcher.dispatch(&CombatDecision::default(), &focused_frame, &sensitive, &mut backend);
        assert!(!dispatcher.calibration_ready);
        assert_eq!(
            dispatcher.degrees_per_count,
            Vec2 {
                x: initial_degrees_per_count / 2.0,
                y: initial_degrees_per_count / 2.0,
            }
        );

    }

    #[test]
    fn failed_button_dispatch_forces_release_before_any_later_output() {

        let first = frame(&[]);
        let trigger = TriggerDecision {
            action: TriggerAction::Press,
            key: first.players[0].key,
            part: UniversalAimPart::Head,
            character_generation: first.players[0].key.generation,
            settings_revision: first.settings_revision,
            world_point: first.players[0].parts["Head"],
            roll: 1,
            approximate_shape: false,
        };
        let press = CombatDecision {
            trigger: Some(trigger),
            owner: Some(CombatInputOwner::Trigger),
            ..Default::default()
        };
        let mut backend = FakeBackend::default();
        let mut dispatcher = CombatDispatcher::default();
        assert!(
            dispatcher
                .dispatch(
                    &press,
                    &first,
                    &UniversalCombatSettingsV2::default(),
                    &mut backend,
                )
                .applied
        );

        let mut second = first.clone();
        second.frame_id = 2;
        let release = CombatDecision {
            trigger: Some(TriggerDecision { action: TriggerAction::Release, ..trigger }),
            owner: Some(CombatInputOwner::Trigger),
            ..Default::default()
        };
        backend.fail_button = true;
        let failed = dispatcher.dispatch(&release, &second, &UniversalCombatSettingsV2::default(), &mut backend);
        assert!(!failed.applied);
        assert!(dispatcher.release_pending);

        let mut recovery = second.clone();
        recovery.frame_id = 3;
        backend.fail_button = false;
        let released = dispatcher.dispatch(
            &CombatDecision::default(),
            &recovery,
            &UniversalCombatSettingsV2::default(),
            &mut backend,
        );
        assert_eq!(released.owner, Some(CombatInputOwner::EmergencyRestore));
        assert!(released.applied);
        assert!(!dispatcher.trigger_down);
        assert!(!dispatcher.release_pending);
        assert_eq!(backend.operations.last(), Some(&Operation::Button(false)));

    }

    #[test]
    fn camera_response_uses_the_axis_that_contains_the_error() {

        assert_eq!(camera_response_ms(30.0, 0.0, 90.0, 110.0), 90.0);
        assert_eq!(camera_response_ms(0.0, -20.0, 90.0, 110.0), 110.0);
        assert_eq!(camera_response_ms(10.0, 10.0, 90.0, 110.0), 100.0);

    }

    #[test]
    fn every_input_loss_reason_releases_trigger_before_new_output() {

        let reasons = [
            CombatDropReason::FocusLost,
            CombatDropReason::AuthenticationLost,
            CombatDropReason::InputBlocked,
            CombatDropReason::MenuOpen,
            CombatDropReason::InvalidProcess,
        ];

        for reason in reasons {

            let first = frame(&[]);
            let trigger = TriggerDecision {
                action: TriggerAction::Press,
                key: first.players[0].key,
                part: UniversalAimPart::Head,
                character_generation: first.players[0].key.generation,
                settings_revision: first.settings_revision,
                world_point: first.players[0].parts["Head"],
                roll: 1,
                approximate_shape: false,
            };
            let mut backend = FakeBackend::default();
            let mut dispatcher = CombatDispatcher::default();
            let pressed = dispatcher.dispatch(
                &CombatDecision {
                    trigger: Some(trigger),
                    owner: Some(CombatInputOwner::Trigger),
                    ..Default::default()
                },
                &first,
                &UniversalCombatSettingsV2::default(),
                &mut backend,
            );
            assert!(pressed.applied);

            let mut lost = first.clone();
            lost.frame_id = 2;
            let released = dispatcher.dispatch(
                &CombatDecision {
                    aim: Some(AimDecision {
                        key: first.players[0].key,
                        part: UniversalAimPart::Head,
                        current_world_point: first.players[0].parts["Head"],
                        world_point: first.players[0].parts["Head"],
                        screen_point: Vec2 { x: 520.0, y: 500.0 },
                        output: UniversalCombatOutputMode::MouseRelative,
                    }),
                    owner: Some(CombatInputOwner::RelativeMouse),
                    drop_reason: Some(reason),
                    ..Default::default()
                },
                &lost,
                &UniversalCombatSettingsV2::default(),
                &mut backend,
            );

            assert_eq!(released.owner, Some(CombatInputOwner::EmergencyRestore));
            assert!(released.applied);
            assert!(!dispatcher.trigger_down);
            assert_eq!(
                backend.operations,
                vec![Operation::Button(true), Operation::Button(false)]
            );

        }

    }
}
