use super::*;

#[test]
fn latest_frame_mailbox_drops_queued_stale_frames() {

    let mailbox = LatestFrameMailbox::default();
    let accounting = PresentationAccounting::default();
    mailbox.publish(
        RenderFrame {
            width: 800,
            height: 600,
            commands: Vec::new(),
            exact_scene: None,
            world_scene: None,
        },
        false,
    );
    mailbox.publish(
        RenderFrame {
            width: 1_600,
            height: 900,
            commands: Vec::new(),
            exact_scene: None,
            world_scene: None,
        },
        false,
    );

    let frame = mailbox.take().unwrap();

    assert_eq!(frame.generation, 2);
    assert_eq!(frame.frame.width, 1_600);
    assert!(!frame.clear);
    assert_eq!(mailbox.dropped(), 1);
    assert_eq!(accounting.dropped(), 0);
    assert!(mailbox.take().is_none());

}

#[test]
fn failed_present_is_counted_separately_from_mailbox_coalescing() {

    let accounting = PresentationAccounting::default();

    accounting.record_failed();

    assert_eq!(accounting.dropped(), 1);

}

#[test]
fn clear_frame_keeps_the_last_surface_size() {

    let mailbox = LatestFrameMailbox::default();
    mailbox.publish(
        RenderFrame {
            width: 2_560,
            height: 1_440,
            commands: Vec::new(),
            exact_scene: None,
            world_scene: None,
        },
        false,
    );
    mailbox.take();

    mailbox.clear();
    let clear = mailbox.take().unwrap();

    assert_eq!((clear.frame.width, clear.frame.height), (2_560, 1_440));
    assert!(clear.frame.commands.is_empty());
    assert!(clear.clear);

}

#[test]
fn resized_surface_waits_for_a_matching_present() {

    assert!(!should_mark_surface_ready(
        Some((2_560, 1_440)),
        (1_920, 1_080),
        true,
    ));
    assert!(!should_mark_surface_ready(
        Some((2_560, 1_440)),
        (2_560, 1_440),
        false,
    ));
    assert!(should_mark_surface_ready(
        Some((2_560, 1_440)),
        (2_560, 1_440),
        true,
    ));

}

#[test]
fn first_present_is_immediate_then_targets_the_next_monitor_slot() {

    let now = Instant::now();
    let interval = Duration::from_nanos(2_083_333);

    assert_eq!(present_slot(None, now, interval), (None, now + interval, 0));

}

#[test]
fn early_present_waits_for_its_slot_without_adding_a_second_interval() {

    let now = Instant::now();
    let interval = Duration::from_nanos(2_083_333);
    let deadline = now + Duration::from_micros(700);

    assert_eq!(
        present_slot(Some(deadline), now, interval),
        (Some(deadline), deadline + interval, 0)
    );

}

#[test]
fn missed_present_slot_runs_immediately_and_keeps_the_display_phase() {

    let origin = Instant::now();
    let interval = Duration::from_nanos(2_083_333);
    let deadline = origin + interval;
    let now = deadline + Duration::from_micros(70);

    assert_eq!(
        present_slot(Some(deadline), now, interval),
        (None, deadline + interval, 1)
    );

    let accounting = PresentationAccounting::default();
    accounting.record_missed(present_slot(Some(deadline), now, interval).2);
    assert_eq!(accounting.dropped(), 1);

}
