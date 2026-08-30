use crate::process::WindowBounds;
use crate::services::players::PlayerRosterSnapshot;
use crate::shared::shared_math::Mat4;
use crate::state::GameProfile;

#[derive(Clone, Debug)]
pub(crate) struct GameFrameSource {
    pub(crate) profile: GameProfile,
    pub(crate) roster_sequence: u64,
    pub(crate) roster: PlayerRosterSnapshot,
    pub(crate) view_projection: Mat4,
    pub(crate) bounds: WindowBounds,
}

pub(crate) trait GameFrameSourceHost {
    fn frame_source(
        &self,
        profile: GameProfile,
        bounds: WindowBounds,
    ) -> Result<Option<GameFrameSource>, String>;
}
