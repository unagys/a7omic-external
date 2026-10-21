#![allow(non_upper_case_globals)]

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

use crate::auth_services::AuthService;
use crate::services::input::{InputDispatchReceipt, InputRequest, InputSink, WindowsInput};
use crate::games::esp_geometry::{hitbox_points, point_on_screen, project_player_core, projected_avatar_bounds};
use crate::offsets;
use crate::process::{ProcessError, TargetProcess, WindowBounds};
use crate::sdk::Instance;
use crate::services::players::{PlayerKey, PlayerSnapshot as PlayerData};
use crate::settings::{
    ParryType, UniversalAimLogic, UniversalAimPart, UniversalAimbotSettings, UniversalCombatRuntimeMode,
    UniversalEspSettings, UniversalOutputMode, UniversalPredictionMathMode, UniversalPredictionType, UniversalSettings,
    UniversalSilentAimSettings, UniversalTriggerbotSettings,
};
use crate::shared::frame::{DrawCommand, RenderFrame, TextFont, TextSegment};
use crate::shared::color::{parse_color, with_alpha};
use crate::shared::math::{Mat3, Mat4, Vec2, Vec3, world_to_screen};

fn string_error(error: ProcessError) -> String {

    error.to_string()

}

const click_cooldown: Duration = Duration::from_millis(50);
const input_backoff: Duration = Duration::from_millis(50);

const aim_parts: [UniversalAimPart; 16] = [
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

mod camera;
mod central_icons;
mod combat_dispatcher;
mod combat_v2;
mod control;
mod esp;
mod esp_shapes;
mod widgets;
mod exact_scene;
mod hitbox;
mod labels;
mod mesh_asset;
mod mouse_hook;
mod prediction;
mod resolver;
mod target;
mod target_lock;
#[cfg(test)]
#[path = "../../../../tests/unit/games/universal/engine/tests.rs"]
mod tests;
mod viewport;
mod visibility;
mod visibility_geometry;

#[cfg(test)]
use crate::games::bladeball::auto_parry::synthetic_mouse_marker;
use camera::*;
pub use combat_dispatcher::DispatchReceipt;
pub(crate) use combat_dispatcher::{CombatDispatcher, RuntimeDispatchBackend};
pub(crate) use combat_v2::{
    ActivationState, CombatCapabilities, CombatProcessIdentity, CombatTargetChannel, PhysicalButtonEvent, ResetReason,
    TargetingEngine, combat_fov_radius_pixels, has_precise_parts, resolve_fov_anchor,
};
pub use combat_v2::{
    CombatCapabilitiesDto, CombatDecision, CombatDropReason, CombatFrame, CombatInputOwner, TargetingTelemetryDto,
};
use control::CameraAccess;
#[cfg(test)]
pub use control::CombatShadowDiffDto;
pub use control::{CombatShadowReason, UniversalActivity, UniversalEngine, UniversalStateDto};
#[cfg(test)]
use control::{redirect_point, restore_retry_allowed, silent_identity_matches, smooth_axis_factor, smooth_axis_factor_dt};
#[cfg(test)]
use esp::{build_frame, draw_combat_v2_overlay};
pub(crate) use esp::{build_runtime_frame, update_runtime};
pub(crate) use widgets::WidgetContext;
use widgets::WidgetState;
use esp_shapes::*;
use exact_scene::*;
use hitbox::*;
use labels::*;
use mouse_hook::*;
use prediction::*;
use resolver::*;
use target::*;
use target_lock::*;
pub use viewport::ViewportAnchorMode;
pub(crate) use viewport::{ViewportSample, ViewportTracker};
use visibility::*;
