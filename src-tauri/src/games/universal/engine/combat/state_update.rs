use super::*;

impl TargetingEngine {
    pub(super) fn sync_generation(&mut self, frame: &CombatFrame, activation: ActivationState) {
        if self
            .last_process
            .is_some_and(|value| value != frame.process)
        {
            self.reset(ResetReason::ProcessChanged);
        } else if self
            .last_settings_revision
            .is_some_and(|value| value != frame.settings_revision)
        {
            self.aim_state = TargetState::default();
            self.silent_state = TargetState::default();
            self.trigger_state = TargetState::default();
            self.trigger_runtime = TriggerRuntime::default();
        }
        if self
            .last_activation_epoch
            .is_some_and(|value| value != activation.activation_epoch)
        {
            self.aim_state = TargetState::default();
            self.silent_state = TargetState::default();
            self.trigger_state = TargetState::default();
            self.trigger_runtime = TriggerRuntime::default();
        }
        self.last_process = Some(frame.process);
        self.last_settings_revision = Some(frame.settings_revision);
        self.last_activation_epoch = Some(activation.activation_epoch);
    }

    pub(super) fn select_sticky(
        state: &mut TargetState,
        frame: &CombatFrame,
        settings: &UniversalTargetingSettings,
        activation_epoch: u64,
        air_states: &HashMap<PlayerKey, AirFallbackState>,
        closest_shape_point: bool,
    ) -> Option<Candidate> {
        let current = state.target_lock.and_then(|locked| {
            candidate_for_key(
                frame,
                settings,
                activation_epoch,
                locked.key,
                Some(locked.part),
                false,
                false,
                air_states,
                closest_shape_point,
            )
        });
        let Some(current) = current else {
            let invalidated = state.target_lock.take().is_some();
            if invalidated {
                state.lock_event = Some(CombatLockEvent::BreakInvalid);
                state.challenge = None;
                state.outside_fov = Debounce::default();
                state.occluded = Debounce::default();
                if settings.dont_reacquire {
                    state.reacquire_blocked = true;
                }
            }
            if state.reacquire_blocked {
                state.lock_event = Some(CombatLockEvent::ReacquireBlocked);
                return None;
            }
            let selected = best_candidate(
                frame,
                settings,
                activation_epoch,
                true,
                true,
                air_states,
                closest_shape_point,
            )?;
            Self::set_lock(
                state,
                selected,
                frame.timestamp_qpc,
                if invalidated {
                    CombatLockEvent::Switched
                } else {
                    CombatLockEvent::Acquired
                },
            );
            return Some(selected);
        };

        if settings.wallcheck && current.visible != Some(true) {
            if debounce_ready(
                &mut state.occluded,
                frame.timestamp_qpc,
                frame.visibility_generation,
                Duration::from_millis(settings.occlusion_break_ms.into()),
                2,
            ) {
                Self::break_lock(state, settings, CombatLockEvent::BreakOcclusion);
                return None;
            }
            return None;
        }
        state.occluded = Debounce::default();

        let break_radius = settings.fov.radius * settings.fov.break_scale;
        if settings.fov.gate_enabled && current.fov_metric > break_radius {
            if debounce_ready(
                &mut state.outside_fov,
                frame.timestamp_qpc,
                frame.world_sequence,
                Duration::from_millis(settings.break_dwell_ms.into()),
                u8::MAX,
            ) {
                Self::break_lock(state, settings, CombatLockEvent::BreakFov);
                return None;
            }
        } else {
            state.outside_fov = Debounce::default();
        }

        let Some(best) = best_candidate(
            frame,
            settings,
            activation_epoch,
            true,
            true,
            air_states,
            closest_shape_point,
        ) else {
            state.challenge = None;
            state.challenger_margin = None;
            return Some(current);
        };
        if best.key == current.key && best.part == current.part {
            state.challenge = None;
            state.challenger_margin = None;
            return Some(current);
        }
        let required = current.score.total * (1.0 - settings.switch_margin);
        if best.score.total > required {
            state.challenge = None;
            state.challenger_margin = None;
            return Some(current);
        }
        state.challenger_margin = Some(
            ((current.score.total - best.score.total) / current.score.total.abs().max(0.0001))
                .max(0.0),
        );

        let challenge = state.challenge.get_or_insert(Challenge {
            key: best.key,
            part: best.part,
            started_at: frame.timestamp_qpc,
        });
        if challenge.key != best.key || challenge.part != best.part {
            *challenge = Challenge {
                key: best.key,
                part: best.part,
                started_at: frame.timestamp_qpc,
            };
            return Some(current);
        }
        let dwell = frame.timestamp_qpc.saturating_sub(challenge.started_at);
        if dwell < Duration::from_millis(settings.switch_dwell_ms.into()) {
            return Some(current);
        }
        Self::set_lock(state, best, frame.timestamp_qpc, CombatLockEvent::Switched);
        Some(best)
    }

    pub(super) fn set_lock(
        state: &mut TargetState,
        selected: Candidate,
        now: Duration,
        event: CombatLockEvent,
    ) {
        state.target_lock = Some(TargetLock {
            key: selected.key,
            part: selected.part,
            acquired_at: now,
        });
        state.challenge = None;
        state.challenger_margin = None;
        state.lock_event = Some(event);
        state.outside_fov = Debounce::default();
        state.occluded = Debounce::default();
    }

    pub(super) fn break_lock(
        state: &mut TargetState,
        settings: &UniversalTargetingSettings,
        event: CombatLockEvent,
    ) {
        state.target_lock = None;
        state.challenge = None;
        state.challenger_margin = None;
        state.lock_event = Some(event);
        state.outside_fov = Debounce::default();
        state.occluded = Debounce::default();
        if settings.dont_reacquire {
            state.reacquire_blocked = true;
        }
    }

    pub(super) fn update_histories(
        &mut self,
        frame: &CombatFrame,
        settings: &UniversalMotionSettings,
    ) {
        let active = frame
            .players
            .iter()
            .map(|player| player.key)
            .collect::<Vec<_>>();
        self.histories.retain(|key, _| active.contains(key));
        for player in frame.players.iter() {
            let Some(position) = root_position(player).filter(|value| finite_vec3(*value)) else {
                continue;
            };
            let history = self.histories.entry(player.key).or_default();
            if history
                .samples
                .back()
                .is_some_and(|sample| sample.sequence == player.sequence)
            {
                continue;
            }
            if let Some(previous) = history.samples.back().copied() {
                let elapsed = frame
                    .world_timestamp_qpc
                    .saturating_sub(previous.timestamp)
                    .as_secs_f32();
                let distance = position.distance(previous.position);
                let speed = if elapsed > f32::EPSILON {
                    distance / elapsed
                } else {
                    f32::INFINITY
                };
                if distance > settings.teleport_distance_studs
                    || speed > settings.teleport_speed_studs_per_second
                {
                    history.samples.clear();
                }
            }
            history.samples.push_back(MotionSample {
                sequence: player.sequence,
                timestamp: frame.world_timestamp_qpc,
                position,
            });
            while history.samples.len() > settings.history_samples as usize {
                history.samples.pop_front();
            }
            let cutoff = frame
                .world_timestamp_qpc
                .saturating_sub(Duration::from_millis(settings.history_window_ms.into()));
            while history
                .samples
                .front()
                .is_some_and(|sample| sample.timestamp < cutoff)
            {
                history.samples.pop_front();
            }
        }
    }

    pub(super) fn update_air_states(&mut self, frame: &CombatFrame) {
        self.air_states
            .retain(|key, _| frame.players.iter().any(|player| player.key == *key));
        for player in frame.players.iter() {
            let state = self.air_states.entry(player.key).or_default();
            if let Some(grounded) = player.grounded {
                state.airborne = !grounded;
                state.stable_since = None;
                continue;
            }
            let Some(position) = root_position(player).filter(|value| finite_vec3(*value)) else {
                *state = AirFallbackState::default();
                continue;
            };
            let velocity_y = player
                .root_velocity
                .filter(|value| finite_vec3(*value))
                .map(|value| value.y);
            let displacement = self
                .histories
                .get(&player.key)
                .map(recent_vertical_displacement)
                .unwrap_or_default();
            if !state.airborne {
                state.airborne =
                    velocity_y.is_some_and(|value| value.abs() > 6.0) || displacement > 0.15;
                if state.airborne {
                    state.stable_since = None;
                }
                continue;
            }
            let exit_velocity = velocity_y.is_none_or(|value| value.abs() < 2.0);
            if !exit_velocity {
                state.stable_since = None;
                continue;
            }
            let Some(stable_since) = state.stable_since else {
                state.stable_since = Some(frame.world_timestamp_qpc);
                state.stable_y = position.y;
                continue;
            };
            if (position.y - state.stable_y).abs() >= 0.15 {
                state.stable_since = Some(frame.world_timestamp_qpc);
                state.stable_y = position.y;
                continue;
            }
            if frame.world_timestamp_qpc.saturating_sub(stable_since) >= Duration::from_millis(100)
            {
                state.airborne = false;
                state.stable_since = None;
            }
        }
    }

    pub(super) fn motion_estimate(
        &self,
        player: &PlayerData,
        frame: &CombatFrame,
        settings: &UniversalMotionSettings,
    ) -> MotionEstimate {
        let raw = player.root_velocity.filter(|value| finite_vec3(*value));
        if settings.source == UniversalMotionSource::ReportedVelocity {
            return MotionEstimate {
                raw_velocity: raw,
                resolved_velocity: raw,
                confidence: raw.map(|_| 1.0).unwrap_or_default(),
                ..Default::default()
            };
        }
        let fitted = self
            .histories
            .get(&player.key)
            .map(|history| fit_motion(history, frame, settings))
            .unwrap_or_default();
        if settings.source == UniversalMotionSource::History {
            return MotionEstimate {
                raw_velocity: raw,
                resolved_velocity: (fitted.valid
                    && fitted.confidence >= settings.history_confidence)
                    .then_some(fitted.velocity)
                    .filter(|value| finite_vec3(*value)),
                history_velocity: (fitted.valid && finite_vec3(fitted.velocity))
                    .then_some(fitted.velocity),
                acceleration: (fitted.acceleration_ready && finite_vec3(fitted.acceleration))
                    .then_some(fitted.acceleration),
                confidence: fitted.confidence,
                ..Default::default()
            };
        }

        let history_velocity =
            (fitted.valid && finite_vec3(fitted.velocity)).then_some(fitted.velocity);
        let acceleration = (fitted.acceleration_ready && finite_vec3(fitted.acceleration))
            .then_some(fitted.acceleration);
        let discrepancy = raw.zip(history_velocity).map(|(reported, history)| {
            let difference = reported.distance(history);
            let maximum_speed = vec3_length(reported).max(vec3_length(history));
            difference > 6.0_f32.max(0.35 * maximum_speed)
        });
        let history_ready = fitted.confidence >= settings.history_confidence;
        let mut raw_velocity_rejected = false;
        let resolved = if history_ready {
            if discrepancy == Some(true) {
                raw_velocity_rejected = true;
            }
            history_velocity
        } else if fitted.confidence >= settings.raw_fallback_confidence {
            raw
        } else {
            None
        };
        MotionEstimate {
            raw_velocity: raw,
            history_velocity,
            acceleration,
            resolved_velocity: resolved,
            confidence: fitted.confidence,
            raw_velocity_rejected,
        }
    }
}
