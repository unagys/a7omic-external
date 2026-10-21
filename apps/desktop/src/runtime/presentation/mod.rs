#![allow(non_upper_case_globals)]

use super::*;

const frame_due_tolerance: Duration = Duration::from_micros(150);

fn frame_due(now: Instant, last: &mut Instant, interval: Duration) -> bool {

    let deadline = *last + interval;
    if now < deadline && deadline.duration_since(now) > frame_due_tolerance {
        return false;
    }
    *last = if now > deadline && now.duration_since(deadline) > interval {
        now
    } else {
        deadline
    };
    true

}

pub(super) struct PresentationContext<'a> {
    pub(super) app: &'a AppHandle,
    pub(super) state: &'a SharedState,
    pub(super) active: &'a mut EngineSession,
    pub(super) active_game: &'a mut Option<Box<dyn GameRuntime>>,

    pub(super) capabilities: GameCapabilities,
    pub(super) combat_settings: &'a AppSettings,
    pub(super) ability_esp_active: bool,
    pub(super) sample_players: bool,
    pub(super) game_active: bool,
    pub(super) urgent: bool,
    pub(super) target_focused: bool,

    pub(super) now: Instant,
    pub(super) last_ranked_update: &'a mut Instant,
    pub(super) last_players: &'a mut Instant,
    pub(super) last_player_motion: &'a mut Instant,
    pub(super) last_render: &'a mut Instant,
    pub(super) last_metrics: &'a mut Instant,

    pub(super) renderer: &'a mut Option<PresentationWorker>,
    pub(super) bounds: WindowBounds,
    pub(super) recorder: &'a mut GameplayRecorder,
    pub(super) last_recorder_sample: &'a mut Instant,
    pub(super) last_recorder_emit: &'a mut Instant,

    pub(super) last_telemetry: &'a BallTelemetryDto,
    pub(super) auto_parry_settings: &'a AutoParrySettings,
    pub(super) announced_staff: &'a mut HashSet<String>,

    pub(super) cadence: RuntimeCadence,
    pub(super) game_demand: GameDemand,
    pub(super) runtime_metrics: &'a RuntimeMetrics,
}

mod update;
pub(super) use update::update_presentation;

#[cfg(test)]
#[path = "../../../tests/unit/runtime/presentation/inline_tests.rs"]
mod tests;
