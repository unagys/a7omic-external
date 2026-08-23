use crate::services::players::PlayerService;

#[derive(Default)]
pub(crate) struct ServiceHub {
    pub(crate) players: PlayerService,
}
