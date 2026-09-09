use std::mem::size_of;
use std::sync::LazyLock;
use std::sync::atomic::{
    AtomicBool, AtomicI32, AtomicI64, AtomicU8, AtomicU64, AtomicUsize, Ordering,
};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::{
    GetRegisteredRawInputDevices, RAWINPUTDEVICE, RAWINPUTDEVICE_FLAGS, RIDEV_INPUTSINK,
    RegisterRawInputDevices,
};
use windows::Win32::UI::Shell::SetWindowSubclass;
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

use super::platform_input::RecordedInput;

#[path = "__raw_input/__aim.rs"]
mod aim;
#[path = "__raw_input/__observe.rs"]
mod observe;

pub(crate) use aim::request_aim;

use observe::capture_proc;

pub(crate) const __max_events: usize = 8192;
pub(crate) const __max_duration: Duration = Duration::from_secs(30);
const __subclass: usize = 0xA70C_4D41;
static __capture: LazyLock<Mutex<Capture>> = LazyLock::new(|| Mutex::new(Capture::default()));
static __enabled: AtomicBool = AtomicBool::new(false);
static __lost: AtomicBool = AtomicBool::new(false);
static __count: AtomicUsize = AtomicUsize::new(0);
static __look_x: AtomicI32 = AtomicI32::new(0);
static __look_y: AtomicI32 = AtomicI32::new(0);
static __mode: AtomicU8 = AtomicU8::new(0);
static __aim_x: AtomicI64 = AtomicI64::new(0);
static __aim_y: AtomicI64 = AtomicI64::new(0);
static __aim_sequence: AtomicU64 = AtomicU64::new(0);
static __aim_epoch: AtomicU64 = AtomicU64::new(0);
static __aim_pressed: AtomicU8 = AtomicU8::new(0);
static __aim_right_pressed: AtomicU8 = AtomicU8::new(0);
static __aim_press_at: AtomicU64 = AtomicU64::new(0);
static __aim_clock: LazyLock<Instant> = LazyLock::new(Instant::now);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(u8)]
enum CaptureMode {
    #[default]
    Record,
    Look,
    Aim,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AimMotion {
    pub(crate) epoch: u64,
    pub(crate) x: i64,
    pub(crate) y: i64,
    pub(crate) sequence: u64,
    pub(crate) pressed: Option<bool>,
    pub(crate) right_pressed: Option<bool>,
    pub(crate) pressed_at: Option<Instant>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MacroEvent {
    pub(crate) at: Duration,
    pub(crate) input: RecordedInput,
}

#[derive(Default)]
pub(crate) struct MacroClip {
    pub(crate) events: Vec<MacroEvent>,
    pub(crate) duration: Duration,
}

#[derive(Clone, Copy)]
struct Registration {
    hwnd: usize,
    usage: u16,
    flags: u32,
}

impl Registration {
    fn device(self, capture: bool) -> RAWINPUTDEVICE {
        RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: self.usage,
            dwFlags: RAWINPUTDEVICE_FLAGS(self.flags)
                | if capture {
                    RIDEV_INPUTSINK
                } else {
                    RAWINPUTDEVICE_FLAGS(0)
                },
            hwndTarget: HWND(self.hwnd as *mut _),
        }
    }
}

struct Capture {
    installed: Vec<usize>,
    previous: Vec<Registration>,
    target: usize,
    started: Option<Instant>,
    clip: MacroClip,
    keys: [bool; 512],
    excluded: [u16; 2],
    mode: CaptureMode,
    buttons: u8,
    error: Option<String>,
}

impl Default for Capture {
    fn default() -> Self {
        Self {
            installed: Vec::new(),
            previous: Vec::new(),
            target: 0,
            started: None,
            clip: MacroClip::default(),
            keys: [false; 512],
            excluded: [0; 2],
            mode: CaptureMode::Record,
            buttons: 0,
            error: None,
        }
    }
}

fn registrations() -> Result<Vec<RAWINPUTDEVICE>, String> {
    let mut devices = [RAWINPUTDEVICE::default(); 64];
    let mut count = devices.len() as u32;
    // the bounded array is aligned and remains alive for the entire Win32 call.
    let result = unsafe {
        GetRegisteredRawInputDevices(
            Some(devices.as_mut_ptr()),
            &mut count,
            size_of::<RAWINPUTDEVICE>() as u32,
        )
    };
    if result == u32::MAX || result as usize > devices.len() {
        return Err(format!(
            "raw input registration query failed: {}",
            windows::core::Error::from_win32()
        ));
    }
    Ok(devices[..result as usize]
        .iter()
        .copied()
        .filter(|device| device.usUsagePage == 1 && matches!(device.usUsage, 2 | 6))
        .collect())
}

pub(crate) fn install() -> Result<(), String> {
    let devices = registrations()?;
    if devices.len() != 2 {
        return Err("the application raw input window is unavailable".to_string());
    }
    let mut capture = __capture.lock();
    for device in devices {
        let hwnd = device.hwndTarget;
        if capture.installed.contains(&(hwnd.0 as usize)) {
            continue;
        }
        // Tao owns this window. Subclass it only on its own event-loop thread.
        if hwnd.0.is_null()
            || unsafe { GetWindowThreadProcessId(hwnd, None) } != unsafe { GetCurrentThreadId() }
        {
            return Err("raw input window belongs to a different thread".to_string());
        }
        if !unsafe { SetWindowSubclass(hwnd, Some(capture_proc), __subclass, 0) }.as_bool() {
            return Err("raw input callback could not be installed".to_string());
        }
        capture.installed.push(hwnd.0 as usize);
    }
    drop(capture);
    aim::install()?;
    Ok(())
}

pub(crate) fn start_recording(target: usize, excluded: [u16; 2]) -> Result<(), String> {
    start(target, excluded, CaptureMode::Record)
}

pub(crate) fn start_look(target: usize) -> Result<(), String> {
    start(target, [0; 2], CaptureMode::Look)
}

/**begin aim input observation */
fn start_aim(target: usize) -> Result<(), String> {
    start(target, [0; 2], CaptureMode::Aim)
}

/**begin latest physical aim input */
pub(crate) fn aim_motion() -> Option<AimMotion> {
    if !aim::requested()
        || !__enabled.load(Ordering::Acquire)
        || __lost.load(Ordering::Acquire)
        || __mode.load(Ordering::Acquire) != CaptureMode::Aim as u8
    {
        return None;
    }
    let sequence = __aim_sequence.load(Ordering::Acquire);
    if sequence & 1 != 0 {
        return None;
    }
    let x = __aim_x.load(Ordering::Acquire);
    let y = __aim_y.load(Ordering::Acquire);
    let epoch = __aim_epoch.load(Ordering::Acquire);
    let pressed = __aim_pressed.load(Ordering::Acquire);
    let right_pressed = __aim_right_pressed.load(Ordering::Acquire);
    let pressed_at = __aim_press_at.load(Ordering::Acquire);
    if __aim_sequence.load(Ordering::Acquire) != sequence || !__enabled.load(Ordering::Acquire) {
        return None;
    }
    Some(AimMotion {
        epoch,
        x,
        y,
        sequence,
        pressed: match pressed {
            1 => Some(false),
            2 => Some(true),
            _ => None,
        },
        right_pressed: match right_pressed {
            1 => Some(false),
            2 => Some(true),
            _ => None,
        },
        pressed_at: (pressed == 2 && pressed_at != 0)
            .then(|| __aim_clock.checked_add(Duration::from_nanos(pressed_at - 1)))
            .flatten(),
    })
}

pub(crate) fn look_delta() -> Result<(i32, i32), String> {
    if !__enabled.load(Ordering::Acquire) || __lost.load(Ordering::Acquire) {
        return Err("freecam mouse input lost focus or overflowed".to_string());
    }
    Ok((
        __look_x.swap(0, Ordering::AcqRel),
        __look_y.swap(0, Ordering::AcqRel),
    ))
}

fn start(target: usize, excluded: [u16; 2], mode: CaptureMode) -> Result<(), String> {
    let mut devices = registrations()?;
    let mut capture = __capture.lock();
    if mode != CaptureMode::Aim && capture.mode == CaptureMode::Aim && capture.started.is_some() {
        stop_capture(&mut capture)?;
        devices = registrations()?;
    }
    if !capture.previous.is_empty() || capture.started.is_some() {
        return Err("the previous raw input session has not stopped".to_string());
    }
    if target == 0
        || devices.len() != 2
        || devices
            .iter()
            .any(|device| !capture.installed.contains(&(device.hwndTarget.0 as usize)))
    {
        return Err("raw input capture is unavailable".to_string());
    }
    let previous: Vec<_> = devices
        .iter()
        .map(|device| Registration {
            hwnd: device.hwndTarget.0 as usize,
            usage: device.usUsage,
            flags: device.dwFlags.0,
        })
        .collect();
    let enabled: Vec<_> = previous.iter().map(|device| device.device(true)).collect();
    // keep Tao's registration; only add background delivery while input is owned.
    unsafe { RegisterRawInputDevices(&enabled, size_of::<RAWINPUTDEVICE>() as u32) }
        .map_err(|error| error.to_string())?;
    capture.previous = previous;
    capture.target = target;
    capture.started = Some(Instant::now());
    capture.clip = MacroClip {
        events: if mode != CaptureMode::Record {
            Vec::new()
        } else {
            Vec::with_capacity(__max_events)
        },
        duration: Duration::ZERO,
    };
    capture.keys.fill(false);
    capture.excluded = excluded;
    capture.mode = mode;
    capture.buttons = 0;
    capture.error = None;
    __lost.store(false, Ordering::Release);
    __count.store(0, Ordering::Release);
    __look_x.store(0, Ordering::Release);
    __look_y.store(0, Ordering::Release);
    __aim_sequence.fetch_add(1, Ordering::AcqRel);
    __aim_epoch.fetch_add(1, Ordering::Release);
    __aim_x.store(0, Ordering::Release);
    __aim_y.store(0, Ordering::Release);
    __aim_pressed.store(0, Ordering::Release);
    __aim_right_pressed.store(0, Ordering::Release);
    __aim_press_at.store(0, Ordering::Release);
    __aim_sequence.fetch_add(1, Ordering::Release);
    __mode.store(mode as u8, Ordering::Release);
    if mode == CaptureMode::Aim {
        aim::set_target(target);
    }
    __enabled.store(true, Ordering::Release);
    drop(capture);
    Ok(())
}

pub(crate) fn progress() -> (usize, bool) {
    (
        __count.load(Ordering::Acquire),
        !__enabled.load(Ordering::Acquire) || __lost.load(Ordering::Acquire),
    )
}

pub(crate) fn stop() -> Result<MacroClip, String> {
    let mut capture = __capture.lock();
    let result = stop_capture(&mut capture);
    drop(capture);
    aim::wake();
    result
}

fn stop_capture(capture: &mut Capture) -> Result<MacroClip, String> {
    if capture.mode == CaptureMode::Aim {
        aim::set_target(0);
    }
    __enabled.store(false, Ordering::Release);
    if !capture.previous.is_empty() {
        let current = registrations()?;
        let mut restore = Vec::new();
        for previous in &capture.previous {
            let device = current
                .iter()
                .find(|device| device.usUsage == previous.usage);
            if device == Some(&previous.device(true)) {
                restore.push(previous.device(false));
            } else if device != Some(&previous.device(false)) {
                return Err(
                    "raw input registration changed; capture cleanup is pending".to_string()
                );
            }
        }
        if !restore.is_empty() {
            unsafe { RegisterRawInputDevices(&restore, size_of::<RAWINPUTDEVICE>() as u32) }
                .map_err(|error| error.to_string())?;
        }
        capture.previous.clear();
    }
    if let Some(started) = capture.started.take() {
        capture.clip.duration = started.elapsed().min(__max_duration);
    }
    if __lost.swap(false, Ordering::AcqRel) {
        capture.error = Some("macro capture overflowed; record a shorter clip".to_string());
    }
    if let Some(error) = capture.error.take() {
        capture.clip = MacroClip::default();
        return Err(error);
    }
    Ok(std::mem::take(&mut capture.clip))
}
