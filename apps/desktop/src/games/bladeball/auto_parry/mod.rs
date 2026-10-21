pub(crate) mod physics;
pub(crate) mod source_logic;
pub(crate) mod timing;

use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};

use crate::offsets;
use crate::process::{ProcessIo, read_value};
use crate::sdk::{Instance, read_string};
use crate::settings::{AutoParrySettings, AutoParryTuningSettings, CurveMode, DribbleMode, ParryType};
use crate::shared::math::{Mat3, Vec3};
use curve::{CurveObservation, CurveResult, CurveTracker, CurveUrgency};
use physics::{CollisionGeometry, MotionEstimate, MotionTracker};
use timing::{TimingContext, TimingEnvelope};

mod curve;
mod dribble;
mod engine;
use dribble::*;
mod latency;
mod reader;
pub(crate) use reader::{FuryReader, ParryReader, ParrySample};
mod rules;
mod types;

pub use engine::AutoParryEngine;
pub(crate) use engine::{CameraStep, ParryDispatch};
use crate::services::input::{
    InputDispatchReceipt, InputMode, InputPress, InputReceipt, InputRequest, InputSink, SpamReceipt,
};
use crate::shared::time::unix_ms;
pub(crate) use crate::services::input::output::synthetic_mouse_marker;
use latency::*;
#[cfg(test)]
use reader::*;
use rules::*;
pub(crate) use rules::preclick_time_ms;
pub(crate) use types::{BallState, InputAckState, PassPhase, PreclickContext};
use types::*;
pub use types::{BallTelemetryDto, FeatureActivity};

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/auto_parry/tests/mod.rs"]
pub(crate) mod tests;
