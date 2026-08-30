use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GameObserverPhase {
    #[default]
    Idle,
    Starting,
    Active,
    Stopping,
    Finished,
    Failed,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GameObserverErrorCode {
    AlreadyActive,
    NotActive,
    InvalidRunId,
    ArtifactRootUnavailable,
    RunExists,
    StartManifestFailed,
    PublicationOpenFailed,
    WriterStartFailed,
    GameplayQuiescenceFailed,
    TargetChanged,
    RecordSerializationFailed,
    RecordOversize,
    CaptureQueueFull,
    CaptureWriterUnavailable,
    PublicationWriteFailed,
    PublicationSyncFailed,
    EndManifestWriteFailed,
    CaptureWriterPanicked,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GameObserverStopReason {
    Explicit,
    ProfileChange,
    Rescan,
    Eject,
    Disconnect,
    AuthLoss,
    TargetExit,
    Shutdown,
    Panic,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameObserverStartDto {
    pub run_id: String,
}

#[derive(Clone, Debug)]
pub(crate) struct GameObserverStart {
    pub(crate) request: GameObserverStartDto,
    pub(crate) artifact_root: PathBuf,
    pub(crate) provenance: GameObserverProvenance,
    pub(crate) target_hwnd: usize,
    pub(crate) target_identity_token: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GameObserverProvenance {
    pub(crate) target_pid: u32,
    pub(crate) target_version: String,
    pub(crate) target_executable: String,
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
    pub phase: GameObserverPhase,
    pub run_id: Option<String>,
    pub artifact_path: Option<String>,
    pub attempted: u64,
    pub enqueued: u64,
    pub written: u64,
    pub dropped: u64,
    pub oversize: u64,
    pub writer_errors: u64,
    pub publication_sha256: Option<String>,
    pub stop_reason: Option<GameObserverStopReason>,
    pub last_error: Option<GameObserverErrorCode>,
}
