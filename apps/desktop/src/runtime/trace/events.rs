use super::*;

impl AutoParryTrace {
    pub(crate) fn enabled(&self) -> bool {

        self.sender.is_some() || self.clip.as_ref().is_some_and(|clip| clip.enabled())

    }

    pub(crate) fn status(&self) -> AutoParryTraceStatus {

        if let Some(clip) = &self.clip
            && (clip.busy() || self.sender.is_none())
        {
            return clip.status();
        }
        AutoParryTraceStatus {
            revision: self.revision,
            version: Some(env!("CARGO_PKG_VERSION").to_string()),
            binary_sha256: self.binary_sha256.clone(),
            settings_revision: self.last_settings_revision,
            settings_sha256: self.settings_sha256.clone(),
            enabled: self.enabled(),
            file: self
                .health
                .current_file
                .lock()
                .as_ref()
                .or(self.file.as_ref())
                .map(|path| path.to_string_lossy().into_owned()),
            submitted: self.sequence,
            written: self.health.written.load(Ordering::Relaxed),
            dropped: self.health.dropped.load(Ordering::Relaxed),
            error: self.health.error.lock().clone(),
        }

    }

    pub(super) fn submit(&mut self, now: Instant, payload: TracePayload) {

        if let TracePayload::Configuration { revision, sha256, .. } = &payload {

            self.last_settings_revision = Some(*revision);
            self.settings_sha256 = Some(sha256.clone());

        }
        if let Some(clip) = &mut self.clip
            && let Some(trace) = clip.trace.as_mut()
        {

            if self.sender.is_none() {

                trace.submit(now, payload);
                return;

            }
            trace.submit(now, payload.clone());

        }
        let Some(sender) = self.sender.as_ref() else {
            return;
        };

        self.sequence = self.sequence.saturating_add(1);
        let elapsed = now.checked_duration_since(self.origin);
        let record = TraceRecord {
            schema_version: 1,
            sequence: self.sequence,
            at_us: elapsed.map_or(0, |value| value.as_micros().min(u64::MAX as u128) as u64),
            wall_ms: unix_ms(),
            clock_reversed: elapsed.is_none(),
            payload,
        };

        if let Err(error) = sender.try_send(record) {

            self.health.dropped.fetch_add(1, Ordering::Relaxed);
            if matches!(error, TrySendError::Disconnected(_)) {

                *self.health.error.lock() = Some("diagnostics writer disconnected".to_string());
                self.health.failed.store(true, Ordering::Release);

            }

        }

        if self.health.failed.load(Ordering::Acquire) {
            self.sender = None;
        }

    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_combat(
        &mut self,
        started: Instant,
        target_pid: u32,
        settings_revision: u64,
        focused: bool,
        menu_focused: bool,
        input_allowed: bool,
        input_gate_reason: &'static str,
        ball: &BallTelemetryDto,
        combat: &CombatStateDto,
        balls: &[BallTelemetryDto],
    ) {

        if !self.enabled() {
            return;
        }

        let balls = balls
            .iter()
            .map(|candidate| {
                if candidate.ball_id == ball.ball_id && candidate.pass_generation == ball.pass_generation {
                    ball.clone()
                } else {
                    candidate.clone()
                }
            })
            .collect();
        let ball = Box::new(ball.clone());
        let combat = Box::new(combat.clone());
        self.submit(
            started,
            TracePayload::Combat {
                update_us: started.elapsed().as_micros().min(u64::MAX as u128) as u64,
                target_pid,
                settings_revision,
                focused,
                menu_focused,
                input_allowed,
                input_gate_reason,
                ball,
                combat,
                balls,
            },
        );

    }

    pub(crate) fn write(&mut self, state: &str, details: &str, now: Instant, force: bool) {

        let heartbeat_due = self.last_write.is_none_or(|last| {
            now.checked_duration_since(last).is_none_or(|elapsed| elapsed >= Duration::from_secs(1))
        });
        if !self.enabled() || (!force && state == self.last_state && !heartbeat_due) {
            return;
        }

        self.submit(now, TracePayload::Lifecycle { state: state.to_string(), details: details.to_string() });

        self.last_state.clear();
        self.last_state.push_str(state);
        self.last_write = Some(now);

    }
}

impl TraceRecord {
    pub(super) fn redact(&mut self, origin: Instant) {

        let TracePayload::Combat { ball, combat, balls, .. } = &mut self.payload else {
            return;
        };

        let local_name = ball.local_player.clone();
        let selected_name = combat.cursor_target.as_ref().map(|target| target.name.clone());

        let role = |name: &str| {
            if name.is_empty() {
                "unknown"
            } else if Some(name) == local_name.as_deref() {
                "local"
            } else if Some(name) == selected_name.as_deref() {
                "selected"
            } else {
                "other"
            }
        };

        let from = ball.from.take();
        let from_role = from.as_deref().map(&role);
        let local_role = ball.local_player.as_deref().map(&role);
        let target_role = ball.target.as_deref().map(&role);
        let observed_target_role = combat.observed_ball_target.as_deref().map(&role);
        let preparry_target_role = combat.preparry_target.as_deref().map(&role);
        let victim_role = combat.kill_pre_parry_victim.as_deref().map(&role);

        let mut names: Vec<_> = [
            ball.local_player.take(),
            ball.target.take(),
            from,
            selected_name.clone(),
            combat.observed_ball_target.take(),
            combat.preparry_target.take(),
            combat.kill_pre_parry_victim.take(),
        ]
        .into_iter()
        .flatten()
        .filter(|name| !name.is_empty())
        .collect();
        names.sort_unstable_by(|left, right| right.len().cmp(&left.len()));

        for candidate in balls.iter_mut() {

            for name in [candidate.local_player.take(), candidate.target.take(), candidate.from.take()]
                .into_iter()
                .flatten()
                .filter(|name| !name.is_empty())
            {
                if let Some(result) = &mut candidate.last_input_result {
                    *result = result.replace(&name, "[player]");
                }
            }
            candidate.local_player = candidate.local_alive.then(|| "local".to_string());
            candidate.target = Some(if candidate.local_target { "local" } else { "other" }.to_string());
            candidate.ball_name = None;
            candidate.ball_id = candidate.ball_id.take().map(|id| redact_ball_id(&id, origin));

        }

        for name in &names {

            ball.last_input_result = ball.last_input_result.take().map(|text| {
                if text.contains(name.as_str()) {
                    text.replace(name.as_str(), "[player]")
                } else {
                    text
                }
            });
            combat.last_input_result = combat.last_input_result.take().map(|text| {
                if text.contains(name.as_str()) {
                    text.replace(name.as_str(), "[player]")
                } else {
                    text
                }
            });

        }

        if let Some(target) = combat.cursor_target.as_mut() {
            target.name = "selected".to_string();
        }
        combat.cursor_pair = combat.cursor_pair.take().map(|_| "local->selected".to_string());
        combat.observed_ball_target = observed_target_role.map(str::to_string);
        combat.preparry_target = preparry_target_role.map(str::to_string);
        combat.kill_pre_parry_victim = victim_role.map(str::to_string);
        ball.from = from_role.map(str::to_string);
        ball.local_player = local_role.map(str::to_string);
        ball.target = target_role.map(str::to_string);
        ball.ball_name = None;

        ball.ball_id = ball.ball_id.take().map(|id| redact_ball_id(&id, origin));

    }
}

fn redact_ball_id(id: &str, origin: Instant) -> String {

    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    origin.hash(&mut hash);
    id.hash(&mut hash);
    format!("ball-{:016x}", hash.finish())

}
