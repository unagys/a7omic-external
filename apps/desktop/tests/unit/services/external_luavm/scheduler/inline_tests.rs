use super::*;

#[test]
fn frame_tasks_only_run_after_the_requested_frame() {

    let now = Instant::now();

    assert!(!task_ready(TaskReady::Frame(12), now, 11));
    assert!(task_ready(TaskReady::Frame(12), now, 12));

}
