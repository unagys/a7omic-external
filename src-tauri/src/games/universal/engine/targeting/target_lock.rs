use super::*;

const __CHALLENGE_MINIMUM: Duration = Duration::from_millis(8);
const __AIR_EXIT_HOLD: Duration = Duration::from_millis(30);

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
            if now.saturating_duration_since(*below_since) >= __AIR_EXIT_HOLD {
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
                let bone =
                    self.candidate_bone(player, matrix, bounds, crosshair, settings, part_seed)?;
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
                aim_metric(left, settings.aim_logic)
                    .total_cmp(&aim_metric(right, settings.aim_logic))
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
            && requested_bone(player, settings, self.air_state.airborne) == UniversalAimPart::Random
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

fn challenge_ready(challenge: &mut Option<TargetChallenge>, id: TargetId, now: Instant) -> bool {
    let Some(current) = challenge.as_mut().filter(|challenge| challenge.id == id) else {
        *challenge = Some(TargetChallenge {
            id,
            started_at: now,
            frames: 1,
        });
        return false;
    };
    current.frames = current.frames.saturating_add(1);
    current.frames >= 2 || now.saturating_duration_since(current.started_at) >= __CHALLENGE_MINIMUM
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
