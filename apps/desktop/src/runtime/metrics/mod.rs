#![allow(non_upper_case_globals)]

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use super::alerts::{AlertLevel, PerformanceAlertDto};
use super::system_telemetry::SystemTelemetryDto;
use super::{PresentationWorker, RuntimeCadence, RuntimeOptions, UniversalStateDto, ViewportAnchorMode};
use crate::games::universal::engine::{CombatDropReason, CombatShadowReason};
use crate::settings::UniversalCombatRuntimeMode;
use crate::state::SharedState;

#[path = "types.rs"]
mod types;
mod collector;
mod publish;

pub use types::{OverlayStagesDto, RuntimeLaneDto, RuntimePerfDto, RuntimeTraceEventDto};
pub(super) use collector::{RuntimeLane, RuntimeMetrics};
use publish::{anchor_mode, duration_us, percentile, unix_ms};
pub(super) use publish::{publish_runtime_performance, record_maintenance};
