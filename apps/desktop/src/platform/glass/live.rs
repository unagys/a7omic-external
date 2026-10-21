use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

use tauri::{PhysicalPosition, PhysicalSize};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO};
use windows_capture::dxgi_duplication_api::{DxgiDuplicationApi, DxgiDuplicationFormat, Error as DxgiError};
use windows_capture::monitor::Monitor;

use super::capture::{capture_bounds, copy_pixels};

pub(crate) struct LiveBackdrop {
    active: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
    cleanup: mpsc::Sender<thread::JoinHandle<()>>,
    error: mpsc::Receiver<String>,
}

impl LiveBackdrop {
    pub(crate) fn take_error(&self) -> Option<String> {

        self.error.try_recv().ok()

    }
}

impl Drop for LiveBackdrop {
    fn drop(&mut self) {

        self.active.store(false, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = self.cleanup.send(worker);
        }

    }
}

pub(crate) fn start_live_backdrop(
    window: tauri::WebviewWindow,
    position: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    padding: i32,
    generation: Arc<AtomicU64>,
    current: u64,
) -> Result<LiveBackdrop, String> {

    let monitor = Monitor::primary().map_err(|error| error.to_string())?;
    let bounds = monitor_bounds(monitor)?;
    let crop = live_crop(bounds, (position.x, position.y), (size.width, size.height), padding)?;

    let (cleanup, _completed) = start_cleanup()?;
    let active = Arc::new(AtomicBool::new(true));
    let capture_active = active.clone();
    let capture_timeout = Duration::from_millis(100);
    let (ready_sender, ready_receiver) = mpsc::sync_channel(1);
    let (error_sender, error_receiver) = mpsc::sync_channel(1);

    let worker = thread::Builder::new()
        .name("a7mc-live-backdrop".to_string())
        .spawn(move || {

            let mut capture = match DxgiDuplicationApi::new_options(monitor, &[DxgiDuplicationFormat::Bgra8]) {

                Ok(capture) => capture,
                Err(error) => {

                    let _ = ready_sender.send(Err(error.to_string()));
                    return;

                }

            };
            if crop[2] > capture.width() || crop[3] > capture.height() {

                let _ =
                    ready_sender.send(Err("notification backdrop crop is outside the duplicated monitor".to_string()));
                return;

            }

            if ready_sender.send(Ok(())).is_err() {
                return;
            }

            let mut scratch = Vec::new();
            while capture_active.load(Ordering::Relaxed)
                && generation.load(Ordering::Relaxed) == current
                && crate::platform::process::is_target_foreground()
            {

                let frame = match capture.acquire_next_frame(capture_timeout.as_millis() as u32) {

                    Ok(frame) => frame,
                    Err(DxgiError::Timeout) => continue,
                    Err(error) => {

                        let _ = error_sender.try_send(format!("live backdrop frame acquisition failed: {error}"));
                        break;

                    }

                };
                let mut frame = frame;

                let mut buffer = match frame.buffer_crop(crop[0], crop[1], crop[2], crop[3]) {

                    Ok(buffer) => buffer,
                    Err(error) => {

                        let _ = error_sender.try_send(format!("live backdrop frame crop failed: {error}"));
                        break;

                    }

                };
                if let Err(error) = copy_pixels(&mut buffer, &mut scratch) {

                    let _ = error_sender.try_send(format!("live backdrop pixel copy failed: {error}"));
                    break;

                }

                let backdrop = match super::bitmap::encode(crop[2] - crop[0], crop[3] - crop[1], &scratch) {

                    Ok(backdrop) => backdrop,
                    Err(error) => {

                        let _ = error_sender.try_send(format!("live backdrop encoding failed: {error}"));
                        break;

                    }

                };

                if !capture_active.load(Ordering::Relaxed)
                    || generation.load(Ordering::Relaxed) != current
                    || !crate::platform::process::is_target_foreground()
                {
                    break;
                }

                if let Err(error) = set_backdrop(&window, &backdrop) {

                    let _ = error_sender.try_send(format!("live backdrop presentation failed: {error}"));
                    break;

                }

            }

        })
        .map_err(|error| error.to_string())?;

    wait_ready(LiveBackdrop { active, worker: Some(worker), cleanup, error: error_receiver }, ready_receiver)

}

fn start_cleanup() -> Result<(mpsc::Sender<thread::JoinHandle<()>>, mpsc::Receiver<()>), String> {

    let (cleanup, workers) = mpsc::channel::<thread::JoinHandle<()>>();
    let (completed, completion) = mpsc::sync_channel(1);
    thread::Builder::new()
        .name("a7mc-backdrop-cleanup".to_string())
        .spawn(move || {
            if let Ok(worker) = workers.recv() {

                let _ = worker.join();
                let _ = completed.send(());

            }
        })
        .map_err(|error| error.to_string())?;

    Ok((cleanup, completion))

}

fn wait_ready(owner: LiveBackdrop, ready: mpsc::Receiver<Result<(), String>>) -> Result<LiveBackdrop, String> {

    ready
        .recv_timeout(Duration::from_millis(750))
        .map_err(|_| "live notification backdrop timed out during startup".to_string())??;
    if let Some(error) = owner.take_error() {
        return Err(error);
    }

    Ok(owner)

}

fn set_backdrop(window: &tauri::WebviewWindow, backdrop: &str) -> Result<(), String> {

    let css_backdrop = format!("url(\"{backdrop}\")");
    let css_backdrop = serde_json::to_string(&css_backdrop).map_err(|error| error.to_string())?;
    window
        .eval(format!(
            "document.documentElement.style.setProperty('--a7mc-backdrop', {css_backdrop});"
        ))
        .map_err(|error| error.to_string())

}

fn live_crop(bounds: RECT, position: (i32, i32), size: (u32, u32), padding: i32) -> Result<[u32; 4], String> {

    let invalid = || "backdrop bounds overflow".to_string();
    let width = i32::try_from(size.0).map_err(|_| invalid())?;
    let height = i32::try_from(size.1).map_err(|_| invalid())?;
    let x = position.0.checked_sub(bounds.left).ok_or_else(invalid)?;
    let y = position.1.checked_sub(bounds.top).ok_or_else(invalid)?;

    let (x, y, width, height, _) = capture_bounds(x, y, width, height, padding)?;
    if x < 0 || y < 0 {
        return Err("notification backdrop is outside the primary monitor".to_string());
    }

    let end_x = x.checked_add(width).ok_or_else(invalid)?;
    let end_y = y.checked_add(height).ok_or_else(invalid)?;

    Ok([x as u32, y as u32, end_x as u32, end_y as u32])

}

fn monitor_bounds(monitor: Monitor) -> Result<RECT, String> {

    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let monitor = HMONITOR(monitor.as_raw_hmonitor());
    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return Err("Windows could not read the primary monitor bounds".to_string());
    }

    Ok(info.rcMonitor)

}

#[cfg(test)]
#[path = "../../../tests/unit/platform/glass/live.rs"]
mod tests;
