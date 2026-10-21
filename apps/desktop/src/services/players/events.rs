use super::{PlayerHealth, PlayerIdentity, PlayerKey, PlayerRosterSnapshot, PlayerSnapshot};
use crate::shared::math::Vec3;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PlayerValueChanged<T> {
    pub player: PlayerKey,
    pub previous: T,
    pub current: T,

    pub updated_at_ms: u64,
    pub sequence: u64,
}

pub(crate) type PlayerPositionMoved = PlayerValueChanged<Option<Vec3>>;
pub(crate) type PlayerVelocityChanged = PlayerValueChanged<Option<Vec3>>;
pub(crate) type PlayerHealthChanged = PlayerValueChanged<PlayerHealth>;
pub(crate) type PlayerTeamChanged = PlayerValueChanged<bool>;
pub(crate) type PlayerToolChanged = PlayerValueChanged<Option<String>>;
pub(crate) type PlayerAbilityChanged = PlayerValueChanged<Option<String>>;
pub(crate) type PlayerForcefieldChanged = PlayerValueChanged<bool>;
pub(crate) type PlayerIdentityChanged = PlayerValueChanged<PlayerIdentity>;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PlayerCharacterChanged {
    pub previous: PlayerKey,
    pub current: PlayerKey,
    pub previous_character_address: usize,
    pub current_character_address: usize,

    pub updated_at_ms: u64,
    pub sequence: u64,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub(crate) struct PlayerAdded {
    pub player: PlayerSnapshot,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub(crate) struct PlayerRemoved {
    pub player: PlayerSnapshot,

    pub updated_at_ms: u64,
    pub sequence: u64,
}

pub(crate) type PlayerSnapshotUpdated = PlayerRosterSnapshot;
