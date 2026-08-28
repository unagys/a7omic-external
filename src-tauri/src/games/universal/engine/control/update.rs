use super::types::{CombatShadowDiffDto, CombatShadowReason};
use super::*;

impl UniversalEngine {
    pub(crate) fn with_auth(auth: AuthService) -> Self {
        Self {
            input: WindowsInput::with_auth(auth),
            ..Self::default()
        }
    }

    pub fn clear_input(&mut self) {
        disarm_mouse_hook();
        while next_mouse_event().is_some() {}
        self.input.release(ParryType::Mouse, 0);
        self.clear_aim_lock();
        self.silent_target = None;
        self.silent_transaction = None;
        self.silent_restore_blocked = false;
        self.reacquire_blocked = false;
        self.trigger_target = None;
        self.trigger_started = None;
        self.trigger_fired = None;
        self.last_click = None;
        self.aimbot_backoff_until = None;
        self.trigger_backoff_until = None;
        self.v2_activation_epoch = 0;
        self.v2_was_active = false;
        self.mouse_remainder = Vec2::default();
        self.last_aim_update = None;
        self.shake_offset = Vec2::default();
        self.targeting_v2.reset(ResetReason::InputLost);
        self.dispatcher_v2.reset();
        self.combat_frame_v2 = None;
        self.state = UniversalStateDto::default();
    }

    pub(crate) fn emergency_restore_v2(
        &mut self,
        players: &[PlayerData],
        process: &TargetProcess,
    ) -> DispatchReceipt {
        let now_qpc = Instant::now().saturating_duration_since(self.started);
        let mut backend = RuntimeDispatchBackend {
            process,
            input: &mut self.input,
            settings_revision: 0,
            now_qpc,
        };
        self.dispatcher_v2.emergency_restore(players, &mut backend)
    }

    pub fn reset_profile(&mut self) {
        let auth = self.input.auth();
        self.clear_input();
        *self = Self::with_auth(auth);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update(
        &mut self,
        players: &std::sync::Arc<[PlayerData]>,
        world_generation: u64,
        world_updated_at_ms: u64,
        local_position: Vec3,
        matrix: Mat4,
        bounds: WindowBounds,
        crosshair: Vec2,
        process: &TargetProcess,
        camera: Option<CameraAccess<'_>>,
        settings: &UniversalSettings,
        settings_revision: u64,
        activity: UniversalActivity,
        input_allowed: bool,
        authenticated: bool,
        focused: bool,
        menu_open: bool,
        ping_ms: Option<f32>,
        ping_sampled_at: Option<Instant>,
        visibility: VisibilityStatus,
        intent_max_age: Duration,
        render_interval: Duration,
        control_interval: Duration,
        now: Instant,
    ) -> UniversalStateDto {
        let __input_lost = self.state.input_allowed && !input_allowed;
        let __restore_error = self
            .silent_restore_blocked
            .then(|| self.state.silent_aim_restore_error.clone())
            .flatten();
        self.observed_at_ms = unix_ms();
        self.part_sequence = self.part_sequence.wrapping_add(1).max(1);
        self.resolver.sample(players);
        let resolved_players = (settings.aimbot.resolver || settings.silent_aim.resolver)
            .then(|| self.resolver.resolved_players(players));
        let aimbot_players = if settings.aimbot.resolver {
            resolved_players.as_deref().unwrap_or(players)
        } else {
            players
        };
        let silent_players = if settings.silent_aim.resolver {
            resolved_players.as_deref().unwrap_or(players)
        } else {
            players
        };
        self.state = UniversalStateDto {
            active: activity.aimbot
                || activity.silent_aim
                || activity.triggerbot
                || settings.esp.enabled,
            input_allowed,
            wallcheck_supported: visibility.capability == VisibilityCapability::Ready,
            visibility_capability: visibility.capability,
            visibility_generation: visibility.generation,
            visibility_age_ms: visibility.age_ms,
            viewport_generation: self
                .last_viewport
                .map(|viewport| viewport.generation)
                .unwrap_or_default(),
            viewport_age_ms: self.last_viewport.map(|viewport| {
                now.saturating_duration_since(viewport.captured_at)
                    .as_millis()
                    .min(u64::MAX as u128) as u64
            }),
            viewport_anchor_mode: self
                .last_viewport
                .map(|viewport| viewport.anchor_mode)
                .unwrap_or_default(),
            viewport_sample: self.last_viewport.map(|viewport| ViewportSampleDto {
                generation: viewport.generation,
                age_ms: now
                    .saturating_duration_since(viewport.captured_at)
                    .as_millis()
                    .min(u64::MAX as u128) as u64,
                x: viewport.bounds.x,
                y: viewport.bounds.y,
                width: viewport.bounds.width,
                height: viewport.bounds.height,
                anchor: viewport.anchor,
                cursor: viewport.cursor,
                anchor_mode: viewport.anchor_mode,
            }),
            world_snapshot: WorldSnapshotDto {
                generation: world_generation,
                sampled_at_ms: world_updated_at_ms,
                age_ms: self.observed_at_ms.saturating_sub(world_updated_at_ms),
                player_count: players.len(),
            },
            combat_v2_mode: settings.combat_v2.runtime_mode,
            aimbot_active: activity.aimbot,
            silent_aim_active: activity.silent_aim,
            silent_aim_restore_error: __restore_error,
            triggerbot_active: activity.triggerbot,
            esp_status: if settings.esp.enabled {
                "ready".to_string()
            } else {
                "disabled".to_string()
            },
            updated_at_ms: self.observed_at_ms,
            ..Default::default()
        };
        let v2_active = activity.aimbot || activity.triggerbot || activity.silent_aim;
        if v2_active && !self.v2_was_active {
            self.v2_activation_epoch = self.v2_activation_epoch.wrapping_add(1).max(1);
        } else if !v2_active && self.v2_was_active {
            self.targeting_v2.reset(ResetReason::ActivationReleased);
        }
        self.v2_was_active = v2_active;
        let mut hook_ready = false;
        let physical_events = if settings.combat_v2.runtime_mode == UniversalCombatRuntimeMode::V2 {
            let hook_armed = activity.silent_aim
                && input_allowed
                && authenticated
                && focused
                && !menu_open
                && camera.is_some()
                && process.can_write();
            hook_ready = arm_mouse_hook(process.hwnd, hook_armed);
            let events = std::iter::from_fn(next_mouse_event)
                .map(|event| match event {
                    PhysicalMouseEvent::Down => PhysicalButtonEvent::Down,
                    PhysicalMouseEvent::Up => PhysicalButtonEvent::Up,
                })
                .collect::<Vec<_>>();
            if let Some(error) = take_hook_error() {
                self.input.release(ParryType::Mouse, 0);
                self.state.silent_aim_restore_error = Some(error);
            }
            std::sync::Arc::<[PhysicalButtonEvent]>::from(events)
        } else {
            std::sync::Arc::from([])
        };
        let v2_evaluation = (settings.combat_v2.runtime_mode != UniversalCombatRuntimeMode::Legacy)
            .then(|| {
                let frame = build_combat_frame(
                    self.started,
                    self.part_sequence,
                    settings_revision,
                    players,
                    world_generation,
                    world_updated_at_ms,
                    local_position,
                    matrix,
                    bounds,
                    crosshair,
                    self.last_viewport.and_then(|viewport| viewport.cursor),
                    process,
                    camera,
                    self.last_viewport.map(|viewport| viewport.generation),
                    self.last_viewport.map(|viewport| viewport.anchor_mode),
                    self.last_viewport.map(|viewport| viewport.captured_at),
                    ping_ms,
                    ping_sampled_at,
                    visibility,
                    render_interval,
                    control_interval,
                    self.dispatcher_v2.physical_mouse_down(),
                    physical_events,
                    now,
                );
                let decision = self.targeting_v2.evaluate(
                    &frame,
                    &settings.combat_v2,
                    ActivationState {
                        focused,
                        authenticated,
                        input_allowed,
                        menu_open,
                        aimbot_active: activity.aimbot,
                        trigger_active: activity.triggerbot,
                        silent_active: activity.silent_aim,
                        activation_epoch: self.v2_activation_epoch,
                    },
                );
                (frame, decision)
            });
        if let Some((_, decision)) = &v2_evaluation {
            self.state.combat_v2_drop_reason = decision.drop_reason;
            self.state.combat_v2_telemetry = Some(decision.telemetry.clone());
        }
        if let Some((frame, _)) = &v2_evaluation {
            self.state.combat_v2_capabilities = frame.capabilities;
        }
        self.combat_frame_v2 = v2_evaluation.as_ref().map(|(frame, _)| frame.clone());
        let use_legacy = settings.combat_v2.runtime_mode != UniversalCombatRuntimeMode::V2;
        if use_legacy {
            self.update_aimbot(
                aimbot_players,
                local_position,
                matrix,
                bounds,
                crosshair,
                Some(process),
                camera,
                &settings.aimbot,
                activity.aimbot,
                activity.aimbot_prediction,
                activity.aimbot_shake,
                input_allowed,
                intent_max_age,
                now,
                self.part_sequence,
            );
            self.update_silent_aim(
                silent_players,
                local_position,
                matrix,
                bounds,
                crosshair,
                Some(process),
                camera,
                &settings.silent_aim,
                activity.silent_aim,
                activity.silent_aim_prediction,
                input_allowed,
                __input_lost,
                intent_max_age,
                now,
                self.part_sequence ^ 0x5A5A_5A5A_5A5A_5A5A,
            );
            self.update_triggerbot(
                players,
                local_position,
                matrix,
                bounds,
                crosshair,
                Some(process),
                &settings.triggerbot,
                activity.triggerbot,
                activity.triggerbot_prediction,
                input_allowed,
                __input_lost,
                intent_max_age,
                now,
                self.part_sequence ^ 0xA5A5_A5A5_A5A5_A5A5,
            );
        } else if let Some((frame, decision)) = &v2_evaluation {
            let mut backend = RuntimeDispatchBackend {
                process,
                input: &mut self.input,
                settings_revision,
                now_qpc: now.saturating_duration_since(self.started),
            };
            let receipt =
                self.dispatcher_v2
                    .dispatch(decision, frame, &settings.combat_v2, &mut backend);
            self.targeting_v2.record_dispatch(
                decision,
                receipt.owner,
                receipt.applied,
                receipt.dispatch_ms,
            );
            if let Some(telemetry) = self.state.combat_v2_telemetry.as_mut() {
                telemetry.dispatch_owner = receipt.owner;
                telemetry.dispatch_applied = receipt.applied;
                telemetry.dispatch_error.clone_from(&receipt.error);
                telemetry.dispatched_output = (receipt.applied
                    && matches!(
                        receipt.owner,
                        Some(CombatInputOwner::Camera | CombatInputOwner::RelativeMouse)
                    ))
                .then(|| decision.aim.map(|aim| aim.output))
                .flatten();
                telemetry.trigger_phase = activity
                    .triggerbot
                    .then_some(self.targeting_v2.trigger_phase());
            }
            self.state.aimbot_status = if receipt.error.is_some()
                && matches!(
                    receipt.owner,
                    Some(CombatInputOwner::Camera | CombatInputOwner::RelativeMouse)
                ) {
                "dispatch_error"
            } else if receipt.applied
                && matches!(
                    receipt.owner,
                    Some(CombatInputOwner::Camera | CombatInputOwner::RelativeMouse)
                )
            {
                "dispatched"
            } else if decision.aim.is_some() {
                "suppressed_by_arbiter"
            } else {
                "no_target"
            }
            .to_string();
            self.state.silent_aim_status = if receipt.blocked {
                "blocked"
            } else if !activity.silent_aim {
                "disabled"
            } else if !hook_ready {
                "hook_starting"
            } else if receipt.silent_redirected {
                "redirected"
            } else if receipt.silent_restored {
                "restored"
            } else {
                "armed"
            }
            .to_string();
            self.state.silent_aim_transaction_phase =
                format!("{:?}", receipt.silent_phase).to_lowercase();
            self.state.silent_aim_input_replayed = receipt.physical_replayed;
            self.state.silent_aim_part_redirected = receipt.silent_redirected;
            self.state.silent_aim_restored = receipt.silent_restored;
            self.state.silent_aim_restore_error = receipt.error.clone();
            self.state.silent_aim_redirect_point = decision.silent.map(|silent| silent.world_point);
            self.state.triggerbot_status =
                if receipt.error.is_some() && receipt.owner == Some(CombatInputOwner::Trigger) {
                    "dispatch_error"
                } else if receipt.applied && receipt.owner == Some(CombatInputOwner::Trigger) {
                    "dispatched"
                } else if activity.triggerbot {
                    "armed"
                } else {
                    "disabled"
                }
                .to_string();
            self.state.triggerbot_roll = decision.trigger.map(|trigger| trigger.roll);
            self.state.triggerbot_input_result = receipt
                .error
                .clone()
                .or_else(|| receipt.applied.then(|| "dispatched".to_string()));
            self.state.combat_v2_dispatch = Some(receipt);
        }
        self.state.combat_v2_shadow =
            if settings.combat_v2.runtime_mode == UniversalCombatRuntimeMode::Shadow {
                v2_evaluation
                    .as_ref()
                    .map(|(frame, decision)| self.shadow_diff(frame.frame_id, decision))
            } else {
                None
            };
        self.state.esp_players = count_esp_players(players, &settings.esp);
        if settings.esp.enabled && settings.esp.wallcheck && !self.state.wallcheck_supported {
            self.state.esp_status = "wallcheck_unavailable".to_string();
        }
        let channel = if activity.aimbot {
            Some("continuous_pointer")
        } else if activity.silent_aim || activity.triggerbot {
            Some("discrete_action")
        } else {
            None
        };
        self.state.control_intent = channel.map(|channel| ControlIntentDto {
            generation: self.part_sequence,
            channel: channel.to_string(),
            viewport_generation: self.state.viewport_generation,
            world_generation,
            age_ms: Instant::now()
                .saturating_duration_since(now)
                .as_millis()
                .min(u64::MAX as u128) as u64,
            dropped: self.state.aimbot_status == "stale_or_unfocused"
                || self.state.silent_aim_status == "stale_or_unfocused"
                || self.state.triggerbot_status == "stale_or_unfocused",
        });
        self.state.clone()
    }

    fn shadow_diff(&self, frame_id: u64, decision: &CombatDecision) -> CombatShadowDiffDto {
        let v2_aim = decision.aim.map(|aim| (aim.key, aim.part));
        let legacy_aim = self.aim_lock.map(|aim| (aim.key, aim.bone));
        CombatShadowDiffDto {
            frame_id,
            aimbot: compare_shadow_target(v2_aim, legacy_aim, decision.drop_reason),
            trigger: compare_shadow_key(
                decision.trigger.map(|trigger| trigger.key.player_address),
                self.trigger_target,
                decision.drop_reason,
            ),
            silent: compare_shadow_key(
                decision.silent.map(|silent| silent.key),
                self.silent_target,
                decision.drop_reason,
            ),
            v2_drop_reason: decision.drop_reason,
        }
    }
}

fn compare_shadow_target(
    v2: Option<(PlayerKey, UniversalAimPart)>,
    legacy: Option<(PlayerKey, UniversalAimPart)>,
    drop_reason: Option<CombatDropReason>,
) -> CombatShadowReason {
    match (v2, legacy) {
        (None, None) => CombatShadowReason::BothIdle,
        (Some(_), None) => CombatShadowReason::V2Only,
        (None, Some(_)) if drop_reason.is_some() => CombatShadowReason::V2Dropped,
        (None, Some(_)) => CombatShadowReason::LegacyOnly,
        (Some((v2_key, _)), Some((legacy_key, _))) if v2_key != legacy_key => {
            CombatShadowReason::TargetMismatch
        }
        (Some((_, v2_part)), Some((_, legacy_part))) if v2_part != legacy_part => {
            CombatShadowReason::PartMismatch
        }
        (Some(_), Some(_)) => CombatShadowReason::Match,
    }
}

fn compare_shadow_key<T: PartialEq>(
    v2: Option<T>,
    legacy: Option<T>,
    drop_reason: Option<CombatDropReason>,
) -> CombatShadowReason {
    match (v2, legacy) {
        (None, None) => CombatShadowReason::BothIdle,
        (Some(_), None) => CombatShadowReason::V2Only,
        (None, Some(_)) if drop_reason.is_some() => CombatShadowReason::V2Dropped,
        (None, Some(_)) => CombatShadowReason::LegacyOnly,
        (Some(v2), Some(legacy)) if v2 == legacy => CombatShadowReason::Match,
        (Some(_), Some(_)) => CombatShadowReason::TargetMismatch,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_combat_frame(
    started: Instant,
    frame_id: u64,
    settings_revision: u64,
    players: &std::sync::Arc<[PlayerData]>,
    world_sequence: u64,
    world_updated_at_ms: u64,
    local_position: Vec3,
    matrix: Mat4,
    bounds: WindowBounds,
    anchor: Vec2,
    cursor_anchor: Option<Vec2>,
    process: &TargetProcess,
    camera: Option<CameraAccess<'_>>,
    viewport_generation: Option<u64>,
    viewport_anchor_mode: Option<ViewportAnchorMode>,
    viewport_captured_at: Option<Instant>,
    ping_ms: Option<f32>,
    ping_sampled_at: Option<Instant>,
    visibility: VisibilityStatus,
    render_interval: Duration,
    control_interval: Duration,
    physical_mouse_down: bool,
    physical_events: std::sync::Arc<[PhysicalButtonEvent]>,
    now: Instant,
) -> CombatFrame {
    let timestamp_qpc = now.saturating_duration_since(started);
    let world_age_ms = unix_ms().saturating_sub(world_updated_at_ms);
    let world_timestamp_qpc = timestamp_qpc.saturating_sub(Duration::from_millis(world_age_ms));
    let viewport_timestamp_qpc = viewport_captured_at
        .map(|captured| captured.saturating_duration_since(started))
        .unwrap_or_default();
    let visibility_timestamp_qpc = visibility
        .age_ms
        .map(|age| timestamp_qpc.saturating_sub(Duration::from_millis(age)))
        .unwrap_or_default();
    let camera_position = camera
        .and_then(|camera| {
            process
                .read::<Vec3>(camera.address + offsets::camera::POSITION)
                .ok()
        })
        .unwrap_or_default();
    let camera_rotation = camera.and_then(|camera| {
        process
            .read::<Mat3>(camera.address + offsets::camera::ROTATION)
            .ok()
    });
    let camera_forward = camera_rotation
        .map(|rotation| Vec3 {
            x: -rotation.data[2],
            y: -rotation.data[5],
            z: -rotation.data[8],
        })
        .unwrap_or_default();
    let identity = process.identity_token();
    CombatFrame {
        frame_id,
        timestamp_qpc,
        process: CombatProcessIdentity {
            pid: process.pid,
            generation: identity,
            image_identity: identity
                ^ (process.module_base as u64).rotate_left(17)
                ^ process.module_size as u64,
        },
        settings_revision,
        world_sequence,
        world_timestamp_qpc,
        viewport_generation: viewport_generation.unwrap_or_default(),
        viewport_anchor_mode: viewport_anchor_mode.unwrap_or_default(),
        viewport_timestamp_qpc,
        visibility_generation: visibility.generation,
        visibility_timestamp_qpc,
        render_interval,
        control_interval,
        matrix,
        bounds,
        anchor,
        crosshair_anchor: screen_center(bounds),
        cursor_anchor,
        camera_position,
        camera_forward,
        camera_address: camera.map(|camera| camera.address).unwrap_or_default(),
        camera_rotation: camera_rotation.unwrap_or_default(),
        local_position,
        ping_ms,
        ping_timestamp_qpc: ping_sampled_at
            .map(|sampled| sampled.saturating_duration_since(started)),
        physical_mouse_down,
        physical_events,
        capabilities: CombatCapabilities {
            relative_mouse: true,
            camera_read: camera.is_some() && camera_rotation.is_some(),
            camera_write: camera.is_some() && process.can_write(),
            primitive_read: process.is_alive(),
            primitive_write: process.can_write(),
            precise_parts: has_precise_parts(players),
            visibility: visibility.capability == VisibilityCapability::Ready,
            trajectory: false,
        },
        players: players.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(address: usize) -> PlayerKey {
        PlayerKey {
            player_address: address,
            generation: 7,
        }
    }

    #[test]
    fn shadow_target_comparison_explains_every_difference() {
        assert_eq!(
            compare_shadow_target(None, None, None),
            CombatShadowReason::BothIdle
        );
        assert_eq!(
            compare_shadow_target(Some((key(1), UniversalAimPart::Head)), None, None),
            CombatShadowReason::V2Only
        );
        assert_eq!(
            compare_shadow_target(
                None,
                Some((key(1), UniversalAimPart::Head)),
                Some(CombatDropReason::WorldStale),
            ),
            CombatShadowReason::V2Dropped
        );
        assert_eq!(
            compare_shadow_target(
                Some((key(1), UniversalAimPart::Head)),
                Some((key(2), UniversalAimPart::Head)),
                None,
            ),
            CombatShadowReason::TargetMismatch
        );
        assert_eq!(
            compare_shadow_target(
                Some((key(1), UniversalAimPart::Head)),
                Some((key(1), UniversalAimPart::UpperTorso)),
                None,
            ),
            CombatShadowReason::PartMismatch
        );
        assert_eq!(
            compare_shadow_target(
                Some((key(1), UniversalAimPart::Head)),
                Some((key(1), UniversalAimPart::Head)),
                None,
            ),
            CombatShadowReason::Match
        );
    }

    #[test]
    fn shadow_key_comparison_never_uses_untyped_error_text() {
        assert_eq!(
            compare_shadow_key(Some(key(1)), Some(key(2)), None),
            CombatShadowReason::TargetMismatch
        );
        assert_eq!(
            compare_shadow_key(None, Some(key(1)), None),
            CombatShadowReason::LegacyOnly
        );
        assert_eq!(
            compare_shadow_key(Some(key(1)), Some(key(1)), None),
            CombatShadowReason::Match
        );
    }
}
