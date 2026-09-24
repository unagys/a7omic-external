pub(super) struct InputDispatcher {
    pub(super) service: BallService,
    pub(super) now: Instant,
    pub(super) backoff_until: Option<Instant>,
    pub(super) config: Option<(ParryType, u16)>,
    pub(super) guard: Option<std::sync::Arc<dyn Fn() -> bool + Send + Sync>>,
    pub(super) revision: Option<u64>,
}

impl Default for InputDispatcher {
    fn default() -> Self {
        Self::with_auth(AuthService::new(AuthControl::default()))
    }
}

impl InputDispatcher {
    pub(super) fn with_auth(auth: AuthService) -> Self {
        Self {
            service: BallService::new(auth),
            now: Instant::now(),
            backoff_until: None,
            config: None,
            guard: None,
            revision: None,
        }
    }

    #[cfg(test)]
    pub(super) fn with_sink(sink: Box<dyn InputSink>, now: Instant) -> Self {
        Self {
            service: BallService::with_input(sink),
            now,
            backoff_until: None,
            config: None,
            guard: None,
            revision: None,
        }
    }

    pub(super) fn begin_tick(&mut self, now: Instant) -> Option<String> {
        self.now = now;
        if self
            .backoff_until
            .is_some_and(|backoff_until| now >= backoff_until)
        {
            self.backoff_until = None;
        }
        self.service.take_error().map(|error| self.fail(error))
    }

    pub(super) fn sync_config(&mut self, parry_type: ParryType, key: u16) -> bool {
        let next = (parry_type, key);
        if self.config == Some(next) {
            return false;
        }
        let changed = self.config.is_some();
        if let Some((old_type, old_key)) = self.config {
            self.service.release(old_type, old_key);
        }
        self.config = Some(next);
        self.backoff_until = None;
        changed
    }

    pub(super) fn blocked(&self) -> bool {
        self.backoff_until
            .is_some_and(|backoff_until| self.now < backoff_until)
    }

    pub(super) fn clear(&mut self) {
        if let Some((parry_type, key)) = self.config {
            self.service.release(parry_type, key);
        }
        self.backoff_until = None;
    }

    pub(super) fn invalidate_config(&mut self) {
        self.clear();
        self.config = None;
    }

    pub(super) fn fail(&mut self, error: String) -> String {
        self.backoff_until = Some(self.now + __INPUT_BACKOFF);
        error
    }

    pub(super) fn auth(&self) -> AuthService {
        self.service.auth()
    }

    pub(super) fn connection(&self) -> BallConnection {
        self.service.connection()
    }

    pub(super) fn observe_ball(&self, telemetry: &BallTelemetryDto) {
        self.service.observe(telemetry);
    }
}

impl Drop for InputDispatcher {
    fn drop(&mut self) {
        self.clear();
    }
}

impl InputSink for InputDispatcher {
    fn diagnostics(&mut self) -> crate::games::bladeball::auto_parry::InputDiagnostics {
        self.service.diagnostics()
    }
    fn send_input(&mut self, request: InputRequest) -> Result<InputDispatchReceipt, String> {
        if self.guard.as_ref().is_some_and(|current| !current()) {
            self.clear();
            return Ok(InputDispatchReceipt::Cancelled);
        }
        if self.blocked() {
            return Err("input backoff active".to_string());
        }
        self.service
            .send_input(request)
            .map_err(|error| self.fail(error))
    }

    fn release(&mut self, parry_type: ParryType, key: u16) {
        self.service.release(parry_type, key);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CombatConfig {
    pub(super) logic_mode: CombatLogicMode,
    pub(super) game_parry_key: u16,
    pub(super) auto_parry_type: ParryType,
    pub(super) kill_pre_parry: bool,
    pub(super) kill_pre_parry_minimum_speed: f32,
    pub(super) triggerbot_type: ParryType,
    pub(super) auto_spam_type: ParryType,
    pub(super) manual_spam_type: ParryType,
    pub(super) auto_spam_rps: u16,
    pub(super) manual_spam_cps: u16,
    pub(super) triggerbot_reaction_ms: u16,
    pub(super) triggerbot_min_reaction_ms: u16,
    pub(super) triggerbot_max_reaction_ms: u16,
    pub(super) triggerbot_randomized: bool,
    pub(super) triggerbot_no_click_on_spawn: bool,
    pub(super) triggerbot_minimum_speed: f32,
    pub(super) ability_triggerbot_reaction_ms: u16,
    pub(super) ability_triggerbot_min_reaction_ms: u16,
    pub(super) ability_triggerbot_max_reaction_ms: u16,
    pub(super) ability_triggerbot_randomized: bool,
    pub(super) ability_triggerbot_no_click_on_spawn: bool,
    pub(super) ability_triggerbot_minimum_speed: f32,
}

impl CombatConfig {
    pub(super) fn from_settings(settings: &AppSettings) -> Self {
        Self {
            logic_mode: settings.combat_logic_mode,
            game_parry_key: settings.auto_parry.game_parry_key,
            auto_parry_type: settings.auto_parry.parry_type,
            kill_pre_parry: settings.auto_parry.kill_pre_parry,
            kill_pre_parry_minimum_speed: settings.auto_parry.kill_pre_parry_minimum_speed,
            triggerbot_type: settings.triggerbot.parry_type,
            auto_spam_type: settings.auto_spam.parry_type,
            manual_spam_type: settings.manual_spam.parry_type,
            auto_spam_rps: settings.auto_spam.rps,
            manual_spam_cps: settings.manual_spam.target_cps,
            triggerbot_reaction_ms: settings.triggerbot.reaction_time_ms,
            triggerbot_min_reaction_ms: settings.triggerbot.min_reaction_time_ms,
            triggerbot_max_reaction_ms: settings.triggerbot.max_reaction_time_ms,
            triggerbot_randomized: settings.triggerbot.randomized_reaction_time,
            triggerbot_no_click_on_spawn: settings.triggerbot.no_click_on_spawn,
            triggerbot_minimum_speed: settings.triggerbot.minimum_speed,
            ability_triggerbot_reaction_ms: settings.ability_triggerbot.reaction_time_ms,
            ability_triggerbot_min_reaction_ms: settings.ability_triggerbot.min_reaction_time_ms,
            ability_triggerbot_max_reaction_ms: settings.ability_triggerbot.max_reaction_time_ms,
            ability_triggerbot_randomized: settings.ability_triggerbot.randomized_reaction_time,
            ability_triggerbot_no_click_on_spawn: settings.ability_triggerbot.no_click_on_spawn,
            ability_triggerbot_minimum_speed: settings.ability_triggerbot.minimum_speed,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct ClashRescue {
    pub(super) generation: Option<u64>,
    pub(super) action_at: Option<Instant>,
    pub(super) seeded: bool,
    pub(super) completed_generation: Option<u64>,
}

#[derive(Default)]
pub struct CombatEngine {
    pub(super) auto_parry: AutoParryEngine,
    pub(super) input: InputDispatcher,
    pub(super) triggerbot: TriggerLatch,
    pub(super) ability_triggerbot: TriggerLatch,
    pub(super) manual_spam: ManualPulseAccumulator,
    pub(super) auto_spam: PulseAccumulator,
    pub(super) manual_rate: RateMeter,
    pub(super) auto_rate: RateMeter,
    pub(super) clash_rescue: ClashRescue,
    pub(super) clash_until: Option<Instant>,
    pub(super) recent_parries: VecDeque<Instant>,
    pub(super) source_spam: SourceSpamState,
    pub(super) cursor_clash: CursorClash,
    pub(super) rally: RallyTracker,
    pub(super) action_ledger: ActionLedger,
    pub(super) kill_pre_parry: KillPreParry,
    pub(super) preparry: Preparry,
    pub(super) slashes_fury: SlashesFurySpam,
    pub(super) last_auto_spam_dispatch_generation: Option<u64>,
    pub(super) anti_phantom_latched: bool,
    pub(super) anti_phantom_pending_generation: Option<u64>,
    pub(super) operational: bool,
    pub(super) state: CombatStateDto,
    pub(super) config: Option<CombatConfig>,
    pub(super) rng_state: u64,
}

#[derive(Debug)]
pub(crate) enum SingleDispatchOutcome {
    Submitted(InputReceipt),
    Busy,
    Cancelled,
    Rejected(String),
}
use super::*;
