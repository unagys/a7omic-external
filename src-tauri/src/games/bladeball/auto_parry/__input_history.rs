use super::*;
use std::collections::VecDeque;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct InputDiagnostics {
    #[serde(default)]
    pub keyboard: DeviceInputStats,
    #[serde(default)]
    pub mouse: DeviceInputStats,
    pub events: Vec<InputEvent>,
    pub dropped: u64,
    pub ownership_known: bool,
    pub keyboard_scan: Option<u16>,
    pub mouse_held: bool,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct DeviceInputStats {
    pub presses: u64,
    pub releases: u64,
    pub completed_clicks: u64,
    pub repeated_downs: u64,
    pub unmatched_releases: u64,
    pub cps_last_second: u32,
    pub last_interval_ms: Option<u64>,
}

#[derive(Default)]
struct DeviceCounter {
    stats: DeviceInputStats,
    held: std::collections::HashSet<u16>,
    recent: VecDeque<Instant>,
    last_press: Option<Instant>,
}

impl DeviceCounter {
    fn edge(&mut self, key: u16, up: bool, now: Instant) {
        if up {
            self.stats.releases += 1;
            if self.held.remove(&key) {
                self.stats.completed_clicks += 1;
            } else {
                self.stats.unmatched_releases += 1;
            }
        } else if self.held.insert(key) {
            self.stats.presses += 1;
            self.stats.last_interval_ms = self
                .last_press
                .map(|last| now.saturating_duration_since(last).as_millis() as u64);
            self.last_press = Some(now);
            self.recent.push_back(now);
        } else {
            self.stats.repeated_downs += 1;
        }
        self.prune(now);
    }

    fn prune(&mut self, now: Instant) {
        while self
            .recent
            .front()
            .is_some_and(|at| now.saturating_duration_since(*at) >= Duration::from_secs(1))
        {
            self.recent.pop_front();
        }
        self.stats.cps_last_second = self.recent.len() as u32;
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct InputEvent {
    pub sequence: u64,
    pub owner_sequence: u64,
    pub started_at_ms: u64,
    pub completed_at_ms: u64,
    pub elapsed_us: u64,
    pub requested: u32,
    pub sent: u32,
    pub actions: Vec<InputAction>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct InputAction {
    pub scan: Option<u16>,
    pub flags: u32,
}

#[derive(Default)]
pub(super) struct InputHistory {
    sequence: u64,
    dropped: u64,
    events: VecDeque<InputEvent>,
    keyboard: DeviceCounter,
    mouse: DeviceCounter,
}

impl InputHistory {
    pub(super) fn record(
        &mut self,
        inputs: &[INPUT],
        sent: u32,
        owner: u64,
        started: Instant,
        completed: Instant,
        wall_ms: u64,
    ) {
        self.sequence = self.sequence.saturating_add(1);
        if self.events.len() == 256 {
            self.events.pop_front();
            self.dropped = self.dropped.saturating_add(1);
        }
        let actions: Vec<InputAction> = inputs
            .iter()
            .map(|input| {
                // each input's tag selects the initialized union member.
                unsafe {
                    if input.r#type == INPUT_KEYBOARD {
                        InputAction {
                            scan: Some(input.Anonymous.ki.wScan),
                            flags: input.Anonymous.ki.dwFlags.0,
                        }
                    } else {
                        InputAction {
                            scan: None,
                            flags: input.Anonymous.mi.dwFlags.0,
                        }
                    }
                }
            })
            .collect();
        for action in actions.iter().take(sent as usize) {
            if let Some(scan) = action.scan {
                self.keyboard
                    .edge(scan, action.flags & KEYEVENTF_KEYUP.0 != 0, started);
            } else {
                if action.flags & MOUSEEVENTF_LEFTDOWN.0 != 0 {
                    self.mouse.edge(0, false, started);
                }
                if action.flags & MOUSEEVENTF_LEFTUP.0 != 0 {
                    self.mouse.edge(0, true, started);
                }
            }
        }
        self.events.push_back(InputEvent {
            sequence: self.sequence,
            owner_sequence: owner,
            started_at_ms: wall_ms,
            completed_at_ms: wall_ms
                .saturating_add(completed.duration_since(started).as_millis() as u64),
            elapsed_us: completed.duration_since(started).as_micros() as u64,
            requested: inputs.len() as u32,
            sent,
            actions,
        });
    }

    pub(super) fn drain(&mut self) -> InputDiagnostics {
        self.keyboard.prune(Instant::now());
        self.mouse.prune(Instant::now());
        InputDiagnostics {
            keyboard: self.keyboard.stats.clone(),
            mouse: self.mouse.stats.clone(),
            events: self.events.drain(..).collect(),
            dropped: self.dropped,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_edges_count_completed_clicks_without_counting_releases_twice() {
        let mut device = DeviceCounter::default();
        let start = Instant::now();
        for index in 0..100 {
            let now = start + Duration::from_millis(index * 10);
            device.edge(21, false, now);
            device.edge(21, true, now);
        }
        assert_eq!(device.stats.presses, 100);
        assert_eq!(device.stats.releases, 100);
        assert_eq!(device.stats.completed_clicks, 100);
        assert_eq!(device.stats.cps_last_second, 100);
        assert_eq!(device.stats.last_interval_ms, Some(10));
        device.edge(21, false, start + Duration::from_secs(1));
        device.edge(21, false, start + Duration::from_secs(1));
        assert_eq!(device.stats.repeated_downs, 1);
        assert_eq!(device.stats.cps_last_second, 100);
        device.prune(start + Duration::from_secs(3));
        assert_eq!(device.stats.cps_last_second, 0);
    }

    #[test]
    fn history_counts_only_accepted_edges_and_separates_mouse_and_keyboard() {
        let now = Instant::now();
        let keyboard = [false, true].map(|up| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wScan: 0x21,
                    dwFlags: if up {
                        KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP
                    } else {
                        KEYEVENTF_SCANCODE
                    },
                    ..Default::default()
                },
            },
        });
        let mouse = [false, true].map(|up| INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dwFlags: if up {
                        MOUSEEVENTF_LEFTUP
                    } else {
                        MOUSEEVENTF_LEFTDOWN
                    },
                    ..Default::default()
                },
            },
        });
        let mut history = InputHistory::default();
        history.record(&keyboard, 1, 1, now, now, 1000);
        history.record(&mouse, 2, 2, now, now, 1000);
        let first = history.drain();
        assert_eq!(first.keyboard.presses, 1);
        assert_eq!(first.keyboard.completed_clicks, 0);
        assert_eq!(first.mouse.completed_clicks, 1);
        history.record(&keyboard[1..], 1, 1, now, now, 1000);
        let second = history.drain();
        assert_eq!(second.keyboard.completed_clicks, 1);
        assert_eq!(second.keyboard.releases, 1);
        assert_eq!(second.mouse.presses, 1);
    }

    #[test]
    fn input_history_keeps_releases_and_reports_overflow() {
        let mut history = InputHistory::default();
        let release = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wScan: 0x21,
                    dwFlags: KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP,
                    ..Default::default()
                },
            },
        };
        for owner in 0..258 {
            let started = Instant::now();
            history.record(
                &[release],
                1,
                owner,
                started,
                started + Duration::from_micros(1200),
                7,
            );
        }
        let drained = history.drain();
        assert_eq!(drained.events.len(), 256);
        assert_eq!(drained.dropped, 2);
        assert_eq!(drained.events[0].elapsed_us, 1200);
        assert_eq!(drained.events[0].completed_at_ms, 8);
        assert_eq!(drained.events[0].owner_sequence, 2);
        assert_eq!(drained.events[255].actions[0].scan, Some(0x21));
        assert_ne!(drained.events[255].actions[0].flags & KEYEVENTF_KEYUP.0, 0);
        assert!(history.drain().events.is_empty());
    }
}
