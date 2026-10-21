use super::*;

impl WindowsInput {
    pub(crate) fn with_auth(auth: AuthService) -> Self {

        Self::with_events(auth, InputEvents::default())

    }

    pub(super) fn permit(&self) -> Result<CorePermit, String> {

        self.auth.authorize(CoreCapability::Input)

    }

    pub(crate) fn auth(&self) -> AuthService {

        self.auth.clone()

    }

    pub(crate) fn send_right_mouse(&mut self) -> Result<(), String> {

        let Some(mut held) = self.releases.held.try_lock() else {
            return Err("right mouse owner is busy".to_string());
        };

        if held.stopped {
            return Err("input release worker has stopped".to_string());
        }

        if held.right_mouse.is_some() {

            held.release_right(&self.release_error, &self.events);
            return Err(if held.right_mouse.is_some() {
                "right mouse release remains pending".to_string()
            } else {
                "previous right mouse release recovered; retry action".to_string()
            });

        }

        let permit = self.permit()?;
        self.sequence = self.sequence.wrapping_add(1).max(1);
        let inputs = [right_mouse_input(false), right_mouse_input(true)];
        let sent = send_count_authorized(&inputs, &permit, &self.events, self.sequence)?;

        if sent == 1 {

            held.right_mouse = Some(HeldInput { scan: 0, sequence: self.sequence, release_at: None });
            held.release_right(&self.release_error, &self.events);
            if held.right_mouse.is_some() {
                return Err(
                    "SendInput transferred 1/2 right mouse events; right mouse release remains pending".to_string()
                );
            }

        }

        if sent != 2 {
            return Err(format!("SendInput transferred {sent}/2 right mouse events"));
        }

        Ok(())

    }

    pub(super) fn dispatch_timed_click(&mut self, release_ms: u16) -> Result<TimedClickReceipt, String> {

        self.sequence = self.sequence.wrapping_add(1).max(1);
        let receipt =
            self.dispatch_held(None, Duration::from_millis(u64::from(release_ms)), unix_ms(), Instant::now())?;

        Ok(TimedClickReceipt {
            sequence: self.sequence,
            down_sent: receipt.sent > 0,
            release_ms,
        })

    }

    pub(super) fn dispatch_parry(
        &mut self,
        mode: InputMode,
        parry_type: ParryType,
        key: u16,
    ) -> Result<InputReceipt, String> {

        self.sequence = self.sequence.wrapping_add(1).max(1);
        let started_at_ms = unix_ms();
        let started = Instant::now();

        match parry_dispatch(mode, parry_type) {

            ParryDispatch::HeldKeyboard => self.dispatch_held_keyboard(key, started_at_ms, started),
            ParryDispatch::HeldMouse => self.dispatch_held_mouse(started_at_ms, started),

        }

    }

    pub(super) fn dispatch_held_keyboard(
        &mut self,
        key: u16,
        started_at_ms: u64,
        started: Instant,
    ) -> Result<InputReceipt, String> {

        self.dispatch_held(Some(scan_code(key)?), input_hold, started_at_ms, started)

    }

    pub(super) fn dispatch_held_mouse(&mut self, started_at_ms: u64, started: Instant) -> Result<InputReceipt, String> {

        self.dispatch_held(None, input_hold, started_at_ms, started)

    }

    pub(super) fn dispatch_held(
        &mut self,
        scan: Option<u16>,
        hold: Duration,
        started_at_ms: u64,
        started: Instant,
    ) -> Result<InputReceipt, String> {

        self.releases.ready.as_ref().map_err(Clone::clone)?;
        if self.release_worker.as_ref().is_none_or(JoinHandle::is_finished) {
            return Err("input release worker is unavailable".to_string());
        }

        let permitted = Instant::now();
        let permit = self.permit()?;
        let permit_us = permitted.elapsed().as_micros() as u64;

        let acquired = Instant::now();
        let mut held = self.releases.held.try_lock();
        if held.as_ref().is_some_and(|held| held.stopped) {
            return Err("input release worker has stopped".to_string());
        }

        if let Some(held) = held.as_mut() {
            // an expired hold must not wait for the release thread to be scheduled.
            held.release_due(Instant::now(), &self.release_error, &self.events);
        }

        let ownership_us = acquired.elapsed().as_micros() as u64;
        let slot = held.as_mut().map(|held| {
            if scan.is_some() {
                &mut held.keyboard
            } else {
                &mut held.mouse
            }
        });

        let mut sent = 0;
        let mut send_us = 0;
        if let Some(slot) = slot
            && slot.is_none()
        {

            let input = scan.map_or_else(|| mouse_button_input(false), |scan| keyboard_input(scan, false));
            let submitted = Instant::now();
            sent = send_count_authorized(&[input], &permit, &self.events, self.sequence)?;
            if sent == 0 {
                sent = send_count_authorized(&[input], &permit, &self.events, self.sequence)?;
            }
            if sent == 0 {
                return Err("SendInput transferred 0/1 parry events".to_string());
            }
            send_us = submitted.elapsed().as_micros() as u64;
            *slot = Some(HeldInput {
                sequence: self.sequence,
                scan: scan.unwrap_or_default(),
                release_at: Some(Instant::now() + hold),
            });

        }

        drop(held);
        if sent > 0 {
            self.wake_releases()?;
        }

        Ok(InputReceipt {
            sequence: self.sequence,
            requested: 1,
            sent,
            started_at_ms,
            completed_at_ms: unix_ms(),
            completed_at: Some(Instant::now()),
            dispatch_ms: started.elapsed().as_secs_f32() * 1_000.0,
            permit_us,
            ownership_us,
            send_us,
            partial: sent == 0,
        })

    }
}
