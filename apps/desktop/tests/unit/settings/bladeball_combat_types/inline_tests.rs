use super::*;

#[test]
fn auto_spam_source_slider_limits_commit_atomically() {

    let mut settings = BladeBallSettings::default();
    settings
        .apply(BladeBallPatch {
            auto_spam: Some(BladeBallAutoSpamPatch {
                min_spam_distance_speed_divisor: Some(0.0),
                min_spam_distance: Some(500.0),
                max_speed_divisor: Some(100.0),
                max_spam_distance: Some(200.0),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();
    let before = settings.clone();

    assert!(
        settings
            .apply(BladeBallPatch {
                auto_spam: Some(BladeBallAutoSpamPatch {
                    max_spam_distance: Some(200.1),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .is_err()
    );
    assert_eq!(settings, before);

}

#[test]
fn trigger_source_slider_limits_commit_atomically() {

    let mut settings = BladeBallSettings::default();
    settings
        .apply(BladeBallPatch {
            triggerbot: Some(BladeBallTriggerPatch {
                reaction_ms: Some(1000.0),
                min_reaction_ms: Some(1000.0),
                max_reaction_ms: Some(0.0),
                minimum_speed: Some(100.0),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(settings.triggerbot.reaction_ms, 1000.0);
    let before = settings.clone();
    assert!(
        settings
            .apply(BladeBallPatch {
                triggerbot: Some(BladeBallTriggerPatch {
                    minimum_speed: Some(100.1),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .is_err()
    );
    assert_eq!(settings, before);

}
