#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GeneratorSkillCheckFrame {
    pub(crate) active: bool,
    pub(crate) enabled: bool,
    pub(crate) generation: u64,
    pub(crate) goal_degrees: Option<f32>,
    pub(crate) in_generator_range: bool,
    pub(crate) input_allowed: bool,
    pub(crate) line_degrees: Option<f32>,
    pub(crate) local_is_survivor: bool,
    pub(crate) mapped: bool,
    pub(crate) perfect_skill_check: bool,
    pub(crate) sample_age_us: u64,
    pub(crate) sample_us: u64,
    pub(crate) skill_check_delay_ms: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GeneratorSkillCheckDecision {
    Fire,
    Hold,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GeneratorSkillCheckStatus {
    Submitted,
    Cancelled,
}

#[derive(Clone, Copy, Debug)]
struct RotationSample {
    generation: u64,
    line_degrees: f32,
    goal_degrees: f32,
    sample_us: u64,
}

#[derive(Debug, Default)]
pub(crate) struct GeneratorSkillCheckEngine {
    armed_generation: Option<u64>,
    cancelled_generation: Option<u64>,
    consumed_generation: Option<u64>,
    last_sample: Option<RotationSample>,
    motion_direction: Option<f32>,
    motion_samples: u8,
    degrees_per_us: Option<f32>,
    sample_gap_us: u64,
    target_entered_at_us: Option<u64>,
}

impl GeneratorSkillCheckEngine {
    pub(crate) fn update(
        &mut self,
        frame: GeneratorSkillCheckFrame,
    ) -> GeneratorSkillCheckDecision {
        if !frame.active {
            self.reset();
            return GeneratorSkillCheckDecision::Hold;
        }
        let Some(line_degrees) = frame.line_degrees.filter(|value| value.is_finite()) else {
            self.clear_tracking();
            return GeneratorSkillCheckDecision::Hold;
        };
        let Some(goal_degrees) = frame.goal_degrees.filter(|value| value.is_finite()) else {
            self.clear_tracking();
            return GeneratorSkillCheckDecision::Hold;
        };
        if !frame.enabled
            || !frame.in_generator_range
            || !frame.input_allowed
            || !frame.local_is_survivor
            || !frame.mapped
            || frame.generation == 0
        {
            self.clear_tracking();
            return GeneratorSkillCheckDecision::Hold;
        }
        if self.consumed_generation == Some(frame.generation)
            || self.cancelled_generation == Some(frame.generation)
        {
            return GeneratorSkillCheckDecision::Hold;
        }

        let (target_start, target_end) = if frame.perfect_skill_check {
            (__PERFECT_TARGET_START_DEGREES, __PERFECT_TARGET_END_DEGREES)
        } else {
            (__NORMAL_TARGET_START_DEGREES, __NORMAL_TARGET_END_DEGREES)
        };
        let inside_target = angle_inside(
            line_degrees,
            goal_degrees + target_start,
            goal_degrees + target_end,
        );
        let last_sample = self
            .last_sample
            .filter(|last| last.generation == frame.generation);
        let sample = RotationSample {
            generation: frame.generation,
            line_degrees,
            goal_degrees,
            sample_us: frame.sample_us,
        };

        let Some(last_sample) = last_sample else {
            self.clear_tracking();
            self.last_sample = Some(sample);
            return GeneratorSkillCheckDecision::Hold;
        };
        let Some(elapsed_us) = frame.sample_us.checked_sub(last_sample.sample_us) else {
            self.clear_tracking();
            return GeneratorSkillCheckDecision::Hold;
        };
        if elapsed_us == 0 {
            return GeneratorSkillCheckDecision::Hold;
        }
        if elapsed_us > __MAX_SAMPLE_GAP_US
            || signed_angle_delta(last_sample.goal_degrees, goal_degrees).abs() > 0.25
        {
            self.clear_tracking();
            self.last_sample = Some(sample);
            return GeneratorSkillCheckDecision::Hold;
        }

        let movement = signed_angle_delta(last_sample.line_degrees, line_degrees);
        if movement.abs() < __ARM_MOVEMENT_DEGREES {
            // repeated polls are not new motion samples.
            return self.target_decision(frame, inside_target);
        }
        if movement.abs() > __MAX_SAMPLE_MOVEMENT_DEGREES {
            self.clear_tracking();
            self.last_sample = Some(sample);
            return GeneratorSkillCheckDecision::Hold;
        }

        let direction = movement.signum();
        self.last_sample = Some(sample);
        self.degrees_per_us = Some(movement / elapsed_us as f32);
        self.sample_gap_us = elapsed_us;
        if self.motion_direction == Some(direction) {
            self.motion_samples = self.motion_samples.saturating_add(1);
        } else {
            self.armed_generation = None;
            self.motion_direction = Some(direction);
            self.motion_samples = 1;
            self.target_entered_at_us = None;
        }
        if self.motion_samples >= __ARM_MOTION_SAMPLES {
            self.armed_generation = Some(frame.generation);
        }
        if self.armed_generation != Some(frame.generation) {
            self.target_entered_at_us = None;
            return GeneratorSkillCheckDecision::Hold;
        }

        self.target_decision(frame, inside_target)
    }

    pub(crate) fn commit(&mut self, generation: u64) {
        self.consumed_generation = Some(generation);
    }

    pub(crate) fn status(&self, generation: u64) -> Option<GeneratorSkillCheckStatus> {
        if self.consumed_generation == Some(generation) {
            Some(GeneratorSkillCheckStatus::Submitted)
        } else if self.cancelled_generation == Some(generation) {
            Some(GeneratorSkillCheckStatus::Cancelled)
        } else {
            None
        }
    }

    pub(crate) fn reset(&mut self) {
        self.cancelled_generation = None;
        self.consumed_generation = None;
        self.clear_tracking();
    }

    pub(crate) fn cancel(&mut self) {
        if let Some(sample) = self.last_sample {
            self.cancelled_generation = Some(sample.generation);
        }
        self.clear_tracking();
    }

    pub(crate) fn pause(&mut self) {
        self.clear_tracking();
    }

    fn clear_tracking(&mut self) {
        self.armed_generation = None;
        self.last_sample = None;
        self.motion_direction = None;
        self.motion_samples = 0;
        self.degrees_per_us = None;
        self.sample_gap_us = 0;
        self.target_entered_at_us = None;
    }

    fn target_decision(
        &mut self,
        frame: GeneratorSkillCheckFrame,
        inside_target: bool,
    ) -> GeneratorSkillCheckDecision {
        if self.armed_generation != Some(frame.generation) || !inside_target {
            self.target_entered_at_us = None;
            return GeneratorSkillCheckDecision::Hold;
        }
        if self.target_entered_at_us.is_none() && frame.sample_age_us > __MAX_SAMPLE_GAP_US / 2 {
            return GeneratorSkillCheckDecision::Hold;
        }
        let entered_at = *self.target_entered_at_us.get_or_insert(frame.sample_us);
        let delay_us = u64::from(frame.skill_check_delay_ms.min(500)) * 1_000;
        let mut closing = false;
        if let Some(speed) = self
            .degrees_per_us
            .filter(|speed| speed.abs() > f32::EPSILON)
        {
            let (start, end) = if frame.perfect_skill_check {
                (__PERFECT_TARGET_START_DEGREES, __PERFECT_TARGET_END_DEGREES)
            } else {
                (__NORMAL_TARGET_START_DEGREES, __NORMAL_TARGET_END_DEGREES)
            };
            let relative =
                (frame.line_degrees.unwrap() - frame.goal_degrees.unwrap()).rem_euclid(360.0);
            let remaining = if speed > 0.0 {
                end - relative
            } else {
                relative - start
            };
            let remaining_us = remaining.max(0.0) / speed.abs();
            // prediction can reject an expired sample, never enter an unseen target.
            if frame.sample_age_us as f32 > remaining_us {
                self.target_entered_at_us = None;
                return GeneratorSkillCheckDecision::Hold;
            }
            closing = remaining_us
                <= frame
                    .sample_age_us
                    .saturating_add(self.sample_gap_us)
                    .saturating_add(1_000) as f32;
        }
        if frame.sample_us.saturating_sub(entered_at) >= delay_us || closing {
            GeneratorSkillCheckDecision::Fire
        } else {
            GeneratorSkillCheckDecision::Hold
        }
    }
}

const __ARM_MOVEMENT_DEGREES: f32 = 0.25;
const __ARM_MOTION_SAMPLES: u8 = 2;
const __MAX_SAMPLE_MOVEMENT_DEGREES: f32 = 90.0;
const __MAX_SAMPLE_GAP_US: u64 = 50_000;
const __NORMAL_TARGET_END_DEGREES: f32 = 116.0;
const __NORMAL_TARGET_START_DEGREES: f32 = 102.0;
const __PERFECT_TARGET_END_DEGREES: f32 = 114.0;
const __PERFECT_TARGET_START_DEGREES: f32 = 104.0;

fn angle_inside(angle: f32, start: f32, end: f32) -> bool {
    let angle = angle.rem_euclid(360.0);
    let start = start.rem_euclid(360.0);
    let end = end.rem_euclid(360.0);
    if start > end {
        angle >= start || angle <= end
    } else {
        angle >= start && angle <= end
    }
}

fn signed_angle_delta(from: f32, to: f32) -> f32 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

#[cfg(test)]
#[path = "__generator_skill_check_tests.rs"]
mod tests;
