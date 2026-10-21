use super::*;
use std::sync::Arc;
use std::time::Duration;

#[test]
fn pending_wake_interrupts_a_later_deadline() {

    let wait = Arc::new(InputWait::new().unwrap());
    wait.notify_one().unwrap();
    let worker_wait = wait.clone();
    let (sender, receiver) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        sender.send(worker_wait.wait(Some(Instant::now() + Duration::from_secs(5)))).unwrap();
    });
    receiver.recv_timeout(Duration::from_secs(1)).unwrap().unwrap();
    worker.join().unwrap();

}
