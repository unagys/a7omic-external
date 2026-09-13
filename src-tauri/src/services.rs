#[path = "services/fastflags.services.rs"]
pub(crate) mod fastflags;

#[path = "services/__external_luavm.rs"]
pub(crate) mod external_luavm;

#[path = "services/__luau_decompiler.rs"]
pub(crate) mod luau_decompiler;

pub(crate) mod hub {
    use crate::services::players::PlayerService;
    use crate::services::world::WorldService;

    #[derive(Default)]
    pub(crate) struct ServiceHub {
        pub(crate) players: PlayerService,
        pub(crate) world: WorldService,
    }
}

pub(crate) mod notification {
    use serde::{Deserialize, Serialize};

    use super::players::PlayerKey;
    use super::world::WorldEntityKey;

    #[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
    #[serde(rename_all = "snake_case")]
    pub(crate) enum GameNotificationKind {
        Critical,
        #[default]
        Info,
        Success,
        Warning,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(crate) struct GameNotificationSourceKey {
        pub(crate) address: usize,
        pub(crate) generation: u64,
    }

    impl From<WorldEntityKey> for GameNotificationSourceKey {
        fn from(key: WorldEntityKey) -> Self {
            Self {
                address: key.address,
                generation: key.generation,
            }
        }
    }

    impl From<PlayerKey> for GameNotificationSourceKey {
        fn from(key: PlayerKey) -> Self {
            Self {
                address: key.player_address,
                generation: key.generation,
            }
        }
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(crate) struct GameNotificationRequest {
        pub(crate) title: &'static str,
        pub(crate) description: &'static str,
        pub(crate) kind: GameNotificationKind,
        pub(crate) source_key: GameNotificationSourceKey,
        pub(crate) source_sequence: u64,
        pub(crate) observed_at_ms: u64,
    }
}

#[path = "services/player_mods.services.rs"]
pub(crate) mod player_mods;

#[path = "services/players.services.rs"]
pub(crate) mod players;

pub(crate) mod signal;
pub(crate) mod string_lease;
pub(crate) mod value_lease;

#[path = "services/world.services.rs"]
pub(crate) mod world;
