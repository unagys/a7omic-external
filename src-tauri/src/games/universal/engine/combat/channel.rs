use super::*;

impl TargetingEngine {
    pub(super) fn evaluate_channel(
        &mut self,
        channel: TargetChannel,
        frame: &CombatFrame,
        targeting: &UniversalTargetingSettings,
        activation_epoch: u64,
    ) -> Result<Option<FeatureEvaluation>, CombatDropReason> {
        let closest_shape_point = matches!(channel, TargetChannel::Trigger);
        let selected = {
            let state = match channel {
                TargetChannel::Aim => &mut self.aim_state,
                TargetChannel::Silent => &mut self.silent_state,
                TargetChannel::Trigger => &mut self.trigger_state,
            };
            state.lock_event = None;
            if targeting.sticky {
                Self::select_sticky(
                    state,
                    frame,
                    targeting,
                    activation_epoch,
                    &self.air_states,
                    closest_shape_point,
                )
            } else {
                *state = TargetState::default();
                best_candidate(
                    frame,
                    targeting,
                    activation_epoch,
                    true,
                    true,
                    &self.air_states,
                    closest_shape_point,
                )
            }
        };
        let Some(candidate) = selected else {
            return Ok(None);
        };
        let player = &frame.players[candidate.player_index];
        let estimate = self.motion_estimate(player, frame, &targeting.motion);
        let (predicted_world, timing, trajectory_screen) = predict_target(
            candidate.current_world,
            estimate,
            frame,
            targeting,
            self.dispatch_latency_ms,
        )?;
        let predicted_screen = world_to_screen(
            predicted_world,
            frame.matrix,
            frame.bounds.width as f32,
            frame.bounds.height as f32,
        )
        .ok_or(CombatDropReason::InvalidPrediction)?;
        let state = match channel {
            TargetChannel::Aim => &self.aim_state,
            TargetChannel::Silent => &self.silent_state,
            TargetChannel::Trigger => &self.trigger_state,
        };
        let lock_age_ms = state
            .target_lock
            .filter(|locked| locked.key == candidate.key)
            .map(|locked| duration_ms(frame.timestamp_qpc.saturating_sub(locked.acquired_at)));
        Ok(Some(FeatureEvaluation {
            candidate,
            predicted_world,
            predicted_screen,
            estimate,
            timing,
            trajectory_screen,
            lock_age_ms,
            challenger_margin: state.challenger_margin,
            challenger_dwell_ms: state.challenge.map(|challenge| {
                duration_ms(frame.timestamp_qpc.saturating_sub(challenge.started_at))
            }),
            lock_event: state.lock_event,
            fov_unit: targeting.fov.unit,
            fov_anchor: targeting.fov.anchor,
        }))
    }

    pub(super) fn update_trigger(
        &mut self,
        frame: &CombatFrame,
        settings: &UniversalCombatSettingsV2,
        evaluation: FeatureEvaluation,
        silent_active: bool,
    ) -> Option<TriggerDecision> {
        let trigger = &settings.trigger;
        let player = &frame.players[evaluation.candidate.player_index];
        let Some(shape) = predicted_shape_test(
            player,
            evaluation.candidate.part,
            evaluation.predicted_world,
            frame,
            trigger.hit_test,
            trigger.precision,
            evaluation.candidate.anchor,
            trigger.world_scale,
            trigger.screen_padding_px,
        ) else {
            if self.trigger_runtime.phase != UniversalTriggerPhase::Fired {
                self.trigger_runtime = TriggerRuntime {
                    phase: UniversalTriggerPhase::Armed,
                    ..Default::default()
                };
            }
            return self.pending_trigger_release(frame, trigger);
        };
        if !shape.contains {
            if self.trigger_runtime.phase != UniversalTriggerPhase::Fired {
                self.trigger_runtime = TriggerRuntime {
                    phase: UniversalTriggerPhase::Armed,
                    ..Default::default()
                };
            }
            return self.pending_trigger_release(frame, trigger);
        }
        if self.trigger_runtime.phase == UniversalTriggerPhase::Cooldown {
            if frame.timestamp_qpc < self.trigger_runtime.cooldown_until {
                return None;
            }
            self.trigger_runtime = TriggerRuntime {
                phase: UniversalTriggerPhase::Armed,
                ..Default::default()
            };
        }
        if self.trigger_runtime.phase == UniversalTriggerPhase::Fired {
            return self.pending_trigger_release(frame, trigger);
        }
        let same_target = self.trigger_runtime.key == Some(evaluation.candidate.key)
            && self.trigger_runtime.part == Some(evaluation.candidate.part)
            && self.trigger_runtime.settings_revision == frame.settings_revision
            && self.trigger_runtime.visibility == evaluation.candidate.visible
            && self.trigger_runtime.shape_signature == shape.signature;
        if !same_target
            || matches!(
                self.trigger_runtime.phase,
                UniversalTriggerPhase::Idle | UniversalTriggerPhase::Armed
            )
        {
            self.trigger_acquisition = self.trigger_acquisition.wrapping_add(1).max(1);
            let delay_ms = trigger_delay_ms(
                trigger,
                evaluation.candidate.key,
                frame.settings_revision,
                self.trigger_acquisition,
            );
            self.trigger_runtime = TriggerRuntime {
                phase: UniversalTriggerPhase::Dwelling,
                key: Some(evaluation.candidate.key),
                part: Some(evaluation.candidate.part),
                settings_revision: frame.settings_revision,
                started_at: frame.timestamp_qpc,
                delay_ms,
                visibility: evaluation.candidate.visible,
                shape_signature: shape.signature,
                roll: deterministic_roll(
                    evaluation.candidate.key,
                    frame.settings_revision ^ self.trigger_acquisition.rotate_left(23),
                    0xA7_0C,
                ),
                ..Default::default()
            };
        }
        if frame
            .timestamp_qpc
            .saturating_sub(self.trigger_runtime.started_at)
            < Duration::from_millis(self.trigger_runtime.delay_ms.into())
            || frame.physical_mouse_down
            || silent_active
        {
            return None;
        }
        if self.trigger_runtime.roll > trigger.fire_chance {
            self.trigger_runtime.phase = UniversalTriggerPhase::Cooldown;
            self.trigger_runtime.cooldown_until =
                frame.timestamp_qpc + Duration::from_millis(trigger.cooldown_ms.into());
            return None;
        }
        self.trigger_runtime.phase = UniversalTriggerPhase::Ready;
        self.trigger_runtime.pressed_at = frame.timestamp_qpc;
        Some(TriggerDecision {
            action: TriggerAction::Press,
            key: evaluation.candidate.key,
            part: evaluation.candidate.part,
            character_generation: evaluation.candidate.key.generation,
            settings_revision: frame.settings_revision,
            world_point: evaluation.predicted_world,
            roll: self.trigger_runtime.roll,
            approximate_shape: shape.approximate,
        })
    }

    pub(super) fn pending_trigger_release(
        &mut self,
        frame: &CombatFrame,
        settings: &crate::settings::UniversalTriggerSettings,
    ) -> Option<TriggerDecision> {
        if self.trigger_runtime.phase != UniversalTriggerPhase::Fired
            || frame
                .timestamp_qpc
                .saturating_sub(self.trigger_runtime.pressed_at)
                < Duration::from_millis(settings.release_ms.into())
        {
            return None;
        }
        let key = self.trigger_runtime.key?;
        let part = self.trigger_runtime.part?;
        self.trigger_runtime.cooldown_until =
            frame.timestamp_qpc + Duration::from_millis(settings.cooldown_ms.into());
        Some(TriggerDecision {
            action: TriggerAction::Release,
            key,
            part,
            character_generation: key.generation,
            settings_revision: self.trigger_runtime.settings_revision,
            world_point: Vec3::default(),
            roll: self.trigger_runtime.roll,
            approximate_shape: false,
        })
    }

    pub(crate) fn reset(&mut self, _reason: ResetReason) {
        self.histories.clear();
        self.air_states.clear();
        self.aim_state = TargetState::default();
        self.silent_state = TargetState::default();
        self.trigger_state = TargetState::default();
        self.trigger_runtime = TriggerRuntime::default();
        self.trigger_acquisition = 0;
        self.last_process = None;
        self.last_settings_revision = None;
        self.last_activation_epoch = None;
        self.dispatch_latency_ms = 0.0;
        self.motion_target = None;
    }

    pub(crate) fn locked_target(&self) -> Option<(PlayerKey, UniversalAimPart)> {
        self.motion_target
    }

    pub(crate) fn trigger_phase(&self) -> UniversalTriggerPhase {
        self.trigger_runtime.phase
    }

    pub(crate) fn record_dispatch(
        &mut self,
        decision: &CombatDecision,
        dispatched_owner: Option<CombatInputOwner>,
        applied: bool,
        dispatch_ms: f32,
    ) {
        if dispatch_ms.is_finite() && dispatch_ms >= 0.0 {
            let sample = dispatch_ms.min(50.0);
            self.dispatch_latency_ms = if self.dispatch_latency_ms <= f32::EPSILON {
                sample
            } else {
                self.dispatch_latency_ms * 0.8 + sample * 0.2
            };
        }
        let Some(trigger) = decision.trigger.filter(|_| {
            decision.owner == Some(CombatInputOwner::Trigger)
                && dispatched_owner == Some(CombatInputOwner::Trigger)
        }) else {
            return;
        };
        match (trigger.action, applied) {
            (TriggerAction::Press, true) => {
                self.trigger_runtime.phase = UniversalTriggerPhase::Fired;
            }
            (TriggerAction::Press, false) => {
                self.trigger_runtime = TriggerRuntime {
                    phase: UniversalTriggerPhase::Armed,
                    ..Default::default()
                };
            }
            (TriggerAction::Release, true) => {
                self.trigger_runtime.phase = UniversalTriggerPhase::Cooldown;
            }
            (TriggerAction::Release, false) => {
                self.trigger_runtime.phase = UniversalTriggerPhase::Fired;
            }
        }
    }
}
