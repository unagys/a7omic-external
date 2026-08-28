#[derive(Clone, Copy, Debug)]
pub(crate) struct MotionSample {
    pub(crate) at: Instant,
    pub(crate) ball_position: Vec3,
    pub(crate) player_position: Vec3,
    pub(crate) reported_ball_velocity: Vec3,
}

impl MotionSample {
    pub(crate) fn relative(self) -> Vec3 {
        sub(self.ball_position, self.player_position)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Segment {
    pub(crate) at: Option<Instant>,
    pub(crate) dt: f32,
    pub(crate) relative_velocity: Vec3,
    pub(crate) ball_velocity: Vec3,
    pub(crate) player_velocity: Vec3,
    pub(crate) closing: f32,
    pub(crate) distance_delta: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SegmentEvidence {
    pub velocity: Vec3,
    pub speed: f32,
    pub closing: f32,
    pub distance_delta: f32,
    pub dt: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct MotionEstimate {
    pub relative: Vec3,
    pub previous_relative: Option<Vec3>,
    pub paced_velocity: Vec3,
    pub latest_velocity: Vec3,
    pub fast_velocity: Vec3,
    pub raw_velocity: Option<Vec3>,
    pub player_velocity: Vec3,
    pub derived_speed: f32,
    pub relative_speed: f32,
    pub closing_speed: f32,
    pub closing_high: f32,
    pub sigma_velocity: f32,
    pub observation_age_ms: f32,
    pub replication_interval_ms: f32,
    pub confidence: f32,
    pub distinct_segments: usize,
    pub span_ms: f32,
    pub reported_trusted: bool,
    pub latest: SegmentEvidence,
    pub lateral_acceleration: Vec3,
    pub closing_acceleration_high: f32,
}

impl MotionEstimate {
    pub fn incoming(self) -> bool {
        (self.distinct_segments >= 2
            || (self.distinct_segments >= 1 && self.relative_speed >= __EXTREME_SPEED))
            && self.closing_high > __MIN_SPEED
    }
}

pub struct MotionTracker {
    samples: VecDeque<MotionSample>,
    ball_address: Option<usize>,
    raw_trust_run: u8,
    reported_trusted: bool,
}

impl Default for MotionTracker {
    fn default() -> Self {
        Self {
            samples: VecDeque::with_capacity(__HISTORY_CAPACITY),
            ball_address: None,
            raw_trust_run: 0,
            reported_trusted: false,
        }
    }
}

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

        let sample = MotionSample {
            at: now,
            ball_position,
            player_position,
            reported_ball_velocity,
        };
        if self.samples.back().is_some_and(|last| {
            length(sub(sample.ball_position, last.ball_position)) < __MIN_MOVEMENT
        }) {
            self.trim(now);
            return false;
        }

        self.samples.push_back(sample);
        while self.samples.len() > __HISTORY_CAPACITY {
            self.samples.pop_front();
        }
        self.trim(now);
        self.update_raw_trust();
        true
    }

    pub fn observation_age_ms(&self, now: Instant) -> Option<f32> {
        self.samples.back().map(|sample| {
            now.checked_duration_since(sample.at)
                .unwrap_or_default()
                .as_secs_f32()
                * 1_000.0
        })
    }

    pub fn estimate(&self, now: Instant) -> Option<MotionEstimate> {
        let latest_sample = *self.samples.back()?;
        let mut segments = [Segment::default(); __HISTORY_CAPACITY - 1];
        let count = self.fill_segments(&mut segments);
        if count == 0 {
            return None;
        }
        let segments = &segments[..count];
        let robust_relative = robust_velocity(segments, now, |segment| segment.relative_velocity);
        let robust_ball = robust_velocity(segments, now, |segment| segment.ball_velocity);
        let robust_player = robust_velocity(segments, now, |segment| segment.player_velocity);
        let paced_relative = paced_velocity(&self.samples).unwrap_or(robust_relative);
        let latest = segments[count - 1];
        let recent_start = count.saturating_sub(3);
        let fast = segments[recent_start..]
            .iter()
            .max_by(|left, right| left.closing.total_cmp(&right.closing))
            .copied()
            .unwrap_or(latest);
        let relative = latest_sample.relative();
        let relative_speed = length(paced_relative);
        let closing_speed = closing(relative, robust_relative);
        let raw_velocity = self
            .reported_trusted
            .then(|| sub(latest_sample.reported_ball_velocity, robust_player));
        let mut closing_high = closing(relative, paced_relative).max(0.0);
        if let Some(raw) = raw_velocity {
            closing_high = closing_high.max(closing(relative, raw));
        }
        let sigma_velocity = velocity_sigma(segments, robust_relative);
        let observation_age_ms = now
            .checked_duration_since(latest_sample.at)
            .unwrap_or_default()
            .as_secs_f32()
            * 1000.0;
        let span_ms = latest_sample
            .at
            .checked_duration_since(self.samples.front()?.at)
            .unwrap_or_default()
            .as_secs_f32()
            * 1000.0;
        let replication_interval_ms = replication_interval(&self.samples);
        let sample_score = (count as f32 / 6.0).clamp(0.0, 1.0);
        let stale_score = (1.0 - observation_age_ms / 180.0).clamp(0.0, 1.0);
        let noise_score = 1.0 / (1.0 + sigma_velocity / relative_speed.max(1.0));
        let (lateral_acceleration, closing_acceleration_high) =
            acceleration(segments, relative, robust_relative);

        Some(MotionEstimate {
            relative,
            previous_relative: (self.samples.len() >= 2)
                .then(|| self.samples[self.samples.len() - 2].relative()),
            paced_velocity: paced_relative,
            latest_velocity: latest.relative_velocity,
            fast_velocity: fast.relative_velocity,
            raw_velocity,
            player_velocity: robust_player,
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
        while self.samples.front().is_some_and(|sample| {
            now.checked_duration_since(sample.at)
                .is_some_and(|elapsed| elapsed > __HISTORY_WINDOW)
        }) {
            self.samples.pop_front();
        }
    }

    fn update_raw_trust(&mut self) {
        if self.samples.len() < 2 {
            return;
        }
        let newer = self.samples[self.samples.len() - 1];
        let older = self.samples[self.samples.len() - 2];
        let Some(elapsed) = newer.at.checked_duration_since(older.at) else {
            self.raw_trust_run = 0;
            self.reported_trusted = false;
            return;
        };
        if !(__MIN_SEGMENT..=__MAX_SEGMENT).contains(&elapsed) {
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
        let aligned = derived_speed >= __MIN_SPEED
            && reported_speed >= __MIN_SPEED
            && dot(normalized(derived), normalized(reported)) >= __RAW_ALIGNMENT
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
            if elapsed < __MIN_SEGMENT {
                continue;
            }
            older_index = Some(index);
            if elapsed > __MAX_SEGMENT {
                continue;
            }
            let dt = elapsed.as_secs_f32();
            let relative_delta = sub(newer.relative(), older.relative());
            if length(relative_delta) < __MIN_MOVEMENT {
                continue;
            }
            let relative_velocity = scale(relative_delta, 1.0 / dt);
            let ball_velocity = scale(sub(newer.ball_position, older.ball_position), 1.0 / dt);
            let player_velocity =
                scale(sub(newer.player_position, older.player_position), 1.0 / dt);
            if !valid_vec(relative_velocity)
                || !valid_vec(ball_velocity)
                || !valid_vec(player_velocity)
            {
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

pub(crate) fn replication_interval(samples: &VecDeque<MotionSample>) -> f32 {
    let start = samples.len().saturating_sub(7);
    let mut intervals = [0.0; 6];
    let mut count = 0;
    for index in (start + 1)..samples.len() {
        let Some(elapsed) = samples[index]
            .at
            .checked_duration_since(samples[index - 1].at)
        else {
            continue;
        };
        if elapsed < __MIN_SEGMENT || elapsed > Duration::from_millis(200) {
            continue;
        }
        intervals[count] = elapsed.as_secs_f32() * 1_000.0;
        count += 1;
    }
    intervals[..count].iter().copied().fold(0.0, f32::max)
}

pub(crate) fn paced_velocity(samples: &VecDeque<MotionSample>) -> Option<Vec3> {
    let latest = *samples.back()?;
    for older in samples.iter().rev().skip(1) {
        let elapsed = latest.at.checked_duration_since(older.at)?;
        if elapsed < __PACED_MIN_WINDOW {
            continue;
        }
        if elapsed > __PACED_MAX_WINDOW {
            break;
        }
        let velocity = scale(
            sub(latest.relative(), older.relative()),
            1.0 / elapsed.as_secs_f32(),
        );
        if valid_vec(velocity) && length(velocity) >= __MIN_SPEED {
            return Some(velocity);
        }
    }
    None
}
use super::*;
