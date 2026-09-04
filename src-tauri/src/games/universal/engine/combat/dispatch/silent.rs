use super::*;

impl CombatDispatcher {
    pub(super) fn sync_context(
        &mut self,
        frame: &CombatFrame,
        settings: &UniversalCombatSettingsV2,
    ) -> bool {
        let sensitivity = settings.aimbot.output.sensitivity.max(0.01);
        let process_changed = self.process.is_some_and(|value| value != frame.process);
        let changed = self.process.is_some_and(|value| value != frame.process)
            || self
                .settings_revision
                .is_some_and(|value| value != frame.settings_revision)
            || self.camera_address != frame.camera_address
            || self
                .viewport_anchor_mode
                .is_some_and(|value| value != frame.viewport_anchor_mode)
            || (self.sensitivity - sensitivity).abs() > f32::EPSILON;
        if changed {
            self.reset_output_tracking(sensitivity);
        }
        self.process = Some(frame.process);
        self.settings_revision = Some(frame.settings_revision);
        self.camera_address = frame.camera_address;
        self.viewport_anchor_mode = Some(frame.viewport_anchor_mode);
        self.sensitivity = sensitivity;
        process_changed
    }

    pub(super) fn reset_output_tracking(&mut self, sensitivity: f32) {
        self.calibration = None;
        self.calibration_ready = false;
        self.mouse_remainder = Vec2::default();
        self.mouse_spring_velocity = Vec2::default();
        self.last_mouse_rate = Vec2::default();
        self.camera_spring_velocity = 0.0;
        self.degrees_per_count = Vec2 {
            x: __INITIAL_DEGREES_PER_COUNT / sensitivity.max(0.01),
            y: __INITIAL_DEGREES_PER_COUNT / sensitivity.max(0.01),
        };
        self.last_camera_rate = 0.0;
        self.last_camera_at = None;
    }

    pub(super) fn queue_events(&mut self, frame: &CombatFrame) {
        if self.last_event_frame == Some(frame.frame_id) {
            return;
        }
        self.last_event_frame = Some(frame.frame_id);
        self.pending_events
            .extend(frame.physical_events.iter().copied());
    }

    pub(super) fn replay_next_event(
        &mut self,
        backend: &mut impl CombatDispatchBackend,
        receipt: &mut DispatchReceipt,
    ) -> bool {
        let Some(event) = self.pending_events.front().copied() else {
            return false;
        };
        let pressed = event == PhysicalButtonEvent::Down;
        if pressed && (self.silent_blocked || self.silent.is_some()) {
            return false;
        }
        match backend.send_mouse_button(pressed) {
            Ok(()) => {
                self.pending_events.pop_front();
                self.physical_down = pressed;
                if !pressed {
                    self.release_pending = false;
                }
                receipt.mouse_pressed = pressed;
                true
            }
            Err(error) => {
                self.release_pending = true;
                receipt.error = Some(error);
                false
            }
        }
    }

    pub(super) fn start_silent(
        &mut self,
        frame: &CombatFrame,
        settings: &UniversalCombatSettingsV2,
        backend: &mut impl CombatDispatchBackend,
        silent: SilentDecision,
    ) -> Result<(), String> {
        if self.silent_blocked {
            return Err("silent redirect is blocked until reconnect or safe reset".to_string());
        }
        if self.silent.is_some() {
            return Err("silent redirect is still awaiting restore".to_string());
        }
        self.silent_phase = SilentDispatchPhase::Armed;
        validate_silent(frame, backend, silent)?;
        let primitive_address = backend.read_usize(
            silent
                .part_address
                .checked_add(offsets::base_part::PRIMITIVE)
                .ok_or_else(|| "part primitive address overflowed".to_string())?,
        )?;
        if primitive_address == 0 {
            return Err("selected part primitive is unavailable".to_string());
        }
        let position_address = primitive_address
            .checked_add(offsets::primitive::POSITION)
            .ok_or_else(|| "primitive position address overflowed".to_string())?;
        let original_position = backend.read_vec3(position_address)?;
        if !original_position.x.is_finite()
            || !original_position.y.is_finite()
            || !original_position.z.is_finite()
        {
            return Err("selected part original position is invalid".to_string());
        }
        let rotation_address = frame
            .camera_address
            .checked_add(offsets::camera::ROTATION)
            .ok_or_else(|| "camera rotation address overflowed".to_string())?;
        let rotation = backend.read_mat3(rotation_address)?;
        let redirect_position =
            redirect_target(frame.camera_position, rotation, silent.world_point)
                .ok_or_else(|| "camera forward ray is invalid".to_string())?;
        validate_silent(frame, backend, silent)?;
        let current_primitive = backend.read_usize(
            silent
                .part_address
                .checked_add(offsets::base_part::PRIMITIVE)
                .ok_or_else(|| "part primitive address overflowed".to_string())?,
        )?;
        if current_primitive != primitive_address {
            return Err("selected part primitive changed before redirect".to_string());
        }
        let hold = match settings.silent.hold_mode {
            UniversalRedirectHoldMode::Auto => frame
                .control_interval
                .saturating_mul(2)
                .clamp(Duration::from_millis(4), Duration::from_millis(16)),
            UniversalRedirectHoldMode::Manual => {
                Duration::from_millis(u64::from(settings.silent.redirect_hold_ms.min(50)))
            }
        };
        let now = backend.now_qpc();
        let transaction = SilentDispatchTransaction {
            process: frame.process,
            key: silent.key,
            character_address: silent.character_address,
            part_address: silent.part_address,
            primitive_address,
            original_position,
            settings_revision: frame.settings_revision,
            restore_at: now.saturating_add(hold),
            retry_until: now.saturating_add(__RESTORE_WINDOW),
            retries: 0,
        };
        self.silent = Some(transaction);
        if let Err(error) = backend.write_vec3(position_address, redirect_position) {
            let restore = self.restore_after_failed_redirect(backend, transaction);
            return Err(match restore {
                Ok(()) => format!("part redirect write failed: {error}"),
                Err(restore_error) => format!("{error}; {restore_error}"),
            });
        }
        let redirected = match backend.read_vec3(position_address) {
            Ok(value) => value,
            Err(error) => {
                let restore = self.restore_after_failed_redirect(backend, transaction);
                return Err(match restore {
                    Ok(()) => format!("part redirect readback failed: {error}"),
                    Err(restore_error) => format!("{error}; {restore_error}"),
                });
            }
        };
        let distance = redirected.distance(redirect_position);
        if !distance.is_finite() || distance > __READBACK_EPSILON {
            self.restore_after_failed_redirect(backend, transaction)?;
            return Err("part redirect readback did not match".to_string());
        }
        self.silent_phase = SilentDispatchPhase::Redirected;
        if let Err(error) = backend.send_mouse_button(true) {
            let restore = self.restore_after_failed_redirect(backend, transaction);
            return Err(match restore {
                Ok(()) => error,
                Err(restore_error) => format!("{error}; {restore_error}"),
            });
        }
        self.physical_down = true;
        self.silent_phase = SilentDispatchPhase::ClickReplayed;
        Ok(())
    }

    pub(super) fn restore_after_failed_redirect(
        &mut self,
        backend: &mut impl CombatDispatchBackend,
        transaction: SilentDispatchTransaction,
    ) -> Result<(), String> {
        for _ in 0..3 {
            if self.restore_once(backend, transaction).is_ok() {
                self.silent = None;
                self.silent_blocked = false;
                self.silent_phase = SilentDispatchPhase::Restored;
                return Ok(());
            }
        }
        self.silent_blocked = true;
        self.silent_phase = SilentDispatchPhase::Blocked;
        Err("part restore failed after redirect failure".to_string())
    }

    pub(super) fn restore_silent(
        &mut self,
        frame: &CombatFrame,
        backend: &mut impl CombatDispatchBackend,
        mut transaction: SilentDispatchTransaction,
    ) -> Result<bool, String> {
        self.silent_phase = SilentDispatchPhase::Restoring;
        if !restore_frame_matches(frame, backend)
            || transaction.process != frame.process
            || !player_identity_matches(
                frame,
                transaction.key,
                transaction.character_address,
                transaction.part_address,
            )
        {
            self.silent = Some(transaction);
            self.silent_blocked = true;
            self.silent_phase = SilentDispatchPhase::Blocked;
            return Err("silent restore blocked because target generation changed".to_string());
        }
        if self.restore_once(backend, transaction).is_ok() {
            self.silent = None;
            self.silent_phase = SilentDispatchPhase::Restored;
            return Ok(true);
        }
        transaction.retries = transaction.retries.saturating_add(1);
        if transaction.retries >= 3 || backend.now_qpc() > transaction.retry_until {
            self.silent = Some(transaction);
            self.silent_blocked = true;
            self.silent_phase = SilentDispatchPhase::Blocked;
            return Err("silent restore failed after three attempts or 25 ms".to_string());
        }
        self.silent = Some(transaction);
        Ok(false)
    }

    pub(super) fn restore_once(
        &self,
        backend: &mut impl CombatDispatchBackend,
        transaction: SilentDispatchTransaction,
    ) -> Result<(), String> {
        if backend.process_identity() != transaction.process {
            return Err("process identity changed before restore".to_string());
        }
        let part_pointer = transaction
            .part_address
            .checked_add(offsets::base_part::PRIMITIVE)
            .ok_or_else(|| "part primitive address overflowed".to_string())?;
        if backend.read_usize(part_pointer)? != transaction.primitive_address {
            return Err("part primitive changed before restore".to_string());
        }
        let position_address = transaction
            .primitive_address
            .checked_add(offsets::primitive::POSITION)
            .ok_or_else(|| "primitive position address overflowed".to_string())?;
        backend.restore_vec3(position_address, transaction.original_position)?;
        let restored = backend.read_vec3(position_address)?;
        if !restored.x.is_finite()
            || !restored.y.is_finite()
            || !restored.z.is_finite()
            || restored.distance(transaction.original_position) > __READBACK_EPSILON
        {
            return Err("silent restore readback did not match".to_string());
        }
        Ok(())
    }
}
