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
        fail_vec3_write: bool,
        vec3_write_attempts: usize,
        vec3_read_failures_after_write: Cell<usize>,
        fail_button: bool,
        button_failures_remaining: usize,
        button_attempts: usize,
        button_outcomes: VecDeque<PrimaryMouseDispatch>,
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
                fail_vec3_write: false,
                vec3_write_attempts: 0,
                vec3_read_failures_after_write: Cell::new(0),
                fail_button: false,
                button_failures_remaining: 0,
                button_attempts: 0,
                button_outcomes: VecDeque::new(),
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

        fn send_mouse_button(&mut self, pressed: bool) -> Result<PrimaryMouseDispatch, String> {

            self.button_attempts = self.button_attempts.saturating_add(1);
            if self.button_failures_remaining > 0 {

                self.button_failures_remaining -= 1;
                return Err("button failed".to_string());

            }
            if self.fail_button {
                return Err("button failed".to_string());
            }
            if let Some(outcome) = self.button_outcomes.pop_front() {

                if outcome == PrimaryMouseDispatch::Applied {
                    self.operations.push(Operation::Button(pressed));
                }
                return Ok(outcome);

            }
            self.operations.push(Operation::Button(pressed));
            Ok(PrimaryMouseDispatch::Applied)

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
            if self.fail_vec3_write {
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
            target_allowed: None,
            screen_targets_only: false,
            aim_mouse: None,
        }

    }

    #[test]
    fn mouse_output_moves_toward_the_camera_right_side() {

        for forward in [
            Vec3 { x: 0.0, y: 0.0, z: -1.0 },
            Vec3 { x: 0.0, y: 0.0, z: 1.0 },
            Vec3 { x: 1.0, y: 0.0, z: 0.0 },
            Vec3 { x: -1.0, y: 0.0, z: 0.0 },
        ] {

            let mut frame = frame(&[]);
            frame.camera_forward = forward;
            frame.camera_rotation = look_at_rotation(Vec3::default(), forward).unwrap();
            let right = Vec3 {
                x: frame.camera_rotation.data[0],
                y: frame.camera_rotation.data[3],
                z: frame.camera_rotation.data[6],
            };
            let target = Vec3 {
                x: forward.x * 10.0 + right.x * 2.0,
                y: forward.y * 10.0 + right.y * 2.0,
                z: forward.z * 10.0 + right.z * 2.0,
            };
            let mut player = frame.players[0].clone();
            player.parts.insert("Head".to_string(), target);
            frame.players = Arc::from([player]);
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.output.smoothing.method = UniversalSmoothingMethod::Snap;
            let aim = AimDecision {
                key: frame.players[0].key,
                part: UniversalAimPart::Head,
                current_world_point: target,
                world_point: target,
                screen_point: Vec2 { x: 600.0, y: 500.0 },
                output: UniversalCombatOutputMode::MouseRelative,
            };
            let decision = CombatDecision {
                aim: Some(aim),
                owner: Some(CombatInputOwner::RelativeMouse),
                ..Default::default()
            };
            let mut backend = FakeBackend::default();
            let receipt = CombatDispatcher::default().dispatch(&decision, &frame, &settings, &mut backend);
            assert!(receipt.applied);
            assert!(
                backend
                    .operations
                    .iter()
                    .any(|operation| { matches!(operation, Operation::Move(x, _) if *x > 0) }),
                "right-side target received {:?}",
                backend.operations
            );

        }

    }

    #[test]
    fn camera_smooth_uses_game_mouse_input_for_persistent_rotation() {

        let mut frame = frame(&[]);
        frame.camera_rotation = look_at_rotation(Vec3::default(), Vec3 { x: 0.0, y: 0.0, z: 1.0 }).unwrap();
        let target = Vec3 { x: 2.0, y: 0.0, z: 10.0 };
        let mut player = frame.players[0].clone();
        player.parts.insert("Head".to_string(), target);
        frame.players = Arc::from([player]);
        let aim = AimDecision {
            key: frame.players[0].key,
            part: UniversalAimPart::Head,
            current_world_point: target,
            world_point: target,
            screen_point: Vec2 { x: 600.0, y: 500.0 },
            output: UniversalCombatOutputMode::CameraSmooth,
        };
        let decision = CombatDecision {
            aim: Some(aim),
            owner: Some(CombatInputOwner::RelativeMouse),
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
        assert_eq!(receipt.owner, Some(CombatInputOwner::RelativeMouse));
        assert!(
            backend
                .operations
                .iter()
                .any(|operation| matches!(operation, Operation::Move(_, _)))
        );
        assert!(
            !backend
                .operations
                .iter()
                .any(|operation| matches!(operation, Operation::WriteMat3(_, _)))
        );

    }

    #[test]
    fn vacant_mouse_up_does_not_block_the_next_silent_click() {

        let mut dispatcher = CombatDispatcher::default();
        dispatcher.pending_events.extend([PhysicalButtonEvent::Up, PhysicalButtonEvent::Down]);
        let mut backend = FakeBackend::default();
        backend.button_outcomes.extend([PrimaryMouseDispatch::Vacant, PrimaryMouseDispatch::Applied]);
        let mut receipt = DispatchReceipt::default();

        assert!(!dispatcher.replay_next_event(&mut backend, &mut receipt));
        assert!(!receipt.applied);
        assert!(backend.operations.is_empty());
        assert_eq!(
            dispatcher.pending_events.front(),
            Some(&PhysicalButtonEvent::Down)
        );
        assert!(dispatcher.replay_next_event(&mut backend, &mut receipt));
        assert!(dispatcher.pending_events.is_empty());
        assert_eq!(backend.operations, [Operation::Button(true)]);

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
            frame.players[0].part_addresses["Head"].checked_add(offsets::base_part::__primitive).unwrap();
        let position_address = primitive_address.checked_add(offsets::primitive::__position).unwrap();
        let rotation_address = frame.camera_address.checked_add(offsets::camera::__rotation).unwrap();
        let original = Vec3 { x: 1.0, y: 2.0, z: 3.0 };
        backend.usize_values.insert(primitive_pointer, primitive_address);
        backend.vec3_values.insert(position_address, original);
        backend
            .mat3_values
            .insert(rotation_address, look_at_rotation(Vec3::default(), Vec3 { x: 0.0, y: 0.0, z: 1.0 }).unwrap());
        (backend, position_address, original)

    }

    #[test]
    fn silent_hit_chance_miss_replays_the_original_click_without_redirecting() {

        let first = frame(&[PhysicalButtonEvent::Down]);
        let decision = silent_decision(&first);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.silent.fire_chance = 0;
        let (mut backend, position_address, original_position) = silent_backend(&first);

        let receipt = CombatDispatcher::default().dispatch(&decision, &first, &settings, &mut backend);

        assert!(receipt.applied);
        assert!(receipt.physical_replayed);
        assert!(!receipt.silent_redirected);
        assert_eq!(backend.vec3_values[&position_address], original_position);
        assert_eq!(backend.operations, [Operation::Button(true)]);

    }

    #[test]
    fn silent_click_aligns_the_camera_then_restores_the_exact_rotation() {

        let first = frame(&[PhysicalButtonEvent::Down]);
        let mut decision = silent_decision(&first);
        decision.silent.as_mut().unwrap().world_point = Vec3 { x: 10.0, y: 0.0, z: 10.0 };
        let mut settings = UniversalCombatSettingsV2::default();
        settings.silent.hold_mode = UniversalRedirectHoldMode::Manual;
        settings.silent.redirect_hold_ms = 1;
        let (mut backend, position_address, _) = silent_backend(&first);
        let rotation_address = first.camera_address + offsets::camera::__rotation;
        let original_rotation = backend.mat3_values[&rotation_address];
        let target = decision.silent.unwrap().world_point;
        let redirect_rotation = look_at_rotation(first.camera_position, target).unwrap();
        let mut dispatcher = CombatDispatcher::default();

        let redirected = dispatcher.dispatch(&decision, &first, &settings, &mut backend);

        assert!(redirected.silent_redirected);
        assert_eq!(backend.mat3_values[&rotation_address], redirect_rotation);
        assert!(backend.vec3_values[&position_address].distance(target) <= __readback_epsilon);
        let camera_write = backend
            .operations
            .iter()
            .position(|operation| {
                operation == &Operation::WriteMat3(rotation_address, redirect_rotation)
            })
            .unwrap();
        let click = backend.operations.iter().position(|operation| operation == &Operation::Button(true)).unwrap();
        assert!(camera_write < click);

        let mut restore_frame = frame(&[]);
        restore_frame.frame_id = 2;
        restore_frame.timestamp_qpc = Duration::from_millis(1_002);
        backend.now = restore_frame.timestamp_qpc;
        let restored = dispatcher.dispatch(&CombatDecision::default(), &restore_frame, &settings, &mut backend);

        assert!(restored.silent_restored);
        assert_eq!(backend.mat3_values[&rotation_address], original_rotation);

    }

    #[test]
    fn stale_target_restores_camera_without_writing_the_stale_primitive() {

        let first = frame(&[PhysicalButtonEvent::Down]);
        let mut decision = silent_decision(&first);
        decision.silent.as_mut().unwrap().world_point = Vec3 { x: 10.0, y: 0.0, z: 10.0 };
        let mut settings = UniversalCombatSettingsV2::default();
        settings.silent.hold_mode = UniversalRedirectHoldMode::Manual;
        settings.silent.redirect_hold_ms = 16;
        let (mut backend, position_address, original_position) = silent_backend(&first);
        let rotation_address = first.camera_address + offsets::camera::__rotation;
        let original_rotation = backend.mat3_values[&rotation_address];
        let mut dispatcher = CombatDispatcher::default();
        assert!(
            dispatcher
                .dispatch(&decision, &first, &settings, &mut backend)
                .silent_redirected
        );
        assert_ne!(backend.vec3_values[&position_address], original_position);
        assert_ne!(backend.mat3_values[&rotation_address], original_rotation);
        let operations_before_stale = backend.operations.len();

        let mut stale = frame(&[]);
        stale.frame_id = 2;
        stale.timestamp_qpc = Duration::from_millis(1_001);
        stale.players = Arc::from([]);
        backend.now = stale.timestamp_qpc;
        let receipt = dispatcher.dispatch(&CombatDecision::default(), &stale, &settings, &mut backend);

        assert!(receipt.blocked);
        assert!(
            receipt
                .error
                .as_deref()
                .is_some_and(|error| error.contains("silent camera restored"))
        );
        assert_eq!(backend.mat3_values[&rotation_address], original_rotation);
        assert_ne!(backend.vec3_values[&position_address], original_position);
        assert_eq!(
            &backend.operations[operations_before_stale..],
            &[
                Operation::WriteMat3(rotation_address, original_rotation),
                Operation::Button(false),
            ]
        );

    }

    #[test]
    fn replaced_camera_never_restores_through_the_old_address() {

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
        let operations_before_replacement = backend.operations.len();

        let mut replaced = frame(&[]);
        replaced.frame_id = 2;
        replaced.timestamp_qpc = Duration::from_millis(1_001);
        replaced.camera_address = 200;
        backend.now = replaced.timestamp_qpc;
        let receipt = dispatcher.dispatch(&CombatDecision::default(), &replaced, &settings, &mut backend);

        assert!(receipt.blocked);
        assert_eq!(
            receipt.error.as_deref(),
            Some("redirect target changed before primitive restore")
        );
        assert_eq!(
            &backend.operations[operations_before_replacement..],
            &[Operation::Button(false)]
        );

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
    fn silent_reapplies_redirect_when_the_game_overwrites_it_before_restore() {

        let first = frame(&[PhysicalButtonEvent::Down]);
        let decision = silent_decision(&first);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.silent.hold_mode = UniversalRedirectHoldMode::Manual;
        settings.silent.redirect_hold_ms = 10;
        let (mut backend, position_address, _) = silent_backend(&first);
        let mut dispatcher = CombatDispatcher::default();

        let started = dispatcher.dispatch(&decision, &first, &settings, &mut backend);
        assert!(started.silent_redirected);
        let redirect = backend.vec3_values[&position_address];
        backend.vec3_values.insert(position_address, Vec3 { x: 90.0, y: 80.0, z: 70.0 });

        let mut waiting = frame(&[]);
        waiting.frame_id = 2;
        waiting.timestamp_qpc = Duration::from_millis(1_001);
        backend.now = waiting.timestamp_qpc;
        let maintained = dispatcher.dispatch(&CombatDecision::default(), &waiting, &settings, &mut backend);

        assert!(maintained.applied);
        assert!(maintained.silent_redirected);
        assert_eq!(maintained.owner, Some(CombatInputOwner::Silent));
        assert_eq!(backend.vec3_values[&position_address], redirect);
        assert_eq!(
            backend.operations.last(),
            Some(&Operation::WriteVec3(position_address, redirect))
        );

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
    fn transition_memory_restore_keeps_the_v2_physical_claim_until_full_cleanup() {

        let first = frame(&[PhysicalButtonEvent::Down]);
        let decision = silent_decision(&first);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.silent.hold_mode = UniversalRedirectHoldMode::Manual;
        let (mut backend, position_address, original) = silent_backend(&first);
        let mut dispatcher = CombatDispatcher::default();
        let redirected = dispatcher.dispatch(&decision, &first, &settings, &mut backend);
        assert!(redirected.silent_redirected);
        let button_operations =
            backend.operations.iter().filter(|operation| matches!(operation, Operation::Button(_))).count();

        let memory = dispatcher.restore_memory(&first.players, &mut backend);

        assert!(memory.silent_restored);
        assert_eq!(backend.vec3_values[&position_address], original);
        assert!(dispatcher.physical_mouse_down());
        assert_eq!(
            backend
                .operations
                .iter()
                .filter(|operation| matches!(operation, Operation::Button(_)))
                .count(),
            button_operations
        );

        let cleanup = dispatcher.emergency_restore(&first.players, &mut backend);

        assert!(!cleanup.blocked);
        assert_eq!(backend.operations.last(), Some(&Operation::Button(false)));
        assert!(!dispatcher.physical_mouse_down());

    }

    #[test]
    fn settings_change_restores_before_any_new_output() {

        let first = frame(&[PhysicalButtonEvent::Down]);
        let decision = silent_decision(&first);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.silent.hold_mode = UniversalRedirectHoldMode::Manual;
        settings.silent.redirect_hold_ms = 16;
        let (mut backend, position_address, original) = silent_backend(&first);
        let rotation_address = first.camera_address + offsets::camera::__rotation;
        let original_rotation = backend.mat3_values[&rotation_address];
        let mut dispatcher = CombatDispatcher::default();
        assert!(
            dispatcher
                .dispatch(&decision, &first, &settings, &mut backend)
                .silent_redirected
        );
        let operations_before_restore = backend.operations.len();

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
        assert_eq!(
            &backend.operations[operations_before_restore..],
            &[
                Operation::WriteMat3(rotation_address, original_rotation),
                Operation::WriteVec3(position_address, original),
            ]
        );

    }

    #[test]
    fn restore_blocks_after_three_failures() {

        let first = frame(&[PhysicalButtonEvent::Down]);
        let decision = silent_decision(&first);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.silent.hold_mode = UniversalRedirectHoldMode::Manual;
        settings.silent.redirect_hold_ms = 0;
        let (mut backend, _, _) = silent_backend(&first);
        let mut dispatcher = CombatDispatcher::default();
        assert!(
            dispatcher
                .dispatch(&decision, &first, &settings, &mut backend)
                .silent_redirected
        );
        let writes_before_restore = backend.vec3_write_attempts;
        backend.fail_vec3_write = true;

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
        backend.fail_vec3_write = false;
        let restored = dispatcher.emergency_restore(&first.players, &mut backend);
        assert!(restored.silent_restored);
        assert!(!restored.blocked);
        assert!(dispatcher.silent.is_none());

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
    fn stale_same_owner_claim_is_reconciled_before_queued_down_retries() {

        let first = frame(&[PhysicalButtonEvent::Down]);
        let mut backend = FakeBackend::default();
        backend.button_outcomes = VecDeque::from([PrimaryMouseDispatch::Reconciled, PrimaryMouseDispatch::Applied]);
        let mut dispatcher = CombatDispatcher::default();

        let reconciled = dispatcher.dispatch(
            &CombatDecision::default(),
            &first,
            &UniversalCombatSettingsV2::default(),
            &mut backend,
        );

        assert!(!reconciled.applied);
        assert_eq!(
            reconciled.error.as_deref(),
            Some("stale v2 primary mouse claim was released for retry")
        );
        assert!(!dispatcher.release_pending);
        assert_eq!(
            dispatcher.pending_events,
            VecDeque::from([PhysicalButtonEvent::Down])
        );
        assert!(backend.operations.is_empty());

        let mut retry = first.clone();
        retry.frame_id = 2;
        retry.physical_events = Arc::from([]);
        let applied = dispatcher.dispatch(
            &CombatDecision::default(),
            &retry,
            &UniversalCombatSettingsV2::default(),
            &mut backend,
        );

        assert!(applied.applied);
        assert!(applied.physical_replayed);
        assert!(dispatcher.pending_events.is_empty());
        assert!(dispatcher.physical_down);
        assert_eq!(backend.operations, vec![Operation::Button(true)]);

    }

    #[test]
    fn foreign_primary_contention_preserves_queued_down_without_release_state() {

        let first = frame(&[PhysicalButtonEvent::Down]);
        let mut backend = FakeBackend::default();
        backend.button_outcomes = VecDeque::from([PrimaryMouseDispatch::Busy(Some(
            crate::services::input::output::PrimaryInputOwner::Legacy,
        ))]);
        let mut dispatcher = CombatDispatcher::default();

        let receipt = dispatcher.dispatch(
            &CombatDecision::default(),
            &first,
            &UniversalCombatSettingsV2::default(),
            &mut backend,
        );

        assert!(!receipt.applied);
        assert!(
            receipt
                .error
                .as_deref()
                .is_some_and(|error| error.contains("Legacy"))
        );
        assert!(!dispatcher.release_pending);
        assert!(!dispatcher.physical_down);
        assert_eq!(
            dispatcher.pending_events,
            VecDeque::from([PhysicalButtonEvent::Down])
        );
        assert!(backend.operations.is_empty());

    }

    #[test]
    fn foreign_release_mismatch_clears_only_stale_v2_state_once() {

        let current = frame(&[PhysicalButtonEvent::Up]);
        let mut backend = FakeBackend::default();
        backend.button_outcomes = VecDeque::from([PrimaryMouseDispatch::Foreign(
            crate::services::input::output::PrimaryInputOwner::Legacy,
        )]);
        let mut dispatcher = CombatDispatcher { physical_down: true, ..Default::default() };

        let receipt = dispatcher.dispatch(
            &CombatDecision::default(),
            &current,
            &UniversalCombatSettingsV2::default(),
            &mut backend,
        );

        assert!(!receipt.applied);
        assert_eq!(
            receipt.error.as_deref(),
            Some("v2 mouse state disagreed with the primary input claim")
        );
        assert!(!dispatcher.physical_down);
        assert!(!dispatcher.trigger_down);
        assert!(!dispatcher.release_pending);
        assert!(dispatcher.pending_events.is_empty());
        assert!(backend.operations.is_empty());

    }

    #[test]
    fn transition_handoff_keeps_every_queued_hook_event_in_order() {

        let mut dispatcher = CombatDispatcher {
            pending_events: VecDeque::from([
                PhysicalButtonEvent::Down,
                PhysicalButtonEvent::Up,
                PhysicalButtonEvent::Down,
            ]),
            ..Default::default()
        };

        let events = dispatcher.take_transition_events();

        assert_eq!(
            events,
            VecDeque::from([
                PhysicalButtonEvent::Down,
                PhysicalButtonEvent::Up,
                PhysicalButtonEvent::Down,
            ])
        );
        assert!(dispatcher.pending_events.is_empty());
        for event in events {
            dispatcher.transition_event_applied(event);
        }
        assert!(dispatcher.physical_down);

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
                x: __initial_degrees_per_count,
                y: __initial_degrees_per_count,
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
                x: __initial_degrees_per_count / 2.0,
                y: __initial_degrees_per_count / 2.0,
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
    fn vd_aim_calibration_rejects_physical_motion_between_samples() {

        let mut current = frame(&[]);
        current.aim_mouse = Some(AimMouse { sequence: 4, moved: false, count_limit: None });
        let mut dispatcher = CombatDispatcher::default();
        let original = dispatcher.degrees_per_count;
        dispatcher.calibration = Some(MouseCalibrationSample {
            process: current.process,
            settings_revision: current.settings_revision,
            camera_address: current.camera_address,
            yaw_degrees: 15.0,
            pitch_degrees: 5.0,
            x_counts: 10,
            y_counts: 5,
            physical_sequence: Some(2),
        });
        dispatcher.update_mouse_calibration(&current);
        assert_eq!(dispatcher.degrees_per_count, original);
        assert!(!dispatcher.calibration_ready);
        assert!(dispatcher.calibration.is_none());

    }

    #[test]
    fn vd_aim_calibration_counts_every_output_before_the_next_camera_sample() {

        let mut current = frame(&[]);
        current.camera_rotation = Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] };
        current.aim_mouse = Some(AimMouse { sequence: 2, moved: false, count_limit: None });
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.output.smoothing.method = UniversalSmoothingMethod::Snap;
        let aim = AimDecision {
            key: current.players[0].key,
            part: UniversalAimPart::Head,
            current_world_point: current.players[0].parts["Head"],
            world_point: Vec3 { x: 20.0, y: 5.0, z: -50.0 },
            screen_point: Vec2 { x: 600.0, y: 350.0 },
            output: UniversalCombatOutputMode::MouseRelative,
        };
        let mut dispatcher = CombatDispatcher::default();
        let mut backend = FakeBackend::default();
        for _ in 0..3 {

            dispatcher.update_mouse_calibration(&current);
            assert!(
                dispatcher
                    .dispatch_mouse(&current, &settings, &mut backend, aim)
                    .unwrap()
            );

        }
        let counts = backend.operations.iter().fold((0, 0), |(x, y), operation| {

            let Operation::Move(dx, dy) = operation else {
                panic!("unexpected input");
            };
            (x + dx, y + dy)

        });
        let sample = dispatcher.calibration.as_ref().unwrap();
        assert_eq!((sample.x_counts, sample.y_counts), counts);
        assert!(!dispatcher.calibration_ready);
        current.camera_rotation = look_at_rotation(current.camera_position, aim.world_point).unwrap();
        current.viewport_generation += 1;
        dispatcher.update_mouse_calibration(&current);
        assert!(dispatcher.calibration.is_none());
        assert!(dispatcher.calibration_ready);

    }

    #[test]
    fn mouse_calibration_counts_outputs_while_the_game_camera_is_unchanged() {

        for sequence in [None, Some(2)] {

            let mut current = frame(&[]);
            current.camera_rotation = Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] };
            current.aim_mouse = sequence.map(|sequence| AimMouse { sequence, moved: false, count_limit: None });
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.output.smoothing.method = UniversalSmoothingMethod::Snap;
            let aim = AimDecision {
                key: current.players[0].key,
                part: UniversalAimPart::Head,
                current_world_point: current.players[0].parts["Head"],
                world_point: Vec3 { x: 20.0, y: 5.0, z: -50.0 },
                screen_point: Vec2 { x: 600.0, y: 350.0 },
                output: UniversalCombatOutputMode::MouseRelative,
            };
            let mut dispatcher = CombatDispatcher::default();
            let original = dispatcher.degrees_per_count;
            let mut backend = FakeBackend::default();
            for _ in 0..4 {

                current.viewport_generation += 1;
                dispatcher.update_mouse_calibration(&current);
                assert!(
                    dispatcher
                        .dispatch_mouse(&current, &settings, &mut backend, aim)
                        .unwrap()
                );

            }
            let counts = backend.operations.iter().fold((0, 0), |(x, y), operation| {

                let Operation::Move(dx, dy) = operation else {
                    panic!("unexpected input");
                };
                (x + dx, y + dy)

            });
            let sample = dispatcher.calibration.unwrap();
            assert_eq!((sample.x_counts, sample.y_counts), counts, "{sequence:?}");
            assert!(!dispatcher.calibration_ready);
            current.camera_rotation = look_at_rotation(current.camera_position, aim.world_point).unwrap();
            current.viewport_generation += 1;
            let (yaw, pitch) = camera_angles(current.camera_rotation).unwrap();
            dispatcher.update_mouse_calibration(&current);
            assert!(dispatcher.calibration.is_none());
            assert!(dispatcher.calibration_ready);
            let expected_x =
                original.x * 0.8 + wrap_degrees(yaw - sample.yaw_degrees).abs() / counts.0.unsigned_abs() as f32 * 0.2;
            let expected_y =
                original.y * 0.8 + (pitch - sample.pitch_degrees).abs() / counts.1.unsigned_abs() as f32 * 0.2;
            assert!((dispatcher.degrees_per_count.x - expected_x).abs() < 0.00001);
            assert!((dispatcher.degrees_per_count.y - expected_y).abs() < 0.00001);

        }

    }

    #[test]
    fn vd_aim_assist_never_exceeds_the_current_physical_count_budget() {

        let mut current = frame(&[]);
        current.camera_rotation = Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] };
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.output.smoothing.method = UniversalSmoothingMethod::CriticalSpring;
        let aim = AimDecision {
            key: current.players[0].key,
            part: UniversalAimPart::Head,
            current_world_point: current.players[0].parts["Head"],
            world_point: Vec3 { x: 100.0, y: 40.0, z: -50.0 },
            screen_point: Vec2 { x: 700.0, y: 300.0 },
            output: UniversalCombatOutputMode::MouseRelative,
        };
        let mut dispatcher = CombatDispatcher::default();
        for budget in [0.0, 0.4, 1.0, 4.8, 12.0, 0.0] {

            let mut backend = FakeBackend::default();
            current.aim_mouse = Some(AimMouse { sequence: 2, moved: budget > 0.0, count_limit: Some(budget) });
            let applied = dispatcher.dispatch_mouse(&current, &settings, &mut backend, aim).unwrap();
            assert_eq!(applied, budget >= 1.0);
            for operation in backend.operations {

                let Operation::Move(x, y) = operation else {
                    panic!("aim emitted a non-motion input");
                };
                assert!(
                    (x as f32).hypot(y as f32) <= budget,
                    "{x},{y} exceeds {budget}"
                );

            }
            if budget > 0.0 {
                assert!(dispatcher.calibration.is_none());
            }
            assert_eq!(dispatcher.mouse_remainder, Vec2::default());

        }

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
