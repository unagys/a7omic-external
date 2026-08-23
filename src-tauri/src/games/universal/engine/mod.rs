use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

use crate::auth_services::AuthService;
use crate::games::bladeball::auto_parry::{
    InputDispatchReceipt, InputMode, InputRequest, InputSink, WindowsInput,
};
use crate::offsets;
use crate::process::{ProcessError, TargetProcess, WindowBounds};
use crate::services::players::PlayerSnapshot as PlayerData;
use crate::settings::{
    ParryType, UniversalAimLogic, UniversalAimPart, UniversalAimbotSettings, UniversalAimingMethod,
    UniversalBoxType, UniversalEspPosition, UniversalEspSettings, UniversalPredictionMathMode,
    UniversalPredictionType, UniversalSettings, UniversalTracerOrigin, UniversalTriggerbotSettings,
    UniversalWallcheckAction,
};
use crate::shared::frame::{DrawCommand, RenderFrame, TextFont, TextSegment};
use crate::shared::math::{Mat3, Mat4, Vec2, Vec3, world_to_screen};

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

mod camera;
mod control;
mod esp;
mod esp_shapes;
mod external2_shapes;
mod labels;
mod target;
#[cfg(test)]
mod tests;

use camera::*;
use control::CameraAccess;
pub use control::{UniversalActivity, UniversalEngine, UniversalStateDto};
#[cfg(test)]
use esp::build_frame;
pub(crate) use esp::{build_runtime_frame, update_runtime};
use esp_shapes::*;
use external2_shapes::*;
use labels::*;
use target::*;
