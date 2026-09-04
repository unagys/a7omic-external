use serde::Serialize;

use super::reader::BallSource;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CombatStatus {
    #[default]
    Disabled,
    Suspended,
    BindingInactive,
    SignalUnavailable,
    NoValidBall,
    NoNearestPlayer,
    SingularityBlocked,
    PulsedBlocked,
    Tracking,
    Threshold,
    Latched,
    Waiting,
    Ready,
    ReadyDisarmed,
    NotForeground,
    InputRejected,
    Submitted,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct CombatReceipt {
    pub(super) sequence: u64,
    pub(super) target_pid: Option<u32>,
    pub(super) published_at_unix_ms: u64,
    pub(super) status: CombatStatus,
    pub(super) enabled: bool,
    pub(super) activation_active: bool,
    pub(super) ball: Option<usize>,
    pub(super) source: Option<BallSource>,
    pub(super) container: Option<usize>,
    pub(super) local_target: bool,
    pub(super) nearest_character: Option<usize>,
    pub(super) nearest_root: Option<usize>,
    pub(super) pulsed: Option<bool>,
    pub(super) singularity_active: Option<bool>,
    pub(super) ball_distance: Option<f32>,
    pub(super) nearest_distance: Option<f32>,
    pub(super) speed: Option<f32>,
    pub(super) approach_dot: Option<f32>,
    pub(super) dynamic_distance: Option<f32>,
    pub(super) counter: Option<i32>,
    pub(super) counter_after: Option<i32>,
    pub(super) delay_ms: Option<u32>,
    pub(super) target_cps: Option<f32>,
    pub(super) period_us: Option<u64>,
    pub(super) input_kind: Option<&'static str>,
    pub(super) input_submitted: bool,
    pub(super) error: Option<String>,
}
