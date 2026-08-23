#[cfg(debug_assertions)]
use std::io::{Read, Write};
#[cfg(debug_assertions)]
use std::net::TcpListener;
use std::sync::Arc;
#[cfg(debug_assertions)]
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(debug_assertions)]
use std::sync::mpsc;
#[cfg(debug_assertions)]
use std::thread;
#[cfg(debug_assertions)]
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
#[cfg(debug_assertions)]
use tauri::{Manager, PhysicalPosition};

#[cfg(debug_assertions)]
const __NOTIFICATION_TEST_ADDRESS: &str = "127.0.0.1:47631";
#[cfg(debug_assertions)]
const __NOTIFICATION_OFFSET: i32 = 28;
#[cfg(debug_assertions)]
const __NOTIFICATION_IN_MS: u64 = 220;
#[cfg(debug_assertions)]
const __NOTIFICATION_HOLD_MS: u64 = 3_550;
#[cfg(debug_assertions)]
const __NOTIFICATION_OUT_MS: u64 = 180;
#[cfg(debug_assertions)]
const __NOTIFICATION_GLASS_RETRIES: usize = 24;
#[cfg(debug_assertions)]
const __NOTIFICATION_GLASS_DELAY_MS: u64 = 16;
#[cfg(debug_assertions)]
const __NOTIFICATION_BACKDROP_PADDING: i32 = 20;

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct TestNotificationDto {
    pub(crate) title: String,
    pub(crate) description: String,
}

#[derive(Clone, Default)]
pub(crate) struct NotificationQueue(pub(crate) Arc<parking_lot::Mutex<Vec<TestNotificationDto>>>);

pub(crate) fn parse_test_notification(payload: &[u8]) -> Option<TestNotificationDto> {
    let notice = serde_json::from_slice::<TestNotificationDto>(payload).ok()?;
    let title = notice.title.trim();
    let description = notice.description.trim();
    if title.is_empty()
        || description.is_empty()
        || title.chars().count() > 80
        || description.chars().count() > 160
    {
        return None;
    }
    Some(TestNotificationDto {
        title: title.to_string(),
        description: description.to_string(),
    })
}

#[cfg(debug_assertions)]
pub(crate) fn start_notification_test_server(
    app: tauri::AppHandle,
    queue: NotificationQueue,
    position: PhysicalPosition<i32>,
) {
    let generation = Arc::new(AtomicU64::new(0));
    let _ = thread::Builder::new()
        .name("a7mc-notifications".to_string())
        .spawn(move || {
            let Ok(listener) = TcpListener::bind(__NOTIFICATION_TEST_ADDRESS) else {
                return;
            };
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else {
                    continue;
                };
                let _ = stream.set_read_timeout(Some(Duration::from_millis(1_500)));
                let _ = stream.set_write_timeout(Some(Duration::from_millis(1_500)));
                let mut payload = [0_u8; 4096];
                let Ok(length) = stream.read(&mut payload) else {
                    continue;
                };
                let Some(notice) = parse_test_notification(&payload[..length]) else {
                    let _ = stream.write_all(b"invalid\n");
                    continue;
                };
                if !crate::platform::process::is_target_foreground() {
                    let _ = stream.write_all(b"roblox_inactive\n");
                    continue;
                }
                queue.0.lock().push(notice.clone());
                let Some(window) = app.get_webview_window("notifications") else {
                    let _ = stream.write_all(b"unavailable\n");
                    continue;
                };
                let Ok(payload) = serde_json::to_string(&notice) else {
                    let _ = stream.write_all(b"invalid\n");
                    continue;
                };
                let script = format!(
                    "document.documentElement.setAttribute('data-a7mc-notification', JSON.stringify({{ ...{payload}, nonce: Date.now() }}));"
                );
                if window.eval(&script).is_err() {
                    let _ = stream.write_all(b"unavailable\n");
                    continue;
                }
                let current = generation.fetch_add(1, Ordering::Relaxed) + 1;
                let hide_generation = generation.clone();
                let hide_window = window.clone();
                let start_position = PhysicalPosition::new(position.x + __NOTIFICATION_OFFSET, position.y);
                if !prepare_window(&app, &window, start_position, position) {
                    let _ = stream.write_all(b"unavailable\n");
                    continue;
                }
                let Ok(size) = window.outer_size() else {
                    let _ = window.hide();
                    let _ = stream.write_all(b"unavailable\n");
                    continue;
                };
                let Ok(live_backdrop) = crate::platform::glass::start_live_backdrop(
                    window.clone(),
                    position,
                    size,
                    __NOTIFICATION_BACKDROP_PADDING,
                    generation.clone(),
                    current,
                ) else {
                    let _ = window.hide();
                    let _ = stream.write_all(b"backdrop_unavailable\n");
                    continue;
                };
                let _ = thread::Builder::new()
                    .name("a7mc-notification-hide".to_string())
                    .spawn(move || {
                        let _live_backdrop = live_backdrop;

                        if !animate_window(
                            &hide_window,
                            position,
                            __NOTIFICATION_OFFSET,
                            0,
                            __NOTIFICATION_IN_MS,
                            &hide_generation,
                            current,
                        ) {
                            return;
                        }
                        let deadline = Instant::now() + Duration::from_millis(__NOTIFICATION_HOLD_MS);
                        while Instant::now() < deadline {
                            if hide_generation.load(Ordering::Relaxed) != current {
                                return;
                            }
                            if !crate::platform::process::is_target_foreground() {
                                let _ = hide_window.hide();
                                let _ = hide_window.set_position(position);
                                return;
                            }
                            thread::sleep(Duration::from_millis(50));
                        }
                        if !animate_window(
                            &hide_window,
                            position,
                            0,
                            __NOTIFICATION_OFFSET,
                            __NOTIFICATION_OUT_MS,
                            &hide_generation,
                            current,
                        ) {
                            return;
                        }
                        if hide_generation.load(Ordering::Relaxed) == current {
                            let _ = hide_window.hide();
                            let _ = hide_window.set_position(position);
                        }
                    });
                let _ = stream.write_all(b"ok\n");
            }
        });
}

#[cfg(debug_assertions)]
fn prepare_window(
    app: &tauri::AppHandle,
    window: &tauri::WebviewWindow,
    start_position: PhysicalPosition<i32>,
    final_position: PhysicalPosition<i32>,
) -> bool {
    let (position_sender, position_receiver) = mpsc::sync_channel(1);
    let position_window = window.clone();
    if app
        .run_on_main_thread(move || {
            let result = position_window
                .set_position(start_position)
                .map_err(|error| error.to_string());
            let _ = position_sender.send(result);
        })
        .is_err()
    {
        return false;
    }
    if !matches!(
        position_receiver.recv_timeout(Duration::from_millis(500)),
        Ok(Ok(()))
    ) {
        return false;
    }

    let Ok(size) = window.outer_size() else {
        return false;
    };
    let Ok(backdrop) = crate::platform::glass::capture_backdrop(
        final_position.x,
        final_position.y,
        size.width as i32,
        size.height as i32,
        __NOTIFICATION_BACKDROP_PADDING,
    ) else {
        return false;
    };
    if crate::platform::glass::set_backdrop(window, &backdrop).is_err() {
        return false;
    }

    for _ in 0..__NOTIFICATION_GLASS_RETRIES {
        let (glass_sender, glass_receiver) = mpsc::sync_channel(1);
        let glass_window = window.clone();
        if app
            .run_on_main_thread(move || {
                let _ = glass_sender.send(crate::platform::glass::apply(&glass_window));
            })
            .is_err()
        {
            return false;
        }
        if matches!(
            glass_receiver.recv_timeout(Duration::from_millis(250)),
            Ok(Ok(()))
        ) {
            let (show_sender, show_receiver) = mpsc::sync_channel(1);
            let show_window = window.clone();
            if app
                .run_on_main_thread(move || {
                    let _ = show_sender.send(show_window.show().map_err(|error| error.to_string()));
                })
                .is_err()
            {
                return false;
            }

            return matches!(
                show_receiver.recv_timeout(Duration::from_millis(500)),
                Ok(Ok(()))
            );
        }
        thread::sleep(Duration::from_millis(__NOTIFICATION_GLASS_DELAY_MS));
    }

    let _ = window.hide();
    false
}

#[cfg(debug_assertions)]
fn animate_window(
    window: &tauri::WebviewWindow,
    position: PhysicalPosition<i32>,
    from: i32,
    to: i32,
    duration_ms: u64,
    generation: &AtomicU64,
    current: u64,
) -> bool {
    let started = Instant::now();
    loop {
        if generation.load(Ordering::Relaxed) != current
            || !crate::platform::process::is_target_foreground()
        {
            return false;
        }
        let progress = (started.elapsed().as_secs_f64() * 1_000.0 / duration_ms as f64).min(1.0);
        let eased = 1.0 - (1.0 - progress).powi(3);
        let offset = from as f64 + (to - from) as f64 * eased;
        let _ = window.set_position(PhysicalPosition::new(
            position.x + offset.round() as i32,
            position.y,
        ));
        if progress >= 1.0 {
            return true;
        }
        thread::sleep(Duration::from_millis(16));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bounded_notification_payloads() {
        let notice = parse_test_notification(br#"{"title":"Auto Parry","description":"Enabled"}"#)
            .expect("valid notification");
        assert_eq!(notice.title, "Auto Parry");
        assert_eq!(notice.description, "Enabled");
        assert!(parse_test_notification(br#"{"title":"","description":"Enabled"}"#).is_none());
        assert!(parse_test_notification(b"not-json").is_none());
    }
}
