use super::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct MovementKeys {
    pub forward: bool,
    pub backward: bool,
    pub left: bool,
    pub right: bool,

    pub up: bool,
    pub down: bool,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct AvatarVisualStateDto {
    pub status: String,
    pub last_error: Option<String>,
    pub writes: u32,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct PlayerModsStateDto {
    #[serde(default)]
    pub avatar_visuals: AvatarVisualStateDto,

    pub status: String,
    pub foreground: bool,

    pub walkspeed_applied: bool,
    pub jump_power_applied: bool,
    pub camera_fov_applied: bool,
    pub noclip_applied: bool,
    pub fly_applied: bool,
    pub spinbot_applied: bool,

    pub writes: u32,
    pub last_error: Option<String>,
    pub updated_at_ms: u64,
}

#[derive(Default)]
pub struct PlayerModsEngine {
    pub(super) previous_walkspeed: bool,
    pub(super) previous_jump_power: bool,
    pub(super) previous_fov: bool,
    pub(super) previous_fly: bool,
    pub(super) previous_noclip: bool,
    pub(super) previous_spinbot: bool,

    pub(super) collision_originals: HashMap<usize, u8>,
    pub(super) noclip_parts: Vec<(usize, usize)>,
    pub(super) noclip_discovered_at: Option<Instant>,
    pub(super) noclip_children_header: Option<(usize, usize, usize)>,

    pub(super) walkspeed: ValueLease<f32>,
    pub(super) walkspeed_check: ValueLease<f32>,
    pub(super) jump_power: ValueLease<f32>,
    pub(super) camera_fov: ValueLease<f32>,

    pub(super) fly_velocity: ValueLease<Vec3>,
    pub(super) spin_rotation: ValueLease<Mat3>,
    pub(super) spin_initial: Option<Mat3>,
    pub(super) spin_started: Option<Instant>,

    pub(super) last_humanoid: usize,
    pub(super) last_camera: usize,
    pub(super) last_root_primitive: usize,
    pub(super) last_character: usize,
    pub(super) last_settings: PlayerModsSettings,
    pub(super) last_verify: Option<Instant>,

    pub(super) state: PlayerModsStateDto,
}
