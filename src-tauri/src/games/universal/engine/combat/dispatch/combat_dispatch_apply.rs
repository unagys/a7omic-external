use super::*;

impl CombatDispatcher {
    pub(crate) fn dispatch(
        &mut self,
        decision: &CombatDecision,
        frame: &CombatFrame,
        settings: &UniversalCombatSettingsV2,
        backend: &mut impl CombatDispatchBackend,
    ) -> DispatchReceipt {
        let started = backend.now_qpc();
        let process_changed = self.sync_context(frame, settings);
        let input_blocked = matches!(
            decision.drop_reason,
            Some(
                CombatDropReason::FocusLost
                    | CombatDropReason::AuthenticationLost
                    | CombatDropReason::InputBlocked
                    | CombatDropReason::MenuOpen
                    | CombatDropReason::InvalidProcess
            )
        );
        if input_blocked {
            self.reset_output_tracking(self.sensitivity);
        }
        self.update_mouse_calibration(frame);
        if input_blocked {
            self.last_event_frame = Some(frame.frame_id);
            self.pending_events
                .retain(|event| *event == PhysicalButtonEvent::Up);
            self.pending_events.extend(
                frame
                    .physical_events
                    .iter()
                    .copied()
                    .filter(|event| *event == PhysicalButtonEvent::Up),
            );
        } else {
            self.queue_events(frame);
        }
        let mut receipt = DispatchReceipt {
            silent_phase: self.silent_phase,
            blocked: self.silent_blocked,
            ..Default::default()
        };

        if process_changed {
            let lost_silent = self.silent.take().is_some();
            let needed_release = self.trigger_down || self.physical_down;
            receipt.owner = Some(CombatInputOwner::EmergencyRestore);
            if needed_release {
                match backend.send_mouse_button(false) {
                    Ok(()) => {
                        self.trigger_down = false;
                        self.physical_down = false;
                        self.release_pending = false;
                        receipt.applied = true;
                        receipt.mouse_pressed = false;
                    }
                    Err(error) => {
                        self.release_pending = true;
                        receipt.error = Some(error);
                    }
                }
            }
            self.pending_events.clear();
            if lost_silent {
                self.silent_blocked = true;
                self.silent_phase = SilentDispatchPhase::Blocked;
                receipt.blocked = true;
                receipt.silent_phase = SilentDispatchPhase::Blocked;
                receipt.error =
                    Some("silent restore blocked because process identity changed".to_string());
            } else {
                self.silent_blocked = false;
                self.silent_phase = SilentDispatchPhase::Armed;
                receipt.blocked = false;
                receipt.silent_phase = SilentDispatchPhase::Armed;
            }
            if needed_release || lost_silent {
                return self.finish_receipt(receipt, started, backend);
            }
        }

        if let Some(transaction) = self.silent {
            let release_requested = self
                .pending_events
                .iter()
                .any(|event| *event == PhysicalButtonEvent::Up)
                || decision.drop_reason.is_some()
                || transaction.settings_revision != frame.settings_revision;
            if release_requested || backend.now_qpc() >= transaction.restore_at {
                receipt.owner = Some(CombatInputOwner::EmergencyRestore);
                receipt.silent_phase = SilentDispatchPhase::Restoring;
                match self.restore_silent(frame, backend, transaction) {
                    Ok(true) => {
                        receipt.applied = true;
                        receipt.silent_restored = true;
                        receipt.silent_phase = SilentDispatchPhase::Restored;
                        return self.finish_receipt(receipt, started, backend);
                    }
                    Ok(false) => {
                        receipt.silent_phase = SilentDispatchPhase::Restoring;
                        return self.finish_receipt(receipt, started, backend);
                    }
                    Err(error) => {
                        receipt.error = Some(error);
                        receipt.blocked = true;
                        receipt.silent_phase = SilentDispatchPhase::Blocked;
                    }
                }
            }
        }

        if receipt.blocked && self.silent.is_some() {
            return self.finish_receipt(receipt, started, backend);
        }

        if self.release_pending
            || (decision.drop_reason.is_some() && (self.trigger_down || self.physical_down))
        {
            receipt.owner = Some(CombatInputOwner::EmergencyRestore);
            match backend.send_mouse_button(false) {
                Ok(()) => {
                    self.trigger_down = false;
                    self.physical_down = false;
                    self.release_pending = false;
                    receipt.applied = true;
                    receipt.mouse_pressed = false;
                }
                Err(error) => {
                    self.release_pending = true;
                    receipt.error = Some(error);
                }
            }
            return self.finish_receipt(receipt, started, backend);
        }

        if self.trigger_down
            && (!matches!(decision.owner, Some(CombatInputOwner::Trigger))
                || !dispatch_frame_matches(frame, backend))
        {
            receipt.owner = Some(CombatInputOwner::EmergencyRestore);
            match backend.send_mouse_button(false) {
                Ok(()) => {
                    self.trigger_down = false;
                    self.release_pending = false;
                    receipt.applied = true;
                    receipt.mouse_pressed = false;
                }
                Err(error) => {
                    self.release_pending = true;
                    receipt.error = Some(error);
                }
            }
            return self.finish_receipt(receipt, started, backend);
        }

        let wants_silent = decision.silent.is_some()
            && self.pending_events.front() == Some(&PhysicalButtonEvent::Down);
        if wants_silent {
            receipt.owner = Some(CombatInputOwner::Silent);
            let silent = decision.silent.expect("checked above");
            match self.start_silent(frame, settings, backend, silent) {
                Ok(()) => {
                    receipt.applied = true;
                    receipt.physical_replayed = true;
                    receipt.mouse_pressed = true;
                    receipt.silent_redirected = true;
                    receipt.silent_phase = self.silent_phase;
                    self.pending_events.pop_front();
                    return self.finish_receipt(receipt, started, backend);
                }
                Err(error) => {
                    receipt.error = Some(error);
                    receipt.blocked = self.silent_blocked;
                    receipt.silent_phase = self.silent_phase;
                    let replayed = self.replay_next_event(backend, &mut receipt);
                    receipt.applied = replayed;
                    receipt.physical_replayed = replayed;
                    return self.finish_receipt(receipt, started, backend);
                }
            }
        }

        if !self.pending_events.is_empty() {
            receipt.owner = Some(CombatInputOwner::PhysicalReplay);
            receipt.applied = self.replay_next_event(backend, &mut receipt);
            receipt.physical_replayed = receipt.applied;
            return self.finish_receipt(receipt, started, backend);
        }

        if !dispatch_frame_matches(frame, backend) {
            receipt.error = Some("combat frame changed before dispatch".to_string());
            return self.finish_receipt(receipt, started, backend);
        }

        if let Some(trigger) = decision.trigger {
            receipt.owner = Some(CombatInputOwner::Trigger);
            if let Err(error) = validate_trigger(frame, trigger) {
                receipt.error = Some(error);
                return self.finish_receipt(receipt, started, backend);
            }
            let pressed = trigger.action == TriggerAction::Press;
            if (pressed && (self.trigger_down || self.physical_down || self.silent.is_some()))
                || (!pressed && !self.trigger_down)
            {
                return self.finish_receipt(receipt, started, backend);
            }
            match backend.send_mouse_button(pressed) {
                Ok(()) => {
                    self.trigger_down = pressed;
                    if !pressed {
                        self.release_pending = false;
                    }
                    receipt.applied = true;
                    receipt.mouse_pressed = pressed;
                }
                Err(error) => {
                    self.release_pending = true;
                    receipt.error = Some(error);
                }
            }
            return self.finish_receipt(receipt, started, backend);
        }

        let Some(aim) = decision.aim else {
            return self.finish_receipt(receipt, started, backend);
        };
        if let Err(error) = validate_aim(frame, aim) {
            receipt.error = Some(error);
            return self.finish_receipt(receipt, started, backend);
        }
        match aim.output {
            UniversalCombatOutputMode::MouseRelative => {
                receipt.owner = Some(CombatInputOwner::RelativeMouse);
                match self.dispatch_mouse(frame, settings, backend, aim) {
                    Ok(applied) => receipt.applied = applied,
                    Err(error) => receipt.error = Some(error),
                }
            }
            UniversalCombatOutputMode::CameraSmooth | UniversalCombatOutputMode::CameraSnap => {
                receipt.owner = Some(CombatInputOwner::Camera);
                match self.dispatch_camera(frame, settings, backend, aim) {
                    Ok(applied) => receipt.applied = applied,
                    Err(error) => receipt.error = Some(error),
                }
            }
        }
        self.finish_receipt(receipt, started, backend)
    }
}
