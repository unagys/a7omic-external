pub(crate) mod prediction {
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(crate) struct Trajectory {
        pub(crate) direction: [f32; 3],
        pub(crate) launch_point: [f32; 3],
        pub(crate) impact_point: [f32; 3],
        pub(crate) flight_seconds: f64,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(crate) enum Unavailable {
        Inputs,
        TooClose,
        NoArc,
    }

    impl Unavailable {
        pub(crate) fn message(self) -> &'static str {

            match self {

                Self::Inputs => "spear trajectory inputs are unavailable",
                Self::TooClose => "spear target is too close or vertical",
                Self::NoArc => "selected target is beyond the spear trajectory",

            }

        }
    }

    /**begin stationary low arc */
    pub(crate) fn low_arc(
        origin: [f32; 3],
        point: [f32; 3],
        speed: f64,
        gravity: f64,
    ) -> Result<Trajectory, Unavailable> {

        if !valid(origin) || !valid(point) || !parameters(speed, gravity) {
            return Err(Unavailable::Inputs);
        }
        let delta: [f64; 3] = std::array::from_fn(|axis| (point[axis] - origin[axis]) as f64);
        let horizontal = delta[0].hypot(delta[2]);
        if length(delta) < 2.0 || horizontal < 0.1 {
            return Err(Unavailable::TooClose);
        }
        if gravity == 0.0 {

            let time = length(delta) / speed;
            if !time.is_finite() || time <= 0.0 {
                return Err(Unavailable::Inputs);
            }
            return Ok(trajectory(origin, point, delta, time));

        }
        let square = speed * speed;
        let discriminant = square * square - gravity * (gravity * horizontal * horizontal + 2.0 * delta[1] * square);
        if !discriminant.is_finite() || discriminant < 0.0 {
            return Err(Unavailable::NoArc);
        }
        let pitch = ((square - discriminant.sqrt()) / (gravity * horizontal)).atan();
        let direction = [
            (delta[0] / horizontal * pitch.cos()) as f32,
            pitch.sin() as f32,
            (delta[2] / horizontal * pitch.cos()) as f32,
        ];
        let time = horizontal / (speed * pitch.cos());
        let launch_point = [point[0], (f64::from(point[1]) + 0.5 * gravity * time * time) as f32, point[2]];
        if !time.is_finite() || time <= 0.0 || launch_point.iter().any(|value| !value.is_finite()) {
            return Err(Unavailable::NoArc);
        }
        Ok(Trajectory {
            direction,
            launch_point,
            impact_point: point,
            flight_seconds: time,
        })

    }

    /**begin moving low arc */
    pub(crate) fn intercept(
        origin: [f32; 3],
        point: [f32; 3],
        velocity: [f32; 3],
        speed: f64,
        gravity: f64,
    ) -> Result<Trajectory, Unavailable> {

        if !valid(origin) || !valid(point) || !valid(velocity) || !parameters(speed, gravity) {
            return Err(Unavailable::Inputs);
        }
        if velocity == [0.0; 3] {
            return low_arc(origin, point, speed, gravity);
        }
        let delta: [f64; 3] = std::array::from_fn(|axis| (point[axis] - origin[axis]) as f64);
        if length(delta) < 2.0 || delta[0].hypot(delta[2]) < 0.1 {
            return Err(Unavailable::TooClose);
        }
        let velocity = velocity.map(f64::from);
        let coefficients = [
            dot(delta, delta),
            2.0 * dot(delta, velocity),
            dot(velocity, velocity) + gravity * delta[1] - speed * speed,
            gravity * velocity[1],
            0.25 * gravity * gravity,
        ];
        let mut roots = [0.0; 4];
        let count = positive_roots(coefficients, &mut roots);
        let time = roots[..count].iter().copied().find(|time| *time > 0.0).ok_or(Unavailable::NoArc)?;
        let impact = std::array::from_fn(|axis| f64::from(point[axis]) + velocity[axis] * time);
        let launch = [
            impact[0] - f64::from(origin[0]),
            impact[1] - f64::from(origin[1]) + 0.5 * gravity * time * time,
            impact[2] - f64::from(origin[2]),
        ];
        let result = trajectory(origin, impact.map(|value| value as f32), launch, time);
        if !valid(result.launch_point) || !valid(result.impact_point) {
            return Err(Unavailable::NoArc);
        }
        Ok(result)

    }

    fn parameters(speed: f64, gravity: f64) -> bool {

        speed.is_finite() && speed > 0.0 && gravity.is_finite() && gravity >= 0.0

    }

    fn valid(point: [f32; 3]) -> bool {

        point.iter().all(|value| value.is_finite() && value.abs() <= 100_000.0)

    }

    fn dot(left: [f64; 3], right: [f64; 3]) -> f64 {

        left.iter().zip(right).map(|(left, right)| left * right).sum()

    }

    fn length(vector: [f64; 3]) -> f64 {

        dot(vector, vector).sqrt()

    }

    fn trajectory(origin: [f32; 3], point: [f32; 3], launch: [f64; 3], time: f64) -> Trajectory {

        let norm = length(launch);
        Trajectory {
            direction: launch.map(|value| (value / norm) as f32),
            launch_point: std::array::from_fn(|axis| {
                (f64::from(origin[axis]) + launch[axis]) as f32
            }),
            impact_point: point,
            flight_seconds: time,
        }

    }

    fn value(coefficients: &[f64], time: f64) -> f64 {

        coefficients.iter().rev().fold(0.0, |sum, coefficient| sum * time + coefficient)

    }

    fn near_zero(coefficients: &[f64], time: f64, value: f64) -> bool {

        let scale = coefficients.iter().rev().fold(0.0, |sum, coefficient| sum * time.abs() + coefficient.abs());
        value.abs() <= 1.0e-12 * scale.max(1.0)

    }

    fn positive_roots(coefficients: [f64; 5], roots: &mut [f64; 4]) -> usize {

        let Some(degree) = coefficients.iter().rposition(|value| *value != 0.0) else {
            return 0;
        };
        if degree == 0 || coefficients.iter().any(|value| !value.is_finite()) {
            return 0;
        }
        let leading = coefficients[degree].abs();
        let bound = 1.0 + coefficients[..degree].iter().map(|value| value.abs() / leading).fold(0.0, f64::max);
        if !bound.is_finite() {
            return 0;
        }
        isolate(&coefficients[..=degree], 0.0, bound, roots)

    }

    fn isolate(coefficients: &[f64], begin: f64, end: f64, roots: &mut [f64; 4]) -> usize {

        let degree = coefficients.len() - 1;
        if degree == 1 {

            let root = -coefficients[0] / coefficients[1];
            if root.is_finite() && root >= begin && root <= end {

                roots[0] = root;
                return 1;

            }
            return 0;

        }
        let mut derivative = [0.0; 4];
        for index in 1..=degree {
            derivative[index - 1] = coefficients[index] * index as f64;
        }
        let mut extrema = [0.0; 4];
        let extrema_count = isolate(&derivative[..degree], begin, end, &mut extrema);
        let mut left = begin;
        let mut left_value = value(coefficients, left);
        let mut count = 0;
        for right in extrema[..extrema_count].iter().copied().chain(std::iter::once(end)) {

            let right_value = value(coefficients, right);
            let left_zero = near_zero(coefficients, left, left_value);
            let right_zero = near_zero(coefficients, right, right_value);
            if left_zero {
                append_root(roots, &mut count, left);
            }
            if !left_zero && !right_zero && left_value.is_sign_positive() != right_value.is_sign_positive() {

                let (mut low, mut high) = (left, right);
                let low_positive = left_value.is_sign_positive();
                for _ in 0..80 {

                    let mid = low + (high - low) * 0.5;
                    if mid == low || mid == high {
                        break;
                    }
                    if value(coefficients, mid).is_sign_positive() == low_positive {
                        low = mid;
                    } else {
                        high = mid;
                    }

                }
                append_root(roots, &mut count, low + (high - low) * 0.5);

            }
            if right_zero {
                append_root(roots, &mut count, right);
            }
            left = right;
            left_value = right_value;

        }
        count

    }

    fn append_root(roots: &mut [f64; 4], count: &mut usize, value: f64) {

        if *count < roots.len() && (*count == 0 || (value - roots[*count - 1]).abs() > 1.0e-8 * value.abs().max(1.0)) {

            roots[*count] = value;
            *count += 1;

        }

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/combat/targeting.services/prediction/inline_tests.rs"]
    mod tests;
}

mod targeting {
    use crate::games::esp::point_on_screen;
    use crate::process::WindowBounds;
    use crate::services::players::{PlayerLifeState, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot};
    use crate::settings::{ViolenceDistrictCombatSettings, ViolenceDistrictTargetMode};
    use crate::shared::frame::DrawCommand;
    use crate::shared::shared_math::{Mat4, Vec2, Vec3, world_to_screen};

    use super::player_role::{ViolenceDistrictRole, detect_player_role};

    const __max_age_ms: u64 = 1_000;

    pub(super) struct Target<'a> {
        pub(super) player: &'a PlayerSnapshot,
        pub(super) distance: f32,
        screen: Option<Vec2>,
        score: f32,
    }

    pub(super) fn select<'a>(
        local: &PlayerSnapshot,
        roster: &'a PlayerRosterSnapshot,
        matrix: Mat4,
        bounds: WindowBounds,
        settings: ViolenceDistrictCombatSettings,
        now_ms: u64,
    ) -> Option<Target<'a>> {

        select_where(local, roster, matrix, bounds, settings, now_ms, |_| true)

    }

    pub(super) fn select_where<'a>(
        local: &PlayerSnapshot,
        roster: &'a PlayerRosterSnapshot,
        matrix: Mat4,
        bounds: WindowBounds,
        settings: ViolenceDistrictCombatSettings,
        now_ms: u64,
        mut eligible: impl FnMut(&PlayerSnapshot) -> bool,
    ) -> Option<Target<'a>> {

        if roster.status != PlayerRosterStatus::Ready
            || roster.sequence == 0
            || !fresh(roster.updated_at_ms, now_ms)
            || !fresh(local.updated_at_ms, now_ms)
            || !valid_local(local)
            || bounds.width == 0
            || bounds.height == 0
            || !(10.0..=1_000.0).contains(&settings.target_max_distance)
            || !(10.0..=360.0).contains(&settings.target_fov)
        {
            return None;
        }
        let local_position = local.position.filter(|position| finite(*position))?;
        let target_role = match detect_player_role(local) {

            ViolenceDistrictRole::Survivor => ViolenceDistrictRole::Killer,
            ViolenceDistrictRole::Killer => ViolenceDistrictRole::Survivor,
            ViolenceDistrictRole::Unknown => return None,

        };
        let view = View::from_matrix(matrix)?;
        let min_cosine = (settings.target_fov * 0.5).to_radians().cos();
        let center = Vec2 { x: bounds.width as f32 * 0.5, y: bounds.height as f32 * 0.5 };

        roster
            .players
            .iter()
            .filter_map(|player| {

                if !valid_player(player)
                    || player.key.player_address == local.key.player_address
                    || player.character_address == local.character_address
                    || player.sequence != roster.sequence
                    || player.updated_at_ms != roster.updated_at_ms
                    || detect_player_role(player) != target_role
                    || matches!(
                        player.life_state,
                        PlayerLifeState::Carried | PlayerLifeState::Hooked
                    )
                    || (target_role == ViolenceDistrictRole::Survivor
                        && settings.ignore_downed
                        && player.life_state == PlayerLifeState::Downed)
                    || !eligible(player)
                {
                    return None;
                }
                let position = player.position.filter(|position| finite(*position))?;
                let distance = local_position.distance(position);
                if !distance.is_finite() || distance <= 0.0 || distance > settings.target_max_distance {
                    return None;
                }
                if view.cosine(position)? < min_cosine {
                    return None;
                }
                let screen = world_to_screen(position, matrix, bounds.width as f32, bounds.height as f32)
                    .filter(|point| point_on_screen(*point, bounds));
                let score = match settings.target_mode {

                    ViolenceDistrictTargetMode::Nearest => distance,
                    ViolenceDistrictTargetMode::ClosestToCrosshair => {

                        let point = screen?;
                        (point.x - center.x).hypot(point.y - center.y)

                    }

                };
                Some(Target { player, distance, screen, score })

            })
            .min_by(|left, right| {
                left.score
                    .total_cmp(&right.score)
                    .then_with(|| left.distance.total_cmp(&right.distance))
                    .then_with(|| {
                        left.player
                            .key
                            .player_address
                            .cmp(&right.player.key.player_address)
                    })
                    .then_with(|| left.player.key.generation.cmp(&right.player.key.generation))
            })

    }

    pub(super) fn draw(commands: &mut Vec<DrawCommand>, target: &Target<'_>) {

        let Some(center) = target.screen else { return };
        commands.push(DrawCommand::Circle { center, radius: 6.0, color: [0, 0, 0, 180], thickness: 3.0 });
        commands.push(DrawCommand::Circle {
            center,
            radius: 6.0,
            color: [255, 255, 255, 255],
            thickness: 1.25,
        });

    }

    pub(super) fn fresh(timestamp: u64, now_ms: u64) -> bool {

        timestamp != 0 && timestamp <= now_ms && now_ms - timestamp <= __max_age_ms

    }

    pub(super) fn valid_player(player: &PlayerSnapshot) -> bool {

        player.key.player_address != 0
            && player.key.generation != 0
            && player.character_address != 0
            && player.sequence != 0
            && player.health.is_finite()
            && player.max_health.is_finite()
            && player.health >= 0.0
            && player.max_health > 0.0
            && player.health <= player.max_health
            && (player.health > 0.0 || player.life_state == PlayerLifeState::Downed)

    }

    fn valid_local(player: &PlayerSnapshot) -> bool {

        valid_player(player)
            && player.health > 0.0
            && matches!(
                player.life_state,
                PlayerLifeState::Alive | PlayerLifeState::Injured | PlayerLifeState::Unknown
            )

    }

    fn finite(value: Vec3) -> bool {

        value.x.is_finite() && value.y.is_finite() && value.z.is_finite()

    }

    struct View {
        axes: [[f32; 4]; 3],
    }

    impl View {
        fn from_matrix(matrix: Mat4) -> Option<Self> {

            if !matrix.data.iter().all(|value| value.is_finite()) {
                return None;
            }
            let mut axes = [[0.0; 4]; 3];
            for (axis, offset) in axes.iter_mut().zip([0, 4, 12]) {

                let row = &matrix.data[offset..offset + 4];
                let length = row[0].hypot(row[1]).hypot(row[2]);
                if !length.is_finite() || length <= f32::EPSILON {
                    return None;
                }
                for (value, source) in axis.iter_mut().zip(row) {

                    *value = source / length;
                    if !value.is_finite() {
                        return None;
                    }

                }

            }
            // normalizing the shared perspective rows removes zoom without another camera read.
            for (left, right) in [(0, 1), (0, 2), (1, 2)] {

                let dot =
                    axes[left][0] * axes[right][0] + axes[left][1] * axes[right][1] + axes[left][2] * axes[right][2];
                if dot.abs() > 0.001 {
                    return None;
                }

            }
            Some(Self { axes })

        }

        fn cosine(&self, point: Vec3) -> Option<f32> {

            let [x, y, z] = self.axes.map(|row| row[0] * point.x + row[1] * point.y + row[2] * point.z + row[3]);
            let length = x.hypot(y).hypot(z);
            (length.is_finite() && length > f32::EPSILON).then(|| (z / length).clamp(-1.0, 1.0))

        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/games/violence_district/combat/targeting.services/inline___targeting_tests.rs"]
mod targeting_tests;
