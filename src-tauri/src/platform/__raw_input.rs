use std::mem::size_of;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};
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

#[path = "__raw_input/__observe.rs"]
mod observe;

use observe::capture_proc;

pub(crate) const __MAX_EVENTS: usize = 8192;
pub(crate) const __MAX_DURATION: Duration = Duration::from_secs(30);
const __SUBCLASS: usize = 0xA70C_4D41;
static __CAPTURE: LazyLock<Mutex<Capture>> = LazyLock::new(|| Mutex::new(Capture::default()));
static __ENABLED: AtomicBool = AtomicBool::new(false);
static __LOST: AtomicBool = AtomicBool::new(false);
static __COUNT: AtomicUsize = AtomicUsize::new(0);
static __LOOK_X: AtomicI32 = AtomicI32::new(0);
static __LOOK_Y: AtomicI32 = AtomicI32::new(0);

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
    look: bool,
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
            look: false,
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
    let mut capture = __CAPTURE.lock();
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
        if !unsafe { SetWindowSubclass(hwnd, Some(capture_proc), __SUBCLASS, 0) }.as_bool() {
            return Err("raw input callback could not be installed".to_string());
        }
        capture.installed.push(hwnd.0 as usize);
    }
    Ok(())
}

pub(crate) fn start_recording(target: usize, excluded: [u16; 2]) -> Result<(), String> {
    start(target, excluded, false)
}

pub(crate) fn start_look(target: usize) -> Result<(), String> {
    start(target, [0; 2], true)
}

pub(crate) fn look_delta() -> Result<(i32, i32), String> {
    if !__ENABLED.load(Ordering::Acquire) || __LOST.load(Ordering::Acquire) {
        return Err("freecam mouse input lost focus or overflowed".to_string());
    }
    Ok((
        __LOOK_X.swap(0, Ordering::AcqRel),
        __LOOK_Y.swap(0, Ordering::AcqRel),
    ))
}

fn start(target: usize, excluded: [u16; 2], look: bool) -> Result<(), String> {
    let devices = registrations()?;
    let mut capture = __CAPTURE.lock();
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
        events: if look {
            Vec::new()
        } else {
            Vec::with_capacity(__MAX_EVENTS)
        },
        duration: Duration::ZERO,
    };
    capture.keys.fill(false);
    capture.excluded = excluded;
    capture.look = look;
    capture.buttons = 0;
    capture.error = None;
    __LOST.store(false, Ordering::Release);
    __COUNT.store(0, Ordering::Release);
    __LOOK_X.store(0, Ordering::Release);
    __LOOK_Y.store(0, Ordering::Release);
    drop(capture);
    __ENABLED.store(true, Ordering::Release);
    Ok(())
}

pub(crate) fn progress() -> (usize, bool) {
    (
        __COUNT.load(Ordering::Acquire),
        !__ENABLED.load(Ordering::Acquire) || __LOST.load(Ordering::Acquire),
    )
}

pub(crate) fn stop() -> Result<MacroClip, String> {
    __ENABLED.store(false, Ordering::Release);
    let mut capture = __CAPTURE.lock();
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
        capture.clip.duration = started.elapsed().min(__MAX_DURATION);
    }
    if __LOST.swap(false, Ordering::AcqRel) {
        capture.error = Some("macro capture overflowed; record a shorter clip".to_string());
    }
    if let Some(error) = capture.error.take() {
        capture.clip = MacroClip::default();
        return Err(error);
    }
    Ok(std::mem::take(&mut capture.clip))
}
