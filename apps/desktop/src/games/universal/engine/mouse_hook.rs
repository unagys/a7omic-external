#![allow(non_upper_case_globals)]

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Once, OnceLock};

use parking_lot::Mutex;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, HC_ACTION, HHOOK, LLMHF_INJECTED, MSG,
    MSLLHOOKSTRUCT, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, WH_MOUSE_LL, WM_APP, WM_LBUTTONDOWN, WM_LBUTTONUP,
};

use crate::games::bladeball::auto_parry::synthetic_mouse_marker;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum PhysicalMouseEvent {
    Down,
    Up,
}

struct MouseHookState {
    sender: SyncSender<PhysicalMouseEvent>,
    receiver: Mutex<Receiver<PhysicalMouseEvent>>,
    request: AtomicU64,
    applied: AtomicU64,
    thread_id: AtomicU32,
    wake_pending: AtomicBool,
    intercepting: AtomicBool,
    target_hwnd: AtomicUsize,
    ready: AtomicBool,
    emergency_release: AtomicBool,
    error: Mutex<Option<String>>,
}

static hook_state: OnceLock<Arc<MouseHookState>> = OnceLock::new();
static hook_start: Once = Once::new();
const hook_message: u32 = WM_APP + 1;

fn state() -> &'static Arc<MouseHookState> {

    let state = hook_state.get_or_init(|| {

        let (sender, receiver) = mpsc::sync_channel(32);
        Arc::new(MouseHookState {
            sender,
            receiver: Mutex::new(receiver),
            request: AtomicU64::new(0),
            applied: AtomicU64::new(0),
            thread_id: AtomicU32::new(0),
            wake_pending: AtomicBool::new(false),
            intercepting: AtomicBool::new(false),
            target_hwnd: AtomicUsize::new(0),
            ready: AtomicBool::new(false),
            emergency_release: AtomicBool::new(false),
            error: Mutex::new(None),
        })

    });
    hook_start.call_once(|| {

        let worker = state.clone();
        let started =
            std::thread::Builder::new().name("universal-mouse-hook".to_string()).spawn(move || run_hook(worker));
        if let Err(error) = started {
            *state.error.lock() = Some(format!("mouse hook worker unavailable: {error}"));
        }

    });
    state

}

fn run_hook(worker: Arc<MouseHookState>) {

    let mut message = MSG::default();
    // safety: the local message is valid, and no window handle is dereferenced.
    unsafe {
        let _ = PeekMessageW(&mut message, None, WM_APP, WM_APP, PM_NOREMOVE);
    }
    worker.thread_id.store(unsafe { GetCurrentThreadId() }, Ordering::Release);

    let mut hook: Option<HHOOK> = None;
    let mut failed_request = None;
    loop {

        worker.wake_pending.store(false, Ordering::Release);
        let request = worker.request.load(Ordering::Acquire);
        if request & 1 != 0 {
            if hook.is_none() && failed_request != Some(request) {
                // safety: the callback and its shared state live for the process lifetime.
                match unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(callback), None, 0) } {

                    Ok(installed) => hook = Some(installed),
                    Err(error) => {

                        failed_request = Some(request);
                        *worker.error.lock() = Some(format!("mouse hook unavailable: {error}"));

                    }

                }
            }
        } else if let Some(installed) = hook {

            // safety: this worker owns the hook handle and keeps callback state alive.
            match unsafe { UnhookWindowsHookEx(installed) } {

                Ok(()) => hook = None,
                Err(error) => *worker.error.lock() = Some(format!("mouse hook cleanup failed: {error}")),

            }
            worker.intercepting.store(false, Ordering::Release);

        }
        worker.ready.store(hook.is_some(), Ordering::Release);
        worker.applied.store(request, Ordering::Release);

        // safety: the message belongs to this thread, with no window or range filter.
        let status = unsafe { GetMessageW(&mut message, None, 0, 0) }.0;
        if status <= 0 {

            if status < 0 {
                *worker.error.lock() =
                    Some(format!("mouse hook message loop failed: {}", windows::core::Error::from_win32()));
            }
            break;

        }
        if message.message != hook_message {
            // safety: GetMessageW produced the message for this thread's queue.
            unsafe {

                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);

            }
        }

    }

    worker.thread_id.store(0, Ordering::Release);
    if let Some(installed) = hook {
        // safety: this worker still owns the handle; shared callback state remains alive.
        if let Err(error) = unsafe { UnhookWindowsHookEx(installed) } {
            *worker.error.lock() = Some(format!("mouse hook cleanup failed: {error}"));
        }
    }
    worker.ready.store(false, Ordering::Release);
    worker.intercepting.store(false, Ordering::Release);

}

fn set_armed(state: &MouseHookState, armed: bool) {

    // the low bit is the desired state; the rest distinguishes activation changes.
    let _ = state.request.fetch_update(Ordering::AcqRel, Ordering::Acquire, |request| {
        (request & 1 != u64::from(armed)).then(|| (request & !1).wrapping_add(2) | u64::from(armed))
    });
    if state.applied.load(Ordering::Acquire) != state.request.load(Ordering::Acquire) {
        wake_hook(state);
    }

}

fn wake_hook(state: &MouseHookState) {

    if state.wake_pending.swap(true, Ordering::AcqRel) {
        return;
    }
    let thread_id = state.thread_id.load(Ordering::Acquire);
    if thread_id == 0 {
        return;
    }

    // safety: the worker publishes its thread id only after creating its message queue.
    if let Err(error) = unsafe { PostThreadMessageW(thread_id, hook_message, WPARAM(0), LPARAM(0)) } {

        state.wake_pending.store(false, Ordering::Release);
        *state.error.lock() = Some(format!("mouse hook wake failed: {error}"));

    }

}

pub(super) fn arm_mouse_hook(hwnd: windows::Win32::Foundation::HWND, armed: bool) -> bool {

    let armed = armed && !hwnd.0.is_null();
    let state = if armed { Some(state()) } else { hook_state.get() };
    let Some(state) = state else {
        return false;
    };
    state.target_hwnd.store(if armed { hwnd.0 as usize } else { 0 }, Ordering::Release);
    set_armed(state, armed);
    armed && state.ready.load(Ordering::Acquire)

}

pub(super) fn disarm_mouse_hook() {

    let Some(state) = hook_state.get() else {
        return;
    };
    state.intercepting.store(false, Ordering::Release);
    state.target_hwnd.store(0, Ordering::Release);
    set_armed(state, false);

}

pub(super) fn next_mouse_event() -> Option<PhysicalMouseEvent> {

    let state = hook_state.get()?;
    state.receiver.lock().try_recv().ok()

}

pub(super) fn take_hook_error() -> Option<String> {

    let state = hook_state.get()?;
    if state.emergency_release.swap(false, Ordering::AcqRel) {
        return Some("physical mouse event queue overflowed".to_string());
    }
    state.error.lock().take()

}

unsafe extern "system" fn callback(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {

    if code != HC_ACTION as i32 {
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    }
    let Some(state) = hook_state.get() else {
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    };
    // safety: win32 supplies a valid MSLLHOOKSTRUCT pointer for HC_ACTION.
    let mouse = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
    if mouse.flags & LLMHF_INJECTED != 0 || mouse.dwExtraInfo == synthetic_mouse_marker {
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    }
    let message = wparam.0 as u32;
    if message == WM_LBUTTONDOWN {

        let foreground = unsafe { GetForegroundWindow() };
        let target = state.target_hwnd.load(Ordering::Acquire);
        let eligible = target != 0 && state.request.load(Ordering::Acquire) & 1 != 0 && foreground.0 as usize == target;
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

#[cfg(test)]
pub(super) fn hook_ignores(flags: u32, extra: usize) -> bool {

    flags & LLMHF_INJECTED != 0 || extra == synthetic_mouse_marker

}

#[cfg(test)]
#[path = "../../../../tests/unit/games/universal/engine/mouse_hook_tests.rs"]
mod tests;
