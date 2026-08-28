use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_UNKNOWN, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F,
    D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
    D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
    D2D1CreateFactory, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1PathGeometry,
    ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWriteCreateFactory,
    IDWriteFactory, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_UNKNOWN;
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, HBRUSH, InvalidateRect, PAINTSTRUCT,
    SetBkColor, SetTextColor,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::EM_SETCUEBANNER;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, GetDpiForWindow,
    SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    BN_CLICKED, BS_DEFPUSHBUTTON, CREATESTRUCTW, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT,
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, ES_AUTOHSCROLL, ES_PASSWORD,
    GWLP_USERDATA, GetMessageW, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, HTCAPTION,
    IDC_ARROW, IsDialogMessageW, LoadCursorW, MSG, PostMessageW, PostQuitMessage, RegisterClassW,
    SW_HIDE, SW_SHOW, SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos,
    SetWindowTextW, ShowWindow, TranslateMessage, WINDOW_STYLE, WM_APP, WM_CLOSE, WM_COMMAND,
    WM_CREATE, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND,
    WM_NCCREATE, WM_NCHITTEST, WM_PAINT, WM_SIZE, WNDCLASSW, WS_CHILD, WS_CLIPCHILDREN,
    WS_EX_APPWINDOW, WS_EX_CLIENTEDGE, WS_POPUP, WS_TABSTOP, WS_VISIBLE,
};
use windows::core::{PCWSTR, w};
use windows_numerics::Vector2;

const __WIDTH: i32 = 600;
const __HEIGHT: i32 = 320;
const __WM_UPDATE: u32 = WM_APP + 41;
const __EDIT_ID: usize = 1001;
const __BUTTON_ID: usize = 1;
const __CLOSE_ID: usize = 2;
const __BUTTON: RECT = RECT {
    left: 400,
    top: 238,
    right: 540,
    bottom: 278,
};
const __CLOSE: RECT = RECT {
    left: 548,
    top: 20,
    right: 580,
    bottom: 52,
};
const __LOGO_PATH: &str = "M0 0H601.726V190.091H371.241C385.598 297.281 497.462 370.572 601.726 362.581V552.672C418.499 564.324 234.708 436.611 192.165 259.052C183.263 231.7 171.615 193.048 137.236 190.091H0V0Z";
const __DISCORD_PATH: &str = "M19.6361 5.02282C18.1907 4.35757 16.6648 3.88563 15.0973 3.61903C14.8828 4.00449 14.6888 4.40107 14.5159 4.80712C12.8463 4.5542 11.1484 4.5542 9.47881 4.80712C9.30587 4.40111 9.1118 4.00453 8.8974 3.61903C7.32897 3.88788 5.80205 4.36095 4.35518 5.0263C1.48276 9.29853 0.70409 13.4647 1.09342 17.5716C2.77558 18.821 4.6584 19.7713 6.66003 20.3809C7.11074 19.7716 7.50956 19.1251 7.85226 18.4483C7.20135 18.204 6.57311 17.9024 5.9748 17.5473C6.13227 17.4325 6.28627 17.3142 6.43508 17.1994C8.17601 18.0224 10.0761 18.4491 12 18.4491C13.9238 18.4491 15.8239 18.0224 17.5648 17.1994C17.7154 17.3229 17.8694 17.4412 18.0251 17.5473C17.4257 17.903 16.7963 18.2051 16.1442 18.4501C16.4865 19.1265 16.8853 19.7724 17.3364 20.3809C19.3398 19.7737 21.224 18.8239 22.9065 17.5734C23.3633 12.8106 22.1261 8.68274 19.6361 5.02282ZM8.34541 15.0459C7.26047 15.0459 6.36414 14.0561 6.36414 12.8384C6.36414 11.6208 7.22932 10.6223 8.34195 10.6223C9.45458 10.6223 10.344 11.6208 10.325 12.8384C10.3059 14.0561 9.45112 15.0459 8.34541 15.0459ZM15.6545 15.0459C14.5678 15.0459 13.675 14.0561 13.675 12.8384C13.675 11.6208 14.5401 10.6223 15.6545 10.6223C16.7689 10.6223 17.6514 11.6208 17.6323 12.8384C17.6133 14.0561 16.7602 15.0459 15.6545 15.0459Z";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiMode {
    Busy,
    SignIn,
    Prerequisite,
    Error,
    Ready,
}

#[derive(Clone, Debug)]
pub struct UiUpdate {
    pub status: String,
    pub detail: String,
    pub progress: Option<(u64, u64)>,
    pub mode: UiMode,
}

impl UiUpdate {
    pub fn busy(status: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            status: status.into(),
            detail: detail.into(),
            progress: None,
            mode: UiMode::Busy,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UiEvent {
    SubmitLicense(String),
    Retry,
    Close,
}

#[derive(Clone)]
pub struct UiHandle {
    hwnd: Arc<AtomicIsize>,
    snapshot: Arc<Mutex<UiUpdate>>,
    events: Arc<Mutex<Receiver<UiEvent>>>,
}

impl UiHandle {
    pub fn publish(&self, update: UiUpdate) {
        if let Ok(mut snapshot) = self.snapshot.lock() {
            *snapshot = update;
        }
        let hwnd = HWND(self.hwnd.load(Ordering::Acquire) as *mut _);
        if !hwnd.0.is_null() {
            unsafe {
                let _ = PostMessageW(Some(hwnd), __WM_UPDATE, WPARAM(0), LPARAM(0));
            }
        }
    }

    pub fn wait_event(&self) -> Option<UiEvent> {
        self.events.lock().ok()?.recv().ok()
    }
}

struct WindowState {
    snapshot: Arc<Mutex<UiUpdate>>,
    events: Sender<UiEvent>,
    edit: HWND,
    button: HWND,
    close: HWND,
    renderer: Option<Renderer>,
    edit_brush: HBRUSH,
}

impl Drop for WindowState {
    fn drop(&mut self) {
        if !self.edit_brush.0.is_null() {
            unsafe {
                let _ = DeleteObject(self.edit_brush.into());
            }
        }
    }
}

struct Renderer {
    target: ID2D1HwndRenderTarget,
    outer: ID2D1SolidColorBrush,
    panel: ID2D1SolidColorBrush,
    text: ID2D1SolidColorBrush,
    muted: ID2D1SolidColorBrush,
    blue: ID2D1SolidColorBrush,
    track: ID2D1SolidColorBrush,
    title_format: IDWriteTextFormat,
    status_format: IDWriteTextFormat,
    detail_format: IDWriteTextFormat,
    logo: ID2D1PathGeometry,
    discord: ID2D1PathGeometry,
}

pub fn run(worker: impl FnOnce(UiHandle) + Send + 'static) -> Result<i32, String> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|error| format!("COM initialization failed: {error}"))?;
    }
    let instance = unsafe {
        GetModuleHandleW(None).map_err(|error| format!("module handle failed: {error}"))?
    };
    let class_name = w!("A7omicBootstrapperWindowV1");
    let class = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(window_proc),
        hInstance: instance.into(),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        lpszClassName: class_name,
        ..Default::default()
    };
    if unsafe { RegisterClassW(&class) } == 0 {
        unsafe {
            CoUninitialize();
        }
        return Err("window class registration failed".to_string());
    }

    let snapshot = Arc::new(Mutex::new(UiUpdate::busy(
        "Starting A7omic",
        "Preparing the secure updater…",
    )));
    let hwnd_slot = Arc::new(AtomicIsize::new(0));
    let (event_tx, event_rx) = mpsc::channel();
    let state = Box::new(WindowState {
        snapshot: snapshot.clone(),
        events: event_tx,
        edit: HWND::default(),
        button: HWND::default(),
        close: HWND::default(),
        renderer: None,
        edit_brush: unsafe { CreateSolidBrush(COLORREF(0x0023211f)) },
    });
    let raw_state = Box::into_raw(state);
    let dpi = unsafe { GetDpiForSystem() }.max(96);
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_APPWINDOW,
            class_name,
            w!("A7omic"),
            WS_POPUP | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            scale(__WIDTH, dpi),
            scale(__HEIGHT, dpi),
            None,
            None,
            Some(instance.into()),
            Some(raw_state.cast()),
        )
    };
    let hwnd = match hwnd {
        Ok(hwnd) => hwnd,
        Err(error) => {
            unsafe {
                drop(Box::from_raw(raw_state));
                CoUninitialize();
            }
            return Err(format!("window creation failed: {error}"));
        }
    };
    hwnd_slot.store(hwnd.0 as isize, Ordering::Release);
    let handle = UiHandle {
        hwnd: hwnd_slot.clone(),
        snapshot,
        events: Arc::new(Mutex::new(event_rx)),
    };
    thread::Builder::new()
        .name("a7omic-bootstrap-worker".to_string())
        .spawn(move || worker(handle))
        .map_err(|error| format!("worker start failed: {error}"))?;
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
    }

    let mut message = MSG::default();
    let exit_code = loop {
        let result = unsafe { GetMessageW(&mut message, None, 0, 0) };
        if result.0 == -1 {
            break 1;
        }
        if result.0 == 0 {
            break message.wParam.0 as i32;
        }
        unsafe {
            if !IsDialogMessageW(hwnd, &message).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    };
    hwnd_slot.store(0, Ordering::Release);
    unsafe {
        CoUninitialize();
    }
    Ok(exit_code)
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_NCCREATE {
        let create = unsafe { &*(lparam.0 as *const CREATESTRUCTW) };
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
        }
    }
    let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowState;
    if state_ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
    }
    let state = unsafe { &mut *state_ptr };
    match message {
        WM_CREATE => {
            let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
            state.edit = unsafe {
                CreateWindowExW(
                    WS_EX_CLIENTEDGE,
                    w!("EDIT"),
                    PCWSTR::null(),
                    WINDOW_STYLE(
                        (WS_CHILD | WS_TABSTOP).0 | ES_PASSWORD as u32 | ES_AUTOHSCROLL as u32,
                    ),
                    scale(60, dpi),
                    scale(181, dpi),
                    scale(480, dpi),
                    scale(38, dpi),
                    Some(hwnd),
                    Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                        __EDIT_ID as *mut _,
                    )),
                    None,
                    None,
                )
                .unwrap_or_default()
            };
            state.button = unsafe {
                CreateWindowExW(
                    Default::default(),
                    w!("BUTTON"),
                    w!("Continue"),
                    WINDOW_STYLE((WS_CHILD | WS_TABSTOP).0 | BS_DEFPUSHBUTTON as u32),
                    scale(__BUTTON.left, dpi),
                    scale(__BUTTON.top, dpi),
                    scale(__BUTTON.right - __BUTTON.left, dpi),
                    scale(__BUTTON.bottom - __BUTTON.top, dpi),
                    Some(hwnd),
                    Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                        __BUTTON_ID as *mut _,
                    )),
                    None,
                    None,
                )
                .unwrap_or_default()
            };
            state.close = unsafe {
                CreateWindowExW(
                    Default::default(),
                    w!("BUTTON"),
                    w!("×"),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP,
                    scale(__CLOSE.left, dpi),
                    scale(__CLOSE.top, dpi),
                    scale(__CLOSE.right - __CLOSE.left, dpi),
                    scale(__CLOSE.bottom - __CLOSE.top, dpi),
                    Some(hwnd),
                    Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                        __CLOSE_ID as *mut _,
                    )),
                    None,
                    None,
                )
                .unwrap_or_default()
            };
            if !state.edit.0.is_null() {
                let cue: Vec<u16> = "License key".encode_utf16().chain(Some(0)).collect();
                unsafe {
                    let _ = windows::Win32::UI::WindowsAndMessaging::SendMessageW(
                        state.edit,
                        EM_SETCUEBANNER,
                        Some(WPARAM(1)),
                        Some(LPARAM(cue.as_ptr() as isize)),
                    );
                    let _ = ShowWindow(state.edit, SW_HIDE);
                }
            }
            state.renderer = Renderer::new(hwnd).ok();
            LRESULT(0)
        }
        __WM_UPDATE => {
            let mode = state
                .snapshot
                .lock()
                .map(|snapshot| snapshot.mode)
                .unwrap_or(UiMode::Busy);
            let sign_in = mode == UiMode::SignIn;
            let button = matches!(mode, UiMode::SignIn | UiMode::Prerequisite | UiMode::Error);
            let label = match mode {
                UiMode::SignIn => w!("Continue"),
                UiMode::Prerequisite => w!("Download"),
                _ => w!("Retry"),
            };
            unsafe {
                let _ = ShowWindow(state.edit, if sign_in { SW_SHOW } else { SW_HIDE });
                let _ = SetWindowTextW(state.button, label);
                let _ = ShowWindow(state.button, if button { SW_SHOW } else { SW_HIDE });
                if sign_in {
                    let _ = SetFocus(Some(state.edit));
                }
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_SIZE => {
            if let Some(renderer) = &state.renderer {
                let width = (lparam.0 as u32 & 0xffff).max(1);
                let height = ((lparam.0 as u32 >> 16) & 0xffff).max(1);
                unsafe {
                    let _ = renderer.target.Resize(&D2D_SIZE_U { width, height });
                }
            }
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let dpi = (wparam.0 as u32 & 0xffff).max(96);
            let suggested = unsafe { &*(lparam.0 as *const RECT) };
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                layout_controls(state, dpi);
                if let Some(renderer) = &state.renderer {
                    renderer.target.SetDpi(dpi as f32, dpi as f32);
                }
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            unsafe {
                BeginPaint(hwnd, &mut paint);
            }
            if let (Some(renderer), Ok(snapshot)) = (&state.renderer, state.snapshot.lock()) {
                renderer.draw(&snapshot);
            }
            unsafe {
                let _ = EndPaint(hwnd, &paint);
            }
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT => {
            let dc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut _);
            unsafe {
                SetTextColor(dc, COLORREF(0x00f4f1ed));
                SetBkColor(dc, COLORREF(0x0023211f));
            }
            LRESULT(state.edit_brush.0 as isize)
        }
        WM_NCHITTEST => {
            let result = unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
            if result.0 == 1 {
                LRESULT(HTCAPTION as isize)
            } else {
                result
            }
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xffff;
            let notification = (wparam.0 >> 16) as u32;
            if notification == BN_CLICKED && id == __CLOSE_ID {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            } else if notification == BN_CLICKED && id == __BUTTON_ID {
                submit(state);
            }
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_CLOSE => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = state.events.send(UiEvent::Close);
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(state_ptr));
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

fn submit(state: &mut WindowState) {
    let mode = state
        .snapshot
        .lock()
        .map(|snapshot| snapshot.mode)
        .unwrap_or(UiMode::Busy);
    match mode {
        UiMode::SignIn => {
            let length = unsafe { GetWindowTextLengthW(state.edit) }.max(0) as usize;
            let mut text = vec![0u16; length.saturating_add(1).min(129)];
            let copied = unsafe { GetWindowTextW(state.edit, &mut text) }.max(0) as usize;
            let license = String::from_utf16_lossy(&text[..copied]);
            let _ = state.events.send(UiEvent::SubmitLicense(license));
        }
        UiMode::Prerequisite | UiMode::Error => {
            let _ = state.events.send(UiEvent::Retry);
        }
        _ => {}
    }
}

fn layout_controls(state: &WindowState, dpi: u32) {
    unsafe {
        let _ = SetWindowPos(
            state.edit,
            None,
            scale(60, dpi),
            scale(181, dpi),
            scale(480, dpi),
            scale(38, dpi),
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        let _ = SetWindowPos(
            state.button,
            None,
            scale(__BUTTON.left, dpi),
            scale(__BUTTON.top, dpi),
            scale(__BUTTON.right - __BUTTON.left, dpi),
            scale(__BUTTON.bottom - __BUTTON.top, dpi),
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        let _ = SetWindowPos(
            state.close,
            None,
            scale(__CLOSE.left, dpi),
            scale(__CLOSE.top, dpi),
            scale(__CLOSE.right - __CLOSE.left, dpi),
            scale(__CLOSE.bottom - __CLOSE.top, dpi),
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

fn scale(value: i32, dpi: u32) -> i32 {
    i64::from(value)
        .saturating_mul(i64::from(dpi))
        .saturating_add(48)
        .checked_div(96)
        .unwrap_or(i64::from(value))
        .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

impl Renderer {
    fn new(hwnd: HWND) -> windows::core::Result<Self> {
        let factory: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }?;
        let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }?;
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_UNKNOWN,
                alphaMode: D2D1_ALPHA_MODE_UNKNOWN,
            },
            dpiX: 0.0,
            dpiY: 0.0,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
        let hwnd_properties = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd,
            pixelSize: D2D_SIZE_U {
                width: scale(__WIDTH, dpi) as u32,
                height: scale(__HEIGHT, dpi) as u32,
            },
            presentOptions: D2D1_PRESENT_OPTIONS_NONE,
        };
        let target = unsafe { factory.CreateHwndRenderTarget(&properties, &hwnd_properties) }?;
        unsafe {
            target.SetDpi(dpi as f32, dpi as f32);
        }
        let outer = brush(&target, color(0x11, 0x13, 0x15, 1.0))?;
        let panel = brush(&target, color(0x1a, 0x1c, 0x1f, 1.0))?;
        let text = brush(&target, color(0xf4, 0xf1, 0xed, 1.0))?;
        let muted = brush(&target, color(0x96, 0x9b, 0xa3, 1.0))?;
        let blue = brush(&target, color(0x4e, 0x8c, 0xff, 1.0))?;
        let track = brush(&target, color(0x2a, 0x2e, 0x34, 1.0))?;
        let title_format = format(&dwrite, 18.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
        let status_format = format(&dwrite, 30.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
        let detail_format = format(&dwrite, 13.0, DWRITE_FONT_WEIGHT_MEDIUM)?;
        let logo = svg_geometry(&factory, __LOGO_PATH, 0.039_88, 0.039_88, 24.0, 22.0)?;
        let discord = svg_geometry(&factory, __DISCORD_PATH, 1.0, 1.0, 506.0, 22.0)?;
        unsafe {
            title_format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
            status_format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
            status_format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            detail_format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
        }
        Ok(Self {
            target,
            outer,
            panel,
            text,
            muted,
            blue,
            track,
            title_format,
            status_format,
            detail_format,
            logo,
            discord,
        })
    }

    fn draw(&self, snapshot: &UiUpdate) {
        unsafe {
            self.target.BeginDraw();
            self.target.Clear(Some(&color(0x0b, 0x0d, 0x0f, 1.0)));
            rounded(
                &self.target,
                rect(0.0, 0.0, 600.0, 320.0),
                36.0,
                &self.outer,
            );
            rounded(
                &self.target,
                rect(12.0, 72.0, 588.0, 308.0),
                20.0,
                &self.panel,
            );
            self.target.FillGeometry(&self.logo, &self.text, None);
            draw_text(
                &self.target,
                "A7omic",
                &self.title_format,
                rect(58.0, 22.0, 180.0, 50.0),
                &self.text,
            );
            self.target.FillGeometry(&self.discord, &self.muted, None);
            draw_text(
                &self.target,
                concat!("version ", env!("CARGO_PKG_VERSION")),
                &self.detail_format,
                rect(30.0, 88.0, 240.0, 112.0),
                &self.muted,
            );
            draw_text(
                &self.target,
                "ROBLOX",
                &self.detail_format,
                rect(470.0, 88.0, 560.0, 112.0),
                &self.muted,
            );
            let status_top = if snapshot.mode == UiMode::SignIn {
                112.0
            } else {
                190.0
            };
            draw_text(
                &self.target,
                &snapshot.status,
                &self.status_format,
                rect(30.0, status_top, 570.0, status_top + 54.0),
                &self.text,
            );
            draw_text(
                &self.target,
                &snapshot.detail,
                &self.detail_format,
                rect(30.0, status_top + 42.0, 570.0, status_top + 72.0),
                &self.muted,
            );
            if let Some((received, expected)) = snapshot.progress {
                let fraction = if expected == 0 {
                    0.0
                } else {
                    (received as f32 / expected as f32).clamp(0.0, 1.0)
                };
                rounded(
                    &self.target,
                    rect(30.0, 284.0, 570.0, 291.0),
                    3.5,
                    &self.track,
                );
                rounded(
                    &self.target,
                    rect(30.0, 284.0, 30.0 + 540.0 * fraction, 291.0),
                    3.5,
                    &self.blue,
                );
            }
            let _ = self.target.EndDraw(None, None);
        }
    }
}

struct SvgReader<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> SvgReader<'a> {
    fn new(value: &'a str) -> Self {
        Self {
            bytes: value.as_bytes(),
            offset: 0,
        }
    }

    fn command(&mut self) -> Option<u8> {
        self.skip();
        let command = *self.bytes.get(self.offset)?;
        if !command.is_ascii_alphabetic() {
            return None;
        }
        self.offset += 1;
        Some(command)
    }

    fn number(&mut self) -> Option<f32> {
        self.skip();
        let start = self.offset;
        while let Some(value) = self.bytes.get(self.offset).copied() {
            if value.is_ascii_digit() || matches!(value, b'+' | b'-' | b'.' | b'e' | b'E') {
                self.offset += 1;
            } else {
                break;
            }
        }
        if start == self.offset {
            return None;
        }
        std::str::from_utf8(&self.bytes[start..self.offset])
            .ok()?
            .parse()
            .ok()
    }

    fn done(&mut self) -> bool {
        self.skip();
        self.offset == self.bytes.len()
    }

    fn skip(&mut self) {
        while self
            .bytes
            .get(self.offset)
            .is_some_and(|value| value.is_ascii_whitespace() || *value == b',')
        {
            self.offset += 1;
        }
    }
}

fn svg_geometry(
    factory: &ID2D1Factory,
    value: &str,
    scale_x: f32,
    scale_y: f32,
    offset_x: f32,
    offset_y: f32,
) -> windows::core::Result<ID2D1PathGeometry> {
    let geometry = unsafe { factory.CreatePathGeometry() }?;
    let sink = unsafe { geometry.Open() }?;
    let mut reader = SvgReader::new(value);
    let point = |x: f32, y: f32| Vector2 {
        X: x * scale_x + offset_x,
        Y: y * scale_y + offset_y,
    };
    let mut current = Vector2::default();
    let mut open = false;

    while !reader.done() {
        let command = reader.command().ok_or_else(invalid_geometry)?;
        match command {
            b'M' => {
                if open {
                    return Err(invalid_geometry());
                }
                current = point(
                    reader.number().ok_or_else(invalid_geometry)?,
                    reader.number().ok_or_else(invalid_geometry)?,
                );
                unsafe {
                    sink.BeginFigure(current, D2D1_FIGURE_BEGIN_FILLED);
                }
                open = true;
            }
            b'L' => {
                current = point(
                    reader.number().ok_or_else(invalid_geometry)?,
                    reader.number().ok_or_else(invalid_geometry)?,
                );
                unsafe {
                    sink.AddLine(current);
                }
            }
            b'H' => {
                current.X = reader.number().ok_or_else(invalid_geometry)? * scale_x + offset_x;
                unsafe {
                    sink.AddLine(current);
                }
            }
            b'V' => {
                current.Y = reader.number().ok_or_else(invalid_geometry)? * scale_y + offset_y;
                unsafe {
                    sink.AddLine(current);
                }
            }
            b'C' => {
                let segment = D2D1_BEZIER_SEGMENT {
                    point1: point(
                        reader.number().ok_or_else(invalid_geometry)?,
                        reader.number().ok_or_else(invalid_geometry)?,
                    ),
                    point2: point(
                        reader.number().ok_or_else(invalid_geometry)?,
                        reader.number().ok_or_else(invalid_geometry)?,
                    ),
                    point3: point(
                        reader.number().ok_or_else(invalid_geometry)?,
                        reader.number().ok_or_else(invalid_geometry)?,
                    ),
                };
                current = segment.point3;
                unsafe {
                    sink.AddBezier(&segment);
                }
            }
            b'Z' => {
                if !open {
                    return Err(invalid_geometry());
                }
                unsafe {
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                }
                open = false;
            }
            _ => return Err(invalid_geometry()),
        }
    }
    if open {
        return Err(invalid_geometry());
    }
    unsafe {
        sink.Close()?;
    }
    Ok(geometry)
}

fn invalid_geometry() -> windows::core::Error {
    windows::core::Error::from_hresult(windows::core::HRESULT(0x8007_0057_u32 as i32))
}

fn brush(
    target: &ID2D1HwndRenderTarget,
    value: D2D1_COLOR_F,
) -> windows::core::Result<ID2D1SolidColorBrush> {
    unsafe { target.CreateSolidColorBrush(&value, None) }
}

fn format(
    factory: &IDWriteFactory,
    size: f32,
    weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
) -> windows::core::Result<IDWriteTextFormat> {
    unsafe {
        factory.CreateTextFormat(
            w!("Segoe UI Variable Display"),
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("en-us"),
        )
    }
}

unsafe fn rounded(
    target: &ID2D1HwndRenderTarget,
    bounds: D2D_RECT_F,
    radius: f32,
    brush: &ID2D1SolidColorBrush,
) {
    let shape = D2D1_ROUNDED_RECT {
        rect: bounds,
        radiusX: radius,
        radiusY: radius,
    };
    unsafe {
        target.FillRoundedRectangle(&shape, brush);
    }
}

unsafe fn draw_text(
    target: &ID2D1HwndRenderTarget,
    value: &str,
    format: &IDWriteTextFormat,
    bounds: D2D_RECT_F,
    brush: &ID2D1SolidColorBrush,
) {
    let text: Vec<u16> = value.encode_utf16().collect();
    unsafe {
        target.DrawText(
            &text,
            format,
            &bounds,
            brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }
}

const fn color(red: u8, green: u8, blue: u8, alpha: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: red as f32 / 255.0,
        g: green as f32 / 255.0,
        b: blue as f32 / 255.0,
        a: alpha,
    }
}

const fn rect(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    }
}
