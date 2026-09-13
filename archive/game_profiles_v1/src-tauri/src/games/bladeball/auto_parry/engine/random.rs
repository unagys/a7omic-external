impl AutoParryEngine {
    pub(crate) fn curve_delta(&mut self, settings: &AutoParrySettings) -> (i32, i32) {
        let sensitivity = settings.camera_sensitivity.clamp(0.1, 10.0);
        let sign = if self.next_random() & 1 == 0 {
            -1.0
        } else {
            1.0
        };
        let (yaw, pitch) = match settings.curve_mode {
            CurveMode::Random => (settings.curve_angle as f32 * sign, 0.0),
            CurveMode::Accelerated => (
                settings.curve_angle as f32,
                settings.accelerated_y as f32 * 0.75,
            ),
            CurveMode::Backwards => (180.0 * sign, settings.backwards_y as f32 * 0.75),
            CurveMode::High => (settings.curve_angle as f32, -75.0),
        };
        (
            (yaw * 4.0 / sensitivity).round() as i32,
            (pitch * 2.4 / sensitivity).round() as i32,
        )
    }

    pub(crate) fn random_triangular(&mut self, minimum: f32, maximum: f32) -> f32 {
        let low = minimum.min(maximum);
        let high = minimum.max(maximum);
        if (high - low).abs() <= f32::EPSILON {
            return low;
        }
        let mode = 0.0_f32.clamp(low, high);
        let sample = self.random_unit();
        let split = (mode - low) / (high - low);
        if sample < split {
            low + (sample * (high - low) * (mode - low)).sqrt()
        } else {
            high - ((1.0 - sample) * (high - low) * (high - mode)).sqrt()
        }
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
use super::*;
