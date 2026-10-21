use super::*;

#[test]
fn bounty_does_not_stop_auto_parry() {

    let mut ball = BallTelemetryDto { bounty_active: true, ..Default::default() };
    let guards = AutoParryGuards {
        bounty_detection: true,
        freeze_detection: true,
        ..Default::default()
    };

    assert_eq!(auto_parry_guard(&ball, guards), None);
    assert_eq!(active_special_signal(&ball), Some("bounty"));
    ball.freeze_active = true;
    assert_eq!(auto_parry_guard(&ball, guards), Some(("freeze_hold", false)));

}

#[test]
fn ability_takeover_blocks_every_automatic_parry_owner() {

    let ball = BallTelemetryDto { ability_takeover_active: true, ..Default::default() };

    assert_eq!(
        auto_parry_guard(&ball, AutoParryGuards::default()),
        Some(("ability_takeover_hold", false))
    );
    assert_eq!(
        trigger_guard(&ball, TriggerbotGuards::default()),
        Some("ability_takeover")
    );
    assert_eq!(
        auto_spam_guard(&ball, AutoSpamGuards::default()),
        Some("ability_takeover")
    );
    assert_eq!(active_special_signal(&ball), Some("ability_takeover"));

}
