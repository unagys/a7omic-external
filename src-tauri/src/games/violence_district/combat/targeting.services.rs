pub(crate) mod __prediction {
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
        let discriminant = square * square
            - gravity * (gravity * horizontal * horizontal + 2.0 * delta[1] * square);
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
        let launch_point = [
            point[0],
            (f64::from(point[1]) + 0.5 * gravity * time * time) as f32,
            point[2],
        ];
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
        let time = roots[..count]
            .iter()
            .copied()
            .find(|time| *time > 0.0)
            .ok_or(Unavailable::NoArc)?;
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
        point
            .iter()
            .all(|value| value.is_finite() && value.abs() <= 100_000.0)
    }

    fn dot(left: [f64; 3], right: [f64; 3]) -> f64 {
        left.iter()
            .zip(right)
            .map(|(left, right)| left * right)
            .sum()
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
        coefficients
            .iter()
            .rev()
            .fold(0.0, |sum, coefficient| sum * time + coefficient)
    }

    fn near_zero(coefficients: &[f64], time: f64, value: f64) -> bool {
        let scale = coefficients
            .iter()
            .rev()
            .fold(0.0, |sum, coefficient| sum * time.abs() + coefficient.abs());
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
        let bound = 1.0
            + coefficients[..degree]
                .iter()
                .map(|value| value.abs() / leading)
                .fold(0.0, f64::max);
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
        for right in extrema[..extrema_count]
            .iter()
            .copied()
            .chain(std::iter::once(end))
        {
            let right_value = value(coefficients, right);
            let left_zero = near_zero(coefficients, left, left_value);
            let right_zero = near_zero(coefficients, right, right_value);
            if left_zero {
                append_root(roots, &mut count, left);
            }
            if !left_zero
                && !right_zero
                && left_value.is_sign_positive() != right_value.is_sign_positive()
            {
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
        if *count < roots.len()
            && (*count == 0 || (value - roots[*count - 1]).abs() > 1.0e-8 * value.abs().max(1.0))
        {
            roots[*count] = value;
            *count += 1;
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn close(left: [f32; 3], right: [f32; 3], tolerance: f32) {
            for axis in 0..3 {
                assert!(
                    (left[axis] - right[axis]).abs() <= tolerance,
                    "axis {axis}: {left:?} != {right:?}"
                );
            }
        }

        #[test]
        fn accepted_spear_directions_remain_unchanged() {
            // captured from the accepted installed throws, before extracting the solver.
            let cases = [
                (
                    [-1422.6328, 60.50096, -1441.9154],
                    [-1432.7466, 60.259907, -1520.8778],
                    165.0,
                    96.5,
                    [-0.1258036, 0.13948008, -0.982201],
                ),
                (
                    [-1425.4863, 60.49714, -1427.2754],
                    [-1432.7682, 60.065685, -1521.0854],
                    142.5,
                    96.05,
                    [-0.07542662, 0.2238569, -0.971699],
                ),
            ];
            for (origin, point, speed, gravity, direction) in cases {
                let result = low_arc(origin, point, speed, gravity).unwrap();
                close(result.direction, direction, 1.0e-7);
                assert_eq!(result.impact_point, point);
                assert!(result.launch_point[1] > result.impact_point[1]);
            }
        }

        #[test]
        fn moving_intercept_accounts_for_flight_time_on_every_axis() {
            let origin = [17.0, 5.0, -12.0];
            let point = [108.0, 28.0, 41.0];
            for velocity in [[0.0, 0.0, 16.0], [-16.0, 0.0, 0.0], [14.0, 3.0, -8.0]] {
                let result = intercept(origin, point, velocity, 165.0, 98.1).unwrap();
                let time = result.flight_seconds;
                let impact = std::array::from_fn(|axis| point[axis] + velocity[axis] * time as f32);
                let reached = std::array::from_fn(|axis| {
                    let fall = if axis == 1 {
                        0.5 * 98.1 * time * time
                    } else {
                        0.0
                    };
                    (f64::from(origin[axis]) + f64::from(result.direction[axis]) * 165.0 * time
                        - fall) as f32
                });
                close(result.impact_point, impact, 0.001);
                close(reached, impact, 0.001);
                assert!(time < 1.2, "a high arc was selected: {time}");
            }
        }

        #[test]
        fn zero_velocity_uses_the_same_low_arc_and_returns_distinct_points() {
            let fixed = low_arc([0.0; 3], [150.0, 20.0, 0.0], 142.5, 96.05).unwrap();
            let moving = intercept([0.0; 3], [150.0, 20.0, 0.0], [0.0; 3], 142.5, 96.05).unwrap();
            assert_eq!(fixed, moving);
            assert!(fixed.launch_point[1] > fixed.impact_point[1] + 50.0);
        }

        #[test]
        fn zero_gravity_keeps_projectile_time_without_adding_fall() {
            let result =
                intercept([0.0; 3], [100.0, 0.0, 0.0], [0.0, 0.0, 60.0], 100.0, 0.0).unwrap();
            assert!((result.flight_seconds - 1.25).abs() < 1.0e-9);
            close(result.direction, [0.8, 0.0, 0.6], 1.0e-6);
            close(result.impact_point, [100.0, 0.0, 75.0], 1.0e-5);
            assert_eq!(result.launch_point, result.impact_point);
        }

        #[test]
        fn unreachable_and_bad_inputs_never_produce_a_direction() {
            assert_eq!(
                intercept([0.0; 3], [100.0, 0.0, 0.0], [101.0, 0.0, 0.0], 100.0, 0.0),
                Err(Unavailable::NoArc)
            );
            assert_eq!(
                intercept([0.0; 3], [300.0, 0.0, 0.0], [0.0, 0.0, 1.0], 142.5, 98.1),
                Err(Unavailable::NoArc)
            );
            assert_eq!(
                low_arc([0.0; 3], [1.0, 0.0, 0.0], 142.5, 96.05),
                Err(Unavailable::TooClose)
            );
            assert_eq!(
                low_arc([0.0; 3], [0.0, 20.0, 0.0], 142.5, 96.05),
                Err(Unavailable::TooClose)
            );
            for invalid in [f64::NAN, f64::INFINITY, -1.0] {
                assert_eq!(
                    low_arc([0.0; 3], [100.0, 0.0, 0.0], invalid, 96.05),
                    Err(Unavailable::Inputs)
                );
                assert_eq!(
                    low_arc([0.0; 3], [100.0, 0.0, 0.0], 142.5, invalid),
                    Err(Unavailable::Inputs)
                );
            }
            assert_eq!(
                intercept(
                    [0.0; 3],
                    [100.0, 0.0, 0.0],
                    [f32::NAN, 0.0, 0.0],
                    142.5,
                    96.05
                ),
                Err(Unavailable::Inputs)
            );
        }

        #[test]
        fn polynomial_isolation_keeps_tangent_roots_and_orders_multiple_solutions() {
            let mut roots = [0.0; 4];
            let count = positive_roots([4.0, -12.0, 13.0, -6.0, 1.0], &mut roots);
            assert_eq!(count, 2);
            assert!((roots[0] - 1.0).abs() < 1.0e-7);
            assert!((roots[1] - 2.0).abs() < 1.0e-7);
            let count = positive_roots([24.0, -50.0, 35.0, -10.0, 1.0], &mut roots);
            assert_eq!(count, 4);
            for (actual, expected) in roots.into_iter().zip([1.0, 2.0, 3.0, 4.0]) {
                assert!((actual - expected).abs() < 1.0e-7);
            }
        }
    }
}

mod __targeting {
    use crate::games::esp::point_on_screen;
    use crate::process::WindowBounds;
    use crate::services::players::{
        PlayerLifeState, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot,
    };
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
        let center = Vec2 {
            x: bounds.width as f32 * 0.5,
            y: bounds.height as f32 * 0.5,
        };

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
                if !distance.is_finite()
                    || distance <= 0.0
                    || distance > settings.target_max_distance
                {
                    return None;
                }
                if view.cosine(position)? < min_cosine {
                    return None;
                }
                let screen =
                    world_to_screen(position, matrix, bounds.width as f32, bounds.height as f32)
                        .filter(|point| point_on_screen(*point, bounds));
                let score = match settings.target_mode {
                    ViolenceDistrictTargetMode::Nearest => distance,
                    ViolenceDistrictTargetMode::ClosestToCrosshair => {
                        let point = screen?;
                        (point.x - center.x).hypot(point.y - center.y)
                    }
                };
                Some(Target {
                    player,
                    distance,
                    screen,
                    score,
                })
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
        commands.push(DrawCommand::Circle {
            center,
            radius: 6.0,
            color: [0, 0, 0, 180],
            thickness: 3.0,
        });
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
                let dot = axes[left][0] * axes[right][0]
                    + axes[left][1] * axes[right][1]
                    + axes[left][2] * axes[right][2];
                if dot.abs() > 0.001 {
                    return None;
                }
            }
            Some(Self { axes })
        }

        fn cosine(&self, point: Vec3) -> Option<f32> {
            let [x, y, z] = self
                .axes
                .map(|row| row[0] * point.x + row[1] * point.y + row[2] * point.z + row[3]);
            let length = x.hypot(y).hypot(z);
            (length.is_finite() && length > f32::EPSILON).then(|| (z / length).clamp(-1.0, 1.0))
        }
    }
}

#[cfg(test)]
mod __targeting_tests {
    use std::sync::Arc;

    use crate::games::game_runtime::{
        GameFrameHost, GameFrameSource, GameFrameSourceHost, GameRuntime,
    };
    use crate::process::WindowBounds;
    use crate::services::players::{
        PlayerKey, PlayerLifeState, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot,
    };
    use crate::settings::{
        AppSettings, ViolenceDistrictCombatPatch, ViolenceDistrictPatch, ViolenceDistrictSettings,
        ViolenceDistrictTargetMode,
    };
    use crate::shared::frame::{DrawCommand, RenderFrame};
    use crate::shared::shared_math::{Mat4, Vec2, Vec3};
    use crate::state::GameProfile;

    use super::Runtime;

    struct Host {
        source: GameFrameSource,
        silent_overlay_calls: std::cell::Cell<usize>,
    }

    impl GameFrameSourceHost for Host {
        fn frame_source(
            &self,
            _profile: GameProfile,
            _bounds: WindowBounds,
        ) -> Result<Option<GameFrameSource>, String> {
            Ok(Some(self.source.clone()))
        }
    }

    impl GameFrameHost for Host {
        fn draw_silent_overlay(
            &self,
            _frame: &mut RenderFrame,
            _settings: &crate::settings::UniversalSilentSettings,
        ) -> Option<PlayerKey> {
            self.silent_overlay_calls
                .set(self.silent_overlay_calls.get() + 1);
            None
        }

        fn build_universal_frame(
            &mut self,
            _settings: &AppSettings,
            _bounds: WindowBounds,
        ) -> Result<RenderFrame, String> {
            panic!("VD targeting must reuse the shared frame source")
        }
    }

    fn player(id: usize, team: &str, position: Vec3, timestamp: u64) -> PlayerSnapshot {
        PlayerSnapshot {
            key: PlayerKey {
                player_address: id,
                generation: 1,
            },
            character_address: id + 0x1000,
            team_name: Some(team.to_string()),
            health: 100.0,
            max_health: 100.0,
            life_state: PlayerLifeState::Alive,
            position: Some(position),
            sequence: 1,
            updated_at_ms: timestamp,
            ..Default::default()
        }
    }

    fn host(local_team: &str, target_team: &str) -> Host {
        let timestamp = crate::shared::time::unix_ms();
        Host {
            silent_overlay_calls: std::cell::Cell::new(0),
            source: GameFrameSource {
                profile: GameProfile::ViolenceDistrict,
                roster_sequence: 1,
                local_player: Some(Arc::new(player(1, local_team, Vec3::default(), timestamp))),
                place_id: None,
                camera_forward: None,
                roster: PlayerRosterSnapshot {
                    sequence: 1,
                    updated_at_ms: timestamp,
                    status: PlayerRosterStatus::Ready,
                    players: Arc::from([
                        player(
                            2,
                            target_team,
                            Vec3 {
                                x: 3.0,
                                y: 0.0,
                                z: -10.0,
                            },
                            timestamp,
                        ),
                        player(
                            3,
                            target_team,
                            Vec3 {
                                x: 0.0,
                                y: 0.0,
                                z: -20.0,
                            },
                            timestamp,
                        ),
                    ]),
                    ..Default::default()
                },
                view_projection: Mat4 {
                    data: [
                        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, -1.0, -0.2, 0.0, 0.0,
                        -1.0, 0.0,
                    ],
                },
                bounds: WindowBounds {
                    x: 400,
                    y: 200,
                    width: 1000,
                    height: 1000,
                },
            },
        }
    }

    fn indicator(runtime: &mut Runtime, host: &mut Host, settings: &AppSettings) -> Option<Vec2> {
        let bounds = host.source.bounds;
        let frame = runtime.render(host, settings, bounds).unwrap();
        let centers: Vec<_> = frame
            .commands
            .iter()
            .filter_map(|command| match command {
                DrawCommand::Circle {
                    center,
                    color: [255, 255, 255, 255],
                    ..
                } => Some(*center),
                _ => None,
            })
            .collect();
        assert!(
            centers.len() <= 1,
            "only the selected target gets an indicator"
        );
        centers.first().copied()
    }

    #[test]
    fn every_preset_honors_native_box_and_tracer_switches() {
        use crate::settings::ViolenceDistrictEspPreset;

        let mut host = host("Survivors", "Killer");
        for player in Arc::make_mut(&mut host.source.roster.players) {
            let position = player.position.unwrap();
            player.distance = 20.0;
            player
                .parts
                .insert("Head".into(), Vec3 { y: 2.0, ..position });
            player.parts.insert("HumanoidRootPart".into(), position);
            player.part_sizes.insert(
                "Head".into(),
                Vec3 {
                    x: 1.0,
                    y: 1.0,
                    z: 1.0,
                },
            );
            player.part_sizes.insert(
                "HumanoidRootPart".into(),
                Vec3 {
                    x: 2.0,
                    y: 2.0,
                    z: 1.0,
                },
            );
        }
        let mut runtime = Runtime::default();
        let bounds = host.source.bounds;
        for preset in [
            ViolenceDistrictEspPreset::Minimal,
            ViolenceDistrictEspPreset::Contextual,
            ViolenceDistrictEspPreset::Focus,
            ViolenceDistrictEspPreset::Detailed,
        ] {
            let mut settings = AppSettings::default();
            settings.violence_district.visuals.esp = true;
            settings.violence_district.visuals.esp_preset = preset;
            settings.violence_district.visuals.facing_direction = false;
            settings.violence_district.visuals.box_enabled = true;
            settings.violence_district.visuals.tracer = true;
            let frame = runtime.render(&mut host, &settings, bounds).unwrap();
            assert_eq!(
                frame
                    .commands
                    .iter()
                    .filter(|command| matches!(command, DrawCommand::Rect { .. }))
                    .count(),
                2,
                "{preset:?}"
            );
            assert_eq!(frame.commands.iter().filter(|command| matches!(command, DrawCommand::Line { start, .. } if start.y == bounds.height as f32)).count(), 1, "{preset:?}");
            settings.violence_district.visuals.box_enabled = false;
            settings.violence_district.visuals.tracer = false;
            let frame = runtime.render(&mut host, &settings, bounds).unwrap();
            assert!(
                !frame
                    .commands
                    .iter()
                    .any(|command| matches!(command, DrawCommand::Rect { .. }))
            );
            assert!(!frame.commands.iter().any(|command| matches!(command, DrawCommand::Line { start, .. } if start.y == bounds.height as f32)));
        }
    }

    #[test]
    fn silent_visuals_follow_current_weapon_aiming_and_hide_on_cancel_or_stale_state() {
        let mut host = host("Killer", "Survivors");
        let mut runtime = Runtime::default();
        let bounds = host.source.bounds;
        let mut settings = AppSettings::default();
        settings.violence_district.silent_aim.binding.enabled = true;
        let local = Arc::make_mut(host.source.local_player.as_mut().unwrap());
        local.state_updated_at_ms = local.updated_at_ms;
        local.control.weapon_aiming = Some(false);
        runtime.render(&mut host, &settings, bounds).unwrap();
        assert_eq!(host.silent_overlay_calls.get(), 0);
        Arc::make_mut(host.source.local_player.as_mut().unwrap())
            .control
            .weapon_aiming = Some(true);
        runtime.render(&mut host, &settings, bounds).unwrap();
        assert_eq!(host.silent_overlay_calls.get(), 1);
        Arc::make_mut(host.source.local_player.as_mut().unwrap())
            .control
            .weapon_aiming = Some(false);
        runtime.render(&mut host, &settings, bounds).unwrap();
        assert_eq!(host.silent_overlay_calls.get(), 1);
        let local = Arc::make_mut(host.source.local_player.as_mut().unwrap());
        local.control.weapon_aiming = Some(true);
        local.state_updated_at_ms = 0;
        runtime.render(&mut host, &settings, bounds).unwrap();
        assert_eq!(host.silent_overlay_calls.get(), 1);
    }

    #[test]
    fn target_controls_change_the_native_frame_and_survive_settings_roundtrip() {
        let mut runtime = Runtime::default();
        let mut host = host("Survivors", "Killer");
        let mut settings = AppSettings::default();
        let patch = serde_json::from_value(serde_json::json!({
        "combat": { "target_indicator": true, "target_mode": "nearest", "target_max_distance": 150.0, "target_fov": 120.0, "ignore_downed": true }
    })).unwrap();
        settings.violence_district.apply(patch).unwrap();
        assert_eq!(
            indicator(&mut runtime, &mut host, &settings),
            Some(Vec2 { x: 650.0, y: 500.0 })
        );

        settings
            .violence_district
            .apply(ViolenceDistrictPatch {
                combat: Some(ViolenceDistrictCombatPatch {
                    target_mode: Some(ViolenceDistrictTargetMode::ClosestToCrosshair),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();
        settings.violence_district =
            serde_json::from_str(&serde_json::to_string(&settings.violence_district).unwrap())
                .unwrap();
        assert_eq!(
            indicator(&mut runtime, &mut host, &settings),
            Some(Vec2 { x: 500.0, y: 500.0 })
        );

        settings.violence_district.combat.target_indicator = false;
        assert_eq!(indicator(&mut runtime, &mut host, &settings), None);
    }

    #[test]
    fn targeting_defaults_are_opt_in_and_invalid_patches_are_atomic() {
        let mut settings: ViolenceDistrictSettings = serde_json::from_str("{}").unwrap();
        assert!(!settings.combat.target_indicator);
        let before = settings.clone();
        for invalid in [f32::NAN, f32::INFINITY, 9.0, 1001.0] {
            assert!(
                settings
                    .apply(ViolenceDistrictPatch {
                        combat: Some(ViolenceDistrictCombatPatch {
                            target_indicator: Some(true),
                            target_max_distance: Some(invalid),
                            ..Default::default()
                        }),
                        ..Default::default()
                    })
                    .is_err()
            );
            assert_eq!(settings, before);
        }
        for invalid in [f32::NAN, f32::NEG_INFINITY, 9.0, 361.0] {
            assert!(
                settings
                    .apply(ViolenceDistrictPatch {
                        combat: Some(ViolenceDistrictCombatPatch {
                            target_indicator: Some(true),
                            target_fov: Some(invalid),
                            ..Default::default()
                        }),
                        ..Default::default()
                    })
                    .is_err()
            );
            assert_eq!(settings, before);
        }
    }

    #[test]
    fn native_target_fov_uses_degrees_independent_of_camera_zoom() {
        let mut runtime = Runtime::default();
        let mut host = host("Survivors", "Killer");
        let mut settings = AppSettings::default();
        settings.violence_district.combat.target_indicator = true;
        for (zoom, expected_x) in [(0.5, 575.0), (2.0, 800.0)] {
            host.source.view_projection.data[0] = zoom;
            host.source.view_projection.data[5] = zoom;
            settings.violence_district.combat.target_fov = 40.0;
            assert_eq!(
                indicator(&mut runtime, &mut host, &settings),
                Some(Vec2 {
                    x: expected_x,
                    y: 500.0
                })
            );
            settings.violence_district.combat.target_fov = 30.0;
            assert_eq!(
                indicator(&mut runtime, &mut host, &settings),
                Some(Vec2 { x: 500.0, y: 500.0 })
            );
        }
        settings.violence_district.combat.target_max_distance = 15.0;
        assert_eq!(indicator(&mut runtime, &mut host, &settings), None);
    }

    #[test]
    fn native_targeting_tracks_camera_rotation_translation_and_viewport() {
        let mut runtime = Runtime::default();
        let mut host = host("Survivors", "Killer");
        let mut settings = AppSettings::default();
        settings.violence_district.combat.target_indicator = true;
        host.source.bounds.width = 800;
        host.source.bounds.height = 600;
        host.source.view_projection = Mat4 {
            data: [
                0.0, 0.0, 0.75, -37.5, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, -100.2, 1.0, 0.0, 0.0,
                -100.0,
            ],
        };
        Arc::make_mut(host.source.local_player.as_mut().unwrap()).position = Some(Vec3 {
            x: 100.0,
            y: 0.0,
            z: 50.0,
        });
        let players = Arc::make_mut(&mut host.source.roster.players);
        players[0].position = Some(Vec3 {
            x: 110.0,
            y: 0.0,
            z: 53.0,
        });
        players[1].position = Some(Vec3 {
            x: 120.0,
            y: 0.0,
            z: 50.0,
        });

        assert_eq!(
            indicator(&mut runtime, &mut host, &settings),
            Some(Vec2 { x: 490.0, y: 300.0 })
        );
        settings.violence_district.combat.target_fov = 30.0;
        assert_eq!(
            indicator(&mut runtime, &mut host, &settings),
            Some(Vec2 { x: 400.0, y: 300.0 })
        );
    }

    #[test]
    fn native_targeting_uses_existing_roles_and_downed_state() {
        let mut runtime = Runtime::default();
        let mut host = host("Killer", "Survivors");
        let mut settings = AppSettings::default();
        settings.violence_district.combat.target_indicator = true;
        Arc::make_mut(&mut host.source.roster.players)[0].life_state = PlayerLifeState::Downed;
        assert_eq!(
            indicator(&mut runtime, &mut host, &settings),
            Some(Vec2 { x: 500.0, y: 500.0 })
        );
        settings.violence_district.combat.ignore_downed = false;
        Arc::make_mut(&mut host.source.roster.players)[0].health = 0.0;
        assert_eq!(
            indicator(&mut runtime, &mut host, &settings),
            Some(Vec2 { x: 650.0, y: 500.0 })
        );
        Arc::make_mut(&mut host.source.roster.players)[0].health = 100.0;
        Arc::make_mut(&mut host.source.roster.players)[0].life_state = PlayerLifeState::Unknown;
        settings.violence_district.combat.ignore_downed = true;
        assert_eq!(
            indicator(&mut runtime, &mut host, &settings),
            Some(Vec2 { x: 650.0, y: 500.0 })
        );
        assert_eq!(
            host.source.roster.players[0].life_state,
            PlayerLifeState::Unknown
        );
        for state in [PlayerLifeState::Carried, PlayerLifeState::Hooked] {
            Arc::make_mut(&mut host.source.roster.players)[0].life_state = state;
            assert_eq!(
                indicator(&mut runtime, &mut host, &settings),
                Some(Vec2 { x: 500.0, y: 500.0 })
            );
        }
        Arc::make_mut(&mut host.source.roster.players)[1].team_name = Some("Killer".to_string());
        assert_eq!(indicator(&mut runtime, &mut host, &settings), None);
        Arc::make_mut(host.source.local_player.as_mut().unwrap()).team_name =
            Some("Spectator".to_string());
        assert_eq!(indicator(&mut runtime, &mut host, &settings), None);
    }

    #[test]
    fn native_targeting_drops_missing_stale_and_invalid_snapshots() {
        let mut runtime = Runtime::default();
        let mut host = host("Survivors", "Killer");
        let mut settings = AppSettings::default();
        settings.violence_district.combat.target_indicator = true;
        let original = host.source.clone();
        assert!(indicator(&mut runtime, &mut host, &settings).is_some());

        host.source.local_player = None;
        assert_eq!(indicator(&mut runtime, &mut host, &settings), None);
        host.source = original.clone();
        host.source.roster.updated_at_ms = 1;
        assert_eq!(indicator(&mut runtime, &mut host, &settings), None);
        host.source = original.clone();
        host.source.roster.status = PlayerRosterStatus::Stale;
        assert_eq!(indicator(&mut runtime, &mut host, &settings), None);
        host.source = original.clone();
        host.source.view_projection.data[0] = f32::NAN;
        assert_eq!(indicator(&mut runtime, &mut host, &settings), None);
        host.source = original.clone();
        host.source.view_projection = Mat4::default();
        assert_eq!(indicator(&mut runtime, &mut host, &settings), None);
        host.source = original.clone();
        let players = Arc::make_mut(&mut host.source.roster.players);
        players[0].sequence = 2;
        players[1].key.generation = 0;
        assert_eq!(indicator(&mut runtime, &mut host, &settings), None);
        host.source = original;
        let players = Arc::make_mut(&mut host.source.roster.players);
        players[0].position = Some(Vec3 {
            x: 0.0,
            y: 0.0,
            z: 10.0,
        });
        players[1].position = Some(Vec3 {
            x: f32::NAN,
            y: 0.0,
            z: -20.0,
        });
        assert_eq!(indicator(&mut runtime, &mut host, &settings), None);
    }

    #[test]
    fn target_ties_are_stable_when_the_roster_order_changes() {
        let mut runtime = Runtime::default();
        let mut host = host("Survivors", "Killer");
        let mut settings = AppSettings::default();
        settings.violence_district.combat.target_indicator = true;
        Arc::make_mut(&mut host.source.roster.players)[1].position = Some(Vec3 {
            x: -3.0,
            y: 0.0,
            z: -10.0,
        });
        assert_eq!(
            indicator(&mut runtime, &mut host, &settings),
            Some(Vec2 { x: 650.0, y: 500.0 })
        );
        Arc::make_mut(&mut host.source.roster.players).reverse();
        assert_eq!(
            indicator(&mut runtime, &mut host, &settings),
            Some(Vec2 { x: 650.0, y: 500.0 })
        );
    }

    #[test]
    fn targeting_keeps_the_shared_motion_demand_when_player_esp_is_off() {
        let runtime = Runtime::default();
        let mut settings = AppSettings::default();
        assert!(!runtime.demand(&settings).full_skeleton);
        settings.violence_district.combat.target_indicator = true;
        assert!(runtime.demand(&settings).full_skeleton);
        settings.violence_district.combat.target_indicator = false;
        settings.violence_district.combat.auto_parry = true;
        assert!(runtime.demand(&settings).full_skeleton);
        settings.violence_district.combat.auto_parry = false;
        settings.violence_district.combat.attack_range_indicator = true;
        assert!(runtime.demand(&settings).full_skeleton);
    }

    #[test]
    fn pallet_only_uses_shared_root_motion_without_requesting_every_body_part() {
        let runtime = Runtime::default();
        let mut settings = AppSettings::default();
        settings.violence_district.world.auto_pallet = true;
        let demand = runtime.demand(&settings);
        assert!(demand.dynamic_world);
        assert!(!demand.full_skeleton);
        settings.violence_district.visuals.esp = true;
        assert!(runtime.demand(&settings).full_skeleton);
    }
}
