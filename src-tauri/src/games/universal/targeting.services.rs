use super::combat::CameraAccess;
use super::*;

mod camera {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(in crate::games::universal::engine) struct Quaternion {
        x: f32,
        y: f32,
        z: f32,
        w: f32,
    }

    pub(in crate::games::universal::engine) fn aim_camera(
        camera: CameraAccess<'_>,
        target: Vec3,
        smoothness: f32,
        elapsed: Duration,
    ) -> Result<(), String> {
        if camera.address == 0 {
            return Err("current camera is unavailable".to_string());
        }
        let position: Vec3 = camera
            .process
            .read(camera.address + offsets::camera::__position)
            .map_err(string_error)?;
        let current: Mat3 = camera
            .process
            .read(camera.address + offsets::camera::__rotation)
            .map_err(string_error)?;
        let desired = look_at_rotation(position, target)
            .ok_or_else(|| "camera target direction is invalid".to_string())?;
        let current = quaternion_from_matrix(current)
            .ok_or_else(|| "current camera rotation is invalid".to_string())?;
        let desired = quaternion_from_matrix(desired)
            .ok_or_else(|| "target camera rotation is invalid".to_string())?;
        let smoothness = smoothness.clamp(0.0, 0.99);
        let raw_blend = (1.0 - smoothness).powi(4);
        let nominal_blend = if smoothness > 0.0 {
            raw_blend.max(0.01)
        } else {
            raw_blend
        };
        let blend = time_normalized_factor(nominal_blend, elapsed);
        let rotation = matrix_from_quaternion(slerp(current, desired, blend));
        camera
            .process
            .write(camera.address + offsets::camera::__rotation, &rotation)
            .map_err(string_error)
    }

    pub(in crate::games::universal::engine) fn time_normalized_factor(
        nominal_factor: f32,
        elapsed: Duration,
    ) -> f32 {
        let nominal_factor = nominal_factor.clamp(0.0, 1.0);
        if nominal_factor <= f32::EPSILON || nominal_factor >= 1.0 {
            return nominal_factor;
        }
        let frames = (elapsed.as_secs_f32() / 0.004).clamp(0.0625, 12.5);
        1.0 - (1.0 - nominal_factor).powf(frames)
    }

    pub(in crate::games::universal::engine) fn look_at_rotation(
        position: Vec3,
        target: Vec3,
    ) -> Option<Mat3> {
        let forward = normalize(Vec3 {
            x: target.x - position.x,
            y: target.y - position.y,
            z: target.z - position.z,
        })?;
        let right = normalize(Vec3 {
            x: -forward.z,
            y: 0.0,
            z: forward.x,
        })?;
        let up = Vec3 {
            x: right.y * forward.z - right.z * forward.y,
            y: right.z * forward.x - right.x * forward.z,
            z: right.x * forward.y - right.y * forward.x,
        };
        Some(Mat3 {
            data: [
                right.x, up.x, -forward.x, right.y, up.y, -forward.y, right.z, up.z, -forward.z,
            ],
        })
    }

    pub(in crate::games::universal::engine) fn normalize(value: Vec3) -> Option<Vec3> {
        let length = (value.x * value.x + value.y * value.y + value.z * value.z).sqrt();
        if !length.is_finite() || length <= f32::EPSILON {
            return None;
        }
        Some(Vec3 {
            x: value.x / length,
            y: value.y / length,
            z: value.z / length,
        })
    }

    pub(in crate::games::universal::engine) fn quaternion_from_matrix(
        matrix: Mat3,
    ) -> Option<Quaternion> {
        if !matrix.data.iter().all(|value| value.is_finite()) {
            return None;
        }
        let trace = matrix.data[0] + matrix.data[4] + matrix.data[8];
        let quaternion = if trace > 0.0 {
            let scale = (trace + 1.0).sqrt() * 2.0;
            Quaternion {
                w: scale * 0.25,
                x: (matrix.data[7] - matrix.data[5]) / scale,
                y: (matrix.data[2] - matrix.data[6]) / scale,
                z: (matrix.data[3] - matrix.data[1]) / scale,
            }
        } else if matrix.data[0] > matrix.data[4] && matrix.data[0] > matrix.data[8] {
            let scale = (1.0 + matrix.data[0] - matrix.data[4] - matrix.data[8]).sqrt() * 2.0;
            Quaternion {
                w: (matrix.data[7] - matrix.data[5]) / scale,
                x: scale * 0.25,
                y: (matrix.data[1] + matrix.data[3]) / scale,
                z: (matrix.data[2] + matrix.data[6]) / scale,
            }
        } else if matrix.data[4] > matrix.data[8] {
            let scale = (1.0 + matrix.data[4] - matrix.data[0] - matrix.data[8]).sqrt() * 2.0;
            Quaternion {
                w: (matrix.data[2] - matrix.data[6]) / scale,
                x: (matrix.data[1] + matrix.data[3]) / scale,
                y: scale * 0.25,
                z: (matrix.data[5] + matrix.data[7]) / scale,
            }
        } else {
            let scale = (1.0 + matrix.data[8] - matrix.data[0] - matrix.data[4]).sqrt() * 2.0;
            Quaternion {
                w: (matrix.data[3] - matrix.data[1]) / scale,
                x: (matrix.data[2] + matrix.data[6]) / scale,
                y: (matrix.data[5] + matrix.data[7]) / scale,
                z: scale * 0.25,
            }
        };
        normalize_quaternion(quaternion)
    }

    pub(in crate::games::universal::engine) fn matrix_from_quaternion(
        quaternion: Quaternion,
    ) -> Mat3 {
        let x2 = quaternion.x + quaternion.x;
        let y2 = quaternion.y + quaternion.y;
        let z2 = quaternion.z + quaternion.z;
        let xx = quaternion.x * x2;
        let xy = quaternion.x * y2;
        let xz = quaternion.x * z2;
        let yy = quaternion.y * y2;
        let yz = quaternion.y * z2;
        let zz = quaternion.z * z2;
        let wx = quaternion.w * x2;
        let wy = quaternion.w * y2;
        let wz = quaternion.w * z2;
        Mat3 {
            data: [
                1.0 - (yy + zz),
                xy - wz,
                xz + wy,
                xy + wz,
                1.0 - (xx + zz),
                yz - wx,
                xz - wy,
                yz + wx,
                1.0 - (xx + yy),
            ],
        }
    }

    pub(in crate::games::universal::engine) fn normalize_quaternion(
        value: Quaternion,
    ) -> Option<Quaternion> {
        let length =
            (value.x * value.x + value.y * value.y + value.z * value.z + value.w * value.w).sqrt();
        if !length.is_finite() || length <= f32::EPSILON {
            return None;
        }
        Some(Quaternion {
            x: value.x / length,
            y: value.y / length,
            z: value.z / length,
            w: value.w / length,
        })
    }

    pub(in crate::games::universal::engine) fn slerp(
        left: Quaternion,
        mut right: Quaternion,
        amount: f32,
    ) -> Quaternion {
        let mut dot = left.x * right.x + left.y * right.y + left.z * right.z + left.w * right.w;
        if dot < 0.0 {
            dot = -dot;
            right = Quaternion {
                x: -right.x,
                y: -right.y,
                z: -right.z,
                w: -right.w,
            };
        }
        if dot > 0.9995 {
            return normalize_quaternion(Quaternion {
                x: left.x + (right.x - left.x) * amount,
                y: left.y + (right.y - left.y) * amount,
                z: left.z + (right.z - left.z) * amount,
                w: left.w + (right.w - left.w) * amount,
            })
            .unwrap_or(left);
        }
        let theta = dot.clamp(-1.0, 1.0).acos();
        let sine = theta.sin();
        let left_weight = ((1.0 - amount) * theta).sin() / sine;
        let right_weight = (amount * theta).sin() / sine;
        Quaternion {
            x: left.x * left_weight + right.x * right_weight,
            y: left.y * left_weight + right.y * right_weight,
            z: left.z * left_weight + right.z * right_weight,
            w: left.w * left_weight + right.w * right_weight,
        }
    }

    pub(in crate::games::universal::engine) fn hitchance_roll(sequence: u64, target: usize) -> u8 {
        let mixed = sequence
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(target as u64)
            ^ (sequence >> 7);
        (mixed % 100 + 1) as u8
    }

    pub(in crate::games::universal::engine) fn screen_center(bounds: WindowBounds) -> Vec2 {
        Vec2 {
            x: bounds.width as f32 * 0.5,
            y: bounds.height as f32 * 0.5,
        }
    }

    pub(in crate::games::universal::engine) fn screen_distance(left: Vec2, right: Vec2) -> f32 {
        let x = left.x - right.x;
        let y = left.y - right.y;
        (x * x + y * y).sqrt()
    }

    pub(in crate::games::universal::engine) fn count_esp_players(
        players: &[PlayerData],
        settings: &UniversalEspSettings,
    ) -> usize {
        if !settings.enabled {
            return 0;
        }
        players
            .iter()
            .filter(|player| {
                player.health > 0.0
                    && player.control.in_lobby != Some(true)
                    && !player.control.ignored
                    && !(player.control.friend && settings.ignore_friends)
                    && (!player.filtered_teammate() || settings.team_esp)
                    && (player.filtered_teammate() || settings.enemy_esp)
                    && (settings.render_bots || !player.filtered_bot())
                    && player.distance <= settings.max_distance
            })
            .count()
    }
}
mod hitbox {

    use super::*;

    pub(in crate::games::universal::engine) fn trigger_hitbox_contains(
        player: &PlayerData,
        matrix: Mat4,
        bounds: WindowBounds,
        crosshair: Vec2,
        multiplier: f32,
        padding: f32,
    ) -> bool {
        let points = player
            .parts
            .iter()
            .flat_map(|(name, position)| {
                hitbox_points(*position, player.part_sizes.get(name).copied())
            })
            .filter_map(|position| {
                world_to_screen(position, matrix, bounds.width as f32, bounds.height as f32)
            })
            .collect::<Vec<_>>();
        if points.is_empty() {
            return false;
        }
        let minimum = points.iter().fold(
            Vec2 {
                x: f32::INFINITY,
                y: f32::INFINITY,
            },
            |current, point| Vec2 {
                x: current.x.min(point.x),
                y: current.y.min(point.y),
            },
        );
        let maximum = points.iter().fold(
            Vec2 {
                x: f32::NEG_INFINITY,
                y: f32::NEG_INFINITY,
            },
            |current, point| Vec2 {
                x: current.x.max(point.x),
                y: current.y.max(point.y),
            },
        );
        let center = Vec2 {
            x: (minimum.x + maximum.x) * 0.5,
            y: (minimum.y + maximum.y) * 0.5,
        };
        let half = Vec2 {
            x: ((maximum.x - minimum.x) * 0.5 * multiplier).max(1.0) + padding,
            y: ((maximum.y - minimum.y) * 0.5 * multiplier).max(1.0) + padding,
        };
        crosshair.x >= center.x - half.x
            && crosshair.x <= center.x + half.x
            && crosshair.y >= center.y - half.y
            && crosshair.y <= center.y + half.y
    }
}
mod prediction {

    use super::*;

    const __max_snapshot_extrapolation_ms: u64 = 20;

    pub(in crate::games::universal::engine) fn prediction_age_ms(
        updated_at_ms: u64,
        observed_at_ms: u64,
    ) -> u64 {
        if updated_at_ms == 0 || observed_at_ms <= updated_at_ms {
            return 0;
        }
        observed_at_ms
            .saturating_sub(updated_at_ms)
            .min(__max_snapshot_extrapolation_ms)
    }

    pub(in crate::games::universal::engine) fn predict_silent_position(
        position: Vec3,
        velocity: Option<Vec3>,
        settings: &UniversalSilentAimSettings,
        age_ms: u64,
    ) -> Vec3 {
        if !settings.prediction_enabled {
            return position;
        }
        let velocity = prediction_velocity(velocity);
        let (horizontal, vertical) = aged_prediction_factors(
            settings.prediction_time_x,
            settings.prediction_time_y,
            settings.prediction_type,
            settings.prediction_math_mode,
            age_ms,
        );
        Vec3 {
            x: position.x + velocity.x * horizontal,
            y: position.y + velocity.y * vertical,
            z: position.z + velocity.z * horizontal,
        }
    }

    pub(in crate::games::universal::engine) fn predict_aim_position(
        position: Vec3,
        velocity: Option<Vec3>,
        settings: &UniversalAimbotSettings,
        age_ms: u64,
    ) -> Vec3 {
        if !settings.prediction_enabled {
            return position;
        }
        let velocity = prediction_velocity(velocity);
        let (horizontal, vertical) = aged_prediction_factors(
            settings.prediction_time_x,
            settings.prediction_time_y,
            settings.prediction_type,
            settings.prediction_math_mode,
            age_ms,
        );
        let mut predicted = Vec3 {
            x: position.x + velocity.x * horizontal,
            y: position.y + velocity.y * vertical,
            z: position.z + velocity.z * horizontal,
        };
        if velocity.y < -5.0 {
            if settings.fall_multiplier_enabled {
                predicted.y += settings.fall_multiplier_value * velocity.y * 0.1;
            }
            if settings.invert_fall {
                predicted.y += -velocity.y * settings.invert_fall_multiplier * 0.1;
            }
            if settings.dampen_fall && settings.dampen_fall_multiplier.abs() > f32::EPSILON {
                predicted.y += (velocity.y / settings.dampen_fall_multiplier) * 0.1;
            }
        }
        predicted
    }

    pub(in crate::games::universal::engine) fn predict_trigger_position(
        position: Vec3,
        velocity: Option<Vec3>,
        settings: &UniversalTriggerbotSettings,
        age_ms: u64,
    ) -> Vec3 {
        if !settings.prediction_enabled {
            return position;
        }
        let velocity = prediction_velocity(velocity);
        let (horizontal, vertical) = aged_prediction_factors(
            settings.prediction_time_x,
            settings.prediction_time_y,
            settings.prediction_type,
            settings.prediction_math_mode,
            age_ms,
        );
        Vec3 {
            x: position.x + velocity.x * horizontal,
            y: position.y + velocity.y * vertical,
            z: position.z + velocity.z * horizontal,
        }
    }

    fn aged_prediction_factors(
        horizontal: f32,
        vertical: f32,
        prediction_type: UniversalPredictionType,
        mode: UniversalPredictionMathMode,
        age_ms: u64,
    ) -> (f32, f32) {
        let (horizontal, vertical) =
            prediction_factors(horizontal, vertical, prediction_type, mode);
        let age = age_ms.min(__max_snapshot_extrapolation_ms) as f32 / 1_000.0;
        (horizontal + age, vertical + age)
    }

    fn prediction_velocity(velocity: Option<Vec3>) -> Vec3 {
        let velocity = velocity.unwrap_or_default();
        if [velocity.x, velocity.y, velocity.z]
            .into_iter()
            .all(f32::is_finite)
        {
            velocity
        } else {
            Vec3::default()
        }
    }

    pub(in crate::games::universal::engine) fn prediction_factors(
        horizontal: f32,
        vertical: f32,
        prediction_type: UniversalPredictionType,
        mode: UniversalPredictionMathMode,
    ) -> (f32, f32) {
        let mut horizontal = horizontal / 100.0;
        let mut vertical = vertical / 100.0;
        if mode == UniversalPredictionMathMode::Divide {
            horizontal = if horizontal > 0.0 {
                horizontal.recip()
            } else {
                0.0
            };
            vertical = if vertical > 0.0 {
                vertical.recip()
            } else {
                0.0
            };
        }
        if prediction_type == UniversalPredictionType::Exponential {
            horizontal = horizontal.powi(2);
            vertical = vertical.powi(2);
        }
        (horizontal, vertical)
    }
}
mod target_lock {
    use super::*;

    const __challenge_minimum: Duration = Duration::from_millis(8);
    const __air_exit_hold: Duration = Duration::from_millis(30);

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(in crate::games::universal::engine) struct AimTargetLock {
        pub(in crate::games::universal::engine) key: PlayerKey,
        pub(in crate::games::universal::engine) bone: UniversalAimPart,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    struct TargetId {
        key: PlayerKey,
        bone: UniversalAimPart,
    }

    #[derive(Clone, Copy, Debug)]
    pub(in crate::games::universal::engine) struct TargetChallenge {
        id: TargetId,
        started_at: Instant,
        frames: u8,
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub(in crate::games::universal::engine) struct AirState {
        key: Option<PlayerKey>,
        airborne: bool,
        below_since: Option<Instant>,
    }

    impl AirState {
        fn update(&mut self, key: PlayerKey, velocity_y: f32, now: Instant) -> bool {
            if self.key != Some(key) {
                self.key = Some(key);
                self.airborne = velocity_y.abs() > 6.0;
                self.below_since = None;
                return self.airborne;
            }
            if !self.airborne {
                if velocity_y.abs() > 6.0 {
                    self.airborne = true;
                }
                return self.airborne;
            }
            if velocity_y.abs() < 3.0 {
                let below_since = self.below_since.get_or_insert(now);
                if now.saturating_duration_since(*below_since) >= __air_exit_hold {
                    self.airborne = false;
                    self.below_since = None;
                }
            } else {
                self.below_since = None;
            }
            self.airborne
        }

        fn clear(&mut self) {
            *self = Self::default();
        }
    }

    impl UniversalEngine {
        pub(crate) fn locked_player_key(&self) -> Option<PlayerKey> {
            self.aim_lock
                .map(|locked| locked.key)
                .or_else(|| self.targeting_v2.locked_target().map(|(key, _)| key))
        }

        pub(crate) fn locked_motion_parts(&self) -> Option<(PlayerKey, &'static [&'static str])> {
            let locked = self
                .aim_lock
                .map(|locked| (locked.key, locked.bone))
                .or_else(|| self.targeting_v2.locked_target())?;
            Some((locked.0, part_names(locked.1)?))
        }

        #[allow(clippy::too_many_arguments)]
        pub(in crate::games::universal::engine) fn select_aimbot_target<'a>(
            &mut self,
            players: &'a [PlayerData],
            local_position: Vec3,
            matrix: Mat4,
            bounds: WindowBounds,
            crosshair: Vec2,
            settings: &UniversalAimbotSettings,
            now: Instant,
            part_seed: u64,
        ) -> Option<ProjectedTarget<'a>> {
            self.refresh_locked_bone(players, matrix, bounds, crosshair, settings, now, part_seed);
            let current = self.aim_lock.and_then(|locked| {
                players
                    .iter()
                    .find(|player| player.key == locked.key)
                    .and_then(|player| {
                        project_target_bone(
                            player,
                            local_position,
                            matrix,
                            bounds,
                            settings,
                            crosshair,
                            !settings.sticky_aim,
                            locked.bone,
                            self.observed_at_ms,
                        )
                    })
            });
            if current.is_none() && self.aim_lock.take().is_some() {
                self.target_challenge = None;
                self.air_state.clear();
                if settings.dont_reacquire {
                    self.reacquire_blocked = true;
                }
            }
            if current.is_none() && settings.dont_reacquire && self.reacquire_blocked {
                return None;
            }

            let best = players
                .iter()
                .filter_map(|player| {
                    let bone = self
                        .candidate_bone(player, matrix, bounds, crosshair, settings, part_seed)?;
                    project_target_bone(
                        player,
                        local_position,
                        matrix,
                        bounds,
                        settings,
                        crosshair,
                        true,
                        bone,
                        self.observed_at_ms,
                    )
                })
                .min_by(|left, right| {
                    right
                        .player
                        .control
                        .priority
                        .cmp(&left.player.control.priority)
                        .then_with(|| {
                            aim_metric(left, settings.aim_logic)
                                .total_cmp(&aim_metric(right, settings.aim_logic))
                        })
                        .then_with(|| left.player.address.cmp(&right.player.address))
                });

            let Some(current) = current else {
                let selected = best?;
                self.set_aim_lock(selected.player, selected.bone, now);
                return Some(selected);
            };
            let Some(best) = best else {
                self.target_challenge = None;
                return Some(current);
            };
            let current_id = TargetId {
                key: current.player.key,
                bone: current.bone,
            };
            let best_id = TargetId {
                key: best.player.key,
                bone: best.bone,
            };
            if best_id == current_id {
                self.target_challenge = None;
                return Some(current);
            }
            if best.player.control.priority != current.player.control.priority {
                self.target_challenge = None;
                let selected = if best.player.control.priority {
                    best
                } else {
                    current
                };
                self.set_aim_lock(selected.player, selected.bone, now);
                return Some(selected);
            }
            let required = 4.0_f32.max(settings.fov * 0.02);
            if current.screen_distance - best.screen_distance < required {
                self.target_challenge = None;
                return Some(current);
            }
            if !challenge_ready(&mut self.target_challenge, best_id, now) {
                return Some(current);
            }
            self.set_aim_lock(best.player, best.bone, now);
            Some(best)
        }

        fn candidate_bone(
            &self,
            player: &PlayerData,
            matrix: Mat4,
            bounds: WindowBounds,
            crosshair: Vec2,
            settings: &UniversalAimbotSettings,
            part_seed: u64,
        ) -> Option<UniversalAimPart> {
            if let Some(locked) = self.aim_lock
                && locked.key == player.key
                && requested_bone(player, settings, self.air_state.airborne)
                    == UniversalAimPart::Random
            {
                return Some(locked.bone);
            }
            let airborne = if self.aim_lock.is_some_and(|locked| locked.key == player.key) {
                self.air_state.airborne
            } else {
                player
                    .root_velocity
                    .is_some_and(|velocity| velocity.y.abs() > 6.0)
            };
            select_part_kind(
                player,
                requested_bone(player, settings, airborne),
                matrix,
                bounds,
                crosshair,
                part_seed,
            )
        }

        #[allow(clippy::too_many_arguments)]
        fn refresh_locked_bone(
            &mut self,
            players: &[PlayerData],
            matrix: Mat4,
            bounds: WindowBounds,
            crosshair: Vec2,
            settings: &UniversalAimbotSettings,
            now: Instant,
            part_seed: u64,
        ) {
            let Some(mut locked) = self.aim_lock else {
                return;
            };
            let Some(player) = players.iter().find(|player| player.key == locked.key) else {
                return;
            };
            let velocity_y = player
                .root_velocity
                .map(|velocity| velocity.y)
                .unwrap_or_default();
            let was_airborne = self.air_state.airborne;
            let airborne = self.air_state.update(player.key, velocity_y, now);
            if airborne == was_airborne {
                return;
            }
            if let Some(bone) = select_part_kind(
                player,
                requested_bone(player, settings, airborne),
                matrix,
                bounds,
                crosshair,
                part_seed,
            ) {
                locked.bone = bone;
                self.aim_lock = Some(locked);
                self.target_challenge = None;
            }
        }

        fn set_aim_lock(&mut self, player: &PlayerData, bone: UniversalAimPart, now: Instant) {
            self.aim_lock = Some(AimTargetLock {
                key: player.key,
                bone,
            });
            self.target_challenge = None;
            let velocity_y = player
                .root_velocity
                .map(|velocity| velocity.y)
                .unwrap_or_default();
            self.air_state.clear();
            self.air_state.update(player.key, velocity_y, now);
        }

        pub(in crate::games::universal::engine) fn clear_aim_lock(&mut self) {
            self.aim_lock = None;
            self.target_challenge = None;
            self.air_state.clear();
        }
    }

    fn requested_bone(
        _player: &PlayerData,
        settings: &UniversalAimbotSettings,
        airborne: bool,
    ) -> UniversalAimPart {
        if settings.airpart_enabled && airborne {
            settings.air_target_bone
        } else {
            settings.target_bone
        }
    }

    fn challenge_ready(
        challenge: &mut Option<TargetChallenge>,
        id: TargetId,
        now: Instant,
    ) -> bool {
        let Some(current) = challenge.as_mut().filter(|challenge| challenge.id == id) else {
            *challenge = Some(TargetChallenge {
                id,
                started_at: now,
                frames: 1,
            });
            return false;
        };
        current.frames = current.frames.saturating_add(1);
        current.frames >= 2
            || now.saturating_duration_since(current.started_at) >= __challenge_minimum
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn id(generation: u64) -> TargetId {
            TargetId {
                key: PlayerKey {
                    player_address: generation as usize,
                    generation,
                },
                bone: UniversalAimPart::Head,
            }
        }

        #[test]
        fn legacy_challenger_keeps_the_frozen_rollback_contract() {
            let now = Instant::now();
            let mut challenge = None;
            assert!(!challenge_ready(&mut challenge, id(1), now));
            assert!(challenge_ready(
                &mut challenge,
                id(1),
                now + Duration::from_millis(2)
            ));

            let mut challenge = None;
            assert!(!challenge_ready(&mut challenge, id(2), now));
            assert!(challenge_ready(
                &mut challenge,
                id(2),
                now + Duration::from_millis(8)
            ));
        }

        #[test]
        fn air_state_uses_split_threshold_and_exit_hold() {
            let now = Instant::now();
            let key = PlayerKey {
                player_address: 1,
                generation: 1,
            };
            let mut state = AirState::default();
            assert!(state.update(key, 6.1, now));
            assert!(state.update(key, 2.9, now));
            assert!(state.update(key, 2.9, now + Duration::from_millis(29)));
            assert!(!state.update(key, 2.9, now + Duration::from_millis(30)));
            assert!(!state.update(key, 5.0, now + Duration::from_millis(31)));
        }

        #[test]
        fn character_generation_resets_air_state() {
            let now = Instant::now();
            let mut state = AirState::default();
            assert!(state.update(
                PlayerKey {
                    player_address: 1,
                    generation: 1,
                },
                7.0,
                now
            ));
            assert!(!state.update(
                PlayerKey {
                    player_address: 1,
                    generation: 2,
                },
                0.0,
                now
            ));
        }
    }
}
mod target_resolver {

    use super::*;

    #[derive(Default)]
    pub(crate) struct VelocityResolver {
        samples: HashMap<PlayerKey, VecDeque<Vec3>>,
    }

    impl VelocityResolver {
        pub(in crate::games::universal::engine) fn sample(&mut self, players: &[PlayerData]) {
            let active = players
                .iter()
                .map(|player| player.key)
                .collect::<HashSet<_>>();
            self.samples.retain(|key, _| active.contains(key));
            for player in players {
                let Some(velocity) = player.root_velocity else {
                    continue;
                };
                let samples = self.samples.entry(player.key).or_default();
                let rejected =
                    samples.len() >= 3 && velocity_is_spike(velocity, median_velocity(samples));
                if !rejected {
                    samples.push_back(velocity);
                }
                while samples.len() > 5 {
                    samples.pop_front();
                }
            }
        }

        pub(in crate::games::universal::engine) fn resolved_players(
            &self,
            players: &[PlayerData],
        ) -> Vec<PlayerData> {
            players
                .iter()
                .cloned()
                .map(|mut player| {
                    player.root_velocity = self.resolve(player.key, player.root_velocity);
                    player
                })
                .collect()
        }

        fn resolve(&self, key: PlayerKey, raw: Option<Vec3>) -> Option<Vec3> {
            let raw = raw?;
            let Some(samples) = self.samples.get(&key) else {
                return Some(raw);
            };
            if samples.len() < 3 {
                return Some(raw);
            }
            Some(median_velocity(samples))
        }
    }

    pub(in crate::games::universal::engine) fn median_velocity(samples: &VecDeque<Vec3>) -> Vec3 {
        Vec3 {
            x: median(samples.iter().map(|sample| sample.x).collect()),
            y: median(samples.iter().map(|sample| sample.y).collect()),
            z: median(samples.iter().map(|sample| sample.z).collect()),
        }
    }

    fn median(mut values: Vec<f32>) -> f32 {
        values.sort_by(f32::total_cmp);
        values[values.len() / 2]
    }

    pub(in crate::games::universal::engine) fn velocity_is_spike(raw: Vec3, median: Vec3) -> bool {
        let raw_length = length(raw);
        let median_length = length(median);
        median_length > f32::EPSILON && raw_length > median_length * 3.0
    }

    fn length(value: Vec3) -> f32 {
        (value.x * value.x + value.y * value.y + value.z * value.z).sqrt()
    }
}
mod target_selection {
    use super::*;

    pub(in crate::games::universal::engine) struct ProjectedTarget<'a> {
        pub(in crate::games::universal::engine) player: &'a PlayerData,
        pub(in crate::games::universal::engine) bone: UniversalAimPart,
        pub(in crate::games::universal::engine) predicted_world: Vec3,
        pub(in crate::games::universal::engine) predicted_screen: Vec2,
        pub(in crate::games::universal::engine) screen_distance: f32,
        pub(in crate::games::universal::engine) world_distance: f32,
    }

    #[allow(clippy::too_many_arguments)]
    #[cfg(test)]
    pub(in crate::games::universal::engine) fn project_target<'a>(
        player: &'a PlayerData,
        local_position: Vec3,
        matrix: Mat4,
        bounds: WindowBounds,
        settings: &UniversalAimbotSettings,
        center: Vec2,
        require_fov: bool,
        part_seed: u64,
    ) -> Option<ProjectedTarget<'a>> {
        let airborne = settings.airpart_enabled
            && player
                .root_velocity
                .is_some_and(|velocity| velocity.y.abs() > 6.0);
        let requested = if airborne {
            settings.air_target_bone
        } else {
            settings.target_bone
        };
        let bone = select_part_kind(player, requested, matrix, bounds, center, part_seed)?;
        project_target_bone(
            player,
            local_position,
            matrix,
            bounds,
            settings,
            center,
            require_fov,
            bone,
            player.updated_at_ms,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::games::universal::engine) fn project_target_bone<'a>(
        player: &'a PlayerData,
        local_position: Vec3,
        matrix: Mat4,
        bounds: WindowBounds,
        settings: &UniversalAimbotSettings,
        center: Vec2,
        require_fov: bool,
        bone: UniversalAimPart,
        observed_at_ms: u64,
    ) -> Option<ProjectedTarget<'a>> {
        if !allowed(
            player,
            local_position,
            settings.team_check,
            settings.render_bots,
            settings.range,
            settings.health_check,
            false,
        ) {
            return None;
        }
        let base = fixed_part(player, bone)?;
        if settings.wallcheck && !part_is_visible(player, bone) {
            return None;
        }
        let base_screen = world_to_screen(base, matrix, bounds.width as f32, bounds.height as f32)?;
        let base_distance = screen_distance(center, base_screen);
        let predicted = if settings.prediction_enabled
            && (!settings.prediction_only_fov || base_distance <= settings.fov)
        {
            predict_aim_position(
                base,
                player.root_velocity,
                settings,
                prediction_age_ms(player.updated_at_ms, observed_at_ms),
            )
        } else {
            base
        };
        let predicted_screen =
            world_to_screen(predicted, matrix, bounds.width as f32, bounds.height as f32)?;
        let distance = screen_distance(center, predicted_screen);
        if require_fov && distance > settings.fov {
            return None;
        }
        Some(ProjectedTarget {
            player,
            bone,
            predicted_world: predicted,
            predicted_screen,
            screen_distance: distance,
            world_distance: base.distance(local_position),
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::games::universal::engine) fn project_trigger_target<'a>(
        player: &'a PlayerData,
        local_position: Vec3,
        matrix: Mat4,
        bounds: WindowBounds,
        settings: &UniversalTriggerbotSettings,
        center: Vec2,
        part_seed: u64,
        observed_at_ms: u64,
    ) -> Option<ProjectedTarget<'a>> {
        if !allowed(
            player,
            local_position,
            settings.team_check,
            settings.render_bots,
            f32::MAX,
            true,
            settings.forcefield_check,
        ) {
            return None;
        }
        let base = select_part(
            player,
            settings.target_bone,
            matrix,
            bounds,
            center,
            part_seed,
        )?;
        if settings.wallcheck && !part_is_visible(player, settings.target_bone) {
            return None;
        }
        let base_screen = world_to_screen(base, matrix, bounds.width as f32, bounds.height as f32)?;
        let base_distance = screen_distance(center, base_screen);
        if settings.fov_check && base_distance > settings.fov {
            return None;
        }
        let predicted = if settings.prediction_enabled
            && (!settings.prediction_only_fov || base_distance <= settings.fov)
        {
            predict_trigger_position(
                base,
                player.root_velocity,
                settings,
                prediction_age_ms(player.updated_at_ms, observed_at_ms),
            )
        } else {
            base
        };
        let predicted_screen =
            world_to_screen(predicted, matrix, bounds.width as f32, bounds.height as f32)?;
        let distance = screen_distance(center, predicted_screen);
        if settings.fov_check && distance > settings.fov {
            return None;
        }
        Some(ProjectedTarget {
            player,
            bone: settings.target_bone,
            predicted_world: predicted,
            predicted_screen,
            screen_distance: distance,
            world_distance: base.distance(local_position),
        })
    }

    pub(in crate::games::universal::engine) fn aim_metric(
        target: &ProjectedTarget<'_>,
        logic: UniversalAimLogic,
    ) -> f32 {
        match logic {
            UniversalAimLogic::ClosestPlayer => target.world_distance,
            UniversalAimLogic::ClosestToFov => target.screen_distance,
        }
    }

    pub(in crate::games::universal::engine) fn select_part(
        player: &PlayerData,
        part: UniversalAimPart,
        matrix: Mat4,
        bounds: WindowBounds,
        center: Vec2,
        seed: u64,
    ) -> Option<Vec3> {
        match part {
            UniversalAimPart::Random => {
                let available = __aim_parts
                    .iter()
                    .filter_map(|part| fixed_part(player, *part))
                    .collect::<Vec<_>>();
                let index = random_part_index(seed, player.address, available.len())?;
                available.get(index).copied()
            }
            UniversalAimPart::ClosestPart => __aim_parts
                .iter()
                .filter_map(|part| fixed_part(player, *part))
                .filter_map(|position| {
                    world_to_screen(position, matrix, bounds.width as f32, bounds.height as f32)
                        .map(|screen| (position, screen_distance(center, screen)))
                })
                .min_by(|left, right| left.1.total_cmp(&right.1))
                .map(|entry| entry.0),
            fixed => fixed_part(player, fixed),
        }
    }

    pub(in crate::games::universal::engine) fn select_part_kind(
        player: &PlayerData,
        part: UniversalAimPart,
        matrix: Mat4,
        bounds: WindowBounds,
        center: Vec2,
        seed: u64,
    ) -> Option<UniversalAimPart> {
        match part {
            UniversalAimPart::Random => {
                let available = __aim_parts
                    .iter()
                    .copied()
                    .filter(|part| fixed_part(player, *part).is_some())
                    .collect::<Vec<_>>();
                let index = random_part_index(seed, player.address, available.len())?;
                available.get(index).copied()
            }
            UniversalAimPart::ClosestPart => __aim_parts
                .iter()
                .copied()
                .filter_map(|part| {
                    let position = fixed_part(player, part)?;
                    let screen = world_to_screen(
                        position,
                        matrix,
                        bounds.width as f32,
                        bounds.height as f32,
                    )?;
                    Some((part, screen_distance(center, screen)))
                })
                .min_by(|left, right| left.1.total_cmp(&right.1))
                .map(|entry| entry.0),
            fixed => fixed_part(player, fixed).map(|_| fixed),
        }
    }

    pub(in crate::games::universal::engine) fn fixed_part(
        player: &PlayerData,
        part: UniversalAimPart,
    ) -> Option<Vec3> {
        part_names(part)?
            .iter()
            .find_map(|name| player.parts.get(*name).copied())
    }

    pub(in crate::games::universal::engine) fn fixed_part_entry(
        player: &PlayerData,
        part: UniversalAimPart,
    ) -> Option<(String, Vec3, usize)> {
        part_names(part)?.iter().find_map(|name| {
            let position = player.parts.get(*name).copied()?;
            let address = player.part_addresses.get(*name).copied()?;
            Some(((*name).to_string(), position, address))
        })
    }

    pub(in crate::games::universal::engine) fn part_names(
        part: UniversalAimPart,
    ) -> Option<&'static [&'static str]> {
        Some(match part {
            UniversalAimPart::Head => &["Head"],
            UniversalAimPart::HumanoidRootPart => &["HumanoidRootPart"],
            UniversalAimPart::UpperTorso => &["UpperTorso", "Torso"],
            UniversalAimPart::LowerTorso => &["LowerTorso", "Torso"],
            UniversalAimPart::LeftUpperArm => &["LeftUpperArm", "Left Arm"],
            UniversalAimPart::LeftLowerArm => &["LeftLowerArm", "Left Arm"],
            UniversalAimPart::LeftHand => &["LeftHand", "Left Arm"],
            UniversalAimPart::RightUpperArm => &["RightUpperArm", "Right Arm"],
            UniversalAimPart::RightLowerArm => &["RightLowerArm", "Right Arm"],
            UniversalAimPart::RightHand => &["RightHand", "Right Arm"],
            UniversalAimPart::LeftUpperLeg => &["LeftUpperLeg", "Left Leg"],
            UniversalAimPart::LeftLowerLeg => &["LeftLowerLeg", "Left Leg"],
            UniversalAimPart::LeftFoot => &["LeftFoot", "Left Leg"],
            UniversalAimPart::RightUpperLeg => &["RightUpperLeg", "Right Leg"],
            UniversalAimPart::RightLowerLeg => &["RightLowerLeg", "Right Leg"],
            UniversalAimPart::RightFoot => &["RightFoot", "Right Leg"],
            UniversalAimPart::Random | UniversalAimPart::ClosestPart => return None,
        })
    }

    pub(in crate::games::universal::engine) fn random_part_index(
        seed: u64,
        target: usize,
        count: usize,
    ) -> Option<usize> {
        if count == 0 {
            return None;
        }
        let mut mixed = seed ^ (target as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        mixed ^= mixed >> 30;
        mixed = mixed.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed ^= mixed >> 27;
        Some((mixed as usize) % count)
    }

    pub(in crate::games::universal::engine) fn allowed(
        player: &PlayerData,
        local_position: Vec3,
        team_check: bool,
        render_bots: bool,
        range: f32,
        health_check: bool,
        forcefield_check: bool,
    ) -> bool {
        player.address != 0
            && player.control.in_lobby != Some(true)
            && !player.control.ignored
            && (!health_check || player.health > 0.0)
            && (!team_check || !player.filtered_teammate())
            && (render_bots || !player.filtered_bot())
            && (!forcefield_check || !player.forcefield)
            && player
                .parts
                .get("HumanoidRootPart")
                .is_some_and(|position| position.distance(local_position) <= range)
    }

    pub(in crate::games::universal::engine) fn part_is_visible(
        player: &PlayerData,
        part: UniversalAimPart,
    ) -> bool {
        let Some(names) = part_names(part) else {
            return player.visible == Some(true);
        };
        names
            .iter()
            .find_map(|name| player.part_visibility.get(*name).copied())
            .unwrap_or(false)
    }
}
mod target_visibility {
    use super::*;

    mod geometry {
        use super::*;
        use crate::games::universal::engine::scene::assets::{
            NativeShape, read_asset_id, read_native_shape,
        };
        use crate::process::{ProcessIo, read_value};

        const __anchored: u32 = 2;
        const __can_query: u32 = 32;

        #[derive(Clone, Copy, Debug, PartialEq)]
        pub(in crate::games::universal::engine) struct VisibilityObb {
            pub(in crate::games::universal::engine) address: usize,
            pub(in crate::games::universal::engine) primitive: usize,
            pub(in crate::games::universal::engine) anchored: bool,
            pub(in crate::games::universal::engine) native_shape: Option<NativeShape>,
            pub(in crate::games::universal::engine) mesh_id: Option<u64>,
            pub(in crate::games::universal::engine) position: Vec3,
            pub(in crate::games::universal::engine) rotation: Mat3,
            pub(in crate::games::universal::engine) size: Vec3,
        }

        impl VisibilityObb {
            pub(in crate::games::universal::engine) fn address(self) -> usize {
                self.address
            }

            pub(in crate::games::universal::engine) fn primitive(self) -> usize {
                self.primitive
            }

            pub(in crate::games::universal::engine) fn anchored(self) -> bool {
                self.anchored
            }

            pub(in crate::games::universal::engine) fn box_depth_proxy(self) -> bool {
                self.native_shape == Some(NativeShape::Block)
            }

            pub(in crate::games::universal::engine) fn native_shape(self) -> Option<NativeShape> {
                self.native_shape
            }

            pub(in crate::games::universal::engine) fn mesh_id(self) -> Option<u64> {
                self.mesh_id
            }

            #[cfg(test)]
            pub(in crate::games::universal::engine) fn fixture(
                address: usize,
                primitive: usize,
                anchored: bool,
                box_depth_proxy: bool,
                mesh_id: Option<u64>,
                position: Vec3,
                rotation: Mat3,
                size: Vec3,
            ) -> Self {
                Self {
                    address,
                    primitive,
                    anchored,
                    native_shape: box_depth_proxy.then_some(NativeShape::Block),
                    mesh_id,
                    position,
                    rotation,
                    size,
                }
            }
        }

        pub(in crate::games::universal::engine) fn instance_primitive(
            process: &dyn ProcessIo,
            address: usize,
        ) -> Option<usize> {
            let address = address.checked_add(offsets::base_part::__primitive)?;
            read_value::<usize>(process, address)
                .ok()
                .filter(|address| *address != 0)
        }

        pub(in crate::games::universal::engine) fn read_obb(
            process: &dyn ProcessIo,
            address: usize,
            primitive: usize,
        ) -> Option<VisibilityObb> {
            read_geometry(process, address, Some(primitive), true)
                .ok()
                .flatten()
        }

        pub(in crate::games::universal::engine) fn read_depth_part(
            process: &dyn ProcessIo,
            address: usize,
        ) -> Result<Option<VisibilityObb>, ()> {
            read_geometry(process, address, None, false)
        }

        fn read_geometry(
            process: &dyn ProcessIo,
            address: usize,
            expected: Option<usize>,
            query_only: bool,
        ) -> Result<Option<VisibilityObb>, ()> {
            let instance = Instance::new(process, address);
            let class = instance.class().map_err(|_| ())?;
            if class.is_empty() {
                return Err(());
            }
            if !is_base_part_class(&class) {
                return Ok(None);
            }
            let field = address
                .checked_add(offsets::base_part::__transparency)
                .ok_or(())?;
            let transparency = read_value::<f32>(process, field).map_err(|_| ())?;
            if !transparency.is_finite() || !(0.0..=1.0).contains(&transparency) {
                return Err(());
            }
            if transparency >= 0.95 {
                return Ok(None);
            }
            let field = address
                .checked_add(offsets::base_part::__primitive)
                .ok_or(())?;
            let primitive = read_value::<usize>(process, field).map_err(|_| ())?;
            if primitive == 0 {
                return Ok(None);
            }
            if expected.is_some_and(|expected| expected != primitive) {
                return Err(());
            }
            let field = |offset| field_address(primitive, offset).ok_or(());
            let flags =
                read_value::<u32>(process, field(offsets::primitive::__flags)?).map_err(|_| ())?;
            if query_only && flags & __can_query == 0 {
                return Ok(None);
            }
            let position =
                read_value(process, field(offsets::primitive::__position)?).map_err(|_| ())?;
            let rotation =
                read_value(process, field(offsets::primitive::__rotation)?).map_err(|_| ())?;
            let size = read_value(process, field(offsets::primitive::__size)?).map_err(|_| ())?;
            if !geometry_is_valid(position, rotation, size) {
                return Err(());
            }
            let mesh_part = class == "MeshPart";
            let mesh_id = mesh_part
                .then(|| {
                    read_asset_id(process, address.checked_add(offsets::mesh_part::__mesh_id)?)
                })
                .flatten();
            let shape = read_native_shape(process, address, &class);
            let native_shape = if query_only {
                shape.ok().flatten()
            } else {
                shape?
            };
            if instance_primitive(process, address) != Some(primitive)
                || instance.class().map_err(|_| ())? != class
            {
                return Err(());
            }

            Ok(Some(VisibilityObb {
                address,
                primitive,
                anchored: flags & __anchored != 0,
                native_shape,
                mesh_id,
                position,
                rotation,
                size,
            }))
        }

        fn is_base_part_class(class: &str) -> bool {
            matches!(
                class,
                "Part"
                    | "MeshPart"
                    | "UnionOperation"
                    | "WedgePart"
                    | "CornerWedgePart"
                    | "TrussPart"
                    | "SpawnLocation"
                    | "Seat"
                    | "VehicleSeat"
            )
        }

        fn geometry_is_valid(position: Vec3, rotation: Mat3, size: Vec3) -> bool {
            [position.x, position.y, position.z, size.x, size.y, size.z]
                .into_iter()
                .all(f32::is_finite)
                && rotation.data.into_iter().all(f32::is_finite)
                && size.x > 0.0
                && size.y > 0.0
                && size.z > 0.0
        }

        pub(in crate::games::universal::engine) fn segment_intersects_obb(
            start: Vec3,
            end: Vec3,
            obb: VisibilityObb,
        ) -> bool {
            segment_hit_obb(start, end, obb).is_some()
        }

        pub(in crate::games::universal::engine) fn segment_hit_obb(
            start: Vec3,
            end: Vec3,
            obb: VisibilityObb,
        ) -> Option<(f32, Vec3)> {
            let local_start = to_local(start, obb);
            let local_end = to_local(end, obb);
            let direction = Vec3 {
                x: local_end.x - local_start.x,
                y: local_end.y - local_start.y,
                z: local_end.z - local_start.z,
            };
            let half = Vec3 {
                x: obb.size.x.abs() * 0.5,
                y: obb.size.y.abs() * 0.5,
                z: obb.size.z.abs() * 0.5,
            };
            let mut minimum = f32::NEG_INFINITY;
            let mut maximum = f32::INFINITY;
            let mut near_normal = Vec3::default();
            let mut far_normal = Vec3::default();
            for (axis, origin, delta, extent) in [
                (0_usize, local_start.x, direction.x, half.x),
                (1_usize, local_start.y, direction.y, half.y),
                (2_usize, local_start.z, direction.z, half.z),
            ] {
                if delta.abs() <= f32::EPSILON {
                    if origin < -extent || origin > extent {
                        return None;
                    }
                    continue;
                }
                let mut near = (-extent - origin) / delta;
                let mut far = (extent - origin) / delta;
                let mut near_axis = axis_vector(axis, -1.0);
                let mut far_axis = axis_vector(axis, 1.0);
                if near > far {
                    std::mem::swap(&mut near, &mut far);
                    std::mem::swap(&mut near_axis, &mut far_axis);
                }
                if near > minimum {
                    minimum = near;
                    near_normal = near_axis;
                }
                if far < maximum {
                    maximum = far;
                    far_normal = far_axis;
                }
                if minimum > maximum {
                    return None;
                }
            }
            if maximum < 0.0 || minimum > 1.0 {
                return None;
            }
            let (fraction, local_normal) = if minimum >= 0.0 {
                (minimum, near_normal)
            } else {
                (maximum, far_normal)
            };
            if !(0.0..=1.0).contains(&fraction) {
                return None;
            }
            Some((fraction, rotate_to_world(local_normal, obb.rotation)))
        }

        fn field_address(primitive: usize, offset: usize) -> Option<usize> {
            primitive.checked_add(offset)
        }

        fn to_local(point: Vec3, obb: VisibilityObb) -> Vec3 {
            let offset = Vec3 {
                x: point.x - obb.position.x,
                y: point.y - obb.position.y,
                z: point.z - obb.position.z,
            };
            Vec3 {
                x: offset.x * obb.rotation.data[0]
                    + offset.y * obb.rotation.data[3]
                    + offset.z * obb.rotation.data[6],
                y: offset.x * obb.rotation.data[1]
                    + offset.y * obb.rotation.data[4]
                    + offset.z * obb.rotation.data[7],
                z: offset.x * obb.rotation.data[2]
                    + offset.y * obb.rotation.data[5]
                    + offset.z * obb.rotation.data[8],
            }
        }

        fn rotate_to_world(value: Vec3, rotation: Mat3) -> Vec3 {
            Vec3 {
                x: value.x * rotation.data[0]
                    + value.y * rotation.data[1]
                    + value.z * rotation.data[2],
                y: value.x * rotation.data[3]
                    + value.y * rotation.data[4]
                    + value.z * rotation.data[5],
                z: value.x * rotation.data[6]
                    + value.y * rotation.data[7]
                    + value.z * rotation.data[8],
            }
        }

        fn axis_vector(axis: usize, sign: f32) -> Vec3 {
            match axis {
                0 => Vec3 {
                    x: sign,
                    ..Default::default()
                },
                1 => Vec3 {
                    y: sign,
                    ..Default::default()
                },
                _ => Vec3 {
                    z: sign,
                    ..Default::default()
                },
            }
        }

        #[cfg(test)]
        mod tests {
            use super::*;

            #[test]
            fn mesh_parts_require_exact_triangle_depth() {
                let frame = VisibilityObb::fixture(
                    1,
                    1,
                    true,
                    false,
                    Some(103433791647461),
                    Vec3::default(),
                    Mat3 {
                        data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                    },
                    Vec3 {
                        x: 0.9609,
                        y: 12.801,
                        z: 9.7418,
                    },
                );

                assert!(!frame.box_depth_proxy());
                assert_eq!(frame.mesh_id(), Some(103433791647461));
            }

            #[test]
            fn field_address_rejects_overflow() {
                assert_eq!(field_address(usize::MAX, 1), None);
            }

            #[test]
            fn accepts_only_real_base_part_classes_for_visibility_geometry() {
                for class in ["Part", "MeshPart", "UnionOperation", "WedgePart"] {
                    assert!(is_base_part_class(class));
                }
                for class in ["Terrain", "Sky", "SurfaceAppearance", "SpecialMesh"] {
                    assert!(!is_base_part_class(class));
                }
            }

            #[test]
            fn rejects_non_finite_or_empty_visibility_geometry() {
                let identity = Mat3 {
                    data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                };

                assert!(geometry_is_valid(
                    Vec3::default(),
                    identity,
                    Vec3 {
                        x: 1.0,
                        y: 1.0,
                        z: 1.0,
                    },
                ));
                assert!(!geometry_is_valid(
                    Vec3 {
                        x: f32::NAN,
                        ..Default::default()
                    },
                    identity,
                    Vec3 {
                        x: 1.0,
                        y: 1.0,
                        z: 1.0,
                    },
                ));
                assert!(!geometry_is_valid(
                    Vec3::default(),
                    identity,
                    Vec3 {
                        x: 1.0,
                        y: 0.0,
                        z: 1.0,
                    },
                ));
            }
        }
    }
    mod __scan {
        use super::*;
        use crate::process::{ProcessError, ProcessIo, read_value};

        impl VisibilityCache {
            pub(in crate::games::universal::engine) fn update_world_geometry(
                &mut self,
                process: &dyn ProcessIo,
                workspace: usize,
                local_root: usize,
                players: &[PlayerData],
                now: Instant,
            ) -> VisibilityStatus {
                if workspace == 0 {
                    self.scan = None;
                    self.refresh = None;
                    self.snapshot.clear();
                    self.published_at = None;
                    self.next_update_at = None;
                    self.next_full_scan_at = None;
                    self.capability = VisibilityCapability::Unsupported;
                    return self.status(now);
                }
                if self.scan.is_none()
                    && self.refresh.is_none()
                    && self.next_update_at.is_none_or(|next| now >= next)
                {
                    if self.published_at.is_none()
                        || self.next_full_scan_at.is_none_or(|next| now >= next)
                    {
                        // topology walks catch scripted anchored moves and replacements.
                        self.start_scan(process, workspace, local_root, players, now, false);
                    } else {
                        // known moving parts stay current between full topology walks.
                        self.refresh = Some(VisibilityRefresh {
                            cursor: 0,
                            parts: Vec::with_capacity(self.snapshot.len()),
                        });
                    }
                }
                if self.scan.is_some() {
                    self.scan_step(process, now);
                } else {
                    self.refresh_step(process, now);
                }
                self.status(Instant::now().max(now))
            }

            pub(in crate::games::universal::engine) fn scan_pending(&self) -> bool {
                self.scan.is_some()
            }

            pub(in crate::games::universal::engine) fn world_update_pending(&self) -> bool {
                self.scan.is_some() || self.refresh.is_some()
            }

            pub(super) fn start_scan(
                &mut self,
                process: &dyn ProcessIo,
                workspace: usize,
                local_root: usize,
                players: &[PlayerData],
                now: Instant,
                query_only: bool,
            ) {
                let ignored = players
                    .iter()
                    .flat_map(|player| player.part_addresses.values().copied())
                    .collect();
                let mut ignored_roots = players
                    .iter()
                    .map(|player| player.character_address)
                    .filter(|address| *address != 0)
                    .collect::<HashSet<_>>();
                if local_root != 0
                    && let Ok(Some(character)) = Instance::new(process, local_root).parent()
                {
                    ignored_roots.insert(character.address);
                }
                // camera rigs are local presentation, not world occluders.
                if let Some(camera) = workspace
                    .checked_add(offsets::workspace::__current_camera)
                    .and_then(|address| read_value::<usize>(process, address).ok())
                    .filter(|address| *address != 0)
                    && Instance::new(process, camera).class().ok().as_deref() == Some("Camera")
                {
                    ignored_roots.insert(camera);
                }
                self.scan = Some(VisibilityScan {
                    started_at: now,
                    query_only,
                    queue: VecDeque::from([(workspace, None, 0)]),
                    seen: HashSet::new(),
                    ignored,
                    ignored_roots,
                    parts: Vec::with_capacity(self.snapshot.len()),
                });
                if self.published_at.is_none() {
                    self.capability = VisibilityCapability::Scanning;
                }
            }

            pub(super) fn scan_step(&mut self, process: &dyn ProcessIo, now: Instant) {
                let Some(scan) = self.scan.as_mut() else {
                    return;
                };
                let started = Instant::now();
                while !scan.queue.is_empty() && started.elapsed() < __scan_budget {
                    let Some((address, parent, retries)) = scan.queue.pop_front() else {
                        break;
                    };
                    if !scan.seen.insert(address) || scan.ignored_roots.contains(&address) {
                        continue;
                    }
                    let instance = Instance::new(process, address);
                    match parent_matches(instance, parent) {
                        Ok(true) => {}
                        Ok(false) => continue,
                        Err(_) if scan.query_only => continue,
                        Err(_) => {
                            if retry_node(scan, address, parent, retries) {
                                continue;
                            }
                            self.scan = None;
                            self.next_update_at = Some(now + __scan_retry);
                            return;
                        }
                    }
                    let children = if scan.query_only {
                        instance.children().unwrap_or_default()
                    } else {
                        let available =
                            __max_scan_nodes.saturating_sub(scan.seen.len() + scan.queue.len());
                        match instance.children_complete(available) {
                            Ok(children) => children,
                            Err(_) => {
                                if retry_node(scan, address, parent, retries) {
                                    continue;
                                }
                                self.scan = None;
                                self.next_update_at = Some(now + __scan_retry);
                                return;
                            }
                        }
                    };
                    if scan.ignored.contains(&address) {
                        scan.queue.extend(
                            children
                                .into_iter()
                                .map(|child| (child.address, Some(address), 0)),
                        );
                        continue;
                    }
                    let part = if scan.query_only {
                        instance_primitive(process, address)
                            .and_then(|primitive| read_obb(process, address, primitive))
                    } else {
                        match read_depth_part(process, address) {
                            Ok(part) => part,
                            Err(_) => {
                                if retry_node(scan, address, parent, retries) {
                                    continue;
                                }
                                self.scan = None;
                                self.next_update_at = Some(now + __scan_retry);
                                return;
                            }
                        }
                    };
                    if let Some(part) = part {
                        match parent_matches(instance, parent) {
                            Ok(true) => {}
                            Ok(false) => continue,
                            Err(_) if scan.query_only => continue,
                            Err(_) => {
                                if retry_node(scan, address, parent, retries) {
                                    continue;
                                }
                                self.scan = None;
                                self.next_update_at = Some(now + __scan_retry);
                                return;
                            }
                        }
                        scan.parts.push(part);
                        if scan.parts.len() > __max_parts {
                            self.scan = None;
                            self.snapshot.clear();
                            self.published_at = None;
                            self.next_update_at = Some(now + __scan_retry);
                            self.capability = VisibilityCapability::Overflow;
                            return;
                        }
                    }
                    scan.queue.extend(
                        children
                            .into_iter()
                            .map(|child| (child.address, Some(address), 0)),
                    );
                }
                if !scan.queue.is_empty() {
                    return;
                }
                let Some(scan) = self.scan.take() else {
                    return;
                };
                if self.published_at.is_none() || self.snapshot != scan.parts {
                    self.snapshot = scan.parts;
                    self.generation = self.generation.wrapping_add(1).max(1);
                }
                self.published_at = Some(scan.started_at);
                self.next_update_at = Some(now + __refresh_interval);
                if !scan.query_only {
                    self.next_full_scan_at = Some(now + __world_scan_interval);
                }
                self.capability = VisibilityCapability::Ready;
            }
        }

        fn parent_matches(
            instance: Instance<'_>,
            parent: Option<usize>,
        ) -> Result<bool, ProcessError> {
            if parent.is_none() {
                return Ok(true);
            }
            instance
                .parent()
                .map(|actual| actual.map(|parent| parent.address) == parent)
        }

        fn retry_node(
            scan: &mut VisibilityScan,
            address: usize,
            parent: Option<usize>,
            retries: u8,
        ) -> bool {
            if retries >= __scan_node_retries {
                return false;
            }
            scan.seen.remove(&address);
            scan.queue.push_back((address, parent, retries + 1));
            true
        }

        #[cfg(test)]
        mod tests {
            use super::*;
            use crate::process::ProcessError;
            use bytemuck::{Pod, bytes_of};
            use std::sync::Mutex;

            const __root: usize = 0x10000;
            const __wall: usize = 0x20000;

            #[derive(Default)]
            struct Memory {
                bytes: Mutex<HashMap<usize, u8>>,
                unreadable: Mutex<Option<usize>>,
                failures: Mutex<HashMap<usize, usize>>,
            }

            impl Memory {
                fn set<T: Pod>(&self, address: usize, value: T) {
                    self.set_bytes(address, bytes_of(&value));
                }

                fn set_bytes(&self, address: usize, value: &[u8]) {
                    let mut memory = self.bytes.lock().unwrap();
                    memory.extend(
                        value
                            .iter()
                            .enumerate()
                            .map(|(index, byte)| (address + index, *byte)),
                    );
                }

                fn children(&self, address: usize, children: &[usize]) {
                    let header = address + 0x2000;
                    let entries = address + 0x2100;
                    self.set(address + offsets::instance::__children_start, header);
                    self.set(header, entries);
                    self.set(
                        header + offsets::instance::__children_end,
                        entries + children.len() * 0x10,
                    );
                    for (index, child) in children.iter().enumerate() {
                        self.set(entries + index * 0x10, *child);
                    }
                }

                fn node(&self, address: usize, parent: usize, class: &str, children: &[usize]) {
                    assert!(class.len() < 16);
                    let descriptor = address + 0x1000;
                    let name = address + 0x1100;
                    self.set(address + offsets::instance::__parent, parent);
                    self.set(address + offsets::instance::__class_descriptor, descriptor);
                    self.set(descriptor + offsets::instance::__class_name, name);
                    self.set_bytes(name, class.as_bytes());
                    self.set(name + offsets::misc::__string_length, class.len() as u64);
                    self.children(address, children);
                }

                fn wall(&self, address: usize, parent: usize, x: f32) {
                    self.node(address, parent, "Part", &[]);
                    let primitive = address + 0x3000;
                    self.set(address + offsets::base_part::__primitive, primitive);
                    self.set(address + offsets::base_part::__transparency, 0.0_f32);
                    self.set(address + offsets::base_part::__shape, 1_u8);
                    self.set(primitive + offsets::primitive::__flags, 34_u32);
                    self.set(
                        primitive + offsets::primitive::__position,
                        Vec3 { x, y: 0.0, z: 0.0 },
                    );
                    self.set(
                        primitive + offsets::primitive::__rotation,
                        Mat3 {
                            data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                        },
                    );
                    self.set(
                        primitive + offsets::primitive::__size,
                        Vec3 {
                            x: 8.0,
                            y: 6.0,
                            z: 1.0,
                        },
                    );
                }

                fn fail_once(&self, address: usize) {
                    self.failures.lock().unwrap().insert(address, 1);
                }
            }

            impl ProcessIo for Memory {
                fn read_bytes(
                    &self,
                    address: usize,
                    buffer: &mut [u8],
                ) -> Result<(), ProcessError> {
                    if let Some(remaining) = self.failures.lock().unwrap().get_mut(&address)
                        && *remaining > 0
                    {
                        *remaining -= 1;
                        return Err(ProcessError::PartialTransfer {
                            address,
                            actual: 0,
                            expected: buffer.len(),
                        });
                    }
                    if self.unreadable.lock().unwrap().is_some_and(|blocked| {
                        (address..address.saturating_add(buffer.len())).contains(&blocked)
                    }) {
                        return Err(ProcessError::PartialTransfer {
                            address,
                            actual: 0,
                            expected: buffer.len(),
                        });
                    }
                    let memory = self.bytes.lock().unwrap();
                    for (offset, byte) in buffer.iter_mut().enumerate() {
                        *byte = memory.get(&(address + offset)).copied().unwrap_or(0);
                    }
                    Ok(())
                }
            }

            fn memory() -> Memory {
                let memory = Memory::default();
                memory.node(__root, 0, "Workspace", &[__wall]);
                memory.wall(__wall, __root, 0.0);
                memory
            }

            #[test]
            fn world_parts_keep_native_shapes_instead_of_box_proxies() {
                use crate::games::universal::engine::scene::assets::NativeShape;
                let memory = memory();
                for (class, shape, expected) in [
                    ("Part", 0, NativeShape::Ball),
                    ("Part", 1, NativeShape::Block),
                    ("Part", 2, NativeShape::Cylinder),
                    ("Part", 3, NativeShape::Wedge),
                    ("Part", 4, NativeShape::CornerWedge),
                    ("WedgePart", 1, NativeShape::Wedge),
                    ("CornerWedgePart", 1, NativeShape::CornerWedge),
                ] {
                    memory.node(__wall, __root, class, &[]);
                    memory.set(__wall + offsets::base_part::__shape, shape as u8);
                    let part = read_obb(&memory, __wall, __wall + 0x3000).unwrap();
                    assert_eq!(part.native_shape(), Some(expected), "{class} shape {shape}");
                    assert_eq!(part.box_depth_proxy(), expected == NativeShape::Block);
                }
            }

            #[test]
            fn unsupported_shapes_and_mesh_modifiers_never_become_solid_blocks() {
                let memory = memory();
                for class in ["UnionOperation", "TrussPart", "MeshPart"] {
                    memory.node(__wall, __root, class, &[]);
                    let part = read_obb(&memory, __wall, __wall + 0x3000).unwrap();
                    assert!(!part.box_depth_proxy(), "{class}");
                    assert!(part.native_shape().is_none(), "{class}");
                }
                memory.node(__wall, __root, "Part", &[]);
                memory.set(__wall + offsets::base_part::__shape, 7_u8);
                assert!(
                    !read_obb(&memory, __wall, __wall + 0x3000)
                        .unwrap()
                        .box_depth_proxy()
                );
                memory.set(__wall + offsets::base_part::__shape, 1_u8);
                let modifier = 0x50000;
                for class in ["SpecialMesh", "BlockMesh", "CylinderMesh"] {
                    memory.node(modifier, __wall, class, &[]);
                    memory.children(__wall, &[modifier]);
                    let part = read_obb(&memory, __wall, __wall + 0x3000).unwrap();
                    assert!(!part.box_depth_proxy(), "{class}");
                    assert!(part.native_shape().is_none(), "{class}");
                }
            }

            fn scan(
                cache: &mut VisibilityCache,
                memory: &Memory,
                local_root: usize,
                players: &[PlayerData],
            ) {
                let now = Instant::now();
                cache.next_update_at = Some(now);
                cache.next_full_scan_at = Some(now);
                for _ in 0..2000 {
                    let status = cache.update_world_geometry(
                        memory,
                        __root,
                        local_root,
                        players,
                        Instant::now(),
                    );
                    if cache.scan.is_none() && status.capability == VisibilityCapability::Ready {
                        return;
                    }
                }
                panic!("the bounded fixture scan did not finish");
            }

            #[test]
            fn fresh_player_rays_do_not_expire_with_the_world_geometry() {
                let memory = memory();
                let now = Instant::now();
                let mut cache = VisibilityCache::default();
                let player = PlayerData {
                    key: PlayerKey {
                        player_address: 0x50000,
                        generation: 1,
                    },
                    parts: HashMap::from([(
                        "Head".into(),
                        Vec3 {
                            x: 10.0,
                            y: 2.0,
                            z: -10.0,
                        },
                    )]),
                    ..Default::default()
                };
                cache.published_at = Some(now - Duration::from_millis(80));
                cache.next_update_at = Some(now + Duration::from_millis(100));
                cache.generation = 7;
                cache.capability = VisibilityCapability::Ready;
                let (players, status) = cache.update(
                    &memory,
                    __root,
                    0,
                    std::slice::from_ref(&player),
                    Some(Vec3::default()),
                    Some(player.key),
                    Duration::from_millis(8),
                    now,
                );
                assert_eq!(players[0].part_visibility.get("Head"), Some(&true));
                assert_eq!(status.age_ms, Some(80));
                assert_eq!(status.sampled_at, Some(now));
                assert_ne!(status.sample_generation, 0);
                let (stale, stale_status) = cache.update(
                    &memory,
                    __root,
                    0,
                    std::slice::from_ref(&player),
                    Some(Vec3::default()),
                    None,
                    Duration::from_secs(1),
                    now + Duration::from_millis(60),
                );
                assert_eq!(stale[0].visible, None);
                assert!(stale[0].part_visibility.is_empty());
                assert_eq!(stale_status.sampled_at, Some(now));
                assert_eq!(stale_status.sample_generation, status.sample_generation);
                let (_, refreshed) = cache.update(
                    &memory,
                    __root,
                    0,
                    std::slice::from_ref(&player),
                    Some(Vec3::default()),
                    Some(player.key),
                    Duration::from_secs(1),
                    now + Duration::from_millis(61),
                );
                assert_eq!(refreshed.sampled_at, Some(now + Duration::from_millis(61)));
                assert!(refreshed.sample_generation > status.sample_generation);
                assert_eq!(refreshed.generation, status.generation);
            }

            #[test]
            fn full_visibility_scan_discovers_moved_and_replaced_walls() {
                let memory = memory();
                let mut cache = VisibilityCache::default();
                let sample = |cache: &mut VisibilityCache| {
                    scan(cache, &memory, 0, &[]);
                };
                sample(&mut cache);
                memory.set(
                    __wall + 0x3000 + offsets::primitive::__position,
                    Vec3 {
                        x: 15.0,
                        y: 0.0,
                        z: 0.0,
                    },
                );
                sample(&mut cache);
                assert_eq!(cache.snapshot[0].position.x, 15.0);
                let replacement = 0x70000;
                memory.wall(replacement, __root, -3.0);
                memory.children(__root, &[replacement]);
                memory.set(__wall + offsets::instance::__parent, 0_usize);
                sample(&mut cache);
                assert_eq!(cache.snapshot.len(), 1);
                assert_eq!(cache.snapshot[0].address(), replacement);
                assert_eq!(cache.snapshot[0].position.x, -3.0);
            }

            #[test]
            fn anchored_world_parts_are_reread_after_the_first_scan() {
                let memory = memory();
                let mut cache = VisibilityCache::default();
                scan(&mut cache, &memory, 0, &[]);
                let generation = cache.generation;
                assert!(cache.snapshot[0].anchored());
                memory.set(
                    __wall + 0x3000 + offsets::primitive::__position,
                    Vec3 {
                        x: 15.0,
                        y: 0.0,
                        z: 0.0,
                    },
                );
                scan(&mut cache, &memory, 0, &[]);
                assert_eq!(cache.snapshot[0].position.x, 15.0);
                assert_eq!(cache.generation, generation + 1);
            }

            #[test]
            fn camera_viewmodel_parts_never_become_world_occluders() {
                let memory = memory();
                let mut cache = VisibilityCache::default();
                for camera in [0x50000, 0x90000] {
                    let model = camera + 0x10000;
                    let helper = camera + 0x20000;
                    memory.children(__root, &[__wall, camera]);
                    memory.set(__root + offsets::workspace::__current_camera, camera);
                    memory.node(camera, __root, "Camera", &[model]);
                    memory.node(model, camera, "Model", &[helper]);
                    memory.wall(helper, model, 0.0);
                    memory.set(helper + offsets::base_part::__transparency, 0.55_f32);
                    memory.set(helper + 0x3000 + offsets::primitive::__flags, 0_u32);
                    for x in [0.0, 0.0, 3.0, 3.0] {
                        memory.set(
                            helper + 0x3000 + offsets::primitive::__position,
                            Vec3 { x, y: 0.0, z: 0.0 },
                        );
                        scan(&mut cache, &memory, 0, &[]);
                        let addresses = cache
                            .snapshot
                            .iter()
                            .map(|part| part.address())
                            .collect::<Vec<_>>();
                        assert_eq!(
                            addresses,
                            [__wall],
                            "camera descendants must not hide outlines while the camera is still or moving"
                        );
                    }
                }
            }

            #[test]
            fn a_new_pass_discovers_new_walls_and_retires_removed_ones() {
                let memory = memory();
                let mut cache = VisibilityCache::default();
                scan(&mut cache, &memory, 0, &[]);
                let replacement = 0x30000;
                memory.wall(replacement, __root, 5.0);
                memory.children(__root, &[replacement]);
                scan(&mut cache, &memory, 0, &[]);
                assert_eq!(cache.snapshot.len(), 1);
                assert_eq!(cache.snapshot[0].address(), replacement);
                assert_eq!(cache.snapshot[0].position.x, 5.0);
            }

            #[test]
            fn retained_child_entries_do_not_keep_detached_walls() {
                let memory = memory();
                let mut cache = VisibilityCache::default();
                scan(&mut cache, &memory, 0, &[]);
                memory.set(__wall + offsets::instance::__parent, 0_usize);
                scan(&mut cache, &memory, 0, &[]);
                assert!(cache.snapshot.is_empty());
            }

            #[test]
            fn changed_primitive_identity_is_not_read_from_the_old_pointer() {
                let memory = memory();
                let old_primitive = __wall + 0x3000;
                memory.set(
                    __wall + offsets::base_part::__primitive,
                    old_primitive + 0x1000,
                );
                assert!(read_obb(&memory, __wall, old_primitive).is_none());
                let mut cache = VisibilityCache::default();
                attempt(&mut cache, &memory);
                assert!(cache.snapshot.is_empty());
                assert!(cache.geometry_published_at().is_none());
            }

            #[test]
            fn changed_transparency_and_missing_primitives_retire_cached_walls() {
                for change in 0..2 {
                    let memory = memory();
                    let mut cache = VisibilityCache::default();
                    scan(&mut cache, &memory, 0, &[]);
                    match change {
                        0 => memory.set(__wall + offsets::base_part::__transparency, 1.0_f32),
                        _ => memory.set(__wall + offsets::base_part::__primitive, 0_usize),
                    }
                    scan(&mut cache, &memory, 0, &[]);
                    assert!(cache.snapshot.is_empty());
                }
            }

            #[test]
            fn visible_non_query_parts_occlude_without_changing_targeting_query_policy() {
                let memory = memory();
                memory.set(__wall + 0x3000 + offsets::primitive::__flags, 0_u32);
                assert!(read_obb(&memory, __wall, __wall + 0x3000).is_none());
                assert!(read_depth_part(&memory, __wall).unwrap().is_some());
                let mut cache = VisibilityCache::default();
                scan(&mut cache, &memory, 0, &[]);
                assert_eq!(cache.snapshot.len(), 1);
                assert!(!cache.snapshot[0].anchored());
            }

            #[test]
            fn unreadable_hierarchy_does_not_publish_a_fresh_partial_world() {
                let memory = memory();
                let mut cache = VisibilityCache::default();
                scan(&mut cache, &memory, 0, &[]);
                let generation = cache.generation;
                let published_at = cache.geometry_published_at();
                *memory.unreadable.lock().unwrap() =
                    Some(__root + offsets::instance::__children_start);
                cache.update_world_geometry(&memory, __root, 0, &[], Instant::now());
                assert!(!cache.scan_pending());
                assert_eq!(cache.generation, generation);
                assert_eq!(cache.geometry_published_at(), published_at);
                assert_eq!(cache.snapshot.len(), 1);
                *memory.unreadable.lock().unwrap() = None;
                scan(&mut cache, &memory, 0, &[]);
                assert_eq!(cache.snapshot.len(), 1);
            }

            #[test]
            fn transient_node_reads_do_not_restart_the_entire_pass() {
                for address in [
                    __root + offsets::instance::__children_start,
                    __wall + offsets::base_part::__transparency,
                ] {
                    let memory = memory();
                    memory.fail_once(address);
                    let mut cache = VisibilityCache::default();
                    attempt(&mut cache, &memory);
                    assert_eq!(cache.capability, VisibilityCapability::Ready);
                    assert_eq!(cache.snapshot.len(), 1);
                }
            }

            #[test]
            fn unreadable_native_shape_does_not_invent_block_geometry() {
                let memory = memory();
                *memory.unreadable.lock().unwrap() = Some(__wall + offsets::base_part::__shape);
                assert!(read_depth_part(&memory, __wall).is_err());
            }

            fn attempt(cache: &mut VisibilityCache, memory: &Memory) {
                cache.start_scan(memory, __root, 0, &[], Instant::now(), false);
                for _ in 0..2000 {
                    cache.scan_step(memory, Instant::now());
                    if !cache.scan_pending() {
                        return;
                    }
                }
                panic!("the bounded fixture scan did not finish");
            }

            #[test]
            fn unreadable_part_fields_do_not_replace_the_last_complete_depth_snapshot() {
                for address in [
                    __wall + offsets::instance::__parent,
                    __wall + offsets::instance::__class_descriptor,
                    __wall + offsets::base_part::__primitive,
                    __wall + offsets::base_part::__transparency,
                    __wall + offsets::base_part::__shape,
                    __wall + 0x3000 + offsets::primitive::__flags,
                    __wall + 0x3000 + offsets::primitive::__position,
                    __wall + 0x3000 + offsets::primitive::__rotation,
                    __wall + 0x3000 + offsets::primitive::__size,
                ] {
                    let memory = memory();
                    let mut cache = VisibilityCache::default();
                    scan(&mut cache, &memory, 0, &[]);
                    let snapshot = cache.snapshot.clone();
                    let generation = cache.generation;
                    let published_at = cache.geometry_published_at();
                    *memory.unreadable.lock().unwrap() = Some(address);
                    attempt(&mut cache, &memory);
                    assert_eq!(cache.snapshot, snapshot, "failed read at {address:x}");
                    assert_eq!(cache.generation, generation, "failed read at {address:x}");
                    assert_eq!(
                        cache.geometry_published_at(),
                        published_at,
                        "failed read at {address:x}"
                    );
                }
            }

            #[test]
            fn invalid_part_values_do_not_publish_a_fresh_partial_world() {
                for (address, value) in [
                    (__wall + offsets::base_part::__transparency, f32::NAN),
                    (__wall + offsets::base_part::__transparency, -1.0),
                    (__wall + 0x3000 + offsets::primitive::__size, 0.0),
                    (__wall + 0x3000 + offsets::primitive::__rotation, f32::NAN),
                ] {
                    let memory = memory();
                    let mut cache = VisibilityCache::default();
                    scan(&mut cache, &memory, 0, &[]);
                    let published_at = cache.geometry_published_at();
                    memory.set(address, value);
                    attempt(&mut cache, &memory);
                    assert_eq!(cache.snapshot.len(), 1);
                    assert_eq!(cache.geometry_published_at(), published_at);
                }
            }

            #[test]
            fn non_parts_are_not_read_as_primitive_geometry() {
                let memory = memory();
                *memory.unreadable.lock().unwrap() = Some(__root + offsets::base_part::__primitive);
                assert!(read_depth_part(&memory, __root).unwrap().is_none());
            }

            #[test]
            fn repeated_due_scans_keep_the_generation_for_unchanged_geometry() {
                let memory = memory();
                let mut cache = VisibilityCache::default();
                scan(&mut cache, &memory, 0, &[]);
                let generation = cache.generation;
                for _ in 0..4 {
                    scan(&mut cache, &memory, 0, &[]);
                    assert_eq!(cache.generation, generation);
                }
            }

            #[test]
            fn world_geometry_waits_for_its_refresh_deadline() {
                let memory = memory();
                let mut cache = VisibilityCache::default();
                scan(&mut cache, &memory, 0, &[]);
                let published_at = cache.geometry_published_at().unwrap();
                let generation = cache.generation;
                let due = published_at + Duration::from_secs(1);
                cache.next_update_at = Some(due);
                cache.next_full_scan_at = Some(due + Duration::from_secs(1));

                cache.update_world_geometry(
                    &memory,
                    __root,
                    0,
                    &[],
                    due - Duration::from_millis(1),
                );

                assert!(!cache.scan_pending());
                assert_eq!(cache.geometry_published_at(), Some(published_at));
                assert_eq!(cache.generation, generation);

                cache.update_world_geometry(&memory, __root, 0, &[], due);

                assert_eq!(cache.geometry_published_at(), Some(due));
                assert_eq!(cache.generation, generation);
            }

            #[test]
            fn moving_parts_refresh_between_full_topology_scans() {
                let memory = memory();
                memory.set(__wall + 0x3000 + offsets::primitive::__flags, 32_u32);
                let mut cache = VisibilityCache::default();
                scan(&mut cache, &memory, 0, &[]);
                let due = Instant::now();
                cache.next_update_at = Some(due);
                cache.next_full_scan_at = Some(due + Duration::from_secs(1));
                memory.set(
                    __wall + 0x3000 + offsets::primitive::__position,
                    Vec3 {
                        x: 12.0,
                        y: 0.0,
                        z: 0.0,
                    },
                );

                cache.update_world_geometry(&memory, __root, 0, &[], due);

                assert_eq!(cache.snapshot[0].position.x, 12.0);
                assert_eq!(cache.geometry_published_at(), Some(due));
                assert_eq!(cache.generation, 2);
            }

            #[test]
            fn transient_moving_part_reads_keep_the_last_complete_geometry() {
                let memory = memory();
                memory.set(__wall + 0x3000 + offsets::primitive::__flags, 32_u32);
                let mut cache = VisibilityCache::default();
                scan(&mut cache, &memory, 0, &[]);
                let due = Instant::now();
                cache.next_update_at = Some(due);
                cache.next_full_scan_at = Some(due + Duration::from_secs(1));
                *memory.unreadable.lock().unwrap() =
                    Some(__wall + 0x3000 + offsets::primitive::__position);

                cache.update_world_geometry(&memory, __root, 0, &[], due);

                assert_eq!(cache.snapshot.len(), 1);
                assert_eq!(cache.snapshot[0].position.x, 0.0);
                assert_eq!(cache.geometry_published_at(), Some(due));
                assert_eq!(cache.generation, 1);
            }

            #[test]
            fn new_parts_wait_for_the_full_topology_deadline() {
                let memory = memory();
                let mut cache = VisibilityCache::default();
                scan(&mut cache, &memory, 0, &[]);
                let refresh_due = Instant::now();
                let topology_due = refresh_due + Duration::from_secs(1);
                cache.next_update_at = Some(refresh_due);
                cache.next_full_scan_at = Some(topology_due);
                let replacement = 0x50000;
                memory.wall(replacement, __root, 10.0);
                memory.children(__root, &[__wall, replacement]);

                cache.update_world_geometry(&memory, __root, 0, &[], refresh_due);

                assert_eq!(cache.snapshot.len(), 1);

                cache.update_world_geometry(&memory, __root, 0, &[], topology_due);

                assert_eq!(cache.snapshot.len(), 2);
                assert_eq!(cache.geometry_published_at(), Some(topology_due));
            }

            #[test]
            fn repeated_scans_ignore_remote_and_local_character_subtrees() {
                let memory = memory();
                let remote_character = 0x30000;
                let remote_part = 0x40000;
                let local_character = 0x50000;
                let local_part = 0x60000;
                memory.node(remote_character, __root, "Model", &[remote_part]);
                memory.wall(remote_part, remote_character, 0.0);
                memory.node(local_character, __root, "Model", &[local_part]);
                memory.wall(local_part, local_character, 0.0);
                memory.children(__root, &[__wall, remote_character, local_character]);
                let mut player = PlayerData::default();
                player.character_address = remote_character;
                let mut cache = VisibilityCache::default();
                for _ in 0..3 {
                    scan(
                        &mut cache,
                        &memory,
                        local_part,
                        std::slice::from_ref(&player),
                    );
                    assert_eq!(cache.snapshot.len(), 1);
                    assert_eq!(cache.snapshot[0].address(), __wall);
                }
            }

            #[test]
            fn starting_a_pass_keeps_the_last_completed_geometry_and_its_timestamp() {
                let memory = memory();
                let mut cache = VisibilityCache::default();
                scan(&mut cache, &memory, 0, &[]);
                let published_at = cache.geometry_published_at();
                let generation = cache.generation;
                cache.start_scan(&memory, __root, 0, &[], Instant::now(), false);
                assert!(cache.scan_pending());
                assert_eq!(cache.snapshot[0].address(), __wall);
                assert_eq!(cache.geometry_published_at(), published_at);
                assert_eq!(cache.generation, generation);
            }

            #[test]
            fn a_completed_pass_keeps_the_start_of_its_read_span() {
                let memory = memory();
                let mut cache = VisibilityCache::default();
                let began_at = Instant::now() - Duration::from_millis(20);
                cache.start_scan(&memory, __root, 0, &[], began_at, false);
                for _ in 0..2000 {
                    cache.scan_step(&memory, Instant::now());
                    if !cache.scan_pending() {
                        break;
                    }
                }
                assert!(!cache.scan_pending());
                assert_eq!(cache.geometry_published_at(), Some(began_at));
            }

            #[test]
            fn a_missing_workspace_clears_the_previous_depth_snapshot() {
                let memory = memory();
                let mut cache = VisibilityCache::default();
                scan(&mut cache, &memory, 0, &[]);
                let status = cache.update_world_geometry(&memory, 0, 0, &[], Instant::now());
                assert_eq!(status.capability, VisibilityCapability::Unsupported);
                assert!(cache.snapshot.is_empty());
                assert!(cache.geometry_published_at().is_none());
            }
        }
    }

    pub(in crate::games::universal::engine) use geometry::{
        VisibilityObb, segment_hit_obb, segment_intersects_obb,
    };
    use geometry::{instance_primitive, read_depth_part, read_obb};

    const __scan_budget: Duration = Duration::from_micros(500);
    const __refresh_budget: Duration = Duration::from_micros(500);
    const __locked_refresh_interval: Duration = Duration::from_millis(4);
    const __scan_retry: Duration = Duration::from_millis(250);
    const __refresh_interval: Duration = Duration::from_millis(100);
    const __world_scan_interval: Duration = Duration::from_millis(500);
    const __snapshot_stale: Duration = Duration::from_millis(750);
    const __max_parts: usize = 25_000;
    const __max_scan_nodes: usize = 100_000;
    const __scan_node_retries: u8 = 3;

    #[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
    #[serde(rename_all = "snake_case")]
    pub enum VisibilityCapability {
        Scanning,
        Ready,
        Stale,
        Overflow,
        #[default]
        Unsupported,
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub(crate) struct VisibilityStatus {
        pub(in crate::games::universal::engine) capability: VisibilityCapability,
        pub(in crate::games::universal::engine) generation: u64,
        pub(in crate::games::universal::engine) age_ms: Option<u64>,
        pub(in crate::games::universal::engine) sampled_at: Option<Instant>,
        pub(in crate::games::universal::engine) sample_generation: u64,
    }

    struct VisibilityScan {
        started_at: Instant,
        query_only: bool,
        queue: VecDeque<(usize, Option<usize>, u8)>,
        seen: HashSet<usize>,
        ignored: HashSet<usize>,
        ignored_roots: HashSet<usize>,
        parts: Vec<VisibilityObb>,
    }

    struct VisibilityRefresh {
        cursor: usize,
        parts: Vec<VisibilityObb>,
    }

    #[derive(Clone, Debug)]
    struct PlayerVisibility {
        visible: Option<bool>,
        parts: HashMap<String, bool>,
        sampled_at: Instant,
        geometry_generation: u64,
    }

    #[derive(Default)]
    pub(crate) struct VisibilityCache {
        scan: Option<VisibilityScan>,
        refresh: Option<VisibilityRefresh>,
        snapshot: Vec<VisibilityObb>,
        published_at: Option<Instant>,
        next_update_at: Option<Instant>,
        next_full_scan_at: Option<Instant>,
        generation: u64,
        capability: VisibilityCapability,
        player_visibility: HashMap<PlayerKey, PlayerVisibility>,
        player_cursor: usize,
        last_background_check: Option<Instant>,
        last_locked_check: Option<(PlayerKey, Instant)>,
        sample_generation: u64,
    }

    impl VisibilityCache {
        pub(in crate::games::universal::engine) fn exact_geometry(
            &self,
        ) -> (&[VisibilityObb], u64) {
            (&self.snapshot, self.generation)
        }

        pub(in crate::games::universal::engine) fn geometry_published_at(&self) -> Option<Instant> {
            self.published_at
        }

        pub(in crate::games::universal::engine) fn idle(
            &mut self,
            players: &[PlayerData],
            now: Instant,
        ) -> (Vec<PlayerData>, VisibilityStatus) {
            (unknown(players), self.status(now))
        }

        pub(in crate::games::universal::engine) fn update_geometry(
            &mut self,
            process: &dyn crate::process::ProcessIo,
            workspace: usize,
            local_root_address: usize,
            players: &[PlayerData],
            now: Instant,
        ) -> VisibilityStatus {
            if workspace == 0 {
                self.scan = None;
                self.refresh = None;
                self.snapshot.clear();
                self.published_at = None;
                self.next_update_at = None;
                self.next_full_scan_at = None;
                self.capability = VisibilityCapability::Unsupported;
                return self.status(now);
            }
            if self.published_at.is_none()
                && self.scan.is_none()
                && self.next_update_at.is_none_or(|next| now >= next)
            {
                self.start_scan(process, workspace, local_root_address, players, now, true);
            }
            if self.published_at.is_some()
                && self.refresh.is_none()
                && self.next_update_at.is_none_or(|next| now >= next)
            {
                self.refresh = Some(VisibilityRefresh {
                    cursor: 0,
                    parts: Vec::with_capacity(self.snapshot.len()),
                });
            }
            if self.scan.is_some() {
                self.scan_step(process, now);
            } else {
                self.refresh_step(process, now);
            }
            self.status(now)
        }

        #[allow(clippy::too_many_arguments)]
        pub(in crate::games::universal::engine) fn update(
            &mut self,
            process: &dyn crate::process::ProcessIo,
            workspace: usize,
            local_root_address: usize,
            players: &[PlayerData],
            camera_position: Option<Vec3>,
            locked: Option<PlayerKey>,
            background_interval: Duration,
            now: Instant,
        ) -> (Vec<PlayerData>, VisibilityStatus) {
            if camera_position.is_none() {
                self.scan = None;
                self.refresh = None;
                self.capability = VisibilityCapability::Unsupported;
                return (unknown(players), self.status(now));
            }
            let status = self.update_geometry(process, workspace, local_root_address, players, now);
            if status.capability != VisibilityCapability::Ready {
                return (unknown(players), status);
            }
            let camera = camera_position.unwrap_or_default();
            let ignored = players
                .iter()
                .flat_map(|player| player.part_addresses.values().copied())
                .collect::<HashSet<_>>();
            let valid_keys = players
                .iter()
                .map(|player| player.key)
                .collect::<HashSet<_>>();
            self.player_visibility
                .retain(|key, _| valid_keys.contains(key));
            let mut sampled_rays = false;
            if let Some(key) = locked {
                let locked_due = self.last_locked_check.is_none_or(|(previous, sampled)| {
                    previous != key
                        || now.saturating_duration_since(sampled) >= __locked_refresh_interval
                });
                if locked_due && let Some(player) = players.iter().find(|player| player.key == key)
                {
                    let visibility = sample_player_visibility(
                        &self.snapshot,
                        &ignored,
                        player,
                        camera,
                        now,
                        self.generation,
                    );
                    self.player_visibility.insert(key, visibility);
                    self.last_locked_check = Some((key, now));
                    sampled_rays = true;
                }
            } else {
                self.last_locked_check = None;
            }
            let background_due = self.last_background_check.is_none_or(|sampled| {
                now.saturating_duration_since(sampled) >= background_interval
            });
            if background_due && !players.is_empty() {
                self.last_background_check = Some(now);
                let mut sampled = None;
                for offset in 0..players.len() {
                    let index = (self.player_cursor + offset) % players.len();
                    if Some(players[index].key) != locked {
                        sampled = Some(index);
                        break;
                    }
                }
                if let Some(index) = sampled {
                    let player = &players[index];
                    let visibility = sample_player_visibility(
                        &self.snapshot,
                        &ignored,
                        player,
                        camera,
                        now,
                        self.generation,
                    );
                    self.player_visibility.insert(player.key, visibility);
                    self.player_cursor = (index + 1) % players.len();
                    sampled_rays = true;
                }
            }
            if sampled_rays {
                self.sample_generation = self.sample_generation.wrapping_add(1).max(1);
            }
            let players = players
                .iter()
                .cloned()
                .map(|mut player| {
                    if let Some(visibility) =
                        self.player_visibility
                            .get(&player.key)
                            .filter(|visibility| {
                                visibility.geometry_generation == self.generation
                                    && now.saturating_duration_since(visibility.sampled_at)
                                        <= Duration::from_millis(50)
                            })
                    {
                        player.part_visibility = visibility.parts.clone();
                        player.visible = visibility.visible;
                    } else {
                        player.part_visibility.clear();
                        player.visible = None;
                    }
                    player
                })
                .collect();
            (players, self.status(now))
        }

        fn refresh_step(&mut self, process: &dyn crate::process::ProcessIo, now: Instant) {
            let Some(refresh) = self.refresh.as_mut() else {
                return;
            };
            let started = Instant::now();
            while let Some(part) = self.snapshot.get(refresh.cursor).copied() {
                refresh.cursor += 1;
                if part.anchored() {
                    refresh.parts.push(part);
                } else {
                    let current =
                        read_obb(process, part.address(), part.primitive()).or_else(|| {
                            instance_primitive(process, part.address())
                                .and_then(|primitive| read_obb(process, part.address(), primitive))
                        });
                    // transient reads keep the last complete geometry until the topology pass.
                    refresh.parts.push(current.unwrap_or(part));
                }
                if started.elapsed() >= __refresh_budget {
                    return;
                }
            }
            let Some(refresh) = self.refresh.take() else {
                return;
            };
            if self.snapshot != refresh.parts {
                self.snapshot = refresh.parts;
                self.generation = self.generation.wrapping_add(1).max(1);
            }
            self.published_at = Some(now);
            self.next_update_at = Some(now + __refresh_interval);
            self.capability = VisibilityCapability::Ready;
        }

        fn status(&mut self, now: Instant) -> VisibilityStatus {
            let age_ms = self
                .published_at
                .map(|published| now.saturating_duration_since(published).as_millis() as u64);
            if age_ms.is_some_and(|age| age > __snapshot_stale.as_millis() as u64)
                && self.capability == VisibilityCapability::Ready
            {
                self.capability = VisibilityCapability::Stale;
            }
            VisibilityStatus {
                capability: self.capability,
                generation: self.generation,
                age_ms,
                sampled_at: self
                    .player_visibility
                    .values()
                    .filter(|visibility| visibility.geometry_generation == self.generation)
                    .map(|visibility| visibility.sampled_at)
                    .max(),
                sample_generation: self.sample_generation,
            }
        }
    }

    fn sample_player_visibility(
        geometry: &[VisibilityObb],
        ignored: &HashSet<usize>,
        player: &PlayerData,
        camera: Vec3,
        sampled_at: Instant,
        geometry_generation: u64,
    ) -> PlayerVisibility {
        let parts = player
            .parts
            .iter()
            .map(|(name, target)| {
                let visible = !geometry.iter().any(|part| {
                    !ignored.contains(&part.address())
                        && segment_intersects_obb(camera, *target, *part)
                });
                (name.clone(), visible)
            })
            .collect::<HashMap<_, _>>();
        let visible = parts
            .get("Head")
            .or_else(|| parts.get("HumanoidRootPart"))
            .copied();
        PlayerVisibility {
            visible,
            parts,
            sampled_at,
            geometry_generation,
        }
    }

    pub(in crate::games::universal::engine) fn visibility_required(
        settings: &UniversalSettings,
        activity: UniversalActivity,
    ) -> bool {
        let legacy = settings.combat_v2.runtime_mode != UniversalCombatRuntimeMode::V2
            && ((activity.aimbot && settings.aimbot.wallcheck)
                || (activity.silent_aim && settings.silent_aim.wallcheck)
                || (activity.triggerbot && settings.triggerbot.wallcheck));
        let v2 = settings.combat_v2.runtime_mode != UniversalCombatRuntimeMode::Legacy
            && ((activity.aimbot && settings.combat_v2.aimbot.targeting.wallcheck)
                || (activity.silent_aim && settings.combat_v2.silent.targeting.wallcheck)
                || (activity.triggerbot && settings.combat_v2.trigger.targeting.wallcheck));
        legacy || v2 || (settings.esp.enabled && settings.esp.wallcheck)
    }

    fn unknown(players: &[PlayerData]) -> Vec<PlayerData> {
        players
            .iter()
            .cloned()
            .map(|mut player| {
                player.visible = None;
                player.part_visibility.clear();
                player
            })
            .collect()
    }
}
mod viewport {
    use std::mem::size_of;
    use std::time::Instant;

    use serde::{Deserialize, Serialize};
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::ScreenToClient;
    use windows::Win32::UI::WindowsAndMessaging::{
        CURSOR_SHOWING, CURSORINFO, GetClipCursor, GetCursorInfo, GetForegroundWindow,
    };

    use crate::process::{TargetProcess, WindowBounds};
    use crate::shared::shared_math::{Mat4, Vec2};

    use super::{offsets, screen_center, string_error};

    #[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
    #[serde(rename_all = "snake_case")]
    pub enum ViewportAnchorMode {
        Captured,
        #[default]
        Free,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub(in crate::games::universal::engine) struct ViewportObservation {
        pub(in crate::games::universal::engine) focused: bool,
        pub(in crate::games::universal::engine) cursor_visible: bool,
        pub(in crate::games::universal::engine) cursor_clipped: bool,
        pub(in crate::games::universal::engine) cursor: Option<Vec2>,
    }

    #[derive(Clone, Copy, Debug)]
    pub(crate) struct ViewportSample {
        pub(crate) generation: u64,
        pub(crate) captured_at: Instant,
        pub(crate) matrix: Mat4,
        pub(crate) bounds: WindowBounds,
        pub(crate) anchor: Vec2,
        pub(crate) cursor: Option<Vec2>,
        pub(crate) anchor_mode: ViewportAnchorMode,
        pub(crate) mode_changed: bool,
    }

    #[derive(Clone, Debug, Default)]
    pub(crate) struct ViewportTracker {
        generation: u64,
        anchor_mode: ViewportAnchorMode,
        pending_mode: Option<ViewportAnchorMode>,
        pending_samples: u8,
    }

    impl ViewportTracker {
        pub(in crate::games::universal::engine) fn sample(
            &mut self,
            process: &TargetProcess,
            render_engine: usize,
            bounds: WindowBounds,
            now: Instant,
        ) -> Result<ViewportSample, String> {
            let matrix: Mat4 = process
                .read(render_engine + offsets::visual_engine::__view_matrix)
                .map_err(string_error)?;
            Ok(self.update(observe(process.hwnd, bounds), matrix, bounds, now))
        }

        pub(in crate::games::universal::engine) fn update(
            &mut self,
            observation: ViewportObservation,
            matrix: Mat4,
            bounds: WindowBounds,
            now: Instant,
        ) -> ViewportSample {
            let cursor = observation.cursor;
            let requested_mode = if observation.focused
                && (!observation.cursor_visible || observation.cursor_clipped)
            {
                ViewportAnchorMode::Captured
            } else {
                ViewportAnchorMode::Free
            };
            let mut mode_changed = false;
            if requested_mode == self.anchor_mode {
                self.pending_mode = None;
                self.pending_samples = 0;
            } else if self.pending_mode == Some(requested_mode) {
                self.pending_samples = self.pending_samples.saturating_add(1);
                if self.pending_samples >= 2 {
                    self.anchor_mode = requested_mode;
                    self.pending_mode = None;
                    self.pending_samples = 0;
                    mode_changed = true;
                }
            } else {
                self.pending_mode = Some(requested_mode);
                self.pending_samples = 1;
            }
            self.generation = self.generation.wrapping_add(1).max(1);
            let anchor = if self.anchor_mode == ViewportAnchorMode::Captured {
                screen_center(bounds)
            } else {
                observation.cursor.unwrap_or_else(|| screen_center(bounds))
            };

            ViewportSample {
                generation: self.generation,
                captured_at: now,
                matrix,
                bounds,
                anchor,
                cursor,
                anchor_mode: self.anchor_mode,
                mode_changed,
            }
        }
    }

    fn observe(hwnd: HWND, bounds: WindowBounds) -> ViewportObservation {
        let mut info = CURSORINFO {
            cbSize: size_of::<CURSORINFO>() as u32,
            ..Default::default()
        };
        let cursor_info = unsafe { GetCursorInfo(&mut info) }.is_ok();
        let cursor_visible = !cursor_info || info.flags == CURSOR_SHOWING;
        let mut point = info.ptScreenPos;
        let cursor = if cursor_info && unsafe { ScreenToClient(hwnd, &mut point) }.as_bool() {
            Some(Vec2 {
                x: point.x as f32,
                y: point.y as f32,
            })
        } else {
            None
        };
        let mut clip = RECT::default();
        let cursor_clipped =
            unsafe { GetClipCursor(&mut clip) }.is_ok() && clip_matches_window(clip, bounds);

        ViewportObservation {
            focused: unsafe { GetForegroundWindow() } == hwnd,
            cursor_visible,
            cursor_clipped,
            cursor,
        }
    }

    fn clip_matches_window(clip: RECT, bounds: WindowBounds) -> bool {
        let width = clip.right.saturating_sub(clip.left);
        let height = clip.bottom.saturating_sub(clip.top);
        let expected_right = bounds.x.saturating_add(bounds.width as i32);
        let expected_bottom = bounds.y.saturating_add(bounds.height as i32);
        let tolerance = 4;

        width > 0
            && height > 0
            && (clip.left - bounds.x).abs() <= tolerance
            && (clip.top - bounds.y).abs() <= tolerance
            && (clip.right - expected_right).abs() <= tolerance
            && (clip.bottom - expected_bottom).abs() <= tolerance
    }

    #[cfg(test)]
    mod tests {
        use std::time::{Duration, Instant};

        use super::*;

        fn bounds() -> WindowBounds {
            WindowBounds {
                x: 100,
                y: 200,
                width: 800,
                height: 600,
            }
        }

        #[test]
        fn captured_cursor_anchors_to_the_viewport_center_after_two_samples() {
            let mut tracker = ViewportTracker::default();
            let now = Instant::now();
            let observation = ViewportObservation {
                focused: true,
                cursor_visible: false,
                cursor_clipped: true,
                cursor: Some(Vec2 { x: 731.0, y: 418.0 }),
            };

            tracker.update(observation, Mat4::default(), bounds(), now);
            let sample = tracker.update(
                observation,
                Mat4::default(),
                bounds(),
                now + Duration::from_millis(2),
            );

            assert_eq!(sample.anchor_mode, ViewportAnchorMode::Captured);
            assert_eq!(sample.anchor, Vec2 { x: 400.0, y: 300.0 });
            assert!(sample.mode_changed);
        }

        #[test]
        fn free_cursor_follows_the_physical_client_position() {
            let mut tracker = ViewportTracker::default();
            let sample = tracker.update(
                ViewportObservation {
                    focused: true,
                    cursor_visible: true,
                    cursor_clipped: false,
                    cursor: Some(Vec2 { x: 123.0, y: 456.0 }),
                },
                Mat4::default(),
                bounds(),
                Instant::now(),
            );

            assert_eq!(sample.anchor_mode, ViewportAnchorMode::Free);
            assert_eq!(sample.anchor, Vec2 { x: 123.0, y: 456.0 });
        }

        #[test]
        fn one_contradictory_sample_does_not_flip_the_anchor_mode() {
            let mut tracker = ViewportTracker::default();
            let now = Instant::now();
            let captured = ViewportObservation {
                focused: true,
                cursor_visible: false,
                cursor_clipped: true,
                cursor: None,
            };
            tracker.update(captured, Mat4::default(), bounds(), now);
            tracker.update(
                captured,
                Mat4::default(),
                bounds(),
                now + Duration::from_millis(2),
            );

            let sample = tracker.update(
                ViewportObservation {
                    focused: true,
                    cursor_visible: true,
                    cursor_clipped: false,
                    cursor: Some(Vec2 { x: 10.0, y: 20.0 }),
                },
                Mat4::default(),
                bounds(),
                now + Duration::from_millis(4),
            );

            assert_eq!(sample.anchor_mode, ViewportAnchorMode::Captured);
            assert_eq!(sample.anchor, Vec2 { x: 400.0, y: 300.0 });
            assert!(!sample.mode_changed);
        }
    }
}

pub(in crate::games::universal::engine) use camera::*;
pub(in crate::games::universal::engine) use hitbox::*;
pub(in crate::games::universal::engine) use prediction::*;
pub(in crate::games::universal::engine) use target_lock::*;
pub(in crate::games::universal::engine) use target_resolver::*;
pub(in crate::games::universal::engine) use target_selection::*;
pub(in crate::games::universal::engine) use target_visibility::*;
pub use viewport::ViewportAnchorMode;
pub(in crate::games::universal::engine) use viewport::{ViewportSample, ViewportTracker};
