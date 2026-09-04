use super::*;

#[test]
fn latest_frame_mailbox_drops_queued_stale_frames() {
    let mailbox = LatestFrameMailbox::default();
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
    assert!(mailbox.take().is_none());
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
fn successful_present_does_not_add_a_second_display_wait() {

    assert!(!should_wait_after_render(true, true));
    assert!(should_wait_after_render(true, false));
    assert!(!should_wait_after_render(false, false));

}
