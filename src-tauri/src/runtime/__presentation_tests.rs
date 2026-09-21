use super::*;

#[test]
fn overdue_render_keeps_phase_without_waiting_or_replaying_missed_frames() {
    let start = Instant::now();
    let interval = Duration::from_nanos(2_083_333);
    let due = start + interval;
    let now = due + Duration::from_micros(600);
    assert_eq!(
        next_present_deadline(due, now, interval),
        start + interval * 2
    );
    let stalled = due + interval * 100 + Duration::from_micros(600);
    assert_eq!(
        next_present_deadline(due, stalled, interval),
        due + interval * 101
    );
}

#[test]
fn latest_frame_mailbox_drops_queued_stale_frames() {
    let mailbox = LatestFrameMailbox::default();
    mailbox.publish(RenderFrame {
        width: 800,
        height: 600,
        commands: Vec::new(),
        exact_scene: None,
    });
    mailbox.publish(RenderFrame {
        width: 1_600,
        height: 900,
        commands: Vec::new(),
        exact_scene: None,
    });

    let frame = mailbox.take().unwrap();

    assert_eq!(frame.generation, 2);
    assert_eq!(frame.frame.width, 1_600);
    assert_eq!(mailbox.dropped(), 1);
    assert!(mailbox.take().is_none());
}

#[test]
fn clear_frame_keeps_the_last_surface_size() {
    let mailbox = LatestFrameMailbox::default();
    mailbox.publish(RenderFrame {
        width: 2_560,
        height: 1_440,
        commands: Vec::new(),
        exact_scene: None,
    });
    mailbox.take();

    mailbox.clear();
    let clear = mailbox.take().unwrap();

    assert_eq!((clear.frame.width, clear.frame.height), (2_560, 1_440));
    assert!(clear.frame.commands.is_empty());
    assert!(!clear.repeat);
}

#[test]
fn presentation_keeps_latest_frame_and_counts_missed_intervals() {
    let mailbox = LatestFrameMailbox::default();
    mailbox.publish(RenderFrame {
        width: 100,
        height: 100,
        ..Default::default()
    });
    let current = mailbox.take().unwrap();
    assert!(current.repeat);
    assert!(mailbox.take().is_none());
    assert_eq!(current.frame.width, 100);
    let start = Instant::now();
    let interval = Duration::from_nanos(2_083_333);
    assert_eq!(
        missed_frames(
            start,
            start + interval + Duration::from_micros(10),
            interval
        ),
        0
    );
    assert_eq!(missed_frames(start, start + interval * 3, interval), 2);
}
