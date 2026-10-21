use serde::Serialize;

use crate::shared::math::Vec3;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ViolenceDistrictRole {
    #[default]
    Lobby,
    Survivor,
    Killer,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ObjectKind {
    Generator,
    Gate,
    Hook,
    Pallet,
    Window,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ObjectSnapshot {
    pub(crate) address: usize,
    pub(crate) motion_address: usize,
    pub(crate) name: String,
    pub(crate) kind: ObjectKind,

    pub(crate) position: Vec3,
    pub(crate) velocity: Vec3,
    pub(crate) motion_generation: u64,
    pub(crate) updated_at_ms: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct ViolenceDistrictStateDto {
    pub(crate) active: bool,
    pub(crate) compatible_game: bool,
    pub(crate) offset_compatible: bool,
    pub(crate) roblox_build: String,
    pub(crate) place_id: u64,
    pub(crate) universe_id: u64,

    pub(crate) role: ViolenceDistrictRole,
    pub(crate) map_name: Option<String>,
    pub(crate) player_count: usize,
    pub(crate) ping_ms: Option<f32>,

    pub(crate) equipped_item: Option<String>,
    pub(crate) active_animation: Option<String>,
    pub(crate) animation_mapping: String,
    pub(crate) qte_mapping: String,
    pub(crate) qte_active: bool,
    pub(crate) qte_delta_degrees: Option<f32>,

    pub(crate) object_count: usize,
    pub(crate) nearest_threat: Option<String>,
    pub(crate) nearest_threat_distance: Option<f32>,

    pub(crate) last_action: Option<String>,
    pub(crate) last_action_reason: String,
    pub(crate) runtime_status: String,
    pub(crate) input_dispatched: bool,
    pub(crate) game_state_observed: bool,

    pub(crate) world_status: String,
    pub(crate) world_error: Option<String>,
    pub(crate) unavailable_reason: Option<String>,
    pub(crate) updated_at_ms: u64,
}
