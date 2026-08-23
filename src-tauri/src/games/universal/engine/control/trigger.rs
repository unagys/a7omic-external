use super::*;

impl UniversalEngine {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update_triggerbot(
        &mut self,
        players: &[PlayerData],
        local_position: Vec3,
        matrix: Mat4,
        bounds: WindowBounds,
        crosshair: Vec2,
        settings: &UniversalTriggerbotSettings,
        active: bool,
        prediction_active: bool,
        input_allowed: bool,
        now: Instant,
        part_seed: u64,
    ) {
        if !active {
            self.reset_trigger();
            self.state.triggerbot_status = "disabled".to_string();
            return;
        }
        if settings.wallcheck {
            self.reset_trigger();
            self.state.triggerbot_status = "wallcheck_unavailable".to_string();
            return;
        }

        let mut effective = settings.clone();
        effective.prediction_enabled = prediction_active;
        let selected = players
            .iter()
            .filter_map(|player| {
                project_trigger_target(
                    player,
                    local_position,
                    matrix,
                    bounds,
                    &effective,
                    crosshair,
                    part_seed,
                )
            })
            .filter(|target| target.screen_distance <= settings.threshold)
            .min_by(|left, right| {
                left.screen_distance
                    .total_cmp(&right.screen_distance)
                    .then_with(|| left.player.address.cmp(&right.player.address))
            });
        let Some(selected) = selected else {
            self.reset_trigger();
            self.state.triggerbot_status = "armed".to_string();
            return;
        };

        self.state.triggerbot_target = Some(selected.player.name.clone());
        self.state.triggerbot_prediction_point = Some(selected.predicted_screen);
        if self.trigger_target != Some(selected.player.address) {
            self.trigger_target = Some(selected.player.address);
            self.trigger_started = Some(now);
            self.trigger_fired = None;
        }
        let started = self.trigger_started.get_or_insert(now);
        let elapsed = now.duration_since(*started);
        let delay = Duration::from_millis(u64::from(settings.delay_ms));
        if elapsed < delay {
            self.state.triggerbot_status = "waiting".to_string();
            self.state.triggerbot_pending_ms = Some((delay - elapsed).as_millis() as u64);
            return;
        }
        if self.trigger_fired == Some(selected.player.address) {
            self.state.triggerbot_status = "latched".to_string();
            return;
        }
        if self
            .last_click
            .is_some_and(|last_click| now.duration_since(last_click) < __CLICK_COOLDOWN)
        {
            self.state.triggerbot_status = "cooldown".to_string();
            return;
        }
        if !input_allowed {
            self.state.triggerbot_status = "input_blocked".to_string();
            return;
        }
        if self.trigger_backoff_until.is_some_and(|until| now < until) {
            self.state.triggerbot_status = "input_backoff".to_string();
            return;
        }

        self.click_sequence = self.click_sequence.wrapping_add(1).max(1);
        let roll = hitchance_roll(self.click_sequence, selected.player.address);
        self.state.triggerbot_roll = Some(roll);
        if roll > settings.hitchance {
            self.trigger_fired = Some(selected.player.address);
            self.state.triggerbot_status = "hitchance_miss".to_string();
            return;
        }
        match self.input.send_input(InputRequest::Parry {
            mode: InputMode::Normal,
            parry_type: ParryType::Mouse,
            key: 0,
        }) {
            Ok(InputDispatchReceipt::Parry(receipt)) => {
                self.trigger_fired = Some(selected.player.address);
                self.trigger_backoff_until = None;
                self.last_click = Some(now);
                self.state.triggerbot_status = "fired".to_string();
                self.state.triggerbot_input_result = Some(format!(
                    "sent {}/{} mouse events in {:.2} ms",
                    receipt.sent, receipt.requested, receipt.dispatch_ms,
                ));
            }
            Ok(_) => {
                self.trigger_backoff_until = Some(now + __INPUT_BACKOFF);
                self.state.triggerbot_status = "input_error".to_string();
                self.state.triggerbot_input_result =
                    Some("input dispatcher returned the wrong receipt".to_string());
            }
            Err(error) => {
                self.trigger_backoff_until = Some(now + __INPUT_BACKOFF);
                self.state.triggerbot_status = "input_error".to_string();
                self.state.triggerbot_input_result = Some(error);
            }
        }
    }

    fn reset_trigger(&mut self) {
        self.trigger_target = None;
        self.trigger_started = None;
        self.trigger_fired = None;
    }
}
