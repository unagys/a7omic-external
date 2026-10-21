use super::*;

const max_spam_burst: u32 = 4;

impl WindowsInput {
    pub(super) fn dispatch_spam_hold(
        &mut self,
        parry_type: ParryType,
        key: u16,
        pulses: u32,
        hold: Duration,
    ) -> Result<SpamReceipt, String> {

        if pulses == 0 {
            return self.dispatch_spam(InputMode::External2, parry_type, key, 0, false);
        }

        self.sequence = self.sequence.wrapping_add(1).max(1);
        let scan = if parry_type == ParryType::Keyboard {
            Some(scan_code(key)?)
        } else {
            None
        };

        let receipt = self.dispatch_held(scan, hold, unix_ms(), Instant::now())?;

        Ok(SpamReceipt {
            sequence: receipt.sequence,
            requested_pulses: pulses,
            completed_pulses: u32::from(receipt.sent > 0),
            requested_events: 1,
            sent_events: receipt.sent,
            dispatch_ms: receipt.dispatch_ms,
            emergency_release: false,
        })

    }

    pub(super) fn dispatch_spam(
        &mut self,
        mode: InputMode,
        parry_type: ParryType,
        key: u16,
        pulses: u32,
        alternate_devices: bool,
    ) -> Result<SpamReceipt, String> {

        let pulses = pulses.min(max_spam_burst);
        if pulses == 0 {

            if mode == InputMode::External2 {
                self.sequence = self.sequence.wrapping_add(1).max(1);
            }
            return Ok(SpamReceipt {
                sequence: self.sequence,
                requested_pulses: 0,
                completed_pulses: 0,
                requested_events: 0,
                sent_events: 0,
                dispatch_ms: 0.0,
                emergency_release: false,
            });

        }

        let started = Instant::now();
        if !alternate_devices && mode == InputMode::Normal && parry_type == ParryType::Keyboard {

            let mut held = self.releases.held.lock();
            held.release_due(Instant::now(), &self.release_error, &self.events);
            if held.keyboard.is_some() {
                return Ok(SpamReceipt {
                    sequence: self.sequence,
                    requested_pulses: pulses,
                    completed_pulses: 0,
                    requested_events: 0,
                    sent_events: 0,
                    dispatch_ms: started.elapsed().as_secs_f32() * 1_000.0,
                    emergency_release: false,
                });
            }
            drop(held);
            let receipt = self.dispatch_parry(mode, parry_type, key)?;
            return Ok(SpamReceipt {
                sequence: receipt.sequence,
                requested_pulses: pulses,
                completed_pulses: u32::from(receipt.sent > 0),
                requested_events: pulses,
                sent_events: receipt.sent,
                dispatch_ms: started.elapsed().as_secs_f32() * 1_000.0,
                emergency_release: receipt.partial,
            });

        }

        self.sequence = self.sequence.wrapping_add(1).max(1);
        let Some(mut held) = self.releases.held.try_lock() else {
            return Ok(SpamReceipt {
                sequence: self.sequence,
                requested_pulses: pulses,
                completed_pulses: 0,
                requested_events: 0,
                sent_events: 0,
                dispatch_ms: started.elapsed().as_secs_f32() * 1_000.0,
                emergency_release: false,
            });
        };

        held.release_due(Instant::now(), &self.release_error, &self.events);
        let keyboard = parry_type == ParryType::Keyboard;
        let input_busy = if alternate_devices {
            held.keyboard.is_some() || held.mouse.is_some()
        } else if keyboard {
            held.keyboard.is_some()
        } else {
            held.mouse.is_some()
        };
        if input_busy {
            return Ok(SpamReceipt {
                sequence: self.sequence,
                requested_pulses: pulses,
                completed_pulses: 0,
                requested_events: 0,
                sent_events: 0,
                dispatch_ms: started.elapsed().as_secs_f32() * 1_000.0,
                emergency_release: false,
            });
        }

        let requested_events = pulses.saturating_mul(2);
        let mut inputs = [INPUT::default(); (max_spam_burst * 2) as usize];
        let combo_starts_keyboard = self.combo_next_keyboard;
        for pulse in 0..pulses {

            let pulse_type = spam_pulse_type(parry_type, alternate_devices, combo_starts_keyboard, pulse);
            let start = (pulse * 2) as usize;
            inputs[start..start + 2].copy_from_slice(&input_pair(pulse_type, key)?);

        }

        let permit = self.permit()?;
        let sent_events =
            send_count_authorized(&inputs[..requested_events as usize], &permit, &self.events, self.sequence)?
                .min(requested_events);
        if sent_events == 0 {
            return Err(format!(
                "SendInput transferred 0/{requested_events} spam events"
            ));
        }

        let completed_pulses = sent_events / 2;
        let emergency_release = !sent_events.is_multiple_of(2);
        if emergency_release {

            let incomplete_type =
                spam_pulse_type(parry_type, alternate_devices, combo_starts_keyboard, completed_pulses);
            let incomplete_keyboard = incomplete_type == ParryType::Keyboard;
            let slot = if incomplete_keyboard {
                &mut held.keyboard
            } else {
                &mut held.mouse
            };
            *slot = Some(HeldInput {
                sequence: self.sequence,
                scan: if incomplete_keyboard { scan_code(key)? } else { 0 },
                release_at: None,
            });
            held.release(incomplete_keyboard, &self.release_error, &self.events);

        }

        drop(held);
        if alternate_devices && !completed_pulses.is_multiple_of(2) {
            self.combo_next_keyboard = !self.combo_next_keyboard;
        }

        Ok(SpamReceipt {
            sequence: self.sequence,
            requested_pulses: pulses,
            completed_pulses,
            requested_events,
            sent_events,
            dispatch_ms: started.elapsed().as_secs_f32() * 1_000.0,
            emergency_release,
        })

    }
}

fn spam_pulse_type(configured: ParryType, alternate_devices: bool, starts_keyboard: bool, pulse: u32) -> ParryType {

    if !alternate_devices {
        return configured;
    }

    if starts_keyboard == pulse.is_multiple_of(2) {
        ParryType::Keyboard
    } else {
        ParryType::Mouse
    }

}
