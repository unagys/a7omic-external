use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::Duration;

use super::{NotificationQueue, parse_test_notification, show_notice};

const notification_test_address: &str = "127.0.0.1:47631";

pub(crate) fn start_notification_test_server(app: tauri::AppHandle, queue: NotificationQueue) {

    let _ = thread::Builder::new().name("a7mc-notifications".to_string()).spawn(move || {

        let Ok(listener) = TcpListener::bind(notification_test_address) else {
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

            queue.tests.lock().push(notice.clone());
            if show_notice(&app, notice).is_err() {

                let _ = stream.write_all(b"unavailable\n");
                continue;

            }
            let _ = stream.write_all(b"ok\n");

        }

    });

}
