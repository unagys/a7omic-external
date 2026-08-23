use super::*;

impl UniversalEngine {
    pub(crate) fn with_auth(auth: AuthService) -> Self {
        Self {
            input: WindowsInput::with_auth(auth),
            ..Self::default()
        }
    }

    pub fn clear_input(&mut self) {
        self.sticky_target = None;
        self.reacquire_blocked = false;
        self.trigger_target = None;
        self.trigger_started = None;
        self.trigger_fired = None;
        self.last_click = None;
        self.aimbot_backoff_until = None;
        self.trigger_backoff_until = None;
        self.mouse_remainder = Vec2::default();
        self.shake_offset = Vec2::default();
        self.state = UniversalStateDto::default();
    }

    pub fn reset_profile(&mut self) {
        let auth = self.input.auth();
        self.clear_input();
        *self = Self::with_auth(auth);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update(
        &mut self,
        players: &[PlayerData],
        local_position: Vec3,
        matrix: Mat4,
        bounds: WindowBounds,
        crosshair: Vec2,
        camera: Option<CameraAccess<'_>>,
        settings: &UniversalSettings,
        activity: UniversalActivity,
        input_allowed: bool,
        now: Instant,
    ) -> UniversalStateDto {
        self.part_sequence = self.part_sequence.wrapping_add(1).max(1);
        self.state = UniversalStateDto {
            active: activity.aimbot || activity.triggerbot || settings.esp.enabled,
            input_allowed,
            wallcheck_supported: false,
            aimbot_active: activity.aimbot,
            triggerbot_active: activity.triggerbot,
            esp_status: if settings.esp.enabled {
                "ready".to_string()
            } else {
                "disabled".to_string()
            },
            updated_at_ms: unix_ms(),
            ..Default::default()
        };
        self.update_aimbot(
            players,
            local_position,
            matrix,
            bounds,
            crosshair,
            camera,
            &settings.aimbot,
            activity.aimbot,
            activity.aimbot_prediction,
            activity.aimbot_shake,
            input_allowed,
            now,
            self.part_sequence,
        );
        self.update_triggerbot(
            players,
            local_position,
            matrix,
            bounds,
            crosshair,
            &settings.triggerbot,
            activity.triggerbot,
            activity.triggerbot_prediction,
            input_allowed,
            now,
            self.part_sequence ^ 0xA5A5_A5A5_A5A5_A5A5,
        );
        self.state.esp_players = count_esp_players(players, &settings.esp);
        if settings.esp.enabled && settings.esp.wallcheck {
            self.state.esp_status = match settings.esp.wallcheck_action {
                UniversalWallcheckAction::Hide => "wallcheck_unavailable_hidden",
                UniversalWallcheckAction::Color => "wallcheck_unavailable_colored",
            }
            .to_string();
        }
        self.state.clone()
    }
}
