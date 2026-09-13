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
    UniversalEspSettings, UniversalNpcSettings, UniversalOutputMode, UniversalPredictionMathMode,
    UniversalPredictionType, UniversalSettings, UniversalSilentAimSettings,
    UniversalTriggerbotSettings,
};
use crate::shared::frame::{DepthMesh, DrawCommand, RenderFrame};
use crate::shared::render::{
    PlayerPillLabels, draw_health_bar, draw_player_pills, parse_color, with_alpha,
};
use crate::shared::shared_math::{Mat3, Mat4, Vec2, Vec3, world_to_screen};
use crate::shared::time::unix_ms;

fn string_error(error: ProcessError) -> String {
    error.to_string()
}

const __click_cooldown: Duration = Duration::from_millis(50);
const __input_backoff: Duration = Duration::from_millis(50);

const __aim_parts: [UniversalAimPart; 16] = [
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

#[path = "world_depth.services.rs"]
mod __world_depth;
#[path = "backtrack.services.rs"]
mod backtrack;
#[path = "click_tp.services.rs"]
mod click_tp;
#[path = "combat.services.rs"]
pub(crate) mod combat;
#[path = "desync.services.rs"]
mod desync;
#[path = "__esp_preview.rs"]
pub(crate) mod esp_preview;
#[path = "hitbox.services.rs"]
mod hitbox;
#[path = "scene.services.rs"]
pub(crate) mod scene;
#[path = "session.services.rs"]
mod session;
#[path = "target_hovering.services.rs"]
mod target_hovering;
#[path = "targeting.services.rs"]
mod targeting;
#[path = "timer.services.rs"]
mod timer;
#[cfg(test)]
#[path = "engine.tests.rs"]
mod universal_engine_tests;
#[path = "visuals.services.rs"]
mod visuals;

#[cfg(test)]
use crate::platform::platform_input::__synthetic_mouse_marker;
pub use backtrack::BacktrackStateDto;
pub use click_tp::ClickTpStateDto;
pub(crate) use click_tp::click_tp_destination;
#[cfg(test)]
pub use combat::CombatShadowDiffDto;
pub use combat::{
    CombatDropReason, CombatShadowReason, UniversalActivity, UniversalEngine, UniversalStateDto,
};
pub use desync::DesyncStateDto;
pub(crate) use desync::reserve_fastflags;
pub use hitbox::HitboxExtenderStateDto;
use scene::*;
pub(crate) use session::Freecam;
pub use session::FreecamStateDto;
pub(crate) use session::{MacroAction, MacroStateDto};
use session::{SessionTools, SessionToolsStateDto};
pub use target_hovering::TargetHoveringStateDto;
pub use targeting::ViewportAnchorMode;
use targeting::*;
pub use timer::TimerStateDto;
#[cfg(test)]
use visuals::{build_frame, draw_combat_v2_overlay, draw_damage_reticles, validated_target};
pub(crate) use visuals::{build_runtime_frame, update_runtime};

/**begin profile silent aim field of view */
pub(crate) fn draw_silent_fov(
    engine: &UniversalEngine,
    frame: &mut RenderFrame,
    settings: &crate::settings::UniversalSilentSettings,
) -> Option<crate::services::players::PlayerKey> {
    if !settings.binding.enabled || !engine.state.silent_aim_active {
        return None;
    }
    let combat_frame = engine.combat_frame_v2.as_ref()?;
    if combat_frame.bounds.width != frame.width || combat_frame.bounds.height != frame.height {
        return None;
    }
    if settings.targeting.fov.circle_visible {
        visuals::draw_fov(frame, combat_frame, &settings.targeting.fov);
    }
    engine
        .silent_target
        .filter(|key| combat_frame.players.iter().any(|player| player.key == *key))
}

pub(crate) fn character_world_depth(
    engine: &UniversalEngine,
    now: Instant,
) -> std::sync::Arc<[DepthMesh]> {
    engine
        .world_depth
        .as_ref()
        .map_or_else(|| std::sync::Arc::from([]), |worker| worker.full_depth(now))
}

pub(crate) fn world_geometry(
    engine: &UniversalEngine,
    now: Instant,
) -> Option<crate::shared::frame::WorldGeometry> {
    engine.world_depth.as_ref()?.sample(now)
}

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
        let reader = process
            .try_clone_reader()
            .map_err(|error| error.to_string())?;
        engine.world_depth = Some(__world_depth::WorldDepth::spawn(reader)?);
    }
    engine
        .world_depth
        .as_mut()
        .expect("world depth worker was initialized")
        .refresh(workspace, local_root_address, players, ignored_parts, now)
}
