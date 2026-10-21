use super::*;

#[derive(Clone, Copy)]
pub(super) struct HeldInput {
    pub(super) scan: u16,
    pub(super) sequence: u64,
    pub(super) release_at: Option<Instant>,
}

#[derive(Default)]
pub(super) struct HeldInputs {
    pub(super) keyboard: Option<HeldInput>,
    pub(super) mouse: Option<HeldInput>,
    pub(super) right_mouse: Option<HeldInput>,
    pub(super) stopped: bool,
}

pub(super) struct InputReleases {
    pub(super) held: parking_lot::Mutex<HeldInputs>,
    pub(super) ready: Result<InputWait, String>,
}

impl Default for InputReleases {
    fn default() -> Self {

        Self { held: parking_lot::Mutex::default(), ready: InputWait::new() }

    }
}

impl HeldInputs {
    pub(super) fn release_due(&mut self, now: Instant, error: &Mutex<Option<String>>, events: &InputEvents) {

        for keyboard in [true, false] {

            let input = if keyboard { self.keyboard } else { self.mouse };
            if input.and_then(|input| input.release_at).is_some_and(|due| due <= now) {
                self.release(keyboard, error, events);
            }

        }

        if self.right_mouse.and_then(|input| input.release_at).is_some_and(|due| due <= now) {
            self.release_right(error, events);
        }

    }

    pub(super) fn release(&mut self, keyboard: bool, error: &Mutex<Option<String>>, events: &InputEvents) {

        let slot = if keyboard { &mut self.keyboard } else { &mut self.mouse };
        let Some(held) = slot.as_ref() else { return };

        let input = if keyboard {
            keyboard_input(held.scan, true)
        } else {
            mouse_button_input(true)
        };

        Self::release_slot(slot, input, error, events);

    }

    pub(super) fn release_right(&mut self, error: &Mutex<Option<String>>, events: &InputEvents) {

        Self::release_slot(&mut self.right_mouse, right_mouse_input(true), error, events);

    }

    fn release_slot(slot: &mut Option<HeldInput>, input: INPUT, error: &Mutex<Option<String>>, events: &InputEvents) {

        let Some(held) = slot.as_mut() else { return };

        if release_input(input, held.sequence, error, events) {
            *slot = None;
        } else {
            // keep ownership after a rejected release, and stop automatic retries.
            held.release_at = None;
        }

    }

    pub(super) fn release_all(&mut self, error: &Mutex<Option<String>>, events: &InputEvents) {

        self.release(true, error, events);
        self.release(false, error, events);
        self.release_right(error, events);

    }
}

impl WindowsInput {
    pub(super) fn with_events(auth: AuthService, events: InputEvents) -> Self {

        #[cfg(test)]
        super::native::input_constructions.with(|count| count.set(count.get() + 1));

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

                    held.release_due(Instant::now(), &worker_error, &worker_events);
                    next = [held.keyboard, held.mouse, held.right_mouse]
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

    pub(super) fn wake_releases(&self) -> Result<(), String> {

        let result = self.releases.ready.as_ref().map_err(Clone::clone).and_then(InputWait::notify_one);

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
}
