use super::*;

impl WindowsInput {
    pub(super) fn dispatch_press(
        &mut self,
        press: InputPress,
        parry_type: ParryType,
        key: u16,
    ) -> Result<InputReceipt, String> {

        let press = if matches!(press, InputPress::Hold(_))
            && (self.releases.ready.is_err() || self.release_worker.as_ref().is_none_or(JoinHandle::is_finished))
        {
            // a failed release worker must not strand a held control.
            InputPress::NoHold
        } else {
            press
        };

        if press == InputPress::NoHold {

            let started_at_ms = unix_ms();
            let receipt = self.dispatch_spam(InputMode::External2, parry_type, key, 1, false)?;
            return Ok(InputReceipt {
                sequence: receipt.sequence,
                requested: receipt.requested_events,
                sent: receipt.sent_events,
                started_at_ms,
                completed_at_ms: unix_ms(),
                completed_at: Some(Instant::now()),
                dispatch_ms: receipt.dispatch_ms,
                permit_us: 0,
                ownership_us: 0,
                send_us: 0,
                partial: receipt.sent_events < receipt.requested_events || receipt.emergency_release,
            });

        }

        let InputPress::Hold(duration) = press else {
            unreachable!()
        };

        self.sequence = self.sequence.wrapping_add(1).max(1);
        let scan = if parry_type == ParryType::Keyboard {
            Some(scan_code(key)?)
        } else {
            None
        };

        self.dispatch_held(scan, duration, unix_ms(), Instant::now())

    }

    pub(super) fn dispatch_curved_press(
        &mut self,
        parry_type: ParryType,
        key: u16,
        x: i32,
        y: i32,
    ) -> Result<(InputReceipt, bool), String> {

        self.sequence = self.sequence.wrapping_add(1).max(1);
        let started_at_ms = unix_ms();
        let started = Instant::now();
        let pair = input_pair(parry_type, key)?;
        let acquired = Instant::now();

        let Some(mut held) = self.releases.held.try_lock() else {
            return Ok((
                InputReceipt {
                    sequence: self.sequence,
                    requested: 2,
                    sent: 0,
                    started_at_ms,
                    completed_at_ms: unix_ms(),
                    completed_at: Some(Instant::now()),
                    dispatch_ms: started.elapsed().as_secs_f32() * 1_000.0,
                    permit_us: 0,
                    ownership_us: acquired.elapsed().as_micros() as u64,
                    send_us: 0,
                    partial: false,
                },
                false,
            ));
        };

        let keyboard = parry_type == ParryType::Keyboard;
        if held.stopped
            || if keyboard {
                held.keyboard.is_some()
            } else {
                held.mouse.is_some()
            }
        {
            return Ok((
                InputReceipt {
                    sequence: self.sequence,
                    requested: 2,
                    sent: 0,
                    started_at_ms,
                    completed_at_ms: unix_ms(),
                    completed_at: Some(Instant::now()),
                    dispatch_ms: started.elapsed().as_secs_f32() * 1_000.0,
                    permit_us: 0,
                    ownership_us: acquired.elapsed().as_micros() as u64,
                    send_us: 0,
                    partial: false,
                },
                false,
            ));
        }

        let ownership_us = acquired.elapsed().as_micros() as u64;
        let permitted = Instant::now();
        let permit = self.permit()?;
        let permit_us = permitted.elapsed().as_micros() as u64;
        let submitted = Instant::now();
        let inputs = [mouse_move_input(x, y), pair[0], pair[1]];
        let sent = send_count_authorized(&inputs, &permit, &self.events, self.sequence)?.min(3);
        let camera_moved = sent > 0;
        let mut primary_sent = sent.saturating_sub(1);

        if primary_sent == 0 {
            // a camera-only transfer cannot consume the due primary.
            primary_sent = match send_count_authorized(&pair, &permit, &self.events, self.sequence) {

                Ok(sent) => sent.min(2),
                Err(_) if camera_moved => 0,
                Err(error) => return Err(error),

            };
        }

        let send_us = submitted.elapsed().as_micros() as u64;
        if sent == 0 && primary_sent == 0 {
            return Err("SendInput transferred 0/3 curved parry events and 0/2 fallback events".to_string());
        }

        if primary_sent == 1 {

            let slot = if keyboard { &mut held.keyboard } else { &mut held.mouse };
            *slot = Some(HeldInput {
                sequence: self.sequence,
                scan: if keyboard { scan_code(key)? } else { 0 },
                release_at: None,
            });
            held.release(keyboard, &self.release_error, &self.events);

        }

        drop(held);

        Ok((
            InputReceipt {
                sequence: self.sequence,
                requested: 2,
                sent: primary_sent,
                started_at_ms,
                completed_at_ms: unix_ms(),
                completed_at: Some(Instant::now()),
                dispatch_ms: started.elapsed().as_secs_f32() * 1_000.0,
                permit_us,
                ownership_us,
                send_us,
                partial: primary_sent == 1,
            },
            camera_moved,
        ))

    }
}
