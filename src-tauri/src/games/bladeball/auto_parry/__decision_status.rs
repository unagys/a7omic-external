use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AutoParryDecisionStatus {
    #[default]
    Disabled,
    Suspended,
    BindingInactive,
    NoValidBall,
    SignalUnavailable,
    SingularityBlocked,
    AerodynamicBlocked,
    InvalidObservation,
    Latched,
    Outbound,
    CurveHold,
    Tracking,
    ReadyDisabled,
    ReadyDisarmed,
    NotForeground,
    InputRejected,
    CooldownQSent,
    ParrySent,
    CurveRestoreFailed,
}
