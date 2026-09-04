use super::combat_control_types::{CombatShadowDiffDto, CombatShadowReason};
use super::*;

#[path = "update/lifecycle.rs"]
mod lifecycle;
#[path = "update/shadow.rs"]
mod shadow;
use shadow::{build_combat_frame, silent_status};

impl UniversalEngine {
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
        let session_allowed = input_allowed
            && authenticated
            && focused
            && !menu_open
            && process.can_write()
            && !activity.combat_busy()
            && !activity.session_input_blocked;
        let session_released = session_allowed || self.session_tools.stop(&mut self.input).is_ok();
        let input_allowed = input_allowed && session_released && world_generation != 0;
        let __input_lost = self.state.input_allowed && !input_allowed;
        let __restore_error = (self.silent_restore_blocked || self.dispatcher_v2.blocked())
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
                || activity.anti_afk
                || activity.auto_clicker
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
        let mut hook_error = None;
        let physical_events = if settings.combat_v2.runtime_mode == UniversalCombatRuntimeMode::V2 {
            let hook_armed = activity.silent_aim
                && input_allowed
                && authenticated
                && focused
                && !menu_open
                && camera.is_some()
                && process.can_write()
                && self.dispatcher_v2.input_idle();
            hook_ready = arm_mouse_hook(process.hwnd, hook_armed);
            let events = std::iter::from_fn(next_mouse_event)
                .map(|event| match event {
                    PhysicalMouseEvent::Down => PhysicalButtonEvent::Down,
                    PhysicalMouseEvent::Up => PhysicalButtonEvent::Up,
                })
                .collect::<Vec<_>>();
            hook_error = take_hook_error();
            if hook_error.is_some() {
                arm_mouse_hook(process.hwnd, false);
                self.input.release_mouse();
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
                        input_allowed: input_allowed && hook_error.is_none(),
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
                started: self.started,
            };
            let mut receipt =
                self.dispatcher_v2
                    .dispatch(decision, frame, &settings.combat_v2, &mut backend);
            if let Some(error) = hook_error {
                receipt.error = Some(match receipt.error.take() {
                    Some(previous) => format!("{previous}; {error}"),
                    None => error,
                });
            }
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
            self.state.aimbot_target = decision
                .aim
                .and_then(|aim| v2_target_name(&frame.players, aim.key));
            self.state.aimbot_target_bone = decision.aim.map(|aim| aim.part);
            self.state.aimbot_screen_distance = decision
                .aim
                .map(|aim| screen_distance(frame.anchor, aim.screen_point));
            self.state.aimbot_prediction_point = decision.aim.map(|aim| aim.screen_point);
            self.state.silent_aim_target = decision
                .silent
                .and_then(|silent| v2_target_name(&frame.players, silent.key));
            self.state.triggerbot_target = decision
                .trigger
                .and_then(|trigger| v2_target_name(&frame.players, trigger.key));
            self.state.triggerbot_prediction_point = decision
                .trigger
                .and_then(|_| decision.telemetry.predicted_screen_point);
            let pointer_owner = matches!(
                receipt.owner,
                Some(CombatInputOwner::Camera | CombatInputOwner::RelativeMouse)
            );
            self.state.aimbot_input_result = pointer_owner.then(|| {
                receipt.error.clone().unwrap_or_else(|| {
                    if receipt.applied {
                        "dispatched".to_string()
                    } else {
                        "aligned".to_string()
                    }
                })
            });
            self.state.aimbot_status = if receipt.error.is_some()
                && pointer_owner
            {
                "dispatch_error"
            } else if receipt.applied && pointer_owner {
                "dispatched"
            } else if decision.aim.is_some() && pointer_owner {
                "aligned"
            } else if decision.aim.is_some() {
                "suppressed_by_arbiter"
            } else {
                "no_target"
            }
            .to_string();
            self.state.silent_aim_status =
                silent_status(activity.silent_aim, hook_ready, decision, &receipt).to_string();
            self.state.silent_aim_transaction_phase =
                format!("{:?}", receipt.silent_phase).to_lowercase();
            self.state.silent_aim_input_replayed = receipt.physical_replayed;
            self.state.silent_aim_part_redirected = receipt.silent_redirected;
            self.state.silent_aim_restored = receipt.silent_restored;
            if receipt.error.is_some() || !receipt.blocked {
                self.state.silent_aim_restore_error = receipt.error.clone();
            }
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
        self.session_tools.update(
            &mut self.input,
            &settings.utilities,
            activity.anti_afk,
            activity.auto_clicker,
            session_allowed
                && self.dispatcher_v2.input_idle()
                && self.silent_transaction.is_none()
                && !self.silent_restore_blocked,
            process.hwnd.0 as usize,
            now,
        );
        self.state.session_tools = self.session_tools.state.clone();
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
}

fn v2_target_name(players: &[PlayerData], key: PlayerKey) -> Option<String> {

    players
        .iter()
        .find(|player| player.key == key)
        .map(|player| player.name.clone())

}
