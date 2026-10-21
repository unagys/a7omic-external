use super::*;

impl AutoParryEngine {
    pub(crate) fn ensure_generation(&mut self, settings: &AutoParrySettings, humanizer_active: bool) {

        if self.accuracy_chance.is_some() || self.humanizer_multiplier.is_some() {
            return;
        }
        self.accuracy_roll = None;
        if settings.multiplier_timing {

            let minimum = settings.randomized_accuracy_min;
            let maximum = settings.randomized_accuracy_max;
            let multiplier = if humanizer_active {

                let sample = self.next_humanizer_unit();
                minimum + (maximum - minimum) * sample

            } else {
                settings.accuracy
            };
            self.humanizer_multiplier = Some(multiplier.clamp(0.5, 2.0));
            self.humanizer_distance = if humanizer_active {

                let low = settings.humanizer_distance_min.min(settings.humanizer_distance_max) as f32;
                let high = settings.humanizer_distance_min.max(settings.humanizer_distance_max) as f32;
                low + (high - low) * self.next_humanizer_unit()

            } else {
                0.0
            };
            return;

        }
        self.accuracy_chance = Some(source_logic::legacy_accuracy_percent(settings.accuracy));
        self.humanizer_multiplier = None;
        self.humanizer_distance = if humanizer_active {

            let minimum = settings.humanizer_distance_min as f32;
            let maximum = settings.humanizer_distance_max as f32;
            let low = minimum.min(maximum);
            let high = minimum.max(maximum);
            low + (high - low) * self.random_unit()

        } else {
            0.0
        };

    }

    pub(crate) fn next_humanizer_unit(&mut self) -> f32 {

        let mut value = self.humanizer_rng_state;
        if value == 0 {
            value = 0x94d0_49bb_1331_11eb;
        }

        value ^= value << 13;
        value ^= value >> 7;
        value ^= value << 17;
        self.humanizer_rng_state = value;

        ((value >> 40) as f32) / ((1_u64 << 24) - 1) as f32

    }

    pub(crate) fn curve_delta(&mut self, settings: &AutoParrySettings, target_side: Option<i32>) -> (i32, i32) {

        let sensitivity = settings.camera_sensitivity.clamp(0.1, 10.0);
        let random_sign = if self.next_random() & 1 == 0 { -1.0 } else { 1.0 };
        let sign = target_side.map_or(random_sign, |side| side.signum() as f32);

        let yaw_spread = 0.74 + self.random_unit() * 0.34;
        let pitch_spread = 0.85 + self.random_unit() * 0.30;

        let (yaw, pitch) = match settings.curve_mode {

            CurveMode::Random => (settings.curve_angle as f32 * sign, 0.0),
            CurveMode::Accelerated => (settings.curve_angle as f32 * sign, settings.accelerated_y as f32 * 0.75),
            CurveMode::Backwards => (180.0 * sign, settings.backwards_y as f32 * 0.75),
            CurveMode::High => (settings.curve_angle as f32 * sign, -75.0),

        };
        let yaw_scale = if settings.curve_mode == CurveMode::Backwards {
            0.55
        } else {
            2.0
        };

        let x = (yaw * yaw_spread * yaw_scale / sensitivity).round() as i32;
        let y = (pitch * pitch_spread * 1.2 / sensitivity).round() as i32;

        (x.clamp(-96, 96), y.clamp(-96, 96))

    }

    pub(crate) fn random_unit(&mut self) -> f32 {

        let value = self.next_random() >> 40;
        value as f32 / ((1_u64 << 24) - 1) as f32

    }

    pub(crate) fn next_random(&mut self) -> u64 {

        let mut value = self.rng_state;
        value ^= value << 13;
        value ^= value >> 7;
        value ^= value << 17;
        self.rng_state = value;

        value

    }
}
