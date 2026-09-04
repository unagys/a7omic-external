mod ability;
mod anti_phantom;
mod anti_phantom_action;
#[path = "auto_parry/__anti_phantom_capture.rs"]
mod anti_phantom_capture;
mod anti_phantom_reader;
mod ball_stats;
mod capture;
#[path = "auto_parry/__capture_error.rs"]
mod capture_error;
mod capture_schema;
mod capture_writer;
mod combat;
mod combat_types;
mod core;
mod curve;
mod decision;
#[path = "auto_parry/__decision_status.rs"]
mod decision_status;
mod input_state;
mod manual;
mod nearest;
mod reader;
mod reader_types;
mod recheck;
mod spam;
mod startup;
mod trigger;
mod worker;

#[cfg(test)]
#[path = "auto_parry/anti_phantom_tests.rs"]
mod anti_phantom_tests;

#[cfg(test)]
#[path = "auto_parry/capture_tests.rs"]
mod capture_tests;

#[cfg(test)]
#[path = "auto_parry/publisher_tests.rs"]
mod publisher_tests;

use std::sync::OnceLock;
use std::time::Instant;

use parking_lot::RwLock;
use serde::Serialize;

use crate::games::game_observer::{GameObserverStart, GameObserverStatusDto};
use crate::games::game_runtime::GameModifierHost;
use crate::settings::{AppSettings, BladeBallSettings};
use crate::settings::{BladeBallAutoCurveMode, BladeBallBallStatsSettings};
use crate::shared::frame::RenderFrame;

use anti_phantom::{AntiPhantomReceipt, AntiPhantomRuntime};
use ball_stats::BallStatsReceipt;
use capture::CaptureRuntime;
use combat_types::CombatReceipt;
use input_state::{InputLifecycleReceipt, InputPhase};
use manual::ManualWorker;
pub(crate) use reader::blade_ball_loaded;
use reader::{__BLADE_BALL_UNIVERSE_ID, ReaderRequest};
use reader_types::BallSource;
pub(crate) use trigger::TriggerParryState;
use worker::AutoParryWorker;

pub(crate) use decision_status::AutoParryDecisionStatus;

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct AutoParryDecisionReceipt {
    pub(crate) anti_phantom: AntiPhantomReceipt,
    pub(crate) auto_spam: CombatReceipt,
    pub(crate) manual_spam: CombatReceipt,
    pub(crate) triggerbot: CombatReceipt,
    pub(crate) ability_triggerbot: CombatReceipt,
    pub(crate) input_lifecycle: InputLifecycleReceipt,
    pub(crate) manual_input_lifecycle: InputLifecycleReceipt,
    pub(crate) ball_stats: BallStatsReceipt,
    pub(crate) sequence: u64,
    pub(crate) target_pid: Option<u32>,
    pub(crate) published_at_unix_ms: u64,
    pub(crate) status: AutoParryDecisionStatus,
    pub(crate) enabled: bool,
    pub(crate) activation_active: bool,
    pub(crate) foreground: bool,
    pub(crate) candidate_count: usize,
    pub(crate) ball: Option<usize>,
    pub(crate) ball_source: Option<BallSource>,
    pub(crate) ball_container: Option<usize>,
    pub(crate) real_ball: Option<bool>,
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
    pub(crate) curve_restored: bool,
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

pub(super) fn publish_decision(mut receipt: AutoParryDecisionReceipt) -> AutoParryDecisionReceipt {
    receipt.published_at_unix_ms = crate::shared::time::unix_ms();
    for combat in [
        &mut receipt.auto_spam,
        &mut receipt.triggerbot,
        &mut receipt.ability_triggerbot,
    ] {
        combat.target_pid = receipt.target_pid;
        combat.published_at_unix_ms = receipt.published_at_unix_ms;
    }
    let mut current = decision_state().write();
    receipt.anti_phantom = current.anti_phantom.clone();
    receipt.manual_spam = current.manual_spam.clone();
    receipt.manual_input_lifecycle = current.manual_input_lifecycle.clone();
    if current.input_lifecycle.accepts(&receipt.input_lifecycle) {
        *current = receipt.clone();
    }
    receipt
}

pub(super) fn publish_anti_phantom(receipt: AntiPhantomReceipt) {
    let mut current = decision_state().write();
    if current
        .anti_phantom
        .input_lifecycle
        .accepts(&receipt.input_lifecycle)
    {
        current.anti_phantom = receipt;
    }
}

pub(super) fn publish_ball_stats(owner: u64, receipt: BallStatsReceipt) {
    let mut current = decision_state().write();
    if ball_stats_owner_accepted(current.input_lifecycle.owner, owner) {
        current.ball_stats = receipt;
    }
}

fn ball_stats_owner_accepted(current: u64, next: u64) -> bool {
    next >= current
}

pub(super) fn publish_manual(
    target_pid: u32,
    mut receipt: CombatReceipt,
    lifecycle: InputLifecycleReceipt,
) {
    receipt.target_pid = Some(target_pid);
    receipt.published_at_unix_ms = crate::shared::time::unix_ms();
    let mut current = decision_state().write();
    if !current.manual_input_lifecycle.accepts(&lifecycle) {
        return;
    }
    current.manual_spam = receipt;
    current.manual_input_lifecycle = lifecycle;
}

#[allow(dead_code)]
pub(crate) fn decision_receipt() -> AutoParryDecisionReceipt {
    decision_state().read().clone()
}

pub(crate) fn combat_receipt() -> impl Serialize {
    capture_schema::DecisionRecord::from(&decision_receipt())
}

#[derive(Default)]
pub(crate) struct AutoParryRuntime {
    startup: startup::Startup,
    anti_phantom: Option<AntiPhantomRuntime>,
    worker: Option<AutoParryWorker>,
    manual: Option<ManualWorker>,
    capture: CaptureRuntime,
}

impl AutoParryRuntime {
    pub(crate) fn update(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &AppSettings,
        _now: Instant,
    ) -> Result<(), String> {
        self.capture.poll();
        let request = ReaderRequest {
            data_model: host.data_model(),
            workspace: host.workspace(),
        };
        let capture_active = self.capture.is_active();
        if let Err(error) = self.start_workers(host, &settings.blade_ball, capture_active) {
            self.suspend();
            return Err(error);
        }
        if let Some(manual) = self.manual.as_ref() {
            manual.request(
                request,
                settings.blade_ball.manual_spam.clone(),
                !capture_active,
            );
        }
        if let Some(worker) = self.worker.as_ref() {
            let publisher = self
                .input_quiescence()
                .0
                .then(|| self.capture.publisher())
                .flatten();
            worker.request(
                request,
                settings.blade_ball.clone(),
                (settings.blade_ball.auto_parry.enabled
                    || settings.blade_ball.auto_spam.binding.enabled
                    || settings.blade_ball.triggerbot.binding.enabled
                    || settings.blade_ball.ability_triggerbot.binding.enabled)
                    && !capture_active,
                publisher,
            );
        }
        let anti_settings = &settings.blade_ball.auto_parry.anti_phantom;
        if capture_active {
            if let Some(anti_phantom) = self.anti_phantom.as_mut() {
                anti_phantom.disable();
            }
            return Ok(());
        }
        if let Some(anti_phantom) = self.anti_phantom.as_mut() {
            if anti_settings.binding.enabled {
                anti_phantom.update(request, anti_settings);
            } else {
                anti_phantom.disable();
            }
        }
        Ok(())
    }

    pub(crate) fn suspend(&mut self) {
        self.capture.poll();
        if let Some(manual) = self.manual.as_ref() {
            manual.suspend();
        }
        if let Some(worker) = self.worker.as_ref() {
            worker.suspend(
                self.input_quiescence()
                    .0
                    .then(|| self.capture.publisher())
                    .flatten(),
            );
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
        if !observer_universe_accepted(start.provenance.universe_id) {
            return Err("game observer requires Blade Ball universe 4777817887".to_string());
        }
        self.capture.start(start)?;
        if let Some(manual) = self.manual.as_ref() {
            manual.suspend();
        }
        if let Some(worker) = self.worker.as_ref() {
            worker.suspend(None);
        }
        if let Some(anti_phantom) = self.anti_phantom.as_mut() {
            anti_phantom.disable();
        }
        Ok(self.observer_status())
    }

    pub(crate) fn quiesce_input(&mut self) -> Result<bool, String> {
        self.suspend();
        let (ready, error) = self.input_quiescence();
        error.map_or(Ok(ready), Err)
    }

    pub(crate) fn suspend_input(&mut self) -> Result<(), String> {

        self.suspend();
        input_release_error(self.input_quiescence())

    }

    pub(crate) fn leave_universe(&mut self) -> Result<(), String> {

        self.capture.poll();
        if self.capture.is_active() {
            self.capture.stop(false)?;
        }
        self.suspend_input()

    }

    pub(crate) fn stop_observer(&mut self) -> Result<GameObserverStatusDto, String> {
        self.capture.stop(true)?;
        Ok(self.observer_status())
    }

    pub(crate) fn observer_status(&self) -> GameObserverStatusDto {
        let mut status = self.capture.status();
        (status.input_quiescent, status.input_error) = self.input_quiescence();
        status.accepting &= status.input_quiescent;
        status
    }

    pub(crate) fn input_quiescence(&self) -> (bool, Option<String>) {
        let parry = self
            .worker
            .as_ref()
            .map(AutoParryWorker::input_receipt)
            .unwrap_or_default();
        let manual = self
            .manual
            .as_ref()
            .map(ManualWorker::input_receipt)
            .unwrap_or_default();
        let anti_phantom = self
            .anti_phantom
            .as_ref()
            .map(AntiPhantomRuntime::input_receipt)
            .unwrap_or_default();
        (
            parry.phase == InputPhase::Quiescent
                && manual.phase == InputPhase::Quiescent
                && anti_phantom.phase == InputPhase::Quiescent,
            parry.error.or(manual.error).or(anti_phantom.error),
        )
    }

    pub(crate) fn demand(&self, settings: &BladeBallSettings) -> bool {
        self.capture.is_active()
            || settings.auto_parry.enabled
            || settings.auto_parry.anti_phantom.binding.enabled
            || settings.auto_spam.binding.enabled
            || settings.manual_spam.binding.enabled
            || settings.triggerbot.binding.enabled
            || settings.ability_triggerbot.binding.enabled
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

fn observer_universe_accepted(universe_id: Option<u64>) -> bool {
    universe_id == Some(__BLADE_BALL_UNIVERSE_ID)
}

fn input_release_error((_, error): (bool, Option<String>)) -> Result<(), String> {

    error.map_or(Ok(()), Err)

}
