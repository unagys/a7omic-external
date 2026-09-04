use super::*;

impl UniversalEngine {
    pub(crate) fn with_auth(auth: AuthService) -> Self {
        Self {
            input: WindowsInput::with_auth(auth),
            ..Self::default()
        }
    }

    pub fn clear_input(&mut self) {
        disarm_mouse_hook();
        while next_mouse_event().is_some() {}
        self.input.release_mouse();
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
        self.state = UniversalStateDto::default();
    }

    pub(crate) fn quiesce_input(&mut self, cancel_macro: bool) -> Result<(), String> {
        disarm_mouse_hook();
        if cancel_macro {
            self.session_tools.stop_all(&mut self.input)?;
        } else {
            self.session_tools.stop(&mut self.input)?;
        }
        self.input.quiesce()
    }

    pub(crate) fn emergency_restore_v2(
        &mut self,
        players: &[PlayerData],
        process: &TargetProcess,
    ) -> DispatchReceipt {
        let mut backend = RuntimeDispatchBackend {
            process,
            input: &mut self.input,
            settings_revision: 0,
            started: self.started,
        };
        self.dispatcher_v2.emergency_restore(players, &mut backend)
    }

    pub fn reset_profile(&mut self) {
        let auth = self.input.auth();
        self.clear_input();
        *self = Self::with_auth(auth);
    }
}
