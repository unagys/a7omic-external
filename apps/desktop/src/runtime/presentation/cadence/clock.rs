use std::mem::size_of;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use parking_lot::{Condvar, Mutex};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ERROR_NOT_FOUND, IDXGIFactory1, IDXGIOutput};
use windows::Win32::Graphics::Gdi::{DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW};
use windows::core::PCWSTR;

use super::cadence_refresh_interval;

const display_clock_timeout: Duration = Duration::from_secs(2);

pub(in crate::runtime) struct DisplayClock {
    shared: Arc<(Mutex<DisplayClockState>, Condvar, Condvar)>,
    discovery: Option<JoinHandle<()>>,
    thread: Option<JoinHandle<()>>,
    last_tick: u64,
}

#[derive(Default)]
struct DisplayClockState {
    latest: Option<Result<IDXGIOutput, String>>,
    clock_error: Option<String>,
    tick: u64,
    stopped: bool,
}

impl DisplayClock {
    pub(in crate::runtime) fn new() -> Self {

        let shared = Arc::new((Mutex::new(DisplayClockState::default()), Condvar::new(), Condvar::new()));
        let worker = shared.clone();
        let discovery = thread::Builder::new().name("fatomic-display".into()).spawn(move || {

            let mut factory = None;
            loop {

                let output = Self::refresh(&mut factory);
                let (lock, ready, refresh) = &*worker;
                let mut state = lock.lock();
                if state.stopped {
                    break;
                }
                state.latest = Some(output);
                ready.notify_all();
                refresh.wait_for(&mut state, cadence_refresh_interval);
                if state.stopped {
                    break;
                }

            }

        });
        let discovery = match discovery {

            Ok(thread) => Some(thread),
            Err(error) => {

                shared.0.lock().latest = Some(Err(error.to_string()));
                None

            }

        };
        let worker = shared.clone();
        let thread = thread::Builder::new().name("fatomic-vblank".into()).spawn(move || {

            let mut output = None;
            loop {

                {

                    let mut state = worker.0.lock();
                    while !state.stopped && output.is_none() && state.latest.is_none() {
                        worker.1.wait(&mut state);
                    }
                    if state.stopped {
                        break;
                    }
                    if let Some(latest) = state.latest.take() {
                        match latest {

                            Ok(selected) => {

                                output = Some(selected);
                                state.clock_error = None;

                            }
                            Err(error) => {

                                output = None;
                                state.clock_error = Some(error);
                                worker.1.notify_all();
                                continue;

                            }

                        }
                    }

                }
                // keep the physical clock running while a renderer is busy with its previous frame.
                let result = unsafe { output.as_ref().unwrap().WaitForVBlank() };
                let mut state = worker.0.lock();
                match result {

                    Ok(()) => {

                        state.tick = state.tick.wrapping_add(1).max(1);
                        state.clock_error = None;

                    }
                    Err(error) => {

                        output = None;
                        state.clock_error = Some(error.to_string());

                    }

                }
                worker.1.notify_all();

            }

        });
        let thread = match thread {

            Ok(thread) => Some(thread),
            Err(error) => {

                shared.0.lock().clock_error = Some(error.to_string());
                None

            }

        };
        // startup may wait for discovery; visible frames never enumerate outputs.
        let started = Instant::now();
        let mut state = shared.0.lock();
        while state.tick == 0 && state.clock_error.is_none() && started.elapsed() < display_clock_timeout {
            shared.1.wait_for(&mut state, display_clock_timeout.saturating_sub(started.elapsed()));
        }
        if state.tick == 0 && state.clock_error.is_none() {
            state.clock_error = Some("display clock initialization timed out".to_string());
        }
        drop(state);
        Self { shared, discovery, thread, last_tick: 0 }

    }

    pub(in crate::runtime) fn wait(&mut self) -> Result<(), String> {

        let started = Instant::now();
        let mut state = self.shared.0.lock();
        while !state.stopped && state.clock_error.is_none() && state.tick == self.last_tick {

            let remaining = display_clock_timeout.saturating_sub(started.elapsed());
            if remaining.is_zero() {

                state.clock_error = Some("display clock stopped signaling frames".to_string());
                break;

            }
            self.shared.1.wait_for(&mut state, remaining);

        }
        if let Some(error) = &state.clock_error {
            return Err(error.clone());
        }
        if state.stopped {
            return Err("display clock stopped".to_string());
        }
        // missed clock ticks coalesce; no stale visual state or frame waits are queued.
        self.last_tick = state.tick;
        Ok(())

    }

    fn refresh(factory: &mut Option<IDXGIFactory1>) -> Result<IDXGIOutput, String> {

        if factory.as_ref().is_none_or(|factory| !unsafe { factory.IsCurrent().as_bool() }) {
            *factory = Some(unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }.map_err(|error| error.to_string())?);
        }
        let factory = factory.as_ref().unwrap();
        let mut selected = None;
        let mut refresh_hz = 0.0;
        let mut adapter_index = 0;
        loop {

            let adapter = match unsafe { factory.EnumAdapters1(adapter_index) } {

                Ok(adapter) => adapter,
                Err(error) if error.code() == DXGI_ERROR_NOT_FOUND => break,
                Err(error) => return Err(error.to_string()),

            };
            adapter_index += 1;
            let mut output_index = 0;
            loop {

                let output = match unsafe { adapter.EnumOutputs(output_index) } {

                    Ok(output) => output,
                    Err(error) if error.code() == DXGI_ERROR_NOT_FOUND => break,
                    Err(error) => return Err(error.to_string()),

                };
                output_index += 1;
                let description = unsafe { output.GetDesc() }.map_err(|error| error.to_string())?;
                if !description.AttachedToDesktop.as_bool() {
                    continue;
                }
                let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
                // description and mode own their utf-16 name and output buffers for the call.
                let available = unsafe {
                    EnumDisplaySettingsW(PCWSTR(description.DeviceName.as_ptr()), ENUM_CURRENT_SETTINGS, &mut mode)
                        .as_bool()
                };
                let hz = mode.dmDisplayFrequency as f32;
                if available && hz >= 30.0 && hz > refresh_hz {

                    refresh_hz = hz;
                    selected = Some(output);

                }

            }

        }
        selected.ok_or_else(|| "no active display clock is available".to_string())

    }
}

impl Drop for DisplayClock {
    fn drop(&mut self) {

        self.shared.0.lock().stopped = true;
        self.shared.1.notify_all();
        self.shared.2.notify_all();
        if let Some(thread) = self.discovery.take() {
            let _ = thread.join();
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }

    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/runtime/presentation/cadence/clock/inline_tests.rs"]
mod tests;
