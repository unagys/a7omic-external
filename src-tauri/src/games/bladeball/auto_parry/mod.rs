pub(crate) mod physics;
pub(crate) mod source_logic;
pub(crate) mod timing;

use std::mem::size_of;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE,
    MAPVK_VK_TO_VSC, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE, MOUSEINPUT,
    MapVirtualKeyW, SendInput,
};

use crate::auth_services::{AuthControl, AuthService, CoreCapability, CorePermit};
use crate::offsets;
use crate::process::{ProcessIo, read_value};
use crate::sdk::{Instance, read_string};
use crate::settings::{
    AutoParrySettings, AutoParryTuningSettings, CurveMode, DribbleMode, ParryType,
};
use crate::shared::math::{Mat3, Vec3};
use __curve::{CurveObservation, CurveResult, CurveTracker};
use physics::{CollisionGeometry, MotionEstimate, MotionTracker};
use timing::{TimingContext, TimingEnvelope};

mod __curve;
mod __dribble;
mod __input_history;
mod engine;
mod input;
use __dribble::*;
pub use __input_history::InputDiagnostics;
use __input_history::InputHistory;
pub(crate) mod input_types;
mod latency;
mod reader;
pub(crate) use reader::FuryReader;
mod rules;
mod types;

pub use engine::AutoParryEngine;
pub use input::{InputSink, WindowsInput};
use input_types::TimedClickReceipt;
pub use input_types::{
    __SYNTHETIC_MOUSE_MARKER, InputDispatchReceipt, InputMode, InputPress, InputReceipt,
    InputRequest, SpamReceipt,
};
use latency::*;
#[cfg(test)]
use reader::*;
use rules::*;
pub(crate) use types::PreclickContext;
use types::*;
pub use types::{BallTelemetryDto, FeatureActivity};

#[cfg(test)]
mod tests;
