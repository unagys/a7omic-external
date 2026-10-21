#![allow(non_upper_case_globals)]

use std::mem::size_of;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::OnceLock;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::state::SharedState;

use windows::Win32::Graphics::Gdi::{
    DEVMODEW, DISPLAY_DEVICE_ACTIVE, DISPLAY_DEVICEW, ENUM_CURRENT_SETTINGS, EnumDisplayDevicesW, EnumDisplaySettingsW,
};
use windows::core::PCWSTR;

#[path = "cadence/clock.rs"]
mod clock;
pub(super) use clock::DisplayClock;

const fallback_refresh_hz: f32 = 240.0;

pub(super) const cadence_refresh_interval: Duration = Duration::from_secs(1);
const normal_control_interval: Duration = Duration::from_millis(4);
const urgent_control_interval: Duration = Duration::from_micros(500);
const near_control_interval: Duration = Duration::from_millis(2);

static display_refresh: OnceLock<AtomicU32> = OnceLock::new();

#[cfg(test)]
thread_local! {
    static display_discovery_calls: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn cached_refresh() -> &'static AtomicU32 {

    // first callers initialize during startup, before the runtime and UI frame loops.
    display_refresh.get_or_init(|| AtomicU32::new(system_highest_refresh_hz().to_bits()))

}

pub(super) fn start_cadence_updates(state: SharedState) -> JoinHandle<()> {

    thread::Builder::new()
        .name("fatomic-cadence".to_string())
        .spawn(move || {

            if state.is_cancelled() {
                return;
            }
            let refresh = cached_refresh();
            while !state.is_cancelled() {

                let deadline = Instant::now() + cadence_refresh_interval;
                while !state.is_cancelled() {

                    let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                        break;
                    };
                    thread::park_timeout(remaining);

                }
                if state.is_cancelled() {
                    break;
                }
                refresh.store(system_highest_refresh_hz().to_bits(), Ordering::Release);

            }

        })
        .expect("failed to start display cadence worker")

}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct RuntimeCadence {
    refresh_hz: f32,
    render_interval: Duration,
}

impl RuntimeCadence {
    pub(super) fn for_refresh_hz(refresh_hz: f32) -> Self {

        let refresh_hz = if refresh_hz.is_finite() && refresh_hz >= 30.0 {
            refresh_hz.clamp(30.0, 1_000.0)
        } else {
            fallback_refresh_hz
        };
        let frame_nanos = (1_000_000_000.0 / refresh_hz).round().max(1.0) as u64;

        Self {
            refresh_hz,
            render_interval: Duration::from_nanos(frame_nanos),
        }

    }

    pub(super) fn for_system() -> Self {

        Self::for_refresh_hz(f32::from_bits(cached_refresh().load(Ordering::Acquire)))

    }

    pub(super) fn refresh_hz(self) -> f32 {

        self.refresh_hz

    }

    pub(super) fn render_interval(self) -> Duration {

        self.render_interval

    }

    pub(super) fn control_interval(
        self,
        combat_active: bool,
        universal_busy: bool,
        recording: bool,
        ball_tti_ms: Option<f32>,
    ) -> Duration {

        if combat_active {
            return match ball_tti_ms.filter(|tti| tti.is_finite() && *tti >= 0.0) {

                Some(tti) if tti < 40.0 => urgent_control_interval,
                Some(tti) if tti <= 150.0 => near_control_interval,
                _ => normal_control_interval,

            };
        }
        if universal_busy {
            return self.render_interval.min(normal_control_interval);
        }
        if recording {
            return normal_control_interval;
        }
        normal_control_interval

    }
}

fn system_highest_refresh_hz() -> f32 {

    #[cfg(test)]
    display_discovery_calls.with(|calls| calls.set(calls.get() + 1));

    let mut refresh_rates = Vec::new();
    let mut index = 0;

    loop {

        let mut display = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        let found = unsafe { EnumDisplayDevicesW(PCWSTR::null(), index, &mut display, 0).as_bool() };
        if !found {
            break;
        }
        index += 1;
        if !display.StateFlags.contains(DISPLAY_DEVICE_ACTIVE) {
            continue;
        }

        let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
        let available = unsafe {
            EnumDisplaySettingsW(PCWSTR(display.DeviceName.as_ptr()), ENUM_CURRENT_SETTINGS, &mut mode).as_bool()
        };
        if available {
            refresh_rates.push(mode.dmDisplayFrequency as f32);
        }

    }

    highest_refresh_hz(refresh_rates)

}

fn highest_refresh_hz(refresh_rates: impl IntoIterator<Item = f32>) -> f32 {

    refresh_rates
        .into_iter()
        .filter(|refresh_hz| refresh_hz.is_finite() && *refresh_hz >= 30.0)
        .fold(0.0, f32::max)

}

#[cfg(test)]
#[path = "../../../tests/unit/runtime/presentation/cadence/inline_tests.rs"]
mod tests;
