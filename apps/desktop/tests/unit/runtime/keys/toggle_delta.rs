use super::*;

#[test]
fn blade_ball_toggle_flips_latest_without_losing_another_edit() {

    let original = AppSettings::default();
    let before = BladeBallToggles::capture(&original);
    let mut updated = original.clone();
    let mut latest = original.clone();

    updated.auto_parry.enabled = !updated.auto_parry.enabled;
    latest.triggerbot.enabled = !latest.triggerbot.enabled;
    before.apply(&updated, &mut latest);

    assert_eq!(latest.auto_parry.enabled, updated.auto_parry.enabled);
    assert_ne!(latest.triggerbot.enabled, original.triggerbot.enabled);

}
