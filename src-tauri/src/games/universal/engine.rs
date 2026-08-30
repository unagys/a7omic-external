use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::auth_services::AuthService;
use crate::games::esp::{
    hitbox_points, point_on_screen, project_player_core, projected_avatar_bounds,
};
use crate::offsets;
use crate::platform::platform_input::{
    InputDispatchReceipt, InputRequest, InputSink, WindowsInput, cursor_position,
};
use crate::process::{ProcessError, TargetProcess, WindowBounds};
use crate::sdk::Instance;
use crate::services::players::{PlayerKey, PlayerSnapshot as PlayerData};
use crate::settings::{
    UniversalAimLogic, UniversalAimPart, UniversalAimbotSettings, UniversalCombatRuntimeMode,
    UniversalEspSettings, UniversalOutputMode, UniversalPredictionMathMode,
    UniversalPredictionType, UniversalSettings, UniversalSilentAimSettings,
    UniversalTriggerbotSettings,
};
use crate::shared::frame::{DrawCommand, RenderFrame};
use crate::shared::render::{
    draw_health_bar, draw_skeleton, icons, parse_color, push_text, with_alpha,
};
use crate::shared::shared_math::{Mat3, Mat4, Vec2, Vec3, world_to_screen};
use crate::shared::time::unix_ms;

fn string_error(error: ProcessError) -> String {
    error.to_string()
}

const __CLICK_COOLDOWN: Duration = Duration::from_millis(50);
const __INPUT_BACKOFF: Duration = Duration::from_millis(50);

const __AIM_PARTS: [UniversalAimPart; 16] = [
    UniversalAimPart::Head,
    UniversalAimPart::HumanoidRootPart,
    UniversalAimPart::UpperTorso,
    UniversalAimPart::LowerTorso,
    UniversalAimPart::LeftUpperArm,
    UniversalAimPart::LeftLowerArm,
    UniversalAimPart::LeftHand,
    UniversalAimPart::RightUpperArm,
    UniversalAimPart::RightLowerArm,
    UniversalAimPart::RightHand,
    UniversalAimPart::LeftUpperLeg,
    UniversalAimPart::LeftLowerLeg,
    UniversalAimPart::LeftFoot,
    UniversalAimPart::RightUpperLeg,
    UniversalAimPart::RightLowerLeg,
    UniversalAimPart::RightFoot,
];

mod combat;
mod scene;
mod targeting;
#[cfg(test)]
#[path = "engine/universal_engine_tests.rs"]
mod universal_engine_tests;
mod visuals;

#[cfg(test)]
use crate::platform::platform_input::__SYNTHETIC_MOUSE_MARKER;
#[cfg(test)]
pub use combat::CombatShadowDiffDto;
pub use combat::{
    CombatDropReason, CombatShadowReason, UniversalActivity, UniversalEngine, UniversalStateDto,
};
use scene::*;
pub use targeting::ViewportAnchorMode;
use targeting::*;
#[cfg(test)]
use visuals::{build_frame, draw_combat_v2_overlay};
pub(crate) use visuals::{build_runtime_frame, update_runtime};
