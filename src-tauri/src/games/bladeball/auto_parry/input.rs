use super::*;

pub trait InputSink {
    fn send_input(&mut self, request: InputRequest) -> Result<InputDispatchReceipt, String>;

    fn release(&mut self, _parry_type: ParryType, _key: u16) {}

    fn take_error(&mut self) -> Option<String> {
        None
    }
}

enum ReleaseCommand {
    Keyboard { scan: u16, generation: u64 },
    Mouse { hold: Duration, generation: u64 },
    Stop,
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
    release_sender: Sender<ReleaseCommand>,
    release_worker: Option<JoinHandle<()>>,
    release_generation: Arc<AtomicU64>,
    release_error: Arc<Mutex<Option<String>>>,
    pub(crate) keyboard_pressed: Arc<AtomicBool>,
    pub(crate) mouse_pressed: Arc<AtomicBool>,
    sequence: u64,
}

impl Default for WindowsInput {
    fn default() -> Self {
        Self::with_auth(AuthService::new(AuthControl::default()))
    }
}

impl WindowsInput {
    pub(crate) fn with_auth(auth: AuthService) -> Self {
        let (release_sender, release_receiver) = mpsc::channel();
        let release_generation = Arc::new(AtomicU64::new(0));
        let release_error = Arc::new(Mutex::new(None));
        let worker_generation = release_generation.clone();
        let worker_error = release_error.clone();
        let keyboard_pressed = Arc::new(AtomicBool::new(false));
        let mouse_pressed = Arc::new(AtomicBool::new(false));
        let worker_keyboard_pressed = keyboard_pressed.clone();
        let worker_mouse_pressed = mouse_pressed.clone();
        let release_worker = thread::Builder::new()
            .name("auto-parry-release".to_string())
            .spawn(move || {
                let high_resolution_timer = HighResolutionTimer::new();
                while let Ok(command) = release_receiver.recv() {
                    match command {
                        ReleaseCommand::Keyboard { scan, generation } => {
                            wait_for_release(high_resolution_timer.as_ref());
                            if worker_generation.load(Ordering::Acquire) == generation {
                                release_input(keyboard_input(scan, true), &worker_error);
                                worker_keyboard_pressed.store(false, Ordering::Release);
                            }
                        }
                        ReleaseCommand::Mouse { hold, generation } => {
                            if let Some(timer) = high_resolution_timer.as_ref() {
                                timer.wait(hold);
                            } else {
                                thread::sleep(hold);
                            }
                            if worker_generation.load(Ordering::Acquire) == generation {
                                release_input(mouse_button_input(true), &worker_error);
                                worker_mouse_pressed.store(false, Ordering::Release);
                            }
                        }
                        ReleaseCommand::Stop => break,
                    }
                }
            })
            .ok();
        Self {
            auth,
            release_sender,
            release_worker,
            release_generation,
            release_error,
            keyboard_pressed,
            mouse_pressed,
            sequence: 0,
        }
    }

    fn permit(&self) -> Result<CorePermit, String> {
        self.auth.authorize(CoreCapability::Input)
    }

    pub(crate) fn auth(&self) -> AuthService {
        self.auth.clone()
    }

    fn dispatch_mouse_move(&mut self, x: i32, y: i32) -> Result<(), String> {
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: x,
                    dy: y,
                    dwFlags: MOUSEEVENTF_MOVE,
                    ..Default::default()
                },
            },
        };
        let permit = self.permit()?;
        let sent = send_count_authorized(&[input], &permit)?;
        (sent == 1)
            .then_some(())
            .ok_or_else(|| "SendInput transferred 0/1 mouse events".to_string())
    }

    fn dispatch_mouse_button(&mut self, pressed: bool) -> Result<(), String> {
        let permit = self.permit()?;
        let sent = send_count_authorized(&[mouse_button_input(!pressed)], &permit)?;
        if sent != 1 {
            return Err(format!(
                "SendInput transferred {sent}/1 mouse button events"
            ));
        }
        self.mouse_pressed.store(pressed, Ordering::Release);
        Ok(())
    }

    fn dispatch_timed_click(&mut self, release_ms: u16) -> Result<TimedClickReceipt, String> {
        self.sequence = self.sequence.wrapping_add(1).max(1);
        if self.mouse_pressed.swap(true, Ordering::AcqRel) {
            return Ok(TimedClickReceipt {
                sequence: self.sequence,
                down_sent: false,
                release_ms,
            });
        }
        let permit = match self.permit() {
            Ok(permit) => permit,
            Err(error) => {
                self.mouse_pressed.store(false, Ordering::Release);
                return Err(error);
            }
        };
        let sent = send_count_authorized(&[mouse_button_input(false)], &permit)?;
        if sent != 1 {
            self.mouse_pressed.store(false, Ordering::Release);
            return Err("SendInput transferred 0/1 timed mouse down events".to_string());
        }
        let generation = self.release_generation.load(Ordering::Acquire);
        if self
            .release_sender
            .send(ReleaseCommand::Mouse {
                hold: Duration::from_millis(u64::from(release_ms)),
                generation,
            })
            .is_err()
        {
            release_input(mouse_button_input(true), &self.release_error);
            self.mouse_pressed.store(false, Ordering::Release);
            return Err("input release worker is unavailable".to_string());
        }
        Ok(TimedClickReceipt {
            sequence: self.sequence,
            down_sent: true,
            release_ms,
        })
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
        let scan = scan_code(key)?;
        let generation = self.release_generation.load(Ordering::Acquire);
        if self.keyboard_pressed.swap(true, Ordering::AcqRel) {
            return Ok(InputReceipt {
                sequence: self.sequence,
                requested: 1,
                sent: 0,
                started_at_ms,
                completed_at_ms: unix_ms(),
                dispatch_ms: started.elapsed().as_secs_f32() * 1_000.0,
                partial: true,
            });
        }
        let permit = match self.permit() {
            Ok(permit) => permit,
            Err(error) => {
                self.keyboard_pressed.store(false, Ordering::Release);
                return Err(error);
            }
        };
        let input = keyboard_input(scan, false);
        let mut sent = send_count_authorized(&[input], &permit)?;
        if sent == 0 {
            sent = send_count_authorized(&[input], &permit)?;
        }
        if sent == 0 {
            self.keyboard_pressed.store(false, Ordering::Release);
            return Err("SendInput transferred 0/1 parry events".to_string());
        }
        let release = ReleaseCommand::Keyboard { scan, generation };
        if self.release_sender.send(release).is_err() {
            release_input(keyboard_input(scan, true), &self.release_error);
            self.keyboard_pressed.store(false, Ordering::Release);
            return Err("input release worker is unavailable".to_string());
        }
        Ok(InputReceipt {
            sequence: self.sequence,
            requested: 1,
            sent,
            started_at_ms,
            completed_at_ms: unix_ms(),
            dispatch_ms: started.elapsed().as_secs_f32() * 1_000.0,
            partial: false,
        })
    }

    fn dispatch_held_mouse(
        &mut self,
        started_at_ms: u64,
        started: Instant,
    ) -> Result<InputReceipt, String> {
        let generation = self.release_generation.load(Ordering::Acquire);
        if self.mouse_pressed.swap(true, Ordering::AcqRel) {
            return Ok(InputReceipt {
                sequence: self.sequence,
                requested: 1,
                sent: 0,
                started_at_ms,
                completed_at_ms: unix_ms(),
                dispatch_ms: started.elapsed().as_secs_f32() * 1_000.0,
                partial: true,
            });
        }
        let permit = match self.permit() {
            Ok(permit) => permit,
            Err(error) => {
                self.mouse_pressed.store(false, Ordering::Release);
                return Err(error);
            }
        };
        let input = mouse_button_input(false);
        let mut sent = match send_count_authorized(&[input], &permit) {
            Ok(sent) => sent,
            Err(error) => {
                self.mouse_pressed.store(false, Ordering::Release);
                return Err(error);
            }
        };
        if sent == 0 {
            sent = match send_count_authorized(&[input], &permit) {
                Ok(sent) => sent,
                Err(error) => {
                    self.mouse_pressed.store(false, Ordering::Release);
                    return Err(error);
                }
            };
        }
        if sent == 0 {
            self.mouse_pressed.store(false, Ordering::Release);
            return Err("SendInput transferred 0/1 mouse parry events".to_string());
        }
        if self
            .release_sender
            .send(ReleaseCommand::Mouse {
                hold: __INPUT_HOLD,
                generation,
            })
            .is_err()
        {
            release_input(mouse_button_input(true), &self.release_error);
            self.mouse_pressed.store(false, Ordering::Release);
            return Err("input release worker is unavailable".to_string());
        }
        Ok(InputReceipt {
            sequence: self.sequence,
            requested: 1,
            sent,
            started_at_ms,
            completed_at_ms: unix_ms(),
            dispatch_ms: started.elapsed().as_secs_f32() * 1_000.0,
            partial: false,
        })
    }

    fn dispatch_spam(
        &mut self,
        mode: InputMode,
        parry_type: ParryType,
        key: u16,
        pulses: u32,
    ) -> Result<SpamReceipt, String> {
        let pulses = pulses.min(8);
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
        if mode == InputMode::Normal && parry_type == ParryType::Keyboard {
            if self.keyboard_pressed.load(Ordering::Acquire) {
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
        let mut completed_pulses = 0;
        let mut sent_events = 0;
        let mut emergency_release = false;
        for _ in 0..pulses {
            let inputs = input_pair(parry_type, key)?;
            let permit = self.permit()?;
            let sent = send_count_authorized(&inputs, &permit)?;
            sent_events += sent;
            if sent == 2 {
                completed_pulses += 1;
                continue;
            }
            if sent == 1 {
                emergency_release = true;
                release_input(inputs[1], &self.release_error);
            }
            if completed_pulses == 0 && sent == 0 {
                return Err("SendInput transferred 0/2 spam events".to_string());
            }
            break;
        }
        Ok(SpamReceipt {
            sequence: self.sequence,
            requested_pulses: pulses,
            completed_pulses,
            requested_events: pulses * 2,
            sent_events,
            dispatch_ms: started.elapsed().as_secs_f32() * 1_000.0,
            emergency_release,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external2_keyboard_uses_a_held_pulse() {
        assert_eq!(
            parry_dispatch(InputMode::External2, ParryType::Keyboard),
            ParryDispatch::HeldKeyboard
        );
    }

    #[test]
    fn more_even_primary_mouse_uses_a_held_pulse() {
        assert_eq!(
            parry_dispatch(InputMode::Normal, ParryType::Mouse),
            ParryDispatch::HeldMouse
        );
        assert_eq!(
            parry_dispatch(InputMode::External2, ParryType::Mouse),
            ParryDispatch::HeldMouse
        );
    }
}

#[path = "input_platform.rs"]
mod platform;
use platform::*;
