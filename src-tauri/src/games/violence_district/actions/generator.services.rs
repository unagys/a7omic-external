mod __generator_skill_check {
use crate::settings::SkillCheckMode;
use p256::elliptic_curve::rand_core::{OsRng, RngCore};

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
    pub(crate) skill_check_mode: Option<SkillCheckMode>,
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
    selected_window: Option<(u64, (f32, f32))>,
    random_state: u64,
}

impl GeneratorSkillCheckEngine {
    pub(crate) fn update(
        &mut self,
        frame: GeneratorSkillCheckFrame,
    ) -> GeneratorSkillCheckDecision {
        if !frame.active {
            // an unreadable prompt is not evidence of a new check.
            self.clear_tracking();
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

        let (target_start, target_end) = self.target_window(frame);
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
        if elapsed_us > __max_sample_gap_us
            || signed_angle_delta(last_sample.goal_degrees, goal_degrees).abs() > 0.25
        {
            self.clear_tracking();
            self.last_sample = Some(sample);
            return GeneratorSkillCheckDecision::Hold;
        }

        let movement = signed_angle_delta(last_sample.line_degrees, line_degrees);
        if movement.abs() < __arm_movement_degrees {
            // repeated polls are not new motion samples.
            return self.target_decision(frame, inside_target);
        }
        if movement.abs() > __max_sample_movement_degrees {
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
        if self.motion_samples >= __arm_motion_samples {
            self.armed_generation = Some(frame.generation);
        }
        if self.armed_generation != Some(frame.generation) {
            self.target_entered_at_us = None;
            return GeneratorSkillCheckDecision::Hold;
        }

        self.target_decision(frame, inside_target)
    }

    fn target_window(&mut self, frame: GeneratorSkillCheckFrame) -> (f32, f32) {
        if let Some((generation, window)) = self.selected_window
            && generation == frame.generation
        {
            return window;
        }
        let window = match frame.skill_check_mode {
            Some(SkillCheckMode::Randomize) => self.random_legit_window(frame),
            Some(SkillCheckMode::Legit) => {
                (__legit_target_start_degrees, __legit_target_end_degrees)
            }
            Some(SkillCheckMode::Perfect) => {
                (__perfect_target_start_degrees, __perfect_target_end_degrees)
            }
            None if frame.perfect_skill_check => {
                (__perfect_target_start_degrees, __perfect_target_end_degrees)
            }
            None => (__normal_target_start_degrees, __normal_target_end_degrees),
        };
        self.selected_window = Some((frame.generation, window));
        window
    }

    fn random_legit_window(&mut self, frame: GeneratorSkillCheckFrame) -> (f32, f32) {
        let mut os_bytes = [0_u8; 8];
        let os_random = if OsRng.try_fill_bytes(&mut os_bytes).is_ok() {
            u64::from_le_bytes(os_bytes)
        } else {
            0
        };
        self.random_state = self
            .random_state
            .wrapping_add(frame.sample_us)
            .wrapping_add(frame.generation)
            .wrapping_add(0x9e3779b97f4a7c15);
        let mut choice = self.random_state ^ os_random;
        choice = (choice ^ (choice >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        choice = (choice ^ (choice >> 27)).wrapping_mul(0x94d049bb133111eb);
        choice ^= choice >> 31;

        let safe_start = __legit_target_start_degrees + __random_target_margin_degrees;
        let safe_end = __legit_target_end_degrees - __random_target_margin_degrees;
        let travel = safe_end - safe_start - __random_target_width_degrees;
        let unit = (choice >> 40) as f32 / ((1_u32 << 24) - 1) as f32;
        let start = safe_start + travel * unit;

        (start, start + __random_target_width_degrees)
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
        self.selected_window = None;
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
        if self.target_entered_at_us.is_none() && frame.sample_age_us > __max_sample_gap_us / 2 {
            return GeneratorSkillCheckDecision::Hold;
        }
        let entered_at = *self.target_entered_at_us.get_or_insert(frame.sample_us);
        let delay_us = u64::from(frame.skill_check_delay_ms.min(500)) * 1_000;
        let mut closing = false;
        if let Some(speed) = self
            .degrees_per_us
            .filter(|speed| speed.abs() > f32::EPSILON)
        {
            let (start, end) = self.target_window(frame);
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

const __arm_movement_degrees: f32 = 0.25;
const __arm_motion_samples: u8 = 2;
const __max_sample_movement_degrees: f32 = 90.0;
const __max_sample_gap_us: u64 = 50_000;
const __legit_target_end_degrees: f32 = 155.0;
const __legit_target_start_degrees: f32 = 120.0;
const __normal_target_end_degrees: f32 = 116.0;
const __normal_target_start_degrees: f32 = 102.0;
const __perfect_target_end_degrees: f32 = 114.0;
const __perfect_target_start_degrees: f32 = 104.0;
const __random_target_margin_degrees: f32 = 4.0;
const __random_target_width_degrees: f32 = 10.0;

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
mod tests {
use super::*;

fn frame(line_degrees: f32, sample_us: u64) -> GeneratorSkillCheckFrame {
    GeneratorSkillCheckFrame {
        active: true,
        enabled: true,
        generation: 7,
        goal_degrees: Some(90.0),
        in_generator_range: true,
        input_allowed: true,
        line_degrees: Some(line_degrees),
        local_is_survivor: true,
        mapped: true,
        perfect_skill_check: false,
        skill_check_mode: None,
        sample_age_us: 0,
        sample_us,
        skill_check_delay_ms: 0,
    }
}

#[test]
fn an_inactive_gap_does_not_forget_a_submitted_check() {
    let mut engine = GeneratorSkillCheckEngine::default();
    engine.commit(7);
    assert_eq!(
        engine.update(GeneratorSkillCheckFrame {
            active: false,
            mapped: false,
            ..frame(170.0, 1_000)
        }),
        GeneratorSkillCheckDecision::Hold
    );
    for (line, sample_us) in [(170.0, 10_000), (180.0, 15_000), (193.0, 20_000)] {
        assert_eq!(
            engine.update(frame(line, sample_us)),
            GeneratorSkillCheckDecision::Hold
        );
    }
    assert_eq!(engine.status(7), Some(GeneratorSkillCheckStatus::Submitted));
    for (line, sample_us, expected) in [
        (170.0, 30_000, GeneratorSkillCheckDecision::Hold),
        (180.0, 35_000, GeneratorSkillCheckDecision::Hold),
        (193.0, 40_000, GeneratorSkillCheckDecision::Fire),
    ] {
        assert_eq!(
            engine.update(GeneratorSkillCheckFrame {
                generation: 8,
                ..frame(line, sample_us)
            }),
            expected
        );
    }
}

#[test]
fn uses_the_candidate_target_interval_instead_of_rotation_equality() {
    let mut engine = GeneratorSkillCheckEngine::default();

    for (line, sample_us) in [
        (30.0, 10_000),
        (60.0, 15_000),
        (90.0, 20_000),
        (120.0, 25_000),
        (150.0, 30_000),
        (180.0, 35_000),
    ] {
        assert_eq!(
            engine.update(frame(line, sample_us)),
            GeneratorSkillCheckDecision::Hold
        );
    }
    assert_eq!(
        engine.update(frame(193.0, 40_000)),
        GeneratorSkillCheckDecision::Fire
    );
}

#[test]
fn perfect_mode_uses_the_narrower_candidate_interval() {
    let mut engine = GeneratorSkillCheckEngine::default();
    let perfect_frame = |line_degrees, sample_us| GeneratorSkillCheckFrame {
        perfect_skill_check: true,
        ..frame(line_degrees, sample_us)
    };

    for (line, sample_us) in [(170.0, 10_000), (180.0, 15_000), (190.0, 20_000)] {
        assert_eq!(
            engine.update(perfect_frame(line, sample_us)),
            GeneratorSkillCheckDecision::Hold
        );
    }
    assert_eq!(
        engine.update(perfect_frame(193.0, 25_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(perfect_frame(194.0, 30_000)),
        GeneratorSkillCheckDecision::Fire
    );
}

#[test]
fn delay_requires_the_marker_to_remain_inside_before_firing() {
    let mut engine = GeneratorSkillCheckEngine::default();
    let delayed_frame = |line_degrees, sample_us| GeneratorSkillCheckFrame {
        skill_check_delay_ms: 10,
        ..frame(line_degrees, sample_us)
    };

    for (line, sample_us) in [
        (170.0, 1_000),
        (180.0, 5_000),
        (190.0, 10_000),
        (192.0, 15_000),
        (193.0, 20_000),
    ] {
        assert_eq!(
            engine.update(delayed_frame(line, sample_us)),
            GeneratorSkillCheckDecision::Hold
        );
    }
    assert_eq!(
        engine.update(delayed_frame(194.0, 25_000)),
        GeneratorSkillCheckDecision::Fire
    );
}

#[test]
fn holds_when_assistance_is_disabled_or_generator_is_out_of_range() {
    for blocked in [
        GeneratorSkillCheckFrame {
            enabled: false,
            ..frame(193.0, 20_000)
        },
        GeneratorSkillCheckFrame {
            in_generator_range: false,
            ..frame(193.0, 20_000)
        },
    ] {
        let mut engine = GeneratorSkillCheckEngine::default();

        assert_eq!(
            engine.update(frame(170.0, 10_000)),
            GeneratorSkillCheckDecision::Hold
        );
        assert_eq!(
            engine.update(frame(180.0, 15_000)),
            GeneratorSkillCheckDecision::Hold
        );
        assert_eq!(engine.update(blocked), GeneratorSkillCheckDecision::Hold);
    }
}

#[test]
fn does_not_fire_on_the_zero_degree_pre_animation_frame() {
    let mut engine = GeneratorSkillCheckEngine::default();
    let idle_frame = GeneratorSkillCheckFrame {
        goal_degrees: Some(0.0),
        line_degrees: Some(0.0),
        ..frame(0.0, 10_000)
    };

    assert_eq!(engine.update(idle_frame), GeneratorSkillCheckDecision::Hold);
    assert_eq!(
        engine.update(GeneratorSkillCheckFrame {
            sample_us: 18_000,
            ..idle_frame
        }),
        GeneratorSkillCheckDecision::Hold
    );
}

#[test]
fn fires_when_the_observed_line_enters_the_candidate_target() {
    let mut engine = GeneratorSkillCheckEngine::default();

    assert_eq!(
        engine.update(frame(170.0, 10_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(frame(180.0, 15_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(frame(193.0, 20_000)),
        GeneratorSkillCheckDecision::Fire
    );
}

#[test]
fn waits_for_an_observed_hit_instead_of_predicting_early() {
    let mut engine = GeneratorSkillCheckEngine::default();

    assert_eq!(
        engine.update(frame(180.0, 10_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(frame(187.0, 14_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(frame(190.0, 18_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(frame(191.0, 22_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(frame(192.0, 26_000)),
        GeneratorSkillCheckDecision::Fire
    );
}

#[test]
fn separation_without_two_motion_samples_does_not_arm() {
    let mut engine = GeneratorSkillCheckEngine::default();

    assert_eq!(
        engine.update(frame(70.0, 10_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(frame(90.0, 20_000)),
        GeneratorSkillCheckDecision::Hold
    );
}

#[test]
fn ignores_the_opposite_side_of_the_circle_and_invalid_contracts() {
    let mut engine = GeneratorSkillCheckEngine::default();

    assert_eq!(
        engine.update(frame(270.0, 10_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(GeneratorSkillCheckFrame {
            mapped: false,
            ..frame(90.0, 20_000)
        }),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(GeneratorSkillCheckFrame {
            local_is_survivor: false,
            ..frame(90.0, 30_000)
        }),
        GeneratorSkillCheckDecision::Hold
    );
}

#[test]
fn latches_one_committed_input_per_qte_generation() {
    let mut engine = GeneratorSkillCheckEngine::default();

    assert_eq!(
        engine.update(frame(170.0, 5_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(frame(180.0, 7_500)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(frame(193.0, 10_000)),
        GeneratorSkillCheckDecision::Fire
    );
    engine.commit(7);
    assert_eq!(
        engine.update(frame(90.0, 11_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(GeneratorSkillCheckFrame {
            active: false,
            ..frame(90.0, 12_000)
        }),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(GeneratorSkillCheckFrame {
            generation: 8,
            line_degrees: Some(170.0),
            ..frame(90.0, 13_000)
        }),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(GeneratorSkillCheckFrame {
            generation: 8,
            line_degrees: Some(180.0),
            ..frame(90.0, 18_000)
        }),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(GeneratorSkillCheckFrame {
            generation: 8,
            ..frame(193.0, 23_000)
        }),
        GeneratorSkillCheckDecision::Fire
    );
}

#[test]
fn an_uncommitted_engine_decision_can_be_proposed_again() {
    let mut engine = GeneratorSkillCheckEngine::default();

    assert_eq!(
        engine.update(frame(170.0, 5_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(frame(180.0, 7_500)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(frame(193.0, 10_000)),
        GeneratorSkillCheckDecision::Fire
    );
    assert_eq!(
        engine.update(frame(193.0, 11_000)),
        GeneratorSkillCheckDecision::Fire
    );
}

#[test]
fn pausing_preserves_submitted_and_cancelled_generation_latches() {
    for submitted in [false, true] {
        let mut engine = GeneratorSkillCheckEngine::default();
        engine.update(frame(170.0, 10_000));
        if submitted {
            engine.commit(7);
        } else {
            engine.cancel();
        }
        engine.pause();
        let status = if submitted {
            GeneratorSkillCheckStatus::Submitted
        } else {
            GeneratorSkillCheckStatus::Cancelled
        };
        assert_eq!(engine.status(7), Some(status));
        for (line, at) in [(170.0, 30_000), (180.0, 35_000), (193.0, 40_000)] {
            assert_eq!(
                engine.update(frame(line, at)),
                GeneratorSkillCheckDecision::Hold
            );
        }
        engine.update(GeneratorSkillCheckFrame {
            active: false,
            ..frame(0.0, 45_000)
        });
        for (line, at, expected) in [
            (170.0, 50_000, GeneratorSkillCheckDecision::Hold),
            (180.0, 55_000, GeneratorSkillCheckDecision::Hold),
            (193.0, 60_000, GeneratorSkillCheckDecision::Fire),
        ] {
            assert_eq!(
                engine.update(GeneratorSkillCheckFrame {
                    generation: 8,
                    ..frame(line, at)
                }),
                expected
            );
        }
    }
}

#[test]
fn selected_skill_check_modes_use_distinct_vd_zones() {
    for (mode, expected) in [
        (SkillCheckMode::Perfect, (104.0, 114.0)),
        (SkillCheckMode::Legit, (120.0, 155.0)),
    ] {
        let mut engine = GeneratorSkillCheckEngine::default();
        let sample = GeneratorSkillCheckFrame {
            skill_check_mode: Some(mode),
            ..frame(170.0, 1_000)
        };
        assert_eq!(engine.target_window(sample), expected);
        assert_eq!(engine.update(sample), GeneratorSkillCheckDecision::Hold);
        assert_eq!(
            engine.update(GeneratorSkillCheckFrame {
                ..frame(180.0, 6_000)
            }),
            GeneratorSkillCheckDecision::Hold
        );
        assert_eq!(
            engine.update(GeneratorSkillCheckFrame {
                ..frame(195.0, 11_000)
            }),
            if mode == SkillCheckMode::Perfect {
                GeneratorSkillCheckDecision::Fire
            } else {
                GeneratorSkillCheckDecision::Hold
            }
        );
        if mode == SkillCheckMode::Legit {
            assert_eq!(
                engine.update(frame(212.0, 16_000)),
                GeneratorSkillCheckDecision::Fire
            );
        }
    }
}

#[test]
fn randomize_selects_once_per_generation_and_keeps_the_committed_latch() {
    let mut engine = GeneratorSkillCheckEngine::default();
    let mut starts = std::collections::BTreeSet::new();
    for generation in 1..=64 {
        let sample = GeneratorSkillCheckFrame {
            generation,
            skill_check_mode: Some(SkillCheckMode::Randomize),
            ..frame(170.0, generation * 1_000)
        };
        let window = engine.target_window(sample);
        assert!(
            window.0 >= 124.0,
            "random target starts outside the safe Legit interior: {window:?}"
        );
        assert!(
            window.1 <= 151.0,
            "random target ends outside the safe Legit interior: {window:?}"
        );
        assert!((window.1 - window.0 - 10.0).abs() < 0.0001);
        starts.insert((window.0 * 1_000.0) as u32);
        engine.pause();
        for time in 1..=5 {
            assert_eq!(
                engine.target_window(GeneratorSkillCheckFrame {
                    sample_us: sample.sample_us + time * 1_000,
                    ..sample
                }),
                window
            );
        }
        engine.commit(generation);
        assert_eq!(engine.update(sample), GeneratorSkillCheckDecision::Hold);
    }
    assert!(
        starts.len() > 16,
        "randomize repeated too few safe Legit positions: {}",
        starts.len()
    );
}

}

}

mod __generator_skill_check_observer {
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::offsets;
use crate::process::{ProcessIo, TargetProcess, read_value};
use crate::sdk::Instance;
use crate::services::players::PlayerKey;
use crate::shared::latest_slot::LatestSlot;

const __discovery_interval: Duration = Duration::from_millis(250);

mod __skill_check_reader {
use super::*;

pub(super) struct Reader {
    started_at: Instant,
    generation: u64,
    active: bool,
    check: usize,
    last_rotations: Option<(f32, f32)>,
    restart_line: Option<f32>,
    last_discovery: Option<Instant>,
    mapping: GeneratorSkillCheckMapping,
    player: PlayerKey,
    character: usize,
}

impl Reader {
    pub(super) fn new(started_at: Instant) -> Self {
        Self {
            started_at,
            generation: 0,
            active: false,
            check: 0,
            last_rotations: None,
            restart_line: None,
            last_discovery: None,
            mapping: GeneratorSkillCheckMapping::default(),
            player: PlayerKey::default(),
            character: 0,
        }
    }

    #[cfg(test)]
    pub(super) fn set_generation_for_test(&mut self, generation: u64) {

        self.generation = generation;

    }

    pub(super) fn read(
        &mut self,
        process: &dyn ProcessIo,
        request: GeneratorSkillCheckRequest,
    ) -> GeneratorSkillCheckObservation {
        if request.player != self.player || request.character != self.character {
            self.player = request.player;
            self.character = request.character;
            self.mapping = GeneratorSkillCheckMapping::default();
            self.clear_active_check();
            self.last_discovery = None;
        }
        if !current_character(process, self.player, self.character) {
            return self.unavailable();
        }
        let now = Instant::now();
        if !self.mapping.has_candidate()
            || self
                .last_discovery
                .is_none_or(|last| now.saturating_duration_since(last) >= __discovery_interval)
        {
            self.mapping = find_mapping(process, self.player.player_address).unwrap_or_default();
            self.last_discovery = Some(now);
        }
        let sample_started = Instant::now();
        let selection = select_active(process, self.mapping);
        let candidate = selection.ok().flatten();
        let rotations = candidate.and_then(|candidate| read_rotations(process, candidate));
        let consistent = selection.is_ok()
            && (candidate.is_none() || rotations.is_some())
            && select_active(process, self.mapping) == selection;
        if !current_character(process, self.player, self.character) {
            return self.unavailable();
        }
        let observed_at = Instant::now();
        let read_span = observed_at.saturating_duration_since(sample_started);
        let reliable = consistent && read_span <= Duration::from_millis(25);
        // unknown reads must not rearm an already submitted check.
        if reliable {
            let active = candidate.is_some();
            let check = candidate.map_or(0, |candidate| candidate.check);
            let replaced = active && (!self.active || self.check != check);
            let restarted =
                active && !replaced && rotations.is_some_and(|current| self.restarted(current));
            if replaced || restarted {
                self.generation = self.generation.wrapping_add(1).max(1);
                self.restart_line = None;
            }
            self.active = active;
            self.check = check;
            self.last_rotations = rotations;
            if !active {
                self.restart_line = None;
            }
        } else {
            self.last_rotations = None;
            self.restart_line = None;
        }
        GeneratorSkillCheckObservation {
            player: self.player,
            character: self.character,
            active: reliable && self.active,
            generation: self.generation,
            goal_degrees: rotations.map(|(goal, _)| goal),
            line_degrees: rotations.map(|(_, line)| line),
            mapped: reliable && candidate.is_some() && rotations.is_some(),
            observed_at: Some(observed_at),
            sample_us: observed_at
                .saturating_duration_since(self.started_at)
                .as_micros()
                .min(u64::MAX as u128) as u64,
            read_span_us: read_span.as_micros().min(u64::MAX as u128) as u64,
        }
    }

    fn restarted(&mut self, (_, line): (f32, f32)) -> bool {
        let Some((_, previous_line)) = self.last_rotations else {
            return false;
        };
        if let Some(reset) = self.restart_line {
            if line > reset + 0.25 && line < 90.0 {
                return true;
            }
            if (line - reset).abs() > 0.25 {
                self.restart_line = None;
            }
        }
        // confirm forward motion after a reset; one bad rotation must not unlock Space.
        if (0.0..=45.0).contains(&line) && (90.0..315.0).contains(&previous_line) {
            self.restart_line = Some(line);
        }
        false
    }

    fn unavailable(&mut self) -> GeneratorSkillCheckObservation {
        self.mapping = GeneratorSkillCheckMapping::default();
        self.last_discovery = None;
        self.last_rotations = None;
        self.restart_line = None;
        GeneratorSkillCheckObservation {
            player: self.player,
            character: self.character,
            active: false,
            generation: self.generation,
            ..Default::default()
        }
    }

    fn clear_active_check(&mut self) {
        self.active = false;
        self.check = 0;
        self.last_rotations = None;
        self.restart_line = None;
    }
}
}
use __skill_check_reader::Reader;

#[derive(Clone, Copy, Debug)]
struct GeneratorSkillCheckRequest {
    player: PlayerKey,
    character: usize,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct GeneratorSkillCheckObservation {
    pub(crate) player: PlayerKey,
    pub(crate) character: usize,
    pub(crate) active: bool,
    pub(crate) generation: u64,
    pub(crate) goal_degrees: Option<f32>,
    pub(crate) line_degrees: Option<f32>,
    pub(crate) mapped: bool,
    pub(crate) observed_at: Option<Instant>,
    pub(crate) sample_us: u64,
    pub(crate) read_span_us: u64,
}

#[derive(Debug, Default)]
struct GeneratorSkillCheckMailbox {
    request: LatestSlot<GeneratorSkillCheckRequest>,
    result: LatestSlot<GeneratorSkillCheckObservation>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GeneratorSkillCheckCandidate {
    player: usize,
    gui: usize,
    check: usize,
    goal: usize,
    line: usize,
    prompt: usize,
}

#[derive(Clone, Copy, Debug, Default)]
struct GeneratorSkillCheckMapping {
    candidates: [GeneratorSkillCheckCandidate; 2],
}

pub(crate) struct GeneratorSkillCheckObserver {
    mailbox: Arc<GeneratorSkillCheckMailbox>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl GeneratorSkillCheckObserver {
    pub(crate) fn spawn(process: TargetProcess) -> Result<Self, String> {
        let mailbox = Arc::new(GeneratorSkillCheckMailbox::default());
        let worker_mailbox = Arc::clone(&mailbox);
        let running = Arc::new(AtomicBool::new(true));
        let worker_running = Arc::clone(&running);
        let thread = thread::Builder::new()
            .name("a7omic-violence-generator-skill-check".to_string())
            .spawn(move || {
                let mut reader = Reader::new(Instant::now());

                while worker_running.load(Ordering::Acquire) {
                    let Some(request) = worker_mailbox.request.wait(Duration::from_millis(10))
                    else {
                        continue;
                    };
                    if !worker_running.load(Ordering::Acquire) {
                        break;
                    }
                    let observation = reader.read(&process, request);
                    if !worker_running.load(Ordering::Acquire) {
                        break;
                    }
                    worker_mailbox.result.publish(observation);
                }
            })
            .map_err(|error| {
                format!("violence district generator skill-check observer could not start: {error}")
            })?;

        Ok(Self {
            mailbox,
            running,
            thread: Some(thread),
        })
    }

    pub(crate) fn refresh(
        &self,
        player: PlayerKey,
        character: usize,
    ) -> Option<GeneratorSkillCheckObservation> {
        self.mailbox
            .request
            .publish(GeneratorSkillCheckRequest { player, character });
        self.mailbox.result.take().filter(|observation| {
            observation.player == player && observation.character == character
        })
    }

    pub(crate) fn stopped(&self) -> bool {
        self.thread.as_ref().is_some_and(JoinHandle::is_finished)
    }
}

impl Drop for GeneratorSkillCheckObserver {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        self.mailbox.request.wake();
        // the worker owns its reader until its current bounded sample ends.
        self.thread.take();
    }
}

impl GeneratorSkillCheckCandidate {
    fn complete(self) -> bool {
        self.player != 0
            && self.gui != 0
            && self.prompt != 0
            && self.check != 0
            && self.goal != 0
            && self.line != 0
    }
}

impl GeneratorSkillCheckMapping {
    fn has_candidate(self) -> bool {
        self.candidates
            .into_iter()
            .any(|candidate| candidate.complete())
    }
}

fn find_mapping(process: &dyn ProcessIo, player: usize) -> Option<GeneratorSkillCheckMapping> {
    if player == 0 {
        return None;
    }
    let gui = Instance::new(process, player)
        .find_child("PlayerGui")
        .ok()
        .flatten()?;
    let candidates = [
        find_candidate(process, player, gui.address, "SkillCheckPromptGui"),
        find_candidate(process, player, gui.address, "SkillCheckPromptGui-con"),
    ];
    let mapping = GeneratorSkillCheckMapping { candidates };
    mapping.has_candidate().then_some(mapping)
}

fn find_candidate(
    process: &dyn ProcessIo,
    player: usize,
    gui: usize,
    name: &str,
) -> GeneratorSkillCheckCandidate {
    let Some(prompt) = Instance::new(process, gui).find_child(name).ok().flatten() else {
        return GeneratorSkillCheckCandidate::default();
    };
    let Some(check) = prompt.find_child("Check").ok().flatten() else {
        return GeneratorSkillCheckCandidate::default();
    };
    let Some(goal) = check.find_child("Goal").ok().flatten() else {
        return GeneratorSkillCheckCandidate::default();
    };
    let Some(line) = check.find_child("Line").ok().flatten() else {
        return GeneratorSkillCheckCandidate::default();
    };
    GeneratorSkillCheckCandidate {
        player,
        gui,
        check: check.address,
        goal: goal.address,
        line: line.address,
        prompt: prompt.address,
    }
}

fn select_active(
    process: &dyn ProcessIo,
    mapping: GeneratorSkillCheckMapping,
) -> Result<Option<GeneratorSkillCheckCandidate>, ()> {
    if !mapping.has_candidate() {
        return Err(());
    }
    let mut selected = None;
    for candidate in mapping.candidates {
        if !candidate.complete() {
            continue;
        }
        if !read_active(process, candidate).ok_or(())? {
            continue;
        }
        if selected.is_some_and(|current| current != candidate) {
            return Err(());
        }
        selected = Some(candidate);
    }
    Ok(selected)
}

fn read_active(process: &dyn ProcessIo, candidate: GeneratorSkillCheckCandidate) -> Option<bool> {
    if !candidate.complete() {
        return Some(false);
    }
    for (child, parent) in [
        (candidate.gui, candidate.player),
        (candidate.prompt, candidate.gui),
        (candidate.check, candidate.prompt),
        (candidate.goal, candidate.check),
        (candidate.line, candidate.check),
    ] {
        if read_value::<usize>(process, child + offsets::instance::__parent).ok()? != parent {
            return None;
        }
    }
    let prompt_enabled = read_bool(process, candidate.prompt + offsets::gui_object::__enabled)?;
    let check_visible = read_bool(process, candidate.check + offsets::gui_object::__visible)?;
    let goal_visible = read_bool(process, candidate.goal + offsets::gui_object::__visible)?;
    let line_visible = read_bool(process, candidate.line + offsets::gui_object::__visible)?;
    Some(prompt_enabled && check_visible && goal_visible && line_visible)
}

#[cfg(test)]
mod visibility_tests {
use std::collections::HashMap;
use std::sync::atomic::AtomicUsize;

use bytemuck::{Pod, bytes_of};

use crate::process::ProcessError;

use super::*;

#[derive(Default)]
struct Memory(HashMap<usize, u8>);

impl Memory {
    fn set<T: Pod>(&mut self, address: usize, value: T) {
        self.0.extend(
            bytes_of(&value)
                .iter()
                .enumerate()
                .map(|(index, byte)| (address + index, *byte)),
        );
    }

    fn name(&mut self, address: usize, name: &str) {
        let container = address + 0x800;
        let string = container + offsets::instance::__name;
        self.set(address + offsets::instance::__name_container, container);
        let data = if name.len() >= 16 {
            self.set(string, string + 0x80);
            string + 0x80
        } else {
            string
        };
        self.0.extend(
            name.bytes()
                .enumerate()
                .map(|(index, value)| (data + index, value)),
        );
        self.set(string + offsets::misc::__string_length, name.len() as u64);
    }

    fn children(&mut self, address: usize, children: &[usize]) {
        let list = address + 0x900;
        let entries = address + 0xa00;
        self.set(address + offsets::instance::__children_start, list);
        self.set(list, entries);
        self.set(
            list + offsets::instance::__children_end,
            entries + children.len() * 0x10,
        );
        for (index, child) in children.iter().enumerate() {
            self.set(entries + index * 0x10, *child);
        }
    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
        let expected = buffer.len();
        for (index, value) in buffer.iter_mut().enumerate() {
            *value = *self
                .0
                .get(&(address + index))
                .ok_or(ProcessError::PartialTransfer {
                    address,
                    actual: index,
                    expected,
                })?;
        }
        Ok(())
    }
}

fn candidate(memory: &mut Memory, base: usize) -> GeneratorSkillCheckCandidate {
    let result = GeneratorSkillCheckCandidate {
        player: base,
        gui: base + 0x1000,
        prompt: base + 0x2000,
        check: base + 0x3000,
        goal: base + 0x4000,
        line: base + 0x5000,
    };
    for (child, parent) in [
        (result.gui, result.player),
        (result.prompt, result.gui),
        (result.check, result.prompt),
        (result.goal, result.check),
        (result.line, result.check),
    ] {
        memory.set(child + offsets::instance::__parent, parent);
    }
    memory.set(result.prompt + offsets::gui_object::__enabled, 1_u8);
    for child in [result.check, result.goal, result.line] {
        memory.set(child + offsets::gui_object::__visible, 1_u8);
    }
    result
}

#[test]
fn hidden_ancestors_or_markers_never_offer_a_skill_check() {
    for hidden in 0..4 {
        let mut memory = Memory::default();
        let candidate = candidate(&mut memory, 0x10000);
        assert_eq!(read_active(&memory, candidate), Some(true));
        let address = match hidden {
            0 => candidate.prompt + offsets::gui_object::__enabled,
            1 => candidate.check + offsets::gui_object::__visible,
            2 => candidate.goal + offsets::gui_object::__visible,
            _ => candidate.line + offsets::gui_object::__visible,
        };
        memory.set(address, 0_u8);
        assert_eq!(read_active(&memory, candidate), Some(false));
    }
}

#[test]
fn reparented_prompt_or_marker_is_unknown_not_a_current_check() {
    for child in 0..5 {
        let mut memory = Memory::default();
        let candidate = candidate(&mut memory, 0x10000);
        let address = [
            candidate.gui,
            candidate.prompt,
            candidate.check,
            candidate.goal,
            candidate.line,
        ][child];
        memory.set(address + offsets::instance::__parent, 0_usize);
        assert_eq!(read_active(&memory, candidate), None);
        assert!(
            select_active(
                &memory,
                GeneratorSkillCheckMapping {
                    candidates: [candidate, GeneratorSkillCheckCandidate::default()],
                }
            )
            .is_err()
        );
    }
}

#[test]
fn duplicate_mapping_is_one_prompt_but_two_visible_templates_are_ambiguous() {
    let mut memory = Memory::default();
    let first = candidate(&mut memory, 0x10000);
    let second = candidate(&mut memory, 0x20000);
    assert_eq!(
        select_active(
            &memory,
            GeneratorSkillCheckMapping {
                candidates: [first, first],
            }
        ),
        Ok(Some(first))
    );
    assert!(
        select_active(
            &memory,
            GeneratorSkillCheckMapping {
                candidates: [first, second],
            }
        )
        .is_err()
    );
    memory.set(second.prompt + offsets::gui_object::__enabled, 0_u8);
    assert_eq!(
        select_active(
            &memory,
            GeneratorSkillCheckMapping {
                candidates: [first, second],
            }
        ),
        Ok(Some(first))
    );
    memory
        .0
        .remove(&(second.prompt + offsets::gui_object::__enabled));
    assert!(
        select_active(
            &memory,
            GeneratorSkillCheckMapping {
                candidates: [first, second],
            }
        )
        .is_err()
    );
}

struct ChangingRotation {
    memory: Memory,
    address: usize,
    values: Vec<f32>,
    reads: AtomicUsize,
}

impl ProcessIo for ChangingRotation {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
        if address == self.address && buffer.len() == 4 {
            let index = self
                .reads
                .fetch_add(1, Ordering::Relaxed)
                .min(self.values.len() - 1);
            buffer.copy_from_slice(&self.values[index].to_le_bytes());
            return Ok(());
        }
        self.memory.read_bytes(address, buffer)
    }
}

#[test]
fn rotation_pair_retries_a_torn_line_and_uses_the_latest_stable_value() {
    let mut memory = Memory::default();
    let candidate = candidate(&mut memory, 0x10000);
    memory.set(candidate.goal + offsets::gui_object::__rotation, 90.0_f32);
    let changing = ChangingRotation {
        memory,
        address: candidate.line + offsets::gui_object::__rotation,
        values: vec![170.0, 171.0, 171.0, 171.0],
        reads: AtomicUsize::new(0),
    };
    assert_eq!(read_rotations(&changing, candidate), Some((90.0, 171.0)));
    assert_eq!(changing.reads.load(Ordering::Relaxed), 4);
}

#[test]
fn continuously_changing_rotations_do_not_produce_a_mixed_sample() {
    for changing_goal in [false, true] {
        let mut memory = Memory::default();
        let candidate = candidate(&mut memory, 0x10000);
        memory.set(candidate.goal + offsets::gui_object::__rotation, 90.0_f32);
        memory.set(candidate.line + offsets::gui_object::__rotation, 170.0_f32);
        let changing = ChangingRotation {
            memory,
            address: (if changing_goal {
                candidate.goal
            } else {
                candidate.line
            }) + offsets::gui_object::__rotation,
            values: vec![170.0, 171.0, 172.0, 173.0, 174.0, 175.0],
            reads: AtomicUsize::new(0),
        };
        assert_eq!(read_rotations(&changing, candidate), None);
        assert_eq!(changing.reads.load(Ordering::Relaxed), 6);
    }
}

fn reader_fixture() -> (
    Memory,
    GeneratorSkillCheckRequest,
    GeneratorSkillCheckCandidate,
) {
    let mut memory = Memory::default();
    let candidate = candidate(&mut memory, 0x10000);
    let request = GeneratorSkillCheckRequest {
        player: PlayerKey {
            player_address: candidate.player,
            generation: 1,
        },
        character: 0x90000,
    };
    memory.set(
        candidate.player + offsets::player::__model_instance,
        request.character,
    );
    for (address, name) in [
        (candidate.gui, "PlayerGui"),
        (candidate.prompt, "SkillCheckPromptGui"),
        (candidate.check, "Check"),
        (candidate.goal, "Goal"),
        (candidate.line, "Line"),
    ] {
        memory.name(address, name);
    }
    memory.children(candidate.player, &[candidate.gui]);
    memory.children(candidate.gui, &[candidate.prompt]);
    memory.children(candidate.prompt, &[candidate.check]);
    memory.children(candidate.check, &[candidate.goal, candidate.line]);
    memory.set(candidate.goal + offsets::gui_object::__rotation, 90.0_f32);
    memory.set(candidate.line + offsets::gui_object::__rotation, 170.0_f32);
    (memory, request, candidate)
}

#[test]
fn an_unknown_character_read_preserves_the_check_generation() {
    for replacement in [None, Some(0_usize), Some(0xa0000_usize)] {
        let (mut memory, request, _) = reader_fixture();
        let mut reader = Reader::new(Instant::now());
        let first = reader.read(&memory, request);
        assert!(first.active && first.mapped);
        let field = request.player.player_address + offsets::player::__model_instance;
        match replacement {
            Some(value) => memory.set(field, value),
            None => {
                memory.0.remove(&field);
            }
        }
        let unknown = reader.read(&memory, request);
        assert!(!unknown.mapped);
        assert!(unknown.observed_at.is_none());
        assert_eq!(unknown.generation, first.generation);
        assert!(!unknown.active);
        memory.set(field, request.character);
        let recovered = reader.read(&memory, request);
        assert!(recovered.active && recovered.mapped);
        assert_eq!(recovered.generation, first.generation);
    }
}

#[test]
fn an_unreliable_rotation_gap_preserves_the_check_generation() {
    let (memory, request, candidate) = reader_fixture();
    let mut reader = Reader::new(Instant::now());
    let first = reader.read(&memory, request);
    assert!(first.active && first.mapped);

    let changing = ChangingRotation {
        memory,
        address: candidate.line + offsets::gui_object::__rotation,
        values: vec![170.0, 171.0, 172.0, 173.0, 174.0, 175.0],
        reads: AtomicUsize::new(0),
    };
    let unreliable = reader.read(&changing, request);
    assert!(!unreliable.active);
    assert!(!unreliable.mapped);
    assert!(unreliable.observed_at.is_some());
    assert_eq!(unreliable.generation, first.generation);

    let recovered = reader.read(&changing.memory, request);
    assert!(recovered.active && recovered.mapped);
    assert_eq!(recovered.generation, first.generation);
}

struct LostCharacter<'a> {
    memory: &'a Memory,
    field: usize,
    reads: AtomicUsize,
}

impl ProcessIo for LostCharacter<'_> {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
        if address == self.field && self.reads.fetch_add(1, Ordering::Relaxed) == 1 {
            return Err(ProcessError::PartialTransfer {
                address,
                actual: 0,
                expected: buffer.len(),
            });
        }
        self.memory.read_bytes(address, buffer)
    }
}

#[test]
fn losing_the_character_after_reading_rotations_preserves_the_check_generation() {
    let (memory, request, _) = reader_fixture();
    let mut reader = Reader::new(Instant::now());
    let first = reader.read(&memory, request);
    assert!(first.active && first.mapped);
    let transient = LostCharacter {
        memory: &memory,
        field: request.player.player_address + offsets::player::__model_instance,
        reads: AtomicUsize::new(0),
    };
    let unknown = reader.read(&transient, request);
    assert!(!unknown.mapped);
    assert!(unknown.observed_at.is_none());
    assert!(!unknown.active);
    let recovered = reader.read(&memory, request);
    assert!(recovered.active && recovered.mapped);
    assert_eq!(recovered.generation, first.generation);
}

#[test]
fn an_unknown_read_across_a_line_wrap_does_not_rearm_the_same_check() {

    let (mut memory, request, candidate) = reader_fixture();
    let mut reader = Reader::new(Instant::now());
    let first = reader.read(&memory, request);
    memory.set(candidate.line + offsets::gui_object::__rotation, 200.0_f32);
    assert_eq!(reader.read(&memory, request).generation, first.generation);
    let transient = LostCharacter {
        memory: &memory,
        field: request.player.player_address + offsets::player::__model_instance,
        reads: AtomicUsize::new(0),
    };
    assert!(!reader.read(&transient, request).active);
    memory.set(candidate.line + offsets::gui_object::__rotation, 0.0_f32);
    assert_eq!(reader.read(&memory, request).generation, first.generation);
    memory.set(candidate.line + offsets::gui_object::__rotation, 10.0_f32);
    assert_eq!(reader.read(&memory, request).generation, first.generation);

}

#[test]
fn an_observed_hidden_check_and_a_new_character_still_start_new_cycles() {
    let (mut memory, mut request, candidate) = reader_fixture();
    let mut reader = Reader::new(Instant::now());
    let first = reader.read(&memory, request);
    assert!(first.mapped);
    memory.set(candidate.check + offsets::gui_object::__visible, 0_u8);
    let inactive = reader.read(&memory, request);
    assert!(!inactive.active);
    assert!(inactive.observed_at.is_some());
    memory.set(candidate.check + offsets::gui_object::__visible, 1_u8);
    let next = reader.read(&memory, request);
    assert!(next.mapped);
    assert_eq!(next.generation, first.generation + 1);
    request.character += 0x1000;
    memory.set(
        candidate.player + offsets::player::__model_instance,
        request.character,
    );
    let respawn = reader.read(&memory, request);
    assert!(respawn.mapped);
    assert_eq!(respawn.generation, next.generation + 1);
}

#[test]
fn reused_visible_prompt_rearms_only_after_a_confirmed_line_restart() {
    let (mut memory, request, candidate) = reader_fixture();
    let mut reader = Reader::new(Instant::now());
    let first = reader.read(&memory, request);
    for cycle in 1..=3 {
        memory.set(candidate.line + offsets::gui_object::__rotation, 200.0_f32);
        assert_eq!(
            reader.read(&memory, request).generation,
            first.generation + cycle - 1
        );
        memory.set(candidate.line + offsets::gui_object::__rotation, 0.0_f32);
        assert_eq!(
            reader.read(&memory, request).generation,
            first.generation + cycle - 1
        );
        memory.set(candidate.line + offsets::gui_object::__rotation, 10.0_f32);
        assert_eq!(
            reader.read(&memory, request).generation,
            first.generation + cycle
        );
    }
    memory.set(candidate.line + offsets::gui_object::__rotation, 200.0_f32);
    let current = reader.read(&memory, request).generation;
    for line in [0.0_f32, 200.0, 205.0, 359.0, 0.0, 10.0] {
        memory.set(candidate.line + offsets::gui_object::__rotation, line);
        assert_eq!(
            reader.read(&memory, request).generation,
            current,
            "glitch or angle wrap at {line}"
        );
    }
    memory.set(candidate.goal + offsets::gui_object::__rotation, 110.0_f32);
    assert_eq!(reader.read(&memory, request).generation, current);
}

#[test]
fn generation_wraps_to_one_only_on_a_confirmed_new_check() {
    let (mut memory, request, candidate) = reader_fixture();
    let mut reader = Reader::new(Instant::now());
    reader.set_generation_for_test(u64::MAX);
    let first = reader.read(&memory, request);
    assert_eq!(first.generation, 1);
    memory.set(candidate.goal + offsets::gui_object::__rotation, 120.0_f32);
    assert_eq!(reader.read(&memory, request).generation, 1);
    memory.set(candidate.check + offsets::gui_object::__visible, 0_u8);
    assert!(!reader.read(&memory, request).active);
    memory.set(candidate.check + offsets::gui_object::__visible, 1_u8);
    assert_eq!(reader.read(&memory, request).generation, 2);
}

#[test]
fn every_mode_submits_once_in_each_of_three_reused_generator_checks() {
    use crate::games::violence_district::__generator_skill_check::{
        GeneratorSkillCheckDecision, GeneratorSkillCheckEngine, GeneratorSkillCheckFrame,
    };
    use crate::settings::SkillCheckMode;
    for mode in [
        SkillCheckMode::Perfect,
        SkillCheckMode::Legit,
        SkillCheckMode::Randomize,
    ] {
        let (mut memory, request, candidate) = reader_fixture();
        let mut reader = Reader::new(Instant::now());
        let mut engine = GeneratorSkillCheckEngine::default();
        let mut sample_us = 0;
        for cycle in 0..3 {
            let mut submitted = 0;
            for step in 0..=135 {
                let line = step as f32 * 2.0;
                memory.set(candidate.line + offsets::gui_object::__rotation, line);
                let observed = reader.read(&memory, request);
                sample_us += 5_000;
                let decision = engine.update(GeneratorSkillCheckFrame {
                    active: observed.active,
                    enabled: true,
                    generation: observed.generation,
                    goal_degrees: observed.goal_degrees,
                    line_degrees: observed.line_degrees,
                    in_generator_range: true,
                    input_allowed: true,
                    local_is_survivor: true,
                    mapped: observed.mapped,
                    perfect_skill_check: false,
                    skill_check_mode: Some(mode),
                    sample_age_us: 0,
                    sample_us,
                    skill_check_delay_ms: 0,
                });
                if decision == GeneratorSkillCheckDecision::Fire {
                    submitted += 1;
                    engine.commit(observed.generation);
                }
            }
            assert_eq!(submitted, 1, "{mode:?} cycle {cycle}");
        }
    }
}

}

fn read_rotation(process: &dyn ProcessIo, address: usize) -> Option<f32> {
    read_value::<f32>(process, address + offsets::gui_object::__rotation)
        .ok()
        .filter(|value| value.is_finite())
}

fn read_rotations(
    process: &dyn ProcessIo,
    candidate: GeneratorSkillCheckCandidate,
) -> Option<(f32, f32)> {
    for _ in 0..3 {
        let goal = read_rotation(process, candidate.goal)?;
        let line = read_rotation(process, candidate.line)?;
        if read_rotation(process, candidate.goal) == Some(goal)
            && read_rotation(process, candidate.line) == Some(line)
        {
            return Some((goal, line));
        }
    }
    None
}

fn current_character(process: &dyn ProcessIo, player: PlayerKey, character: usize) -> bool {
    player.player_address != 0
        && player.generation != 0
        && character != 0
        && read_value::<usize>(
            process,
            player.player_address + offsets::player::__model_instance,
        )
        .is_ok_and(|current| current == character)
}

fn read_bool(process: &dyn ProcessIo, address: usize) -> Option<bool> {
    read_value::<u8>(process, address)
        .ok()
        .and_then(|value| match value {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_the_player_rejects_the_previous_qte() {
        let observer = GeneratorSkillCheckObserver {
            mailbox: Arc::new(GeneratorSkillCheckMailbox::default()),
            running: Arc::new(AtomicBool::new(false)),
            thread: None,
        };
        let player = PlayerKey {
            player_address: 0x1000,
            generation: 1,
        };
        assert!(observer.refresh(player, 0x3000).is_none());
        observer
            .mailbox
            .result
            .publish(GeneratorSkillCheckObservation {
                player,
                character: 0x3000,
                active: true,
                generation: 7,
                mapped: true,
                observed_at: Some(Instant::now()),
                ..Default::default()
            });
        let next = PlayerKey {
            player_address: 0x2000,
            generation: 1,
        };
        assert!(observer.refresh(next, 0x3000).is_none());
    }
}

}

mod __generator_skill_check_runtime {
use std::time::{Duration, Instant};

use crate::games::game_runtime::GameModifierHost;
use crate::services::players::{PlayerKey, PlayerLifeState};
use crate::settings::ViolenceDistrictWorldSettings;

use super::__action_status::Failure;
use super::__action_types::Action;
use super::__generator_skill_check::{
    GeneratorSkillCheckDecision, GeneratorSkillCheckEngine, GeneratorSkillCheckFrame,
    GeneratorSkillCheckStatus,
};
use super::__generator_skill_check_observer::{
    GeneratorSkillCheckObservation, GeneratorSkillCheckObserver,
};

const __key: u16 = 0x20;
const __key_hold_ms: u16 = 30;
const __sample_max_age: Duration = Duration::from_millis(50);

#[derive(Default)]
pub(crate) struct GeneratorSkillCheckRuntime {
    engine: GeneratorSkillCheckEngine,
    observer: Option<GeneratorSkillCheckObserver>,
    identity: Option<(PlayerKey, usize)>,
    last_observed: Option<Instant>,
    last_read_span_us: u64,
    note: Option<&'static str>,
}

impl GeneratorSkillCheckRuntime {
    pub(super) fn update(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: ViolenceDistrictWorldSettings,
        in_generator_range: bool,
        action_context: Option<Action>,
        auto_wiggle: bool,
        input_allowed: bool,
        now: Instant,
    ) -> Result<(), Failure> {
        let enabled = settings.auto_generator
            || settings.auto_skill_check
            || settings.auto_heal_skill_check
            || auto_wiggle;
        if !enabled {
            self.reset();
            return Ok(());
        }
        if !input_allowed {
            self.engine.pause();
            self.note = Some("Paused: game input is not focused or another action owns it");
            return Ok(());
        }
        self.note
            .get_or_insert("Waiting for the current survivor and skill-check prompt");
        let Some(local) = host.local_snapshot() else {
            self.engine.pause();
            self.note = Some("Waiting for the current survivor and skill-check prompt");
            return Ok(());
        };
        let identity = (local.key, local.character_address);
        if self.identity != Some(identity) {
            self.engine.reset();
            self.last_observed = None;
            self.identity = Some(identity);
            self.note = Some("Waiting for the current survivor and skill-check prompt");
        }
        let now_ms = crate::shared::time::unix_ms();
        let observed_context = action_context;
        let action_context = observed_context.or_else(|| state_context(local.life_state));
        let state_action = state_action(action_context, local.life_state);
        if let Err(reason) = check_context(observed_context, state_action, &local, now_ms) {
            self.engine.pause();
            self.note = Some(reason);
            return Ok(());
        }
        if self
            .observer
            .as_ref()
            .is_some_and(GeneratorSkillCheckObserver::stopped)
        {
            self.observer = None;
            self.last_observed = None;
            self.engine.reset();
        }
        if self.observer.is_none() {
            self.observer = Some(
                host.clone_reader()
                    .and_then(GeneratorSkillCheckObserver::spawn)
                    .map_err(|error| {
                        self.engine.pause();
                        Failure::Observation(error.into())
                    })?,
            );
        }
        let observation = self
            .observer
            .as_ref()
            .and_then(|observer| observer.refresh(local.key, local.character_address));
        // the control tick can predate a completed worker sample.
        let Some((observation, sample_age_us)) =
            self.accept_sample(observation, Instant::now().max(now))
        else {
            return Ok(());
        };
        let local_is_survivor = check_context(
            observed_context,
            state_action,
            &local,
            crate::shared::time::unix_ms(),
        )
        .is_ok();
        let context_allowed =
            context_allowed(settings, in_generator_range, action_context, auto_wiggle);
        let decision = self.engine.update(GeneratorSkillCheckFrame {
            active: observation.active,
            enabled,
            generation: observation.generation,
            goal_degrees: observation.goal_degrees,
            in_generator_range: context_allowed,
            input_allowed,
            line_degrees: observation.line_degrees,
            local_is_survivor,
            mapped: observation.mapped,
            perfect_skill_check: settings.perfect_skill_check,
            skill_check_mode: settings.skill_check_mode,
            sample_age_us,
            sample_us: observation.sample_us,
            skill_check_delay_ms: settings.skill_check_delay_ms,
        });
        self.note = Some(self.check_note(observation, local_is_survivor, context_allowed));
        if decision == GeneratorSkillCheckDecision::Fire {
            match host.press_key(__key, __key_hold_ms) {
                Ok(true) => {
                    self.engine.commit(observation.generation);
                    self.note = Some("Space submitted; the skill-check result is unconfirmed");
                }
                Ok(false) => {
                    self.engine.cancel();
                    self.note =
                        Some("Input rejected or Space is already held; this check is cancelled");
                }
                Err(error) => {
                    self.engine.cancel();
                    self.note = Some("Input submission failed; this skill check is cancelled");
                    return Err(Failure::Input(error));
                }
            }
        }
        Ok(())
    }

    fn accept_sample(
        &mut self,
        observation: Option<GeneratorSkillCheckObservation>,
        now: Instant,
    ) -> Option<(GeneratorSkillCheckObservation, u64)> {
        let Some(observation) = observation else {
            if self
                .last_observed
                .is_none_or(|last| sample_age(last, now, self.last_read_span_us).is_none())
            {
                self.engine.pause();
                self.note = Some("Waiting for a fresh skill-check sample");
            }
            return None;
        };
        if self
            .last_observed
            .is_some_and(|last| sample_age(last, now, self.last_read_span_us).is_none())
        {
            self.engine.pause();
            self.note = Some("Waiting for a fresh skill-check sample");
        }
        let age = observation
            .observed_at
            .and_then(|at| sample_age(at, now, observation.read_span_us));
        let Some(age) = age else {
            self.engine.pause();
            self.note = Some("Waiting for a fresh skill-check sample");
            return None;
        };
        self.last_observed = observation.observed_at;
        self.last_read_span_us = observation.read_span_us;
        Some((observation, age))
    }

    pub(crate) fn reset(&mut self) {
        self.engine.reset();
        self.observer = None;
        self.identity = None;
        self.last_observed = None;
        self.last_read_span_us = 0;
        self.note = None;
    }

    pub(super) fn note(&self) -> Option<&'static str> {
        self.note
    }

    fn check_note(
        &self,
        observation: GeneratorSkillCheckObservation,
        local_is_survivor: bool,
        context_allowed: bool,
    ) -> &'static str {
        if !local_is_survivor {
            return "Waiting for the current survivor state";
        }
        if !observation.active {
            return "Waiting for a visible skill check";
        }
        if !observation.mapped {
            return "Waiting for readable skill-check geometry";
        }
        match self.engine.status(observation.generation) {
            Some(GeneratorSkillCheckStatus::Submitted) => {
                "Space submitted; the skill-check result is unconfirmed"
            }
            Some(GeneratorSkillCheckStatus::Cancelled) => {
                "This skill check was cancelled; waiting for the next check"
            }
            None if !context_allowed => "Waiting for an enabled action context and range",
            None => "Tracking the candidate skill-check window",
        }
    }
}

fn sample_age(observed_at: Instant, now: Instant, read_span_us: u64) -> Option<u64> {
    let age = now
        .checked_duration_since(observed_at)?
        .checked_add(Duration::from_micros(read_span_us))?;
    (age <= __sample_max_age).then(|| age.as_micros() as u64)
}

fn prompt_allowed(settings: ViolenceDistrictWorldSettings, in_generator_range: bool) -> bool {
    settings.auto_skill_check || (settings.auto_generator && in_generator_range)
}

fn state_action(context: Option<Action>, life_state: PlayerLifeState) -> Action {
    match context {
        Some(Action::Heal) if life_state == PlayerLifeState::Downed => Action::SelfHeal,
        Some(Action::Heal) => Action::Heal,
        Some(Action::SelfHeal) => Action::SelfHeal,
        Some(Action::SelfRescue) => Action::SelfRescue,
        Some(Action::Wiggle) => Action::Wiggle,
        _ => Action::Repair,
    }
}

fn state_context(life_state: PlayerLifeState) -> Option<Action> {
    match life_state {
        PlayerLifeState::Downed => Some(Action::SelfHeal),
        PlayerLifeState::Hooked => Some(Action::SelfRescue),
        PlayerLifeState::Carried => Some(Action::Wiggle),
        _ => None,
    }
}

fn check_context(
    observed_context: Option<Action>,
    state_action: Action,
    local: &crate::services::players::PlayerSnapshot,
    now_ms: u64,
) -> Result<(), &'static str> {
    match observed_context {
        Some(action) => action.check_prompt(local, now_ms),
        None => state_action.check_local(local, now_ms),
    }
}

fn context_allowed(
    settings: ViolenceDistrictWorldSettings,
    in_generator_range: bool,
    context: Option<Action>,
    auto_wiggle: bool,
) -> bool {
    if settings.auto_skill_check {
        return true;
    }
    match context {
        Some(Action::Repair) => settings.auto_generator,
        Some(Action::Heal | Action::SelfHeal) => settings.auto_heal_skill_check,
        Some(Action::Wiggle) => auto_wiggle,
        None => prompt_allowed(settings, in_generator_range),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
use super::*;

#[test]
fn generator_range_can_supply_missing_context_without_overriding_a_known_other_action() {
    let mut settings = ViolenceDistrictWorldSettings::default();
    settings.auto_generator = true;
    assert!(context_allowed(settings, true, None, false));
    assert!(!context_allowed(settings, false, None, false));
    assert!(context_allowed(
        settings,
        false,
        Some(Action::Repair),
        false
    ));
    assert!(!context_allowed(settings, true, Some(Action::Heal), false));
    assert!(!context_allowed(
        settings,
        true,
        Some(Action::Wiggle),
        false
    ));
    settings.auto_heal_skill_check = true;
    assert!(context_allowed(settings, false, Some(Action::Heal), false));
}

#[test]
fn healing_context_uses_the_local_recovery_state() {
    assert_eq!(
        state_action(Some(Action::Heal), PlayerLifeState::Alive),
        Action::Heal
    );
    assert_eq!(
        state_action(Some(Action::Heal), PlayerLifeState::Downed),
        Action::SelfHeal
    );
    assert_eq!(
        state_action(Some(Action::SelfHeal), PlayerLifeState::Downed),
        Action::SelfHeal
    );
    assert_eq!(
        state_action(Some(Action::SelfRescue), PlayerLifeState::Hooked),
        Action::SelfRescue
    );
    assert_eq!(
        state_action(Some(Action::Wiggle), PlayerLifeState::Carried),
        Action::Wiggle
    );
    assert_eq!(
        state_action(Some(Action::Repair), PlayerLifeState::Alive),
        Action::Repair
    );
    assert_eq!(
        state_context(PlayerLifeState::Downed),
        Some(Action::SelfHeal)
    );
    assert_eq!(
        state_context(PlayerLifeState::Hooked),
        Some(Action::SelfRescue)
    );
    assert_eq!(
        state_context(PlayerLifeState::Carried),
        Some(Action::Wiggle)
    );
    assert_eq!(state_context(PlayerLifeState::Injured), None);
}

#[test]
fn observed_prompt_context_accepts_unknown_role_but_state_fallback_stays_strict() {
    let local = crate::services::players::PlayerSnapshot {
        key: crate::services::players::PlayerKey {
            player_address: 0x1000,
            generation: 1,
        },
        character_address: 0x2000,
        health: 100.0,
        max_health: 100.0,
        life_state: PlayerLifeState::Unknown,
        updated_at_ms: 1_000,
        state_updated_at_ms: 0,
        ..Default::default()
    };
    assert!(check_context(Some(Action::Wiggle), Action::Repair, &local, 1_000).is_ok());
    assert!(check_context(None, Action::Repair, &local, 1_000).is_err());
    let mut killer = local.clone();
    killer.team_name = Some("Killer".into());
    assert!(check_context(Some(Action::Repair), Action::Repair, &killer, 1_000).is_err());
}

#[test]
fn submitted_and_cancelled_checks_do_not_return_to_tracking() {
    let mut runtime = GeneratorSkillCheckRuntime::default();
    let observation = GeneratorSkillCheckObservation {
        active: true,
        mapped: true,
        generation: 7,
        ..Default::default()
    };
    let frame = GeneratorSkillCheckFrame {
        active: true,
        enabled: true,
        generation: 7,
        goal_degrees: Some(90.0),
        line_degrees: Some(170.0),
        in_generator_range: true,
        input_allowed: true,
        local_is_survivor: true,
        mapped: true,
        perfect_skill_check: false,
        skill_check_mode: None,
        sample_age_us: 0,
        sample_us: 10_000,
        skill_check_delay_ms: 0,
    };
    runtime.engine.update(frame);
    runtime.engine.cancel();
    assert_eq!(
        runtime.check_note(observation, true, true),
        "This skill check was cancelled; waiting for the next check"
    );
    runtime.engine.reset();
    runtime.engine.update(frame);
    runtime.engine.commit(7);
    runtime.engine.update(GeneratorSkillCheckFrame {
        sample_us: 11_000,
        ..frame
    });
    runtime.engine.cancel();
    assert_eq!(
        runtime.check_note(observation, true, true),
        "Space submitted; the skill-check result is unconfirmed"
    );
    assert_eq!(
        runtime.check_note(
            GeneratorSkillCheckObservation {
                generation: 8,
                ..observation
            },
            true,
            true
        ),
        "Tracking the candidate skill-check window"
    );
    runtime.engine.update(GeneratorSkillCheckFrame {
        active: false,
        ..frame
    });
    assert_eq!(
        runtime.engine.status(7),
        Some(GeneratorSkillCheckStatus::Submitted)
    );
}

#[test]
fn sample_age_rejects_future_and_expired_observations() {
    let now = Instant::now();
    assert_eq!(sample_age(now, now, 0), Some(0));
    assert_eq!(
        sample_age(now - __sample_max_age, now, 0),
        Some(__sample_max_age.as_micros() as u64),
    );
    assert_eq!(
        sample_age(now - __sample_max_age - Duration::from_micros(1), now, 0),
        None
    );
    assert_eq!(sample_age(now + Duration::from_micros(1), now, 0), None);
    let max_age_us = __sample_max_age.as_micros() as u64;
    assert_eq!(sample_age(now, now, max_age_us), Some(max_age_us));
    assert_eq!(
        sample_age(now - Duration::from_millis(1), now, max_age_us - 999),
        None
    );
    assert_eq!(sample_age(now, now, u64::MAX), None);
}

#[test]
fn transient_sample_gaps_rearm_only_from_fresh_motion_in_the_same_check() {
    for missing in 0..4 {
        let now = Instant::now();
        let mut runtime = GeneratorSkillCheckRuntime::default();
        let frame = GeneratorSkillCheckFrame {
            active: true,
            enabled: true,
            generation: 7,
            goal_degrees: Some(90.0),
            line_degrees: Some(170.0),
            in_generator_range: true,
            input_allowed: true,
            local_is_survivor: true,
            mapped: true,
            perfect_skill_check: false,
            skill_check_mode: None,
            sample_age_us: 0,
            sample_us: 10_000,
            skill_check_delay_ms: 0,
        };
        for (line, at) in [(170.0, 10_000), (180.0, 15_000), (190.0, 20_000)] {
            assert_eq!(
                runtime.engine.update(GeneratorSkillCheckFrame {
                    line_degrees: Some(line),
                    sample_us: at,
                    ..frame
                }),
                GeneratorSkillCheckDecision::Hold
            );
        }
        runtime.last_observed = Some(now - __sample_max_age - Duration::from_micros(1));
        let observation = GeneratorSkillCheckObservation {
            active: true,
            mapped: true,
            generation: 7,
            observed_at: Some(now),
            ..Default::default()
        };
        let gap = match missing {
            0 => None,
            1 => Some(GeneratorSkillCheckObservation {
                observed_at: None,
                ..observation
            }),
            2 => Some(GeneratorSkillCheckObservation {
                observed_at: runtime.last_observed,
                ..observation
            }),
            _ => Some(GeneratorSkillCheckObservation {
                observed_at: Some(now + Duration::from_millis(10)),
                ..observation
            }),
        };
        assert!(runtime.accept_sample(gap, now).is_none());
        assert_eq!(
            runtime.engine.status(7),
            None,
            "gap {missing} must not consume the check"
        );
        for (line, at, expected) in [
            (195.0, 30_000, GeneratorSkillCheckDecision::Hold),
            (196.0, 35_000, GeneratorSkillCheckDecision::Hold),
            (197.0, 40_000, GeneratorSkillCheckDecision::Fire),
        ] {
            let (fresh, age) = runtime
                .accept_sample(
                    Some(GeneratorSkillCheckObservation {
                        line_degrees: Some(line),
                        goal_degrees: Some(90.0),
                        sample_us: at,
                        ..observation
                    }),
                    now,
                )
                .unwrap();
            assert_eq!(
                runtime.engine.update(GeneratorSkillCheckFrame {
                    line_degrees: fresh.line_degrees,
                    goal_degrees: fresh.goal_degrees,
                    sample_us: fresh.sample_us,
                    sample_age_us: age,
                    ..frame
                }),
                expected,
                "gap {missing} at {at}"
            );
        }
    }
}

#[test]
fn a_late_fresh_result_discards_expired_motion_even_without_an_empty_poll() {
    for read_span_us in [0, 24_000] {
        let now = Instant::now();
        let mut runtime = GeneratorSkillCheckRuntime::default();
        let frame = GeneratorSkillCheckFrame {
            active: true,
            enabled: true,
            generation: 7,
            goal_degrees: Some(90.0),
            line_degrees: Some(170.0),
            in_generator_range: true,
            input_allowed: true,
            local_is_survivor: true,
            mapped: true,
            perfect_skill_check: false,
            skill_check_mode: None,
            sample_age_us: 0,
            sample_us: 10_000,
            skill_check_delay_ms: 0,
        };
        for (line, at) in [(170.0, 10_000), (180.0, 15_000), (190.0, 20_000)] {
            assert_eq!(
                runtime.engine.update(GeneratorSkillCheckFrame {
                    line_degrees: Some(line),
                    sample_us: at,
                    ..frame
                }),
                GeneratorSkillCheckDecision::Hold
            );
        }
        runtime.last_observed = Some(now);
        runtime.last_read_span_us = read_span_us;
        let gap = Duration::from_micros(if read_span_us == 0 { 50_001 } else { 26_001 });
        let observation = GeneratorSkillCheckObservation {
            active: true,
            mapped: true,
            generation: 7,
            observed_at: Some(now + gap),
            line_degrees: Some(195.0),
            goal_degrees: Some(90.0),
            sample_us: 20_000 + gap.as_micros() as u64,
            ..Default::default()
        };
        let (observation, age) = runtime.accept_sample(Some(observation), now + gap).unwrap();
        assert_eq!(
            runtime.engine.update(GeneratorSkillCheckFrame {
                line_degrees: observation.line_degrees,
                sample_us: observation.sample_us,
                sample_age_us: age,
                ..frame
            }),
            GeneratorSkillCheckDecision::Hold
        );
        assert_eq!(runtime.engine.status(7), None);
    }
}

#[test]
fn a_delayed_but_fresh_result_keeps_motion_tracking() {
    let now = Instant::now();
    let mut runtime = GeneratorSkillCheckRuntime::default();
    let frame = GeneratorSkillCheckFrame {
        active: true,
        enabled: true,
        generation: 7,
        goal_degrees: Some(90.0),
        line_degrees: Some(170.0),
        in_generator_range: true,
        input_allowed: true,
        local_is_survivor: true,
        mapped: true,
        perfect_skill_check: false,
        skill_check_mode: None,
        sample_age_us: 0,
        sample_us: 10_000,
        skill_check_delay_ms: 0,
    };
    for (line, at) in [(170.0, 10_000), (180.0, 15_000)] {
        assert_eq!(
            runtime.engine.update(GeneratorSkillCheckFrame {
                line_degrees: Some(line),
                sample_us: at,
                ..frame
            }),
            GeneratorSkillCheckDecision::Hold
        );
    }
    runtime.last_observed = Some(now);
    let observation = GeneratorSkillCheckObservation {
        active: true,
        mapped: true,
        generation: 7,
        observed_at: Some(now + Duration::from_millis(30)),
        line_degrees: Some(193.0),
        goal_degrees: Some(90.0),
        sample_us: 45_000,
        ..Default::default()
    };
    let (observation, age) = runtime
        .accept_sample(Some(observation), now + Duration::from_millis(30))
        .unwrap();
    assert_eq!(
        runtime.engine.update(GeneratorSkillCheckFrame {
            line_degrees: observation.line_degrees,
            sample_us: observation.sample_us,
            sample_age_us: age,
            ..frame
        }),
        GeneratorSkillCheckDecision::Fire
    );
}

#[test]
fn an_empty_mailbox_does_not_discard_still_fresh_motion() {
    let now = Instant::now();
    let mut runtime = GeneratorSkillCheckRuntime::default();
    let frame = GeneratorSkillCheckFrame {
        active: true,
        enabled: true,
        generation: 7,
        goal_degrees: Some(90.0),
        line_degrees: Some(170.0),
        in_generator_range: true,
        input_allowed: true,
        local_is_survivor: true,
        mapped: true,
        perfect_skill_check: false,
        skill_check_mode: None,
        sample_age_us: 0,
        sample_us: 10_000,
        skill_check_delay_ms: 0,
    };
    for (line, at) in [(170.0, 10_000), (180.0, 15_000), (190.0, 20_000)] {
        assert_eq!(
            runtime.engine.update(GeneratorSkillCheckFrame {
                line_degrees: Some(line),
                sample_us: at,
                ..frame
            }),
            GeneratorSkillCheckDecision::Hold
        );
    }
    runtime.last_observed = Some(now);
    assert!(
        runtime
            .accept_sample(None, now + Duration::from_millis(1))
            .is_none()
    );
    let observation = GeneratorSkillCheckObservation {
        active: true,
        mapped: true,
        generation: 7,
        observed_at: Some(now + Duration::from_millis(2)),
        line_degrees: Some(193.0),
        goal_degrees: Some(90.0),
        sample_us: 22_000,
        ..Default::default()
    };
    let (observation, age) = runtime
        .accept_sample(Some(observation), now + Duration::from_millis(2))
        .unwrap();
    assert_eq!(
        runtime.engine.update(GeneratorSkillCheckFrame {
            line_degrees: observation.line_degrees,
            sample_us: observation.sample_us,
            sample_age_us: age,
            ..frame
        }),
        GeneratorSkillCheckDecision::Fire
    );
}

#[test]
fn shared_skill_check_does_not_require_a_nearby_generator() {
    let settings = ViolenceDistrictWorldSettings {
        auto_skill_check: true,
        ..Default::default()
    };
    let mut engine = GeneratorSkillCheckEngine::default();
    for (line, sample_us, expected) in [
        (170.0, 10_000, GeneratorSkillCheckDecision::Hold),
        (180.0, 15_000, GeneratorSkillCheckDecision::Hold),
        (193.0, 20_000, GeneratorSkillCheckDecision::Fire),
    ] {
        assert_eq!(
            engine.update(GeneratorSkillCheckFrame {
                active: true,
                enabled: settings.auto_skill_check,
                generation: 7,
                goal_degrees: Some(90.0),
                in_generator_range: prompt_allowed(settings, false),
                input_allowed: true,
                line_degrees: Some(line),
                local_is_survivor: true,
                mapped: true,
                perfect_skill_check: false,
                skill_check_mode: None,
                sample_age_us: 0,
                sample_us,
                skill_check_delay_ms: 0,
            }),
            expected
        );
    }
    engine.commit(7);
}

#[test]
fn shared_switch_does_not_enable_itself_from_an_unrelated_action() {
    let settings = ViolenceDistrictWorldSettings::default();
    assert!(!prompt_allowed(settings, true));
    assert!(!prompt_allowed(settings, false));
    assert!(!prompt_allowed(
        ViolenceDistrictWorldSettings {
            auto_heal_skill_check: true,
            ..settings
        },
        false
    ));
    let generator = ViolenceDistrictWorldSettings {
        auto_generator: true,
        ..settings
    };
    assert!(!prompt_allowed(generator, false));
    assert!(prompt_allowed(generator, true));
}

}

}
