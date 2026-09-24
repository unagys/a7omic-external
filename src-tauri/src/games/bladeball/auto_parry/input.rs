use super::*;

#[path = "__input_wait.rs"]
mod __input_wait;
use __input_wait::InputWait;

const __MAX_SPAM_BURST: u32 = 4;

pub trait InputSink {
    fn send_input(&mut self, request: InputRequest) -> Result<InputDispatchReceipt, String>;

    fn release(&mut self, _parry_type: ParryType, _key: u16) {}

    fn diagnostics(&mut self) -> InputDiagnostics {
        InputDiagnostics::default()
    }

    fn take_error(&mut self) -> Option<String> {
        None
    }
}

#[derive(Clone, Copy)]
struct HeldInput {
    scan: u16,
    sequence: u64,
    release_at: Option<Instant>,
}

#[derive(Default)]
struct HeldInputs {
    keyboard: Option<HeldInput>,
    mouse: Option<HeldInput>,
    stopped: bool,
}

struct InputReleases {
    held: parking_lot::Mutex<HeldInputs>,
    ready: Result<InputWait, String>,
}

impl Default for InputReleases {
    fn default() -> Self {
        Self {
            held: parking_lot::Mutex::default(),
            ready: InputWait::new(),
        }
    }
}

impl HeldInputs {
    fn release(&mut self, keyboard: bool, error: &Mutex<Option<String>>, events: &InputEvents) {
        let slot = if keyboard {
            &mut self.keyboard
        } else {
            &mut self.mouse
        };
        let Some(held) = slot.as_mut() else { return };
        let input = if keyboard {
            keyboard_input(held.scan, true)
        } else {
            mouse_button_input(true)
        };
        if release_input(input, held.sequence, error, events) {
            *slot = None;
        } else {
            // keep ownership after a rejected release, and stop automatic retries.
            held.release_at = None;
        }
    }

    fn release_all(&mut self, error: &Mutex<Option<String>>, events: &InputEvents) {
        self.release(true, error, events);
        self.release(false, error, events);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ParryDispatch {
    HeldKeyboard,
    HeldMouse,
}

fn parry_dispatch(mode: InputMode, parry_type: ParryType) -> ParryDispatch {
    match (mode, parry_type) {
        (InputMode::Normal | InputMode::External2, ParryType::Keyboard) => {
            ParryDispatch::HeldKeyboard
        }
        (InputMode::Normal | InputMode::External2, ParryType::Mouse) => ParryDispatch::HeldMouse,
    }
}

pub struct WindowsInput {
    auth: AuthService,
    events: InputEvents,
    releases: Arc<InputReleases>,
    release_worker: Option<JoinHandle<()>>,
    release_error: Arc<Mutex<Option<String>>>,
    sequence: u64,
    combo_next_keyboard: bool,
}

impl WindowsInput {
    pub(crate) fn with_auth(auth: AuthService) -> Self {
        Self::with_events(auth, InputEvents::default())
    }

    fn with_events(auth: AuthService, events: InputEvents) -> Self {
        let releases = Arc::new(InputReleases::default());
        let release_error = Arc::new(Mutex::new(releases.ready.as_ref().err().cloned()));
        let worker_releases = releases.clone();
        let worker_error = release_error.clone();
        let worker_events = events.clone();
        let release_worker = thread::Builder::new()
            .name("auto-parry-release".to_string())
            .spawn(move || {
                let Ok(ready) = &worker_releases.ready else {
                    return;
                };
                let mut next = None;
                loop {
                    // an idle worker must not steal the first input's lock.
                    let waited = ready.wait(next);
                    let mut held = worker_releases.held.lock();
                    if let Err(error) = waited {
                        held.release_all(&worker_error, &worker_events);
                        held.stopped = true;
                        if let Ok(mut stored) = worker_error.lock() {
                            *stored = Some(error);
                        }
                        break;
                    }
                    if held.stopped {
                        break;
                    }
                    let now = Instant::now();
                    if held
                        .keyboard
                        .and_then(|input| input.release_at)
                        .is_some_and(|due| due <= now)
                    {
                        held.release(true, &worker_error, &worker_events);
                    }
                    if held
                        .mouse
                        .and_then(|input| input.release_at)
                        .is_some_and(|due| due <= now)
                    {
                        held.release(false, &worker_error, &worker_events);
                    }
                    next = [held.keyboard, held.mouse]
                        .into_iter()
                        .flatten()
                        .filter_map(|input| input.release_at)
                        .min();
                }
            })
            .ok();
        Self {
            auth,
            events,
            releases,
            release_worker,
            release_error,
            sequence: 0,
            combo_next_keyboard: false,
        }
    }

    fn wake_releases(&self) -> Result<(), String> {
        let result = self
            .releases
            .ready
            .as_ref()
            .map_err(Clone::clone)
            .and_then(InputWait::notify_one);
        if let Err(error) = &result {
            let mut held = self.releases.held.lock();
            held.release_all(&self.release_error, &self.events);
            held.stopped = true;
            if let Ok(mut stored) = self.release_error.lock() {
                *stored = Some(error.clone());
            }
        }
        result
    }

    #[cfg(test)]
    pub(crate) fn keyboard_held(&self) -> bool {
        self.releases.held.lock().keyboard.is_some()
    }

    fn permit(&self) -> Result<CorePermit, String> {
        self.auth.authorize(CoreCapability::Input)
    }

    pub(crate) fn auth(&self) -> AuthService {
        self.auth.clone()
    }

    fn dispatch_timed_click(&mut self, release_ms: u16) -> Result<TimedClickReceipt, String> {
        self.sequence = self.sequence.wrapping_add(1).max(1);
        let receipt = self.dispatch_held(
            None,
            Duration::from_millis(u64::from(release_ms)),
            unix_ms(),
            Instant::now(),
        )?;
        Ok(TimedClickReceipt {
            sequence: self.sequence,
            down_sent: receipt.sent > 0,
            release_ms,
        })
    }

    fn dispatch_press(
        &mut self,
        press: InputPress,
        parry_type: ParryType,
        key: u16,
    ) -> Result<InputReceipt, String> {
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
                partial: receipt.sent_events < receipt.requested_events
                    || receipt.emergency_release,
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

    fn dispatch_parry(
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

    fn dispatch_held_keyboard(
        &mut self,
        key: u16,
        started_at_ms: u64,
        started: Instant,
    ) -> Result<InputReceipt, String> {
        self.dispatch_held(Some(scan_code(key)?), __INPUT_HOLD, started_at_ms, started)
    }

    fn dispatch_held_mouse(
        &mut self,
        started_at_ms: u64,
        started: Instant,
    ) -> Result<InputReceipt, String> {
        self.dispatch_held(None, __INPUT_HOLD, started_at_ms, started)
    }

    fn dispatch_held(
        &mut self,
        scan: Option<u16>,
        hold: Duration,
        started_at_ms: u64,
        started: Instant,
    ) -> Result<InputReceipt, String> {
        self.releases.ready.as_ref().map_err(Clone::clone)?;
        if self
            .release_worker
            .as_ref()
            .is_none_or(JoinHandle::is_finished)
        {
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
            let input = scan.map_or_else(
                || mouse_button_input(false),
                |scan| keyboard_input(scan, false),
            );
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

    fn dispatch_spam_hold(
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

    fn dispatch_spam(
        &mut self,
        mode: InputMode,
        parry_type: ParryType,
        key: u16,
        pulses: u32,
        alternate_devices: bool,
    ) -> Result<SpamReceipt, String> {
        let pulses = pulses.min(__MAX_SPAM_BURST);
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
            if self.releases.held.lock().keyboard.is_some() {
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
        let mut inputs = Vec::with_capacity(requested_events as usize);
        let combo_starts_keyboard = self.combo_next_keyboard;
        for pulse in 0..pulses {
            let pulse_type =
                spam_pulse_type(parry_type, alternate_devices, combo_starts_keyboard, pulse);
            inputs.extend_from_slice(&input_pair(pulse_type, key)?);
        }
        let permit = self.permit()?;
        let sent_events = send_count_authorized(&inputs, &permit, &self.events, self.sequence)?
            .min(requested_events);
        if sent_events == 0 {
            return Err(format!(
                "SendInput transferred 0/{requested_events} spam events"
            ));
        }
        let completed_pulses = sent_events / 2;
        let emergency_release = !sent_events.is_multiple_of(2);
        if emergency_release {
            let incomplete_type = spam_pulse_type(
                parry_type,
                alternate_devices,
                combo_starts_keyboard,
                completed_pulses,
            );
            let incomplete_keyboard = incomplete_type == ParryType::Keyboard;
            let slot = if incomplete_keyboard {
                &mut held.keyboard
            } else {
                &mut held.mouse
            };
            *slot = Some(HeldInput {
                sequence: self.sequence,
                scan: if incomplete_keyboard {
                    scan_code(key)?
                } else {
                    0
                },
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

fn spam_pulse_type(
    configured: ParryType,
    alternate_devices: bool,
    starts_keyboard: bool,
    pulse: u32,
) -> ParryType {
    if !alternate_devices {
        return configured;
    }
    if starts_keyboard == pulse.is_multiple_of(2) {
        ParryType::Keyboard
    } else {
        ParryType::Mouse
    }
}

#[cfg(test)]
#[path = "__input_tests.rs"]
mod tests;

#[path = "input_platform.rs"]
mod platform;
use platform::*;
