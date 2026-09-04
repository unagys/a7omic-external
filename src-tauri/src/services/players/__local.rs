use super::{Arc, PlayerKey, PlayerMotionSample, PlayerService, PlayerSnapshot};

impl PlayerService {
    pub(crate) fn local(&self) -> Option<PlayerSnapshot> {
        self.local.as_deref().cloned()
    }

    pub(crate) fn local_snapshot(&self) -> Option<Arc<PlayerSnapshot>> {
        self.local.clone()
    }

    pub(crate) fn commit_local(&mut self, player: Option<PlayerSnapshot>, updated_at_ms: u64) {
        let Some(mut player) = player.filter(|player| {
            player.key.player_address != 0 && player.character_address != 0 && updated_at_ms != 0
        }) else {
            self.local = None;
            return;
        };
        let same_character = self.local.as_ref().is_some_and(|previous| {
            previous.key.player_address == player.key.player_address
                && previous.character_address == player.character_address
        });
        if !same_character {
            self.local_generation = self.local_generation.wrapping_add(1).max(1);
        } else if player.team_name.is_none() {
            player.team_name = self
                .local
                .as_ref()
                .and_then(|previous| previous.team_name.as_ref())
                .filter(|team_name| !team_name.trim().is_empty())
                .cloned();
        }
        self.local_sequence = self.local_sequence.wrapping_add(1).max(1);
        player.key.generation = self.local_generation;
        player.state_updated_at_ms = updated_at_ms;
        player.updated_at_ms = updated_at_ms;
        player.sequence = self.local_sequence;
        self.local = Some(Arc::new(player));
    }

    pub(crate) fn commit_local_motion(
        &mut self,
        key: PlayerKey,
        sample: &PlayerMotionSample,
        updated_at_ms: u64,
    ) -> bool {
        let Some(local) = self.local.as_mut() else {
            return false;
        };
        if local.key != key
            || local.key.player_address != sample.player_address
            || local.character_address != sample.character_address
            || updated_at_ms == 0
            || updated_at_ms < local.updated_at_ms
            || sample.position.is_none_or(|position| !finite(position))
            || sample.parts.values().any(|position| !finite(*position))
            || sample
                .part_rotations
                .values()
                .any(|rotation| rotation.data.iter().any(|value| !value.is_finite()))
        {
            return false;
        }
        let local = Arc::make_mut(local);
        local.position = sample.position;
        local.root_velocity = sample.root_velocity.filter(|velocity| finite(*velocity));
        if sample.full_pose {
            local.parts.clone_from(&sample.parts);
            local.part_rotations.clone_from(&sample.part_rotations);
        } else {
            local.parts.extend(
                sample
                    .parts
                    .iter()
                    .map(|(name, position)| (name.clone(), *position)),
            );
            local.part_rotations.extend(
                sample
                    .part_rotations
                    .iter()
                    .map(|(name, rotation)| (name.clone(), *rotation)),
            );
        }
        self.local_sequence = self.local_sequence.wrapping_add(1).max(1);
        local.sequence = self.local_sequence;
        local.updated_at_ms = updated_at_ms;
        true
    }
}

fn finite(position: crate::shared::shared_math::Vec3) -> bool {
    position.x.is_finite() && position.y.is_finite() && position.z.is_finite()
}
