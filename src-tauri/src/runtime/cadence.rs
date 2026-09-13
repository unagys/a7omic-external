use std::mem::size_of;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::Duration;

use windows::Win32::Graphics::Gdi::{
    DEVMODEW, DISPLAY_DEVICE_ACTIVE, DISPLAY_DEVICEW, ENUM_CURRENT_SETTINGS, EnumDisplayDevicesW,
    EnumDisplaySettingsW,
};
use windows::core::PCWSTR;

const __fallback_refresh_hz: f32 = 240.0;
pub(crate) const __cadence_refresh_interval: Duration = Duration::from_secs(1);
const __normal_control_interval: Duration = Duration::from_millis(4);
const __urgent_control_interval: Duration = Duration::from_micros(500);
const __near_control_interval: Duration = Duration::from_millis(2);
static __display_refresh_hz: OnceLock<Arc<AtomicU32>> = OnceLock::new();

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RuntimeCadence {
    refresh_hz: f32,
    render_interval: Duration,
}

impl RuntimeCadence {
    pub(super) fn for_refresh_hz(refresh_hz: f32) -> Self {
        let refresh_hz = if refresh_hz.is_finite() && refresh_hz >= 30.0 {
            refresh_hz.clamp(30.0, 1_000.0)
        } else {
            __fallback_refresh_hz
        };
        let frame_nanos = (1_000_000_000.0 / refresh_hz).round().max(1.0) as u64;

        Self {
            refresh_hz,
            render_interval: Duration::from_nanos(frame_nanos),
        }
    }

    pub(crate) fn for_system() -> Self {
        Self::for_refresh_hz(cached_display_refresh_hz())
    }

    pub(super) fn refresh_hz(self) -> f32 {
        self.refresh_hz
    }

    pub(crate) fn render_interval(self) -> Duration {
        self.render_interval
    }

    pub(super) fn control_interval(
        self,
        full_rate: bool,
        combat_active: bool,
        universal_busy: bool,
        recording: bool,
        ball_tti_ms: Option<f32>,
    ) -> Duration {
        if full_rate {
            return self.render_interval;
        }
        if combat_active {
            return match ball_tti_ms.filter(|tti| tti.is_finite() && *tti >= 0.0) {
                Some(tti) if tti < 40.0 => __urgent_control_interval,
                Some(tti) if tti <= 150.0 => __near_control_interval,
                Some(_) => __normal_control_interval,
                None => self.render_interval.min(__normal_control_interval),
            };
        }
        if universal_busy {
            return self.render_interval.min(__normal_control_interval);
        }
        if recording {
            return __normal_control_interval;
        }
        __normal_control_interval
    }
}

fn cached_display_refresh_hz() -> f32 {
    let refresh_hz = __display_refresh_hz.get_or_init(|| {
        let refresh_hz = Arc::new(AtomicU32::new(__fallback_refresh_hz.to_bits()));
        let worker_refresh_hz = refresh_hz.clone();
        let worker = thread::Builder::new()
            .name("a7omic-display-cadence".to_string())
            .spawn(move || {
                loop {
                    let started = std::time::Instant::now();
                    let latest = RuntimeCadence::for_refresh_hz(system_highest_refresh_hz());
                    worker_refresh_hz.store(latest.refresh_hz().to_bits(), Ordering::Release);
                    thread::sleep(__cadence_refresh_interval.saturating_sub(started.elapsed()));
                }
            });
        if let Err(error) = worker {
            eprintln!("display cadence worker failed: {error}");
        }
        refresh_hz
    });

    f32::from_bits(refresh_hz.load(Ordering::Acquire))
}

fn system_highest_refresh_hz() -> f32 {
    let mut refresh_rates = Vec::new();
    let mut index = 0;

    loop {
        let mut display = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        let found =
            unsafe { EnumDisplayDevicesW(PCWSTR::null(), index, &mut display, 0).as_bool() };
        if !found {
            break;
        }
        index += 1;
        if !display.StateFlags.contains(DISPLAY_DEVICE_ACTIVE) {
            continue;
        }

        let mut mode = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        let available = unsafe {
            EnumDisplaySettingsW(
                PCWSTR(display.DeviceName.as_ptr()),
                ENUM_CURRENT_SETTINGS,
                &mut mode,
            )
            .as_bool()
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
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn cadence_tracks_a_479_hz_display_without_a_16_ms_plateau() {
        let cadence = RuntimeCadence::for_refresh_hz(479.0);

        assert!(cadence.render_interval() <= Duration::from_micros(2_100));
        assert_eq!(
            cadence.control_interval(false, false, true, false, None),
            cadence.render_interval()
        );
        assert_eq!(
            cadence.control_interval(true, false, false, false, None),
            cadence.render_interval()
        );
    }

    #[test]
    fn cadence_uses_the_highest_active_display_refresh() {
        let refresh_hz = highest_refresh_hz([60.0, 144.0, 479.0, 240.0]);

        assert_eq!(refresh_hz, 479.0);
        assert_eq!(
            RuntimeCadence::for_refresh_hz(refresh_hz).render_interval(),
            Duration::from_nanos(2_087_683)
        );
    }

    #[test]
    fn invalid_display_modes_do_not_override_a_real_refresh_rate() {
        assert_eq!(highest_refresh_hz([0.0, 1.0, f32::NAN, 240.0]), 240.0);
    }

    #[test]
    fn urgent_control_deadlines_scale_with_time_to_action() {
        let cadence = RuntimeCadence::for_refresh_hz(479.0);

        assert_eq!(
            cadence.control_interval(false, true, false, false, Some(200.0)),
            Duration::from_millis(4)
        );
        assert_eq!(
            cadence.control_interval(false, true, false, false, Some(80.0)),
            Duration::from_millis(2)
        );
        assert_eq!(
            cadence.control_interval(false, true, false, false, Some(20.0)),
            Duration::from_micros(500)
        );
    }

    #[test]
    fn invalid_refresh_rates_use_a_safe_240_hz_fallback() {
        let cadence = RuntimeCadence::for_refresh_hz(0.0);

        assert_eq!(cadence.refresh_hz(), 240.0);
        assert_eq!(cadence.render_interval(), Duration::from_nanos(4_166_667));
    }
}
