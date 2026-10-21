use super::*;

impl TargetingEngine {
    pub(super) fn update_histories(&mut self, frame: &CombatFrame, settings: &UniversalMotionSettings) {

        let active = frame.players.iter().map(|player| player.key).collect::<Vec<_>>();
        self.histories.retain(|key, _| active.contains(key));
        for player in frame.players.iter() {

            let Some(position) = root_position(player).filter(|value| finite_vec3(*value)) else {
                continue;
            };
            let history = self.histories.entry(player.key).or_default();
            if history.samples.back().is_some_and(|sample| sample.sequence == player.sequence) {
                continue;
            }
            if let Some(previous) = history.samples.back().copied() {

                let elapsed = frame.world_timestamp_qpc.saturating_sub(previous.timestamp).as_secs_f32();
                let distance = position.distance(previous.position);
                let speed = if elapsed > f32::EPSILON {
                    distance / elapsed
                } else {
                    f32::INFINITY
                };
                if distance > settings.teleport_distance_studs || speed > settings.teleport_speed_studs_per_second {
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
            let cutoff =
                frame.world_timestamp_qpc.saturating_sub(Duration::from_millis(settings.history_window_ms.into()));
            while history.samples.front().is_some_and(|sample| sample.timestamp < cutoff) {
                history.samples.pop_front();
            }

        }

    }

    pub(super) fn update_air_states(&mut self, frame: &CombatFrame) {

        self.air_states.retain(|key, _| frame.players.iter().any(|player| player.key == *key));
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
            let velocity_y = player.root_velocity.filter(|value| finite_vec3(*value)).map(|value| value.y);
            let displacement = self.histories.get(&player.key).map(recent_vertical_displacement).unwrap_or_default();
            if !state.airborne {

                state.airborne = velocity_y.is_some_and(|value| value.abs() > 6.0) || displacement > 0.15;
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
            if frame.world_timestamp_qpc.saturating_sub(stable_since) >= Duration::from_millis(100) {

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
                resolved_velocity: (fitted.valid && fitted.confidence >= settings.history_confidence)
                    .then_some(fitted.velocity)
                    .filter(|value| finite_vec3(*value)),
                history_velocity: (fitted.valid && finite_vec3(fitted.velocity)).then_some(fitted.velocity),
                acceleration: (fitted.acceleration_ready && finite_vec3(fitted.acceleration))
                    .then_some(fitted.acceleration),
                confidence: fitted.confidence,
                ..Default::default()
            };
        }

        let history_velocity = (fitted.valid && finite_vec3(fitted.velocity)).then_some(fitted.velocity);
        let acceleration =
            (fitted.acceleration_ready && finite_vec3(fitted.acceleration)).then_some(fitted.acceleration);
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
