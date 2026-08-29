use super::*;

impl TargetingEngine {
    pub(crate) fn evaluate(
        &mut self,
        frame: &CombatFrame,
        settings: &UniversalCombatSettingsV2,
        activation: ActivationState,
    ) -> CombatDecision {
        if let Some(reason) = validate_frame(frame, settings, activation) {
            match reason {
                CombatDropReason::Inactive => self.reset(ResetReason::ActivationReleased),
                CombatDropReason::FocusLost
                | CombatDropReason::AuthenticationLost
                | CombatDropReason::InputBlocked
                | CombatDropReason::MenuOpen
                | CombatDropReason::InvalidProcess
                | CombatDropReason::InvalidViewport
                | CombatDropReason::ViewportStale
                | CombatDropReason::WorldStale
                | CombatDropReason::FrameSkew
                | CombatDropReason::VisibilityStale
                | CombatDropReason::MissingCapability => self.reset(ResetReason::InputLost),
                _ => {}
            }
            return CombatDecision::dropped(frame.frame_id, reason);
        }
        self.sync_generation(frame, activation);
        self.update_histories(frame, &settings.aimbot.targeting.motion);
        self.update_air_states(frame);
        let mut first_error = None;
        let aim_evaluation =
            if activation.aimbot_active && output_capability(frame, settings.aimbot.output.mode) {
                match self.evaluate_channel(
                    TargetChannel::Aim,
                    frame,
                    &settings.aimbot.targeting,
                    activation.activation_epoch,
                ) {
                    Ok(value) => value,
                    Err(reason) => {
                        first_error = Some(reason);
                        None
                    }
                }
            } else {
                self.aim_state = TargetState::default();
                None
            };
        let silent_evaluation = if activation.silent_active
            && frame.capabilities.primitive_read
            && frame.capabilities.primitive_write
            && frame.capabilities.camera_read
        {
            match self.evaluate_channel(
                TargetChannel::Silent,
                frame,
                &settings.silent.targeting,
                activation.activation_epoch,
            ) {
                Ok(value) => value,
                Err(reason) => {
                    first_error.get_or_insert(reason);
                    None
                }
            }
        } else {
            self.silent_state = TargetState::default();
            None
        };
        let mut trigger_targeting = settings.trigger.targeting.clone();
        if settings.trigger.hit_test == UniversalTriggerHitTest::ClosestPart {
            trigger_targeting.hit_part_mode = UniversalHitPartMode::ClosestPart;
        }
        let trigger_precision_ready = settings.trigger.precision
            == UniversalTriggerPrecision::AllowApproximate
            || frame.capabilities.precise_parts;
        let trigger_evaluation = if activation.trigger_active
            && frame.capabilities.relative_mouse
            && trigger_precision_ready
        {
            match self.evaluate_channel(
                TargetChannel::Trigger,
                frame,
                &trigger_targeting,
                activation.activation_epoch,
            ) {
                Ok(value) => value,
                Err(reason) => {
                    first_error.get_or_insert(reason);
                    None
                }
            }
        } else {
            self.trigger_state = TargetState::default();
            self.trigger_runtime = TriggerRuntime::default();
            None
        };
        if activation.trigger_active
            && trigger_evaluation.is_none()
            && !matches!(
                self.trigger_runtime.phase,
                UniversalTriggerPhase::Fired | UniversalTriggerPhase::Cooldown
            )
        {
            self.trigger_runtime = TriggerRuntime {
                phase: UniversalTriggerPhase::Armed,
                ..Default::default()
            };
        }

        let aim = aim_evaluation.map(|evaluation| AimDecision {
            key: evaluation.candidate.key,
            part: evaluation.candidate.part,
            current_world_point: evaluation.candidate.current_world,
            world_point: evaluation.predicted_world,
            screen_point: evaluation.predicted_screen,
            output: settings.aimbot.output.mode,
        });
        let silent = silent_evaluation.and_then(|evaluation| {
            build_silent_decision(frame, evaluation, frame.settings_revision)
        });
        let trigger = self
            .pending_trigger_release(frame, &settings.trigger)
            .or_else(|| {
                trigger_evaluation.and_then(|evaluation| {
                    self.update_trigger(
                        frame,
                        settings,
                        evaluation,
                        activation.silent_active && !frame.physical_events.is_empty(),
                    )
                })
            });
        let owner = if silent.is_some() && !frame.physical_events.is_empty() {
            Some(CombatInputOwner::Silent)
        } else if trigger.is_some() {
            Some(CombatInputOwner::Trigger)
        } else {
            aim.map(|intent| match intent.output {
                UniversalCombatOutputMode::MouseRelative => CombatInputOwner::RelativeMouse,
                UniversalCombatOutputMode::CameraSmooth | UniversalCombatOutputMode::CameraSnap => {
                    CombatInputOwner::Camera
                }
            })
        };
        let (selected_telemetry, selected_channel) = match owner {
            Some(CombatInputOwner::Silent) => {
                (silent_evaluation, Some(CombatTargetChannel::Silent))
            }
            Some(CombatInputOwner::Trigger) => {
                (trigger_evaluation, Some(CombatTargetChannel::Trigger))
            }
            _ if aim_evaluation.is_some() => (aim_evaluation, Some(CombatTargetChannel::Aimbot)),
            _ if silent_evaluation.is_some() => {
                (silent_evaluation, Some(CombatTargetChannel::Silent))
            }
            _ => (trigger_evaluation, Some(CombatTargetChannel::Trigger)),
        };
        if owner.is_none() && selected_telemetry.is_none() {
            return CombatDecision::dropped(
                frame.frame_id,
                first_error.unwrap_or(CombatDropReason::NoTarget),
            );
        }
        self.motion_target = selected_telemetry
            .map(|evaluation| (evaluation.candidate.key, evaluation.candidate.part));
        let mut telemetry = selected_telemetry
            .map(|evaluation| {
                evaluation.telemetry(
                    frame,
                    owner.and_then(|owner| {
                        matches!(
                            owner,
                            CombatInputOwner::Camera | CombatInputOwner::RelativeMouse
                        )
                        .then_some(settings.aimbot.output.mode)
                    }),
                )
            })
            .unwrap_or_else(|| TargetingTelemetryDto {
                frame_id: frame.frame_id,
                ..Default::default()
            });
        telemetry.approximate_shape |= trigger.is_some_and(|value| value.approximate_shape);
        telemetry.channel = selected_channel;
        telemetry.trigger_phase = activation
            .trigger_active
            .then_some(self.trigger_runtime.phase);
        CombatDecision {
            aim,
            trigger,
            silent,
            owner,
            drop_reason: None,
            telemetry,
        }
    }
}
