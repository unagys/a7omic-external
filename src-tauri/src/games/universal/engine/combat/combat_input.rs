use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Once};

use parking_lot::Mutex;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, LLMHF_INJECTED, MSG,
    MSLLHOOKSTRUCT, SetWindowsHookExW, TranslateMessage, WH_MOUSE_LL, WM_LBUTTONDOWN, WM_LBUTTONUP,
};

use crate::platform::platform_input::__SYNTHETIC_MOUSE_MARKER;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum PhysicalMouseEvent {
    Down,
    Up,
}

struct MouseHookState {
    sender: SyncSender<PhysicalMouseEvent>,
    receiver: Mutex<Receiver<PhysicalMouseEvent>>,
    armed: AtomicBool,
    intercepting: AtomicBool,
    target_hwnd: AtomicUsize,
    ready: AtomicBool,
    emergency_release: AtomicBool,
    error: Mutex<Option<String>>,
}

static __HOOK: OnceLock<Arc<MouseHookState>> = OnceLock::new();
static __START: Once = Once::new();
#[cfg(debug_assertions)]
const __E2E_MOUSE_MARKER: usize = 0xA70C_E2E1;
#[cfg(debug_assertions)]
static __ALLOW_E2E_MOUSE: OnceLock<bool> = OnceLock::new();

fn state() -> &'static Arc<MouseHookState> {
    let state = __HOOK.get_or_init(|| {
        let (sender, receiver) = mpsc::sync_channel(32);
        Arc::new(MouseHookState {
            sender,
            receiver: Mutex::new(receiver),
            armed: AtomicBool::new(false),
            intercepting: AtomicBool::new(false),
            target_hwnd: AtomicUsize::new(0),
            ready: AtomicBool::new(false),
            emergency_release: AtomicBool::new(false),
            error: Mutex::new(None),
        })
    });
    __START.call_once(|| {
        let worker = state.clone();
        let _ = std::thread::Builder::new()
            .name("universal-mouse-hook".to_string())
            .spawn(move || unsafe {
                match SetWindowsHookExW(WH_MOUSE_LL, Some(callback), None, 0) {
                    Ok(hook) => {
                        worker.ready.store(true, Ordering::Release);
                        let mut message = MSG::default();
                        while GetMessageW(&mut message, None, 0, 0).as_bool() {
                            let _ = TranslateMessage(&message);
                            DispatchMessageW(&message);
                        }
                        let _ = windows::Win32::UI::WindowsAndMessaging::UnhookWindowsHookEx(hook);
                    }
                    Err(error) => {
                        *worker.error.lock() = Some(format!("mouse hook unavailable: {error}"));
                    }
                }
            });
    });
    state
}

pub(super) fn arm_mouse_hook(hwnd: windows::Win32::Foundation::HWND, armed: bool) -> bool {
    let state = state();
    state.target_hwnd.store(hwnd.0 as usize, Ordering::Release);
    state.armed.store(armed, Ordering::Release);
    state.ready.load(Ordering::Acquire)
}

pub(super) fn disarm_mouse_hook() {
    let state = state();
    state.armed.store(false, Ordering::Release);
    state.intercepting.store(false, Ordering::Release);
    state.target_hwnd.store(0, Ordering::Release);
}

pub(super) fn next_mouse_event() -> Option<PhysicalMouseEvent> {
    let state = state();
    state.receiver.lock().try_recv().ok()
}

pub(super) fn take_hook_error() -> Option<String> {
    let state = state();
    if state.emergency_release.swap(false, Ordering::AcqRel) {
        return Some("physical mouse event queue overflowed".to_string());
    }
    state.error.lock().take()
}

unsafe extern "system" fn callback(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code < 0 {
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    }
    let Some(state) = __HOOK.get() else {
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    };
    let mouse = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
    if ignore_mouse_event(mouse.flags, mouse.dwExtraInfo) {
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    }
    let message = wparam.0 as u32;
    if message == WM_LBUTTONDOWN {
        let foreground = unsafe { GetForegroundWindow() };
        let eligible = state.armed.load(Ordering::Acquire)
            && foreground.0 as usize == state.target_hwnd.load(Ordering::Acquire);
        if eligible && state.sender.try_send(PhysicalMouseEvent::Down).is_ok() {
            state.intercepting.store(true, Ordering::Release);
            return LRESULT(1);
        }
    } else if message == WM_LBUTTONUP && state.intercepting.swap(false, Ordering::AcqRel) {
        if state.sender.try_send(PhysicalMouseEvent::Up).is_ok() {
            return LRESULT(1);
        }
        state.emergency_release.store(true, Ordering::Release);
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn ignore_mouse_event(flags: u32, extra: usize) -> bool {
    if extra == __SYNTHETIC_MOUSE_MARKER {
        return true;
    }
    if flags & LLMHF_INJECTED == 0 {
        return false;
    }
    #[cfg(debug_assertions)]
    if extra == __E2E_MOUSE_MARKER
        && *__ALLOW_E2E_MOUSE.get_or_init(|| {
            std::env::var("A7OMIC_E2E_MOUSE").is_ok_and(|value| value == "1")
        })
    {
        return false;
    }
    true
}

#[cfg(test)]
pub(in crate::games::universal::engine) fn hook_ignores(flags: u32, extra: usize) -> bool {
    ignore_mouse_event(flags, extra)
}
