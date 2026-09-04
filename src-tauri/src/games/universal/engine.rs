use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::auth_services::AuthService;
use crate::games::esp::{
    ProjectedPlayer, hitbox_points, point_on_screen, project_players, projected_avatar_bounds,
};
use crate::offsets;
use crate::platform::platform_input::{
    InputDispatchReceipt, InputRequest, InputSink, WindowsInput,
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
use crate::shared::frame::{DepthMesh, DrawCommand, RenderFrame};
use crate::shared::render::{
    PlayerPillLabels, draw_crosshair, draw_health_bar, draw_player_pills, draw_skeleton,
    parse_color, with_alpha,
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
#[path = "engine/__freecam.rs"]
mod freecam;
mod __world_depth;
pub(crate) mod scene;
#[path = "engine/__session_tools.rs"]
mod session_tools;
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
pub(crate) use freecam::Freecam;
pub use freecam::FreecamStateDto;
use scene::*;
pub(crate) use session_tools::{MacroAction, MacroStateDto};
use session_tools::{SessionTools, SessionToolsStateDto};
pub use targeting::ViewportAnchorMode;
use targeting::*;
#[cfg(test)]
use visuals::{build_frame, draw_combat_v2_overlay};
pub(crate) use visuals::{build_runtime_frame, update_runtime};

pub(crate) fn refresh_world_depth(
    engine: &mut UniversalEngine,
    process: &TargetProcess,
    workspace: usize,
    local_root_address: usize,
    players: std::sync::Arc<[PlayerData]>,
    ignored_parts: std::sync::Arc<[usize]>,
    now: Instant,
) -> Result<std::sync::Arc<[DepthMesh]>, String> {
    if workspace == 0 {
        engine.world_depth = None;
        return Ok(std::sync::Arc::from([]));
    }
    if engine.world_depth.is_none() {
        let reader = process.try_clone_reader().map_err(|error| error.to_string())?;
        engine.world_depth = Some(__world_depth::WorldDepth::spawn(reader)?);
    }
    engine.world_depth.as_mut().expect("world depth worker was initialized")
        .refresh(workspace, local_root_address, players, ignored_parts, now)
}
