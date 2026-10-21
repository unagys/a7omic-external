use super::*;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalAimPart {
    #[default]
    Head,
    HumanoidRootPart,
    UpperTorso,
    LowerTorso,
    LeftUpperArm,
    LeftLowerArm,
    LeftHand,
    RightUpperArm,
    RightLowerArm,
    RightHand,
    LeftUpperLeg,
    LeftLowerLeg,
    LeftFoot,
    RightUpperLeg,
    RightLowerLeg,
    RightFoot,
    Random,
    ClosestPart,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalOutputMode {
    #[default]
    Mouse,
    CameraSmooth,
    CameraSnap,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalAimLogic {
    ClosestPlayer,
    #[default]
    ClosestToFov,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalPredictionType {
    #[default]
    Linear,
    Exponential,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalPredictionMathMode {
    #[default]
    Multiply,
    Divide,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalCombatRuntimeMode {
    Legacy,
    #[default]
    Shadow,
    V2,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalTargetPriority {
    #[default]
    ClosestToCrosshair,
    ClosestDistance,
    LowestHealth,
    Composite,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalFovUnit {
    #[default]
    Pixels,
    Degrees,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalFovAnchor {
    #[default]
    Auto,
    Crosshair,
    Cursor,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalHitPartMode {
    #[default]
    Fixed,
    ClosestPart,
    ClosestVisiblePart,
    RandomLocked,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalMotionModel {
    Current,
    #[default]
    ConstantVelocity,
    ConstantAcceleration,
    Projectile,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalLeadMode {
    SnapshotOnly,
    ManualTime,
    #[default]
    AutoLatency,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalNetworkModel {
    #[default]
    Unknown,
    ServerRewind,
    ClientEvaluated,
    Manual,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalMotionSource {
    #[default]
    ReportedVelocity,
    History,
    AutoResolver,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalCombatOutputMode {
    #[default]
    MouseRelative,
    CameraSmooth,
    CameraSnap,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalSmoothingMethod {
    Snap,
    #[default]
    Exponential,
    ConstantRate,
    CriticalSpring,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalTriggerHitTest {
    #[default]
    SelectedPart,
    ClosestPart,
    WholeAvatar,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalTriggerPrecision {
    PreciseOnly,
    #[default]
    AllowApproximate,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalTriggerDelayMode {
    #[default]
    Fixed,
    RandomRange,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalSilentMethod {
    #[default]
    PrimitiveClickRedirect,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalRedirectHoldMode {
    #[default]
    Auto,
    Manual,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalMigrationNotice {
    LegacyLeadOutOfRange,
    LegacyFallModelRemoved,
}
