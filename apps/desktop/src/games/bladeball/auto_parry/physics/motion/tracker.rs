use super::*;

impl MotionTracker {
    pub fn reset(&mut self) {

        self.samples.clear();
        self.ball_address = None;
        self.raw_trust_run = 0;
        self.reported_trusted = false;

    }

    pub fn push(
        &mut self,
        ball_address: usize,
        ball_position: Vec3,
        player_position: Vec3,
        reported_ball_velocity: Vec3,
        now: Instant,
    ) -> bool {

        if self.ball_address != Some(ball_address) {

            self.reset();
            self.ball_address = Some(ball_address);

        }

        let ball_moved = self
            .samples
            .back()
            .is_none_or(|last| length(sub(ball_position, last.ball_position)) >= min_movement);
        let relative = sub(ball_position, player_position);
        let relative_moved = self
            .samples
            .back()
            .is_none_or(|last| {
                length(relative).is_finite() && length(sub(relative, last.relative())) >= min_movement
            });
        if !ball_moved && !relative_moved {

            self.trim(now);
            return false;

        }
        let sample = MotionSample {
            at: now,
            ball_position,
            player_position,
            reported_ball_velocity,
            ball_update: ball_moved,
        };

        self.samples.push_back(sample);
        while self.samples.len() > history_capacity {
            if let Some(index) = self.samples.iter().position(|sample| !sample.ball_update) {
                self.samples.remove(index);
            } else {
                self.samples.pop_front();
            }
        }
        self.trim(now);
        if ball_moved {
            self.update_raw_trust();
        }
        true

    }

    pub fn observation_age_ms(&self, now: Instant) -> Option<f32> {

        self.samples
            .back()
            .map(|sample| {
            now.checked_duration_since(sample.at)
                .unwrap_or_default()
                .as_secs_f32()
                * 1_000.0
        })

    }

    pub fn ball_displacement_age_ms(&self, now: Instant) -> Option<f32> {

        self.samples
            .iter()
            .rev()
            .find(|sample| sample.ball_update)
            .map(|sample| {
                now.checked_duration_since(sample.at)
                    .unwrap_or_default()
                    .as_secs_f32()
                    * 1_000.0
            })

    }

    pub fn estimate(&self, now: Instant) -> Option<MotionEstimate> {

        let latest_sample = *self.samples.back()?;
        let mut segments = [Segment::default(); history_capacity - 1];
        let count = self.fill_segments(&mut segments);
        if count == 0 {
            return None;
        }
        let segments = &segments[..count];
        let robust_relative = robust_velocity(segments, now, |segment| segment.relative_velocity);
        let robust_ball = latest_ball_velocity(&self.samples)
            .unwrap_or_else(|| robust_velocity(segments, now, |segment| segment.ball_velocity));
        let robust_player = robust_velocity(segments, now, |segment| segment.player_velocity);
        let modeled_relative = sub(robust_ball, robust_player);
        let mut paced_relative = paced_velocity(&self.samples).unwrap_or_else(|| {
            if valid_vec(modeled_relative) && length(modeled_relative) >= min_speed {
                modeled_relative
            } else {
                robust_relative
            }
        });
        let latest = segments[count - 1];
        let recent_start = count.saturating_sub(3);
        let fast = segments[recent_start..]
            .iter()
            .max_by(|left, right| left.closing.total_cmp(&right.closing))
            .copied()
            .unwrap_or(latest);
        let relative = latest_sample.relative();
        // a measured speed jump must not wait for the old 40 ms travel average.
        let reported = sub(latest_sample.reported_ball_velocity, robust_player);
        let measured_speed = length(modeled_relative);
        let reported_speed = length(reported);
        let mut updates = self.samples.iter().rev().filter(|sample| sample.ball_update);
        let sustained_jump =
            updates.next().zip(updates.next()).zip(updates.next()).is_some_and(|((newer, previous), older)| {

                let Some(dt) =
                    previous.at.checked_duration_since(older.at).filter(|dt| (min_segment..=max_segment).contains(dt))
                else {
                    return false;
                };
                let previous_velocity =
                    sub(scale(sub(previous.ball_position, older.ball_position), 1.0 / dt.as_secs_f32()), robust_player);
                let previous_speed = length(previous_velocity);
                newer
                    .at
                    .checked_duration_since(previous.at)
                    .is_some_and(|dt| (min_segment..=max_segment).contains(&dt))
                    && previous_speed >= min_speed
                    && (0.80..=1.25).contains(&(measured_speed / previous_speed))
                    && dot(modeled_relative, previous_velocity) >= measured_speed * previous_speed * raw_alignment
                    && closing(relative, previous_velocity) > min_speed

            });
        let fresh_jump = count >= 2
            && self.ball_displacement_age_ms(now).is_some_and(|age| age <= 35.0)
            && now.saturating_duration_since(latest_sample.at) <= Duration::from_millis(35)
            && measured_speed >= if sustained_jump { min_speed } else { 150.0 }
            && measured_speed
                > length(paced_relative) * if sustained_jump { 1.25 } else { recent_speed_ratio } + recent_speed_margin
            && (sustained_jump
                || ((0.65..=1.55).contains(&(reported_speed / measured_speed))
                    && dot(modeled_relative, reported) >= measured_speed * reported_speed * raw_alignment))
            // a measured curve still owns its speed even when its tangent is oblique.
            && closing(relative, modeled_relative) > min_speed;
        if fresh_jump {
            paced_relative = modeled_relative;
        }
        let relative_speed = length(paced_relative);
        let closing_speed = closing(relative, robust_relative);
        let raw_velocity = self.reported_trusted.then(|| sub(latest_sample.reported_ball_velocity, robust_player));
        let mut closing_high = closing(relative, paced_relative).max(0.0);
        if let Some(raw) = raw_velocity {
            closing_high = closing_high.max(closing(relative, raw));
        }
        let sigma_velocity = velocity_sigma(segments, robust_relative);
        let observation_age_ms =
            now.checked_duration_since(latest_sample.at).unwrap_or_default().as_secs_f32() * 1000.0;
        let span_ms =
            latest_sample.at.checked_duration_since(self.samples.front()?.at).unwrap_or_default().as_secs_f32()
                * 1000.0;
        let replication_interval_ms = replication_interval(&self.samples);
        let sample_score = (count as f32 / 6.0).clamp(0.0, 1.0);
        let stale_score = (1.0 - observation_age_ms / 180.0).clamp(0.0, 1.0);
        let noise_score = 1.0 / (1.0 + sigma_velocity / relative_speed.max(1.0));
        let (lateral_acceleration, closing_acceleration_high) = acceleration(segments, relative, robust_relative);

        Some(MotionEstimate {
            relative,
            previous_relative: (self.samples.len() >= 2).then(|| self.samples[self.samples.len() - 2].relative()),
            paced_velocity: paced_relative,
            latest_velocity: latest.relative_velocity,
            fast_velocity: fast.relative_velocity,
            raw_velocity,
            player_velocity: robust_player,
            observed_ball_velocity: robust_ball,
            derived_speed: length(robust_ball),
            relative_speed,
            closing_speed,
            closing_high,
            sigma_velocity,
            observation_age_ms,
            replication_interval_ms,
            confidence: sample_score * stale_score * noise_score,
            distinct_segments: count,
            span_ms,
            reported_trusted: self.reported_trusted,
            latest: SegmentEvidence {
                velocity: latest.relative_velocity,
                speed: length(latest.relative_velocity),
                closing: latest.closing,
                distance_delta: latest.distance_delta,
                dt: latest.dt,
            },
            lateral_acceleration,
            closing_acceleration_high,
        })

    }

    fn trim(&mut self, now: Instant) {

        while self
            .samples
            .front()
            .is_some_and(|sample| {
                now.checked_duration_since(sample.at).is_some_and(|elapsed| elapsed > history_window)
            })
        {
            self.samples.pop_front();
        }

    }

    fn update_raw_trust(&mut self) {

        if self.samples.len() < 2 {
            return;
        }
        let newer = self.samples[self.samples.len() - 1];
        let Some(older) = self
            .samples
            .iter()
            .rev()
            .skip(1)
            .find(|older| {
                length(sub(newer.ball_position, older.ball_position)) >= min_movement
            })
        else {
            return;
        };
        let older = *older;
        let Some(elapsed) = newer.at.checked_duration_since(older.at) else {

            self.raw_trust_run = 0;
            self.reported_trusted = false;
            return;

        };
        if !(min_segment..=max_segment).contains(&elapsed) {

            self.raw_trust_run = 0;
            self.reported_trusted = false;
            return;

        }
        let seconds = elapsed.as_secs_f32();
        let derived = scale(sub(newer.ball_position, older.ball_position), 1.0 / seconds);
        let reported = newer.reported_ball_velocity;
        let derived_speed = length(derived);
        let reported_speed = length(reported);
        let ratio = reported_speed.max(derived_speed) / reported_speed.min(derived_speed).max(1.0);
        let aligned = derived_speed >= min_speed
            && reported_speed >= min_speed
            && dot(normalized(derived), normalized(reported)) >= raw_alignment
            && (0.65..=1.55).contains(&(reported_speed / derived_speed.max(1.0)))
            && ratio <= 1.55;
        if aligned {
            self.raw_trust_run = self.raw_trust_run.saturating_add(1);
        } else {
            self.raw_trust_run = 0;
        }
        self.reported_trusted = self.raw_trust_run >= 2;

    }

    fn fill_segments(&self, output: &mut [Segment]) -> usize {

        let mut count = 0;
        let mut older_index = None;
        for (index, newer) in self.samples.iter().enumerate() {

            let Some(previous_index) = older_index else {

                older_index = Some(index);
                continue;

            };
            let older = self.samples[previous_index];
            let Some(elapsed) = newer.at.checked_duration_since(older.at) else {
                continue;
            };
            if elapsed < min_segment {
                continue;
            }
            older_index = Some(index);
            if elapsed > max_segment {
                continue;
            }
            let dt = elapsed.as_secs_f32();
            let relative_delta = sub(newer.relative(), older.relative());
            if length(relative_delta) < min_movement {
                continue;
            }
            let relative_velocity = scale(relative_delta, 1.0 / dt);
            let ball_velocity = scale(sub(newer.ball_position, older.ball_position), 1.0 / dt);
            let player_velocity = scale(sub(newer.player_position, older.player_position), 1.0 / dt);
            if !valid_vec(relative_velocity) || !valid_vec(ball_velocity) || !valid_vec(player_velocity) {
                continue;
            }
            output[count] = Segment {
                at: Some(newer.at),
                dt,
                relative_velocity,
                ball_velocity,
                player_velocity,
                closing: closing(newer.relative(), relative_velocity),
                distance_delta: length(newer.relative()) - length(older.relative()),
            };
            count += 1;
            if count == output.len() {
                break;
            }

        }
        count

    }
}
