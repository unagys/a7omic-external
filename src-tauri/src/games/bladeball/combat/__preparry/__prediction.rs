use super::*;

impl Preparry {
    pub(super) fn candidate(
        &mut self,
        ball: &BallTelemetryDto,
        players: &PlayerRosterSnapshot,
        model: Option<usize>,
        lead_ms: f32,
        now_ms: u64,
        now: Instant,
    ) -> Result<PreparryContext, &'static str> {
        if self.blocks() {
            return Err("already_submitted");
        }
        if ball.local_target || ball.predictive_return {
            return Err("confirmed_threat_priority");
        }
        if let Some(reason) = preparry_guard(ball) {
            self.sample = None;
            return Err(reason);
        }
        let age = ball
            .observation_age_ms
            .filter(|age| age.is_finite() && (0.0..=__MAX_AGE_MS).contains(age))
            .ok_or("stale_ball")?;
        if now_ms.saturating_sub(players.updated_at_ms) > __MAX_AGE_MS as u64 {
            return Err("stale_roster");
        }
        let target_name = ball
            .target
            .as_deref()
            .filter(|target| !target.is_empty())
            .ok_or("target_unavailable")?;
        let mut matching = players
            .players
            .iter()
            .filter(|player| player.name == target_name);
        let target = matching.next().ok_or("target_unavailable")?;
        if matching.next().is_some()
            || target.character_address == 0
            || !target.health.is_finite()
            || target.health <= 0.0
        {
            return Err("target_unavailable");
        }
        if now_ms.saturating_sub(target.updated_at_ms) > __MAX_AGE_MS as u64 {
            return Err("stale_target");
        }
        let position = ball
            .position
            .filter(|p| finite(*p))
            .ok_or("motion_unavailable")?;
        let velocity = ball
            .observed_ball_velocity
            .filter(|v| finite(*v))
            .ok_or("motion_unavailable")?;
        let opponent = target
            .position
            .filter(|p| finite(*p))
            .ok_or("target_motion_unavailable")?;
        let opponent_velocity = target
            .root_velocity
            .filter(|p| finite(*p))
            .ok_or("target_motion_unavailable")?;
        let target_age_ms = now_ms.saturating_sub(target.updated_at_ms) as f32;
        let opponent = add(
            opponent,
            scale(opponent_velocity, (target_age_ms - age) / 1000.0),
        );
        let local = sub(
            position,
            ball.relative_position
                .filter(|p| finite(*p))
                .ok_or("local_motion_unavailable")?,
        );
        let local_velocity = ball
            .player_velocity
            .filter(|p| finite(*p))
            .ok_or("local_motion_unavailable")?;
        if !ball.reported_velocity_valid || !ball.reported_velocity_trusted {
            return Err("untrusted_velocity");
        }
        let speed = length(velocity);
        if !speed.is_finite() || speed < __MIN_SPEED {
            self.sample = None;
            return Err("below_minimum_speed");
        }
        if length(sub(opponent, local)) > __MAX_DISTANCE {
            self.sample = None;
            return Err("target_too_far");
        }
        let at = now
            .checked_sub(Duration::from_secs_f32(age / 1000.0))
            .ok_or("invalid_time")?;
        let previous = self.sample.clone();
        if previous
            .as_ref()
            .is_some_and(|old| old.position == position)
        {
            return Err("duplicate_observation");
        }
        let encounter = if let Some(old) = previous.as_ref().filter(|old| old.target == target.key)
        {
            old.encounter
        } else {
            self.next_encounter = self.next_encounter.wrapping_add(1).max(1);
            self.next_encounter
        };
        let sample = Sample {
            target: target.key,
            position,
            opponent_position: opponent,
            velocity,
            at,
            encounter,
        };
        self.sample = Some(sample);
        let previous = previous
            .filter(|old| old.target == target.key)
            .ok_or("waiting_for_motion")?;
        let dt = at
            .checked_duration_since(previous.at)
            .ok_or("invalid_time")?
            .as_secs_f32();
        if !(0.001..=0.080).contains(&dt) {
            return Err("motion_gap");
        }
        let measured = scale(sub(position, previous.position), 1.0 / dt);
        let measured_speed = length(measured);
        if measured_speed < __MIN_SPEED
            || length(sub(measured, velocity)) > speed * 0.35 + 5.0
            || dot(velocity, previous.velocity) < speed * length(previous.velocity) * 0.90
        {
            return Err("uncertain_motion");
        }
        let observed_relative = sub(position, opponent);
        if length(observed_relative) >= length(sub(previous.position, previous.opponent_position)) {
            return Err("not_approaching_target");
        }
        let target_step_error = length(sub(
            sub(opponent, previous.opponent_position),
            scale(opponent_velocity, dt),
        ));
        if target_step_error > 0.5 + length(opponent_velocity) * dt * 0.35 {
            return Err("target_motion_jump");
        }
        let position = add(position, scale(measured, age / 1000.0));
        let opponent = add(opponent, scale(opponent_velocity, age / 1000.0));
        let local = add(local, scale(local_velocity, age / 1000.0));
        let relative = sub(position, opponent);
        let relative_velocity = sub(measured, opponent_velocity);
        if -dot(relative, relative_velocity) < length(relative) * length(relative_velocity) * 0.85 {
            return Err("not_approaching_target");
        }
        let radius = ball
            .ball_radius
            .filter(|r| r.is_finite() && *r > 0.0)
            .ok_or("geometry_unavailable")?;
        let geometry = target_geometry(target, radius);
        let contact = geometry
            .ray_toi(relative, relative_velocity, __HORIZON)
            .ok_or("trajectory_miss")?;
        let contact_position = add(opponent, scale(opponent_velocity, contact));
        let future_local = add(local, scale(local_velocity, contact));
        let pair = sub(future_local, contact_position);
        let pair_distance = length(pair);
        if pair_distance > __MAX_DISTANCE {
            return Err("target_moving_away");
        }
        let return_velocity = scale(pair, speed / pair_distance.max(0.001));
        let return_time = CollisionGeometry::sphere(2.0 + radius)
            .ray_toi(
                scale(pair, -1.0),
                sub(return_velocity, local_velocity),
                __HORIZON,
            )
            .ok_or("return_unreachable")?;
        let contact_ms = contact * 1000.0;
        let return_ms = return_time * 1000.0;
        self.contact_ms = Some(contact_ms);
        self.return_ms = Some(return_ms);
        let cadence = ball
            .replication_interval_ms
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(dt * 1000.0)
            .min(80.0);
        if return_ms > cadence {
            return Err("wait_for_return");
        }
        if !lead_ms.is_finite() || lead_ms <= 0.0 || contact_ms + return_ms > lead_ms.min(250.0) {
            return Err("before_preparry_window");
        }
        Ok(PreparryContext {
            target: target.name.clone(),
            opponent: target.key,
            character: target.character_address,
            ball_id: ball.ball_id.clone().ok_or("ball_unavailable")?,
            local_model: model.ok_or("local_unavailable")?,
            encounter,
            opponent_position: opponent,
            opponent_velocity,
            velocity,
            ball_position: position,
            geometry,
            sampled_at: now,
            deadline: now + Duration::from_secs_f32((contact + return_time).max(0.001)),
            contact_ms,
            return_ms,
            lead_ms,
        })
    }
}
