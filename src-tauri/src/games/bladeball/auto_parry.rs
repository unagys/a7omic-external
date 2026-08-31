mod ability;
mod anti_phantom;
mod anti_phantom_action;
mod anti_phantom_reader;
mod ball_stats;
mod binding;
mod capture;
mod capture_schema;
mod capture_writer;
mod core;
mod curve;
mod decision;
mod reader;
mod reader_types;
mod recheck;
mod worker;

#[cfg(test)]
#[path = "auto_parry/anti_phantom_tests.rs"]
mod anti_phantom_tests;

#[cfg(test)]
#[path = "auto_parry/capture_tests.rs"]
mod capture_tests;

use std::sync::OnceLock;
use std::time::Instant;

use parking_lot::RwLock;
use serde::Serialize;

use crate::games::game_observer::{GameObserverStart, GameObserverStatusDto};
use crate::games::game_runtime::GameModifierHost;
use crate::settings::{
    AppSettings, BladeBallAutoCurveMode, BladeBallAutoParrySettings, BladeBallBallStatsSettings,
};
use crate::shared::frame::RenderFrame;

use anti_phantom::{AntiPhantomReceipt, AntiPhantomRuntime};
use ball_stats::BallStatsReceipt;
use capture::CaptureRuntime;
use reader_types::ReaderRequest;
use worker::AutoParryWorker;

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
    CurveInverseFailed,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct AutoParryDecisionReceipt {
    pub(crate) anti_phantom: AntiPhantomReceipt,
    pub(crate) ball_stats: BallStatsReceipt,
    pub(crate) sequence: u64,
    pub(crate) status: AutoParryDecisionStatus,
    pub(crate) enabled: bool,
    pub(crate) activation_active: bool,
    pub(crate) foreground: bool,
    pub(crate) candidate_count: usize,
    pub(crate) ball: Option<usize>,
    pub(crate) real_ball: Option<bool>,
    pub(crate) pulsed: Option<bool>,
    pub(crate) raw_target: Option<String>,
    pub(crate) local_player: Option<String>,
    pub(crate) local_target: bool,
    pub(crate) singularity_check_active: bool,
    pub(crate) singularity_active: Option<bool>,
    pub(crate) ability_cache_ready: bool,
    pub(crate) tornado_present: bool,
    pub(crate) aerodynamic_detection_active: bool,
    pub(crate) aerodynamic_active: Option<bool>,
    pub(crate) aerodynamic_protected: bool,
    pub(crate) cooldown_protection_active: bool,
    pub(crate) cooldown_active: Option<bool>,
    pub(crate) dot_protection: bool,
    pub(crate) stationary_ball_protection: bool,
    pub(crate) stationary_ball_bypass: bool,
    pub(crate) randomized_curve_multiplier: bool,
    pub(crate) auto_curve_active: bool,
    pub(crate) effective_curve_mode: Option<BladeBallAutoCurveMode>,
    pub(crate) curve_x: Option<i32>,
    pub(crate) curve_y: Option<i32>,
    pub(crate) curve_moved: bool,
    pub(crate) curve_wait_ns: Option<u64>,
    pub(crate) curve_inverse_inserted: bool,
    pub(crate) curve_error: Option<String>,
    pub(crate) speed: Option<f32>,
    pub(crate) distance: Option<f32>,
    pub(crate) approach_dot: Option<f32>,
    pub(crate) curve_multiplier: Option<f32>,
    pub(crate) trigger_distance: Option<f32>,
    pub(crate) curve_rejected: bool,
    pub(crate) valid_decision: bool,
    pub(crate) input_kind: Option<String>,
    pub(crate) input_dispatched: bool,
    pub(crate) error: Option<String>,
}

static __DECISION: OnceLock<RwLock<AutoParryDecisionReceipt>> = OnceLock::new();

fn decision_state() -> &'static RwLock<AutoParryDecisionReceipt> {
    __DECISION.get_or_init(|| RwLock::new(AutoParryDecisionReceipt::default()))
}

pub(super) fn publish_decision(mut receipt: AutoParryDecisionReceipt) {
    let mut current = decision_state().write();
    receipt.anti_phantom = current.anti_phantom.clone();
    *current = receipt;
}

pub(super) fn publish_anti_phantom(receipt: AntiPhantomReceipt) {
    decision_state().write().anti_phantom = receipt;
}

pub(super) fn publish_ball_stats(receipt: BallStatsReceipt) {
    decision_state().write().ball_stats = receipt;
}

#[allow(dead_code)]
pub(crate) fn decision_receipt() -> AutoParryDecisionReceipt {
    decision_state().read().clone()
}

#[derive(Default)]
pub(crate) struct AutoParryRuntime {
    anti_phantom: Option<AntiPhantomRuntime>,
    worker: Option<AutoParryWorker>,
    capture: CaptureRuntime,
}

impl AutoParryRuntime {
    pub(crate) fn update(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &AppSettings,
        _now: Instant,
    ) -> Result<(), String> {
        let request = ReaderRequest {
            data_model: host.data_model(),
            workspace: host.workspace(),
        };
        let capture_active = self.capture.is_active();
        if self.worker.is_none() {
            self.worker = Some(AutoParryWorker::spawn(
                host.clone_reader()?,
                host.clone_reader()?,
            )?);
        }
        if let Some(worker) = self.worker.as_ref() {
            worker.request(
                request,
                settings.blade_ball.auto_parry.clone(),
                settings.blade_ball.ball_stats.clone(),
                settings.blade_ball.auto_parry.enabled && !capture_active,
                self.capture.publisher(),
            );
        }
        let anti_settings = &settings.blade_ball.auto_parry.anti_phantom;
        if capture_active {
            if let Some(anti_phantom) = self.anti_phantom.as_mut() {
                anti_phantom.disable();
            }
            return Ok(());
        }
        if anti_settings.binding.enabled && self.anti_phantom.is_none() {
            self.anti_phantom = Some(AntiPhantomRuntime::spawn(
                host.clone_reader()?,
                host.clone_reader()?,
            )?);
        }
        if let Some(anti_phantom) = self.anti_phantom.as_mut() {
            if anti_settings.binding.enabled {
                anti_phantom.update(host.process(), request, anti_settings);
            } else {
                anti_phantom.disable();
            }
        }
        Ok(())
    }

    pub(crate) fn suspend(&mut self) {
        if let Some(worker) = self.worker.as_ref() {
            worker.suspend(self.capture.publisher());
        }
        if let Some(anti_phantom) = self.anti_phantom.as_mut() {
            if self.capture.is_active() {
                anti_phantom.disable();
            } else {
                anti_phantom.suspend();
            }
        }
    }

    pub(crate) fn start_observer(
        &mut self,
        start: GameObserverStart,
    ) -> Result<GameObserverStatusDto, String> {
        let status = self.capture.start(start)?;
        if let Some(worker) = self.worker.as_ref() {
            worker.suspend(self.capture.publisher());
        }
        if let Some(anti_phantom) = self.anti_phantom.as_mut() {
            anti_phantom.disable();
        }
        Ok(status)
    }

    pub(crate) fn stop_observer(&mut self) -> Result<GameObserverStatusDto, String> {
        self.capture.stop(true)
    }

    pub(crate) fn observer_status(&self) -> GameObserverStatusDto {
        self.capture.status()
    }

    pub(crate) fn demand(&self, settings: &BladeBallAutoParrySettings) -> bool {
        self.capture.is_active() || settings.enabled || settings.anti_phantom.binding.enabled
    }

    #[allow(dead_code)]
    pub(crate) fn ball_stats_demand(&self, settings: &BladeBallBallStatsSettings) -> bool {
        settings.any_enabled()
    }

    #[allow(dead_code)]
    pub(crate) fn draw_ball_stats(
        &self,
        frame: &mut RenderFrame,
        settings: &BladeBallBallStatsSettings,
    ) {
        ball_stats::draw_frame(frame, &decision_receipt().ball_stats, settings);
    }
}
