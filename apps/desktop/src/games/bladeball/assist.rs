#![allow(non_upper_case_globals)]

mod audio;
mod decision;
mod dispatch;
mod hotbar;
mod presentation;
mod signals;
mod types;

use std::sync::Arc;
use std::time::Instant;

use crate::auth_services::AuthService;
use crate::games::bladeball::auto_parry::BallTelemetryDto;
#[cfg(test)]
use crate::games::bladeball::auto_parry::timing;
use crate::services::input::output::{self, InputSink};
#[cfg(test)]
use crate::services::input::output::{InputDispatchReceipt, InputRequest};
use crate::process::ProcessIo;
use crate::settings::AssistSettings;
#[cfg(test)]
use crate::shared::frame::DrawCommand;

use audio::AudioWorker;
use decision::{PassWatch, decision};
#[cfg(test)]
use decision::input_clear;
use hotbar::{CooldownSample, HotbarWorker, block_ready};

pub use types::{AssistState, Cue};
pub(crate) use decision::{cue_deadline, same_threat};
pub(crate) use presentation::draw;
pub(crate) use presentation::{draw_detection, draw_flash};

type Scope = (usize, usize);

#[cfg(test)]
use std::sync::atomic::Ordering;
#[cfg(test)]
use std::time::Duration;
#[cfg(test)]
use crate::offsets;
#[cfg(test)]
use audio::{AudioMailbox, wav};
#[cfg(test)]
use hotbar::{HotbarCache, HotbarIo, ReaderMailbox};

#[derive(Default)]
pub(crate) struct AssistService {
    reader: Option<HotbarWorker>,
    signals: Option<signals::SignalWorker>,
    detection: signals::Detection,
    audio: Option<AudioWorker>,
    input: Option<Box<dyn InputSink + Send>>,
    sample: Option<CooldownSample>,
    pub(crate) state: AssistState,
    threat: Option<(Scope, String, u64)>,
    pass: PassWatch,
    zero_failures: u8,
    cue_mode: Option<crate::settings::AssistCueMode>,
    sounds: u8,
    sound_pending: bool,
    active: bool,
    pub(crate) refresh_hz: f32,
    target_hwnd: usize,
}

impl AssistService {
    pub(crate) fn reset(&mut self) {

        self.cancel();
        self.threat = None;
        self.pass = PassWatch::default();
        self.zero_failures = 0;
        self.cue_mode = None;
        self.sounds = 0;
        self.state = AssistState::default();

    }

    pub(crate) fn start(&mut self, process: Box<dyn ProcessIo>, auth: AuthService, hwnd: usize) -> Result<(), String> {

        self.reset();
        self.reader = Some(HotbarWorker::start(process)?);
        self.input = Some(Box::new(output::WindowsInput::with_auth(auth)));
        self.target_hwnd = hwnd;
        match AudioWorker::start() {

            Ok(audio) => self.audio = Some(audio),
            Err(error) => self.state.audio_error = Some(error),

        }
        Ok(())

    }

    pub(crate) fn track(&mut self, scope: Scope, ball: &BallTelemetryDto) -> u64 {

        self.pass.observe(scope, ball)

    }

    pub(crate) fn start_signals(&mut self, process: Box<dyn ProcessIo>) -> Result<(), String> {

        self.signals = Some(signals::SignalWorker::start(process)?);
        Ok(())

    }

    pub(crate) fn cancel(&mut self) {

        if self.active {

            if let Some(reader) = &mut self.reader {
                reader.cancel();
            }
            if let Some(audio) = &self.audio {
                audio.cancel();
            }
            if let Some(signals) = &mut self.signals {
                signals.cancel();
            }

        }
        self.active = false;
        self.sound_pending = false;
        self.sample = None;
        self.state.status = Cue::Idle;
        self.detection.clear(&mut self.state);

    }

    pub(crate) fn observe(
        &mut self,
        scope: Scope,
        ball: &mut BallTelemetryDto,
        settings: &AssistSettings,
        threat_id: Option<u64>,
        now: Instant,
    ) -> Option<u16> {

        let cue_changed = self.cue_mode.is_some_and(|mode| mode != settings.cue_mode);
        self.cue_mode = Some(settings.cue_mode);
        if scope.0 == 0 || scope.1 == 0 || !ball.local_alive {

            self.cancel();
            return None;

        }
        let threat = ball
            .ball_id
            .clone()
            .filter(|_| ball.real_ball && ball.snapshot_consistent)
            .map(|id| (scope, id, ball.pass_generation));
        let new_threat = threat.is_some() && self.threat != threat;
        if new_threat {

            self.threat = threat;
            self.sounds = 0;
            self.zero_failures = 0;
            self.state.rescue_result.clear();
            if let Some(audio) = &self.audio {
                audio.cancel();
            }
            self.sound_pending = false;

        }
        if !settings.cooldown_protection
            && settings.cue_mode == crate::settings::AssistCueMode::Off
            && !settings.singularity_detection
            && !settings.dribble_detection
        {

            self.cancel();
            return None;

        }
        self.active = true;
        self.sample = if settings.cooldown_protection
            || settings.cue_mode != crate::settings::AssistCueMode::Off
            || (settings.singularity_detection
                && settings.singularity_response == crate::settings::SingularityResponse::AutoParry)
        {
            self.reader.as_mut().and_then(|reader| reader.request(scope, now))
        } else {

            if let Some(reader) = &mut self.reader
                && reader.scope.is_some()
            {
                reader.cancel();
            }
            None

        };
        if let Some(sample) = &self.sample {

            ball.block_cooldown_known = sample.block_value >= block_ready || sample.remaining(now).is_some();
            ball.block_cooldown_active = sample.block_value < block_ready;
            ball.block_cooldown_remaining_ms = sample.remaining(now);
            ball.cooldown_rescue_key = sample.key;
            ball.ability_cooldown_component = sample.ability_ready.map(|ready| if ready { 0.5 } else { -0.5 });

        } else {

            ball.block_cooldown_known = false;
            ball.block_cooldown_remaining_ms = None;
            ball.cooldown_rescue_key = None;

        }
        let frame_ms = self.frame_ms().unwrap_or_default();
        let (status, candidate, reason) =
            decision(ball, settings, self.sample.as_ref().and_then(|sample| sample.ability_ready), frame_ms);
        self.state.status = if self.state.rescue_result == "submitted" && status == Cue::Cooldown {
            Cue::Ability
        } else {
            status
        };
        self.state.reason = reason.into();
        self.state.tti_ms = ball.conservative_tti_ms;
        self.state.cooldown_ms = ball.block_cooldown_remaining_ms;
        self.state.deadline_ms = ball.send_deadline_ms;
        self.state.hard_lead_ms = ball.required_lead_ms;
        self.state.ability_key = ball.cooldown_rescue_key;
        self.state.ability_ready = self.sample.as_ref().and_then(|sample| sample.ability_ready);
        self.state.threat_id = threat_id;
        self.state.updated_at_ms = crate::shared::time::unix_ms();
        if let Some(audio) = &self.audio
            && let Some(state) = audio.mailbox.state.try_lock()
        {
            self.state.audio_error = state.error.clone();
        }
        if self.sound_pending
            && (!settings.cue_mode.sound()
                || settings.sound_volume == 0
                || !matches!(self.state.status, Cue::Prepare | Cue::Parry | Cue::Ability))
        {

            if let Some(audio) = &self.audio {
                audio.cancel();
            }
            self.sound_pending = false;

        }
        if cue_changed && !new_threat {
            self.sounds |= match self.state.status {

                Cue::Prepare => 1,
                Cue::Parry => 3,
                Cue::Ability => 4,
                _ => 0,

            };
        }
        self.sound(self.state.status, settings, frame_ms);
        candidate.filter(|_| {
            !matches!(self.state.rescue_result.as_str(), "submitted" | "unknown")
                && self.zero_failures <= crate::games::bladeball::combat::action_ledger::max_not_inserted_retries
        })

    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn observe_detection(
        &mut self,
        scope: Scope,
        workspace: usize,
        alive: usize,
        players: Arc<[crate::services::players::PlayerSnapshot]>,
        ball: &BallTelemetryDto,
        settings: &AssistSettings,
        now: Instant,
    ) {

        if !self.active || scope.0 == 0 || scope.1 == 0 || !ball.local_alive {

            self.detection.clear(&mut self.state);
            return;

        }
        if !settings.singularity_detection && !settings.dribble_detection {

            if let Some(signals) = &mut self.signals {
                signals.cancel();
            }
            self.detection.clear(&mut self.state);
            return;

        }
        let warning = self.detection.observe(
            self.signals.as_mut(),
            scope,
            workspace,
            alive,
            players,
            ball,
            settings,
            &mut self.state,
            now,
        );
        if warning
            && settings.singularity_response == crate::settings::SingularityResponse::Sound
            && settings.sound_volume > 0
            && let Some(audio) = &self.audio
            && let Some(frame) = self.frame_ms()
        {
            audio.send(Cue::Singularity, settings.sound_volume, frame);
        }

    }

    pub(crate) fn singularity_parry(&self, ball: &BallTelemetryDto) -> bool {

        self.active && self.detection.parry(ball, crate::shared::time::unix_ms())

    }

    pub(crate) fn dribble_motion(&self) -> Vec<(crate::services::players::PlayerKey, usize)> {

        if !self.active || crate::shared::time::unix_ms().saturating_sub(self.state.detection_at_ms) > 50 {
            return Vec::new();
        }
        self.state
            .dribblers
            .iter()
            .map(|player| (
                crate::services::players::PlayerKey { player_address: player.player_address, generation: player.generation },
                player.character_address,
            ))
            .collect()

    }

    fn sound(&mut self, cue: Cue, settings: &AssistSettings, frame_ms: f32) {

        let bit = match cue {

            Cue::Prepare => 1,
            Cue::Parry => 2,
            Cue::Ability => 4,
            _ => return,

        };
        if self.sounds & bit != 0 {
            return;
        }
        self.sounds |= if cue == Cue::Parry { bit | 1 } else { bit };
        if settings.cue_mode.sound()
            && settings.sound_volume > 0
            && let Some(audio) = &self.audio
        {
            self.sound_pending = audio.send(cue, settings.sound_volume, frame_ms);
        }

    }

    fn frame_ms(&self) -> Option<f32> {

        (self.refresh_hz.is_finite() && self.refresh_hz > 0.0).then_some(1000.0 / self.refresh_hz)

    }

    pub(crate) fn submitted(&mut self, settings: &AssistSettings) {

        if let Some(frame) = self.frame_ms() {
            self.sound(Cue::Ability, settings, frame);
        }

    }
}
#[cfg(test)]
#[path = "../../../tests/unit/games/bladeball/assist.rs"]
mod tests;
