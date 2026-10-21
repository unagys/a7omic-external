use super::*;

impl UniversalEngine {
    pub(crate) fn with_auth(auth: AuthService) -> Self {

        Self::with_input(WindowsInput::with_auth(auth))

    }

    pub(crate) fn release_input(&mut self) {

        disarm_mouse_hook();
        while next_mouse_event().is_some() {}
        self.input.release(ParryType::Mouse, 0);

    }

    pub fn clear_input(&mut self) {

        self.release_input();
        self.clear_aim_lock();

        self.silent_target = None;
        self.silent_transaction = None;
        self.silent_restore_blocked = false;
        self.reacquire_blocked = false;

        self.trigger_target = None;
        self.trigger_started = None;
        self.trigger_fired = None;
        self.last_click = None;
        self.aimbot_backoff_until = None;
        self.trigger_backoff_until = None;

        self.v2_activation_epoch = 0;
        self.v2_was_active = false;

        self.mouse_remainder = Vec2::default();
        self.last_aim_update = None;
        self.shake_offset = Vec2::default();

        self.targeting_v2.reset(ResetReason::InputLost);
        self.dispatcher_v2.reset();
        self.combat_frame_v2 = None;

        self.widgets.clear();
        self.state = UniversalStateDto::default();

    }

    pub(crate) fn emergency_restore_v2(&mut self, players: &[PlayerData], process: &TargetProcess) -> DispatchReceipt {

        let now_qpc = Instant::now().saturating_duration_since(self.started);
        let mut backend = RuntimeDispatchBackend {
            process,
            input: &mut self.input,
            settings_revision: 0,
            now_qpc,
        };
        self.dispatcher_v2.emergency_restore(players, &mut backend)

    }

    pub fn reset_profile(&mut self) {

        let auth = self.input.auth();
        self.clear_input();
        *self = Self::with_auth(auth);

    }
}
