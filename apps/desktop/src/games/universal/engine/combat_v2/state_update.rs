use super::*;

impl TargetingEngine {
    pub(super) fn sync_generation(&mut self, frame: &CombatFrame, activation: ActivationState) {

        if self.last_process.is_some_and(|value| value != frame.process) {
            self.reset(ResetReason::ProcessChanged);
        } else if self.last_settings_revision.is_some_and(|value| value != frame.settings_revision) {

            self.aim_state = TargetState::default();
            self.silent_state = TargetState::default();
            self.trigger_state = TargetState::default();
            self.trigger_runtime = TriggerRuntime::default();

        }
        if self.last_activation_epoch.is_some_and(|value| value != activation.activation_epoch) {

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
            let selected =
                best_candidate(frame, settings, activation_epoch, true, true, air_states, closest_shape_point)?;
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

        let Some(best) = best_candidate(frame, settings, activation_epoch, true, true, air_states, closest_shape_point)
        else {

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
        state.challenger_margin =
            Some(((current.score.total - best.score.total) / current.score.total.abs().max(0.0001)).max(0.0));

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

    pub(super) fn set_lock(state: &mut TargetState, selected: Candidate, now: Duration, event: CombatLockEvent) {

        state.target_lock = Some(TargetLock { key: selected.key, part: selected.part, acquired_at: now });
        state.challenge = None;
        state.challenger_margin = None;
        state.lock_event = Some(event);
        state.outside_fov = Debounce::default();
        state.occluded = Debounce::default();

    }

    pub(super) fn break_lock(state: &mut TargetState, settings: &UniversalTargetingSettings, event: CombatLockEvent) {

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
}
