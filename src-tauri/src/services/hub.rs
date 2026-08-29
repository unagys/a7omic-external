use crate::services::players::PlayerService;
use crate::services::world::WorldService;

#[derive(Default)]
pub(crate) struct ServiceHub {
    pub(crate) players: PlayerService,
    pub(crate) world: WorldService,
}
