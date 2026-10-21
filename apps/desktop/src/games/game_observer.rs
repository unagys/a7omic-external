use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameObserverStartDto {
    pub run_id: String,
}

#[derive(Clone, Debug)]
pub(crate) struct GameObserverStart {
    pub(crate) request: GameObserverStartDto,
    pub(crate) workspace_root: PathBuf,
    pub(crate) target_path: PathBuf,
    pub(crate) provenance: GameObserverProvenance,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GameObserverProvenance {
    pub(crate) captured_at_unix_ms: u64,

    pub(crate) target_pid: u32,
    pub(crate) target_version: String,
    pub(crate) target_executable: String,
    pub(crate) target_sha256: String,
    pub(crate) target_identity_verified: bool,
    pub(crate) universe_id: Option<u64>,
    pub(crate) place_id: Option<u64>,

    pub(crate) auth_active: bool,
    pub(crate) auth_build_id: String,
    pub(crate) auth_generation: String,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameObserverStatusDto {
    pub active: bool,
    pub starting: bool,
    pub accepting: bool,
    pub stopping: bool,
    pub input_quiescent: bool,
    pub input_error: Option<String>,
    pub complete: bool,

    pub run_id: Option<String>,
    pub artifact_path: Option<String>,

    pub attempted: u64,
    pub enqueued: u64,
    pub written: u64,
    pub dropped: u64,
    pub oversize: u64,
    pub writer_errors: u64,

    pub publication_sha256: Option<String>,
    pub last_error: Option<String>,
}
