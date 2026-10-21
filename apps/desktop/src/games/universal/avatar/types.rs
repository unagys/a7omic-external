use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub(crate) enum AvatarSource {
    User(u64),
    Outfit(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) enum AvatarRig {
    R6,
    R15,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AvatarScales {
    pub(crate) height: f64,
    pub(crate) width: f64,
    pub(crate) head: f64,
    pub(crate) depth: f64,
    pub(crate) proportion: f64,
    pub(crate) body_type: f64,
    #[serde(flatten)]
    pub(crate) extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AvatarColors {
    pub(crate) head_color3: String,
    pub(crate) torso_color3: String,
    pub(crate) right_arm_color3: String,
    pub(crate) left_arm_color3: String,
    pub(crate) right_leg_color3: String,
    pub(crate) left_leg_color3: String,
    #[serde(flatten)]
    pub(crate) extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) struct AvatarAssetType {
    pub(crate) id: u32,
    pub(crate) name: String,
    #[serde(flatten)]
    pub(crate) extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AvatarAsset {
    pub(crate) id: u64,
    pub(crate) name: String,
    pub(crate) asset_type: AvatarAssetType,
    #[serde(flatten)]
    pub(crate) extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AvatarDescription {
    #[serde(alias = "scale")]
    pub(crate) scales: AvatarScales,
    pub(crate) player_avatar_type: AvatarRig,
    pub(crate) body_color3s: AvatarColors,
    pub(crate) assets: Vec<AvatarAsset>,
    #[serde(default)]
    pub(crate) emotes: Vec<Value>,
    #[serde(flatten)]
    pub(crate) extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AvatarVector {
    #[serde(rename = "X")]
    pub(crate) x: f64,
    #[serde(rename = "Y")]
    pub(crate) y: f64,
    #[serde(rename = "Z")]
    pub(crate) z: f64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AvatarMetadata {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) order: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) puffiness: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) position: Option<AvatarVector>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) rotation: Option<AvatarVector>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) scale: Option<AvatarVector>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) head_shape: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) static_facial_animation: Option<bool>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum AvatarEdit {
    EquipAsset { asset_id: u64 },
    EquipBundle { bundle_id: u64 },
    RemoveAsset { asset_id: u64 },
    ClearType { asset_type: u32 },
    SetRig { rig: AvatarRig },
    SetScales { scales: AvatarScales },
    SetColors { colors: AvatarColors },
    SetMetadata { asset_id: u64, metadata: AvatarMetadata },
    Reset {},
    Clear {},
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AvatarPhase {
    Empty,
    Loading,
    Ready,
    Error,
}

#[derive(Debug, Serialize)]
pub(crate) struct AvatarState {
    pub(crate) revision: String,
    pub(crate) phase: AvatarPhase,
    pub(crate) source: Option<AvatarSource>,
    pub(crate) pending_source: Option<AvatarSource>,
    pub(crate) draft: Option<AvatarDescription>,
    pub(crate) unsupported_asset_types: Vec<u32>,
    pub(crate) last_error: Option<String>,
    pub(crate) character_apply_available: bool,
    pub(crate) character_apply_reason: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub(super) enum AvatarError {
    #[error("Invalid avatar input: {0}")]
    InvalidInput(String),
    #[error("Invalid avatar API response: {0}")]
    InvalidResponse(String),
    #[error("Avatar API request failed")]
    Network,
    #[error("Avatar API returned HTTP {status}; retry after seconds: {retry_after:?}")]
    Http { status: u16, retry_after: Option<u64> },
    #[error("Avatar response exceeds the size limit")]
    TooLarge,
    #[error("Avatar request was cancelled or replaced")]
    Cancelled,
    #[error("Avatar draft changed; read its current revision before editing")]
    StaleRevision,
    #[error("Load an avatar before editing its draft")]
    NotLoaded,
    #[error("Avatar state is unavailable")]
    Unavailable,
}
