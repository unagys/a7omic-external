use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

impl Default for WindowsInput {
    fn default() -> Self {
        Self::with_auth(AuthService::new(AuthControl::default()))
    }
}

#[derive(Clone, Default)]
pub(super) struct InputEvents {
    #[cfg(test)]
    pub(super) send: Option<Arc<dyn Fn(&[INPUT]) -> u32 + Send + Sync>>,
    history: Arc<parking_lot::Mutex<InputHistory>>,
    history_dropped: Arc<AtomicU64>,
}

impl InputEvents {
    pub(super) fn send(&self, inputs: &[INPUT], sequence: u64) -> u32 {
        let started = Instant::now();
        let wall_ms = unix_ms();
        #[cfg(test)]
        let sent = self
            .send
            .as_ref()
            .map_or_else(|| send_count(inputs), |send| send(inputs));
        #[cfg(not(test))]
        let sent = send_count(inputs);
        let completed = Instant::now();
        if let Some(mut history) = self.history.try_lock() {
            history.record(inputs, sent, sequence, started, completed, wall_ms);
        } else {
            self.history_dropped.fetch_add(1, Ordering::Relaxed);
        }
        sent
    }
}

impl WindowsInput {
    pub(super) fn dispatch_mouse_move(&mut self, x: i32, y: i32) -> Result<(), String> {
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
        let sent = send_count_authorized(&[input], &permit, &self.events, self.sequence)?;
        (sent == 1)
            .then_some(())
            .ok_or_else(|| "SendInput transferred 0/1 mouse events".to_string())
    }

    pub(super) fn dispatch_mouse_button(&mut self, pressed: bool) -> Result<(), String> {
        let permit = self.permit()?;
        let mut held = self.releases.held.lock();
        if pressed == held.mouse.is_some() {
            return Ok(());
        }
        let sent = send_count_authorized(
            &[mouse_button_input(!pressed)],
            &permit,
            &self.events,
            self.sequence,
        )?;
        if sent != 1 {
            return Err(format!(
                "SendInput transferred {sent}/1 mouse button events"
            ));
        }
        held.mouse = pressed.then_some(HeldInput {
            sequence: self.sequence,
            scan: 0,
            release_at: None,
        });
        drop(held);
        self.wake_releases()?;
        Ok(())
    }
}

impl Drop for WindowsInput {
    fn drop(&mut self) {
        {
            let mut held = self.releases.held.lock();
            held.release_all(&self.release_error, &self.events);
            held.stopped = true;
        }
        let woke = self.wake_releases().is_ok();
        if let Some(worker) = self.release_worker.take()
            && woke
        {
            let _ = worker.join();
        }
    }
}

impl InputSink for WindowsInput {
    fn diagnostics(&mut self) -> InputDiagnostics {
        let mut diagnostics = self.events.history.lock().drain();
        diagnostics.dropped += self.events.history_dropped.load(Ordering::Relaxed);
        if let Some(held) = self.releases.held.try_lock() {
            diagnostics.ownership_known = true;
            diagnostics.keyboard_scan = held.keyboard.map(|key| key.scan);
            diagnostics.mouse_held = held.mouse.is_some();
        }
        diagnostics
    }
    fn send_input(&mut self, request: InputRequest) -> Result<InputDispatchReceipt, String> {
        match request {
            InputRequest::MoveMouse { x, y } => self
                .dispatch_mouse_move(x, y)
                .map(|_| InputDispatchReceipt::MouseMoved),
            InputRequest::MouseButton { pressed } => self
                .dispatch_mouse_button(pressed)
                .map(|_| InputDispatchReceipt::MouseButton(pressed)),
            InputRequest::TimedClick { release_ms } => self
                .dispatch_timed_click(release_ms)
                .map(InputDispatchReceipt::TimedClick),
            InputRequest::Parry {
                parry_type,
                key,
                press,
                ..
            } => self
                .dispatch_press(press, parry_type, key)
                .map(InputDispatchReceipt::Parry),
            InputRequest::Spam {
                parry_type,
                key,
                pulses,
                alternate_devices,
                press,
                ..
            } => match press {
                InputPress::NoHold => self.dispatch_spam(
                    InputMode::External2,
                    parry_type,
                    key,
                    pulses,
                    alternate_devices,
                ),
                InputPress::Hold(duration) if !alternate_devices => {
                    self.dispatch_spam_hold(parry_type, key, pulses, duration)
                }
                InputPress::Hold(_) => Err("held spam requires one input device".to_string()),
            }
            .map(InputDispatchReceipt::Spam),
        }
    }

    fn release(&mut self, _parry_type: ParryType, _key: u16) {
        self.releases
            .held
            .lock()
            .release_all(&self.release_error, &self.events);
        let _ = self.wake_releases();
    }

    fn take_error(&mut self) -> Option<String> {
        self.release_error.lock().ok()?.take()
    }
}

pub(super) fn keyboard_input(scan: u16, released: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wScan: scan,
                dwFlags: if released {
                    KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP
                } else {
                    KEYEVENTF_SCANCODE
                },
                ..Default::default()
            },
        },
    }
}

pub(super) fn mouse_button_input(released: bool) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: if released {
                    MOUSEEVENTF_LEFTUP
                } else {
                    MOUSEEVENTF_LEFTDOWN
                },
                dwExtraInfo: __SYNTHETIC_MOUSE_MARKER,
                ..Default::default()
            },
        },
    }
}

pub(super) fn input_pair(parry_type: ParryType, key: u16) -> Result<[INPUT; 2], String> {
    Ok(match parry_type {
        ParryType::Keyboard => {
            let scan = scan_code(key)?;
            [keyboard_input(scan, false), keyboard_input(scan, true)]
        }
        ParryType::Mouse => [mouse_button_input(false), mouse_button_input(true)],
    })
}

pub(super) fn scan_code(key: u16) -> Result<u16, String> {
    let scan = unsafe { MapVirtualKeyW(u32::from(key), MAPVK_VK_TO_VSC) } as u16;
    (scan != 0)
        .then_some(scan)
        .ok_or_else(|| format!("no scan code for virtual key {key}"))
}

pub(super) fn send_count(inputs: &[INPUT]) -> u32 {
    unsafe { SendInput(inputs, size_of::<INPUT>() as i32) }
}

pub(super) fn send_count_authorized(
    inputs: &[INPUT],
    permit: &CorePermit,
    events: &InputEvents,
    sequence: u64,
) -> Result<u32, String> {
    permit
        .run_if_valid(CoreCapability::Input, || events.send(inputs, sequence))
        .ok_or_else(|| "authentication expired before input dispatch".to_string())
}

pub(super) fn release_input(
    input: INPUT,
    sequence: u64,
    error: &Mutex<Option<String>>,
    events: &InputEvents,
) -> bool {
    if events.send(&[input], sequence) == 1 || events.send(&[input], sequence) == 1 {
        return true;
    }
    if let Ok(mut current) = error.lock() {
        *current = Some(
            "SendInput transferred 0/1 release events after two attempts; input remains held"
                .to_string(),
        );
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;

    #[test]
    fn diagnostics_contention_cannot_delay_input_completion() {
        let events = InputEvents {
            send: Some(Arc::new(|inputs| inputs.len() as u32)),
            ..Default::default()
        };
        let history = events.history.lock();
        let sender = events.clone();
        let (completed, receipt) = mpsc::channel();
        let worker = thread::spawn(move || {
            completed
                .send(sender.send(&[keyboard_input(0x21, false)], 1))
                .unwrap();
        });
        let result = receipt.recv_timeout(Duration::from_millis(100));
        drop(history);
        worker.join().unwrap();
        assert_eq!(
            result.unwrap(),
            1,
            "telemetry delayed an already submitted input"
        );
        assert_eq!(events.history_dropped.load(Ordering::Relaxed), 1);
        assert!(events.history.lock().drain().events.is_empty());
    }

    #[test]
    fn shutdown_clears_a_held_keyboard_pulse() {
        let input = WindowsInput::with_events(
            AuthService::new(AuthControl::default()),
            InputEvents {
                send: Some(Arc::new(|inputs| inputs.len() as u32)),
                ..Default::default()
            },
        );
        input.releases.held.lock().keyboard = Some(HeldInput {
            sequence: 0,
            scan: scan_code(0x46).unwrap(),
            release_at: None,
        });
        let pressed = input.releases.clone();
        drop(input);
        assert!(pressed.held.lock().keyboard.is_none());
    }

    #[test]
    fn cancellation_releases_the_actual_ability_key_and_mouse() {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let observed = sent.clone();
        let events = InputEvents {
            send: Some(Arc::new(move |inputs| {
                for input in inputs {
                    // the tag determines which union field is initialized.
                    let scan = if input.r#type == INPUT_KEYBOARD {
                        unsafe { input.Anonymous.ki.wScan }
                    } else {
                        0
                    };
                    observed.lock().unwrap().push(scan);
                }
                inputs.len() as u32
            })),
            ..Default::default()
        };
        let mut input = WindowsInput::with_events(AuthService::new(AuthControl::default()), events);
        let ability_scan = scan_code(0x51).unwrap();
        {
            let mut held = input.releases.held.lock();
            held.keyboard = Some(HeldInput {
                sequence: 0,
                scan: ability_scan,
                release_at: None,
            });
            held.mouse = Some(HeldInput {
                sequence: 0,
                scan: 0,
                release_at: None,
            });
        }
        input.release(ParryType::Keyboard, 0x46);
        drop(input);
        assert_eq!(*sent.lock().unwrap(), vec![ability_scan, 0]);
    }

    #[test]
    fn failed_release_retains_ownership_until_a_confirmed_release() {
        let accepted = Arc::new(AtomicBool::new(false));
        let observed = accepted.clone();
        let events = InputEvents {
            send: Some(Arc::new(move |inputs| {
                if observed.load(Ordering::Acquire) {
                    inputs.len() as u32
                } else {
                    0
                }
            })),
            ..Default::default()
        };
        let mut input = WindowsInput::with_events(AuthService::new(AuthControl::default()), events);
        input.releases.held.lock().keyboard = Some(HeldInput {
            sequence: 0,
            scan: scan_code(0x51).unwrap(),
            release_at: None,
        });
        input.release(ParryType::Keyboard, 0x46);
        assert!(input.keyboard_held());
        assert!(input.take_error().unwrap().contains("input remains held"));
        accepted.store(true, Ordering::Release);
        input.release(ParryType::Keyboard, 0x46);
        assert!(!input.keyboard_held());
        assert!(input.take_error().is_none());
    }

    #[test]
    fn a_long_mouse_hold_does_not_queue_keyboard_release_behind_it() {
        let (sender, receiver) = mpsc::channel();
        let events = InputEvents {
            send: Some(Arc::new(move |inputs| {
                for input in inputs {
                    if input.r#type == INPUT_KEYBOARD {
                        let _ = sender.send(());
                    }
                }
                inputs.len() as u32
            })),
            ..Default::default()
        };
        let input = WindowsInput::with_events(AuthService::new(AuthControl::default()), events);
        {
            let mut held = input.releases.held.lock();
            held.mouse = Some(HeldInput {
                sequence: 0,
                scan: 0,
                release_at: Some(Instant::now() + Duration::from_secs(5)),
            });
            held.keyboard = Some(HeldInput {
                sequence: 0,
                scan: scan_code(0x46).unwrap(),
                release_at: Some(Instant::now()),
            });
        }
        input.wake_releases().unwrap();
        receiver.recv_timeout(Duration::from_secs(1)).unwrap();
        assert!(!input.keyboard_held());
        assert!(input.releases.held.lock().mouse.is_some());
    }
}
