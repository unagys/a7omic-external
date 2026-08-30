use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};
use windows::Win32::System::Threading::{
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, INFINITE, SetWaitableTimer,
    TIMER_ALL_ACCESS, WaitForSingleObject,
};

use crate::platform::platform_input::{InputDispatchReceipt, InputRequest, InputSink};
use crate::settings::{BladeBallAutoCurveMode, BladeBallAutoCurveSettings};

const __CURVE_WAIT: Duration = Duration::from_millis(10);

#[derive(Clone, Copy, Debug)]
pub(super) struct CurvePlan {
    pub(super) mode: BladeBallAutoCurveMode,
    pub(super) x: i32,
    pub(super) y: i32,
}

pub(super) struct CurveOutcome<S, V> {
    pub(super) plan: Option<CurvePlan>,
    pub(super) moved: bool,
    pub(super) wait_ns: Option<u64>,
    pub(super) blocked: Option<S>,
    pub(super) revalidated: Option<V>,
    pub(super) parry_accepted: bool,
    pub(super) inverse_inserted: bool,
    error: Option<String>,
    inverse_error: Option<String>,
}

impl<S, V> CurveOutcome<S, V> {
    fn empty() -> Self {
        Self {
            plan: None,
            moved: false,
            wait_ns: None,
            blocked: None,
            revalidated: None,
            parry_accepted: false,
            inverse_inserted: false,
            error: None,
            inverse_error: None,
        }
    }

    pub(super) fn error(&self) -> Option<String> {
        match (&self.error, &self.inverse_error) {
            (Some(error), Some(inverse)) => {
                Some(format!("{error}; curve inverse failed: {inverse}"))
            }
            (Some(error), None) => Some(error.clone()),
            (None, Some(inverse)) => Some(format!("curve inverse failed: {inverse}")),
            (None, None) => None,
        }
    }
}

pub(super) struct CurveRuntime {
    timer: Option<HighResolutionTimer>,
    inverse_fault: bool,
}

impl Default for CurveRuntime {
    fn default() -> Self {
        Self {
            timer: HighResolutionTimer::new(),
            inverse_fault: false,
        }
    }
}

impl CurveRuntime {
    pub(super) fn reset(&mut self) {
        self.inverse_fault = false;
    }

    pub(super) fn observe_active(&mut self, active: bool) {
        if !active {
            self.reset();
        }
    }

    pub(super) fn execute<I, R, P, S, V>(
        &mut self,
        input: &mut I,
        settings: &BladeBallAutoCurveSettings,
        revalidate: R,
        parry: P,
    ) -> CurveOutcome<S, V>
    where
        I: InputSink,
        R: FnOnce(&mut I) -> Result<V, (S, Option<String>)>,
        P: FnOnce(&mut I) -> Result<bool, String>,
    {
        let mut outcome = CurveOutcome::empty();
        if self.inverse_fault {
            outcome.error = Some("curve inverse fault is latched".to_string());
            return outcome;
        }
        let plan = match curve_plan(settings) {
            Ok(plan) => plan,
            Err(error) => {
                outcome.error = Some(error);
                return outcome;
            }
        };
        outcome.plan = Some(plan);
        if let Err(error) = move_mouse(input, plan.x, plan.y) {
            outcome.error = Some(error);
            return outcome;
        }
        outcome.moved = true;
        outcome.wait_ns = Some(self.wait());

        match revalidate(input) {
            Ok(value) => {
                match parry(input) {
                    Ok(true) => outcome.parry_accepted = true,
                    Ok(false) => {
                        outcome.error = Some("input down event was not accepted".to_string())
                    }
                    Err(error) => outcome.error = Some(error),
                }
                outcome.revalidated = Some(value);
            }
            Err((status, error)) => {
                outcome.blocked = Some(status);
                outcome.error = error;
            }
        }

        let inverse = plan
            .x
            .checked_neg()
            .zip(plan.y.checked_neg())
            .ok_or_else(|| "curve inverse exceeds the input range".to_string())
            .and_then(|(x, y)| move_mouse(input, x, y));
        match inverse {
            Ok(()) => outcome.inverse_inserted = true,
            Err(error) => {
                self.inverse_fault = true;
                outcome.inverse_error = Some(error);
            }
        }
        outcome
    }

    fn wait(&self) -> u64 {
        let started = Instant::now();
        let waited = self
            .timer
            .as_ref()
            .is_some_and(|timer| timer.wait(__CURVE_WAIT));
        if !waited {
            thread::sleep(__CURVE_WAIT);
        }
        let elapsed = started.elapsed();
        if elapsed < __CURVE_WAIT {
            thread::sleep(__CURVE_WAIT - elapsed);
        }
        u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX)
    }
}

struct HighResolutionTimer {
    handle: HANDLE,
}

impl HighResolutionTimer {
    fn new() -> Option<Self> {
        unsafe {
            CreateWaitableTimerExW(
                None,
                windows::core::PCWSTR::null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS.0,
            )
            .ok()
            .map(|handle| Self { handle })
        }
    }

    fn wait(&self, duration: Duration) -> bool {
        let hundred_nanoseconds = (duration.as_nanos() / 100).max(1).min(i64::MAX as u128) as i64;
        let due_time = -hundred_nanoseconds;
        if unsafe { SetWaitableTimer(self.handle, &due_time, 0, None, None, false) }.is_err() {
            return false;
        }
        unsafe {
            WaitForSingleObject(self.handle, INFINITE);
        }
        true
    }
}

impl Drop for HighResolutionTimer {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.handle);
        }
    }
}

fn curve_plan(settings: &BladeBallAutoCurveSettings) -> Result<CurvePlan, String> {
    let sensitivity = settings.camera_sensitivity;
    if !sensitivity.is_finite() || sensitivity <= 0.0 {
        return Err("curve camera sensitivity is invalid".to_string());
    }
    let scale = 0.2_f32 / sensitivity;
    let (x, y) = match settings.mode {
        BladeBallAutoCurveMode::Backwards => {
            let y = if settings.customize_angle {
                settings.backwards_y
            } else {
                350.0
            };
            (checked_delta(1800.0, scale)?, checked_delta(-y, scale)?)
        }
        BladeBallAutoCurveMode::Randomized => (
            checked_delta(sample_inclusive(-2000, 2000)? as f32, scale)?,
            checked_delta(sample_inclusive(-500, 500)? as f32, scale)?,
        ),
        BladeBallAutoCurveMode::Accelerated => {
            let y = if settings.customize_angle {
                settings.accelerated_y
            } else {
                450.0
            };
            (0, checked_delta(-y, scale)?)
        }
    };
    Ok(CurvePlan {
        mode: settings.mode,
        x,
        y,
    })
}

fn checked_delta(value: f32, scale: f32) -> Result<i32, String> {
    let scaled = value * scale;
    let scaled_f64 = f64::from(scaled);
    if !scaled.is_finite() || scaled_f64 < f64::from(i32::MIN) || scaled_f64 > f64::from(i32::MAX) {
        return Err("curve movement exceeds the input range".to_string());
    }
    Ok(scaled.trunc() as i32)
}

fn system_random_u32() -> Result<u32, String> {
    let mut bytes = [0_u8; 4];
    let status = unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    if status.0 < 0 {
        return Err(format!(
            "curve system random failed: 0x{:08x}",
            status.0 as u32
        ));
    }
    Ok(u32::from_le_bytes(bytes))
}

fn sample_inclusive(min: i32, max: i32) -> Result<i32, String> {
    let width = u64::try_from(i64::from(max) - i64::from(min) + 1)
        .map_err(|_| "curve random range is invalid".to_string())?;
    if width == 0 || width > (u64::from(u32::MAX) + 1) {
        return Err("curve random range is invalid".to_string());
    }
    let sample_space = u64::from(u32::MAX) + 1;
    let limit = sample_space - sample_space % width;
    loop {
        let value = u64::from(system_random_u32()?);
        if value < limit {
            return i32::try_from(i64::from(min) + (value % width) as i64)
                .map_err(|_| "curve random sample exceeds the input range".to_string());
        }
    }
}

fn move_mouse(input: &mut impl InputSink, x: i32, y: i32) -> Result<(), String> {
    match input.send_input(InputRequest::MoveMouse { x, y })? {
        InputDispatchReceipt::MouseMoved => Ok(()),
        _ => Err("input dispatcher returned the wrong curve receipt".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct FakeInput {
        events: Vec<String>,
    }

    impl InputSink for FakeInput {
        fn send_input(&mut self, request: InputRequest) -> Result<InputDispatchReceipt, String> {
            let InputRequest::MoveMouse { x, y } = request else {
                return Err("unexpected fake input request".to_string());
            };
            self.events.push(format!("move:{x},{y}"));
            Ok(InputDispatchReceipt::MouseMoved)
        }
    }

    fn accelerated_settings() -> BladeBallAutoCurveSettings {
        BladeBallAutoCurveSettings {
            mode: BladeBallAutoCurveMode::Accelerated,
            customize_angle: true,
            accelerated_y: 100.0,
            camera_sensitivity: 0.2,
            ..Default::default()
        }
    }

    #[test]
    fn curve_moves_parries_and_inserts_inverse_in_order() {
        let mut runtime = CurveRuntime::default();
        let mut input = FakeInput::default();
        let outcome = runtime.execute(
            &mut input,
            &accelerated_settings(),
            |_| Ok::<(), ((), Option<String>)>(()),
            |input| {
                input.events.push("parry".to_string());
                Ok(true)
            },
        );

        assert_eq!(input.events, ["move:0,-100", "parry", "move:0,100"]);
        assert!(outcome.parry_accepted);
        assert!(outcome.inverse_inserted);
        assert!(outcome.wait_ns.is_some_and(|elapsed| elapsed >= 10_000_000));
    }

    #[test]
    fn curve_inserts_inverse_after_parry_rejection() {
        let mut runtime = CurveRuntime::default();
        let mut input = FakeInput::default();
        let outcome = runtime.execute(
            &mut input,
            &accelerated_settings(),
            |_| Ok::<(), ((), Option<String>)>(()),
            |input| {
                input.events.push("parry".to_string());
                Err("parry rejected".to_string())
            },
        );

        assert_eq!(input.events, ["move:0,-100", "parry", "move:0,100"]);
        assert!(!outcome.parry_accepted);
        assert!(outcome.inverse_inserted);
        assert_eq!(outcome.error().as_deref(), Some("parry rejected"));
    }
}
