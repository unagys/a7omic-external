use super::*;

#[test]
fn unknown_errors_block_input_but_observation_errors_do_not() {

    assert!(Failure::from("dispatch failed".to_owned()).input_failed());
    assert!(!Failure::Observation("reader failed".into()).input_failed());

}

#[test]
fn each_failure_stays_with_its_feature_without_hiding_other_notes() {

    let mut notes = Notes::default();
    notes.update(
        [
            Some("Waiting"),
            Some("Crouching"),
            Some("Submitted"),
            Some("Tracking"),
            Some("Repairing"),
        ],
        [
            Err(Failure::Observation("reader failed".into())),
            Ok(()),
            Ok(()),
            Ok(()),
            Err("release failed".to_owned().into()),
        ],
        [
            None,
            Some("avatar failed"),
            Some("camera failed"),
            Some("depth failed"),
            Some("visuals failed"),
            Some("geometry failed"),
            None,
        ],
    );
    assert_eq!(
        notes.text(),
        "Parry: Observer unavailable: reader failed | Parry: Waiting | Auto Crouch: Crouching | Attack: Submitted | Skill check: Tracking | Actions: Input failed: release failed | Avatar: avatar failed | Camera: camera failed | World depth: depth failed | Visuals: visuals failed | World: geometry failed"
    );
    assert_eq!(
        notes.result(),
        Err("Actions input failed: release failed".into())
    );

}

#[test]
fn observation_only_failure_does_not_abort_the_outer_world_update() {

    let mut notes = Notes::default();
    notes.update(
        [None; 5],
        [
            Err(Failure::Observation("reader failed".into())),
            Ok(()),
            Ok(()),
            Ok(()),
            Ok(()),
        ],
        [None; 7],
    );
    assert!(notes.result().is_ok());
    assert_eq!(notes.text(), "Parry: Observer unavailable: reader failed");

}

#[test]
fn world_geometry_issues_do_not_block_other_input_and_clear_after_recovery() {

    let mut notes = Notes::default();
    let values = [None, None, None, None, Some("Waiting for interaction")];
    notes.update(
        values,
        std::array::from_fn(|_| Ok(())),
        [None, None, None, None, None, Some("geometry at 0x70000: unreadable part"), None],
    );
    assert!(notes.result().is_ok());
    assert_eq!(
        notes.text(),
        "Actions: Waiting for interaction | World: geometry at 0x70000: unreadable part"
    );
    notes.update(values, std::array::from_fn(|_| Ok(())), [None; 7]);
    assert!(notes.result().is_ok());
    assert_eq!(notes.text(), "Actions: Waiting for interaction");

}

#[test]
fn changed_issues_refresh_the_cache_and_removed_failures_do_not_linger() {

    let mut notes = Notes::default();
    let values = [None, None, Some("Waiting"), None, None];
    notes.update(values, std::array::from_fn(|_| Ok(())), [None, None, Some("camera failed"), None, None, None, None]);
    let pointer = notes.text.as_ptr();
    let capacity = notes.text.capacity();
    notes.update(values, std::array::from_fn(|_| Ok(())), [None, None, Some("camera failed"), None, None, None, None]);
    assert_eq!(notes.text.as_ptr(), pointer);
    assert_eq!(notes.text.capacity(), capacity);
    notes.update(values, std::array::from_fn(|_| Ok(())), [None; 7]);
    assert_eq!(notes.text(), "Attack: Waiting");
    notes.update([None; 5], std::array::from_fn(|_| Ok(())), [None; 7]);
    assert_eq!(notes.text(), "Gameplay automation disabled");
    assert!(notes.result().is_ok());

}

#[test]
fn dynamic_action_notes_survive_the_source_string_and_update_without_reallocating_when_unchanged() {

    let mut notes = Notes::default();
    {

        let value =
            String::from("Pallet: No current Killer observation | Self Heal: No visible self-heal or recovery prompt");
        notes.update([None, None, None, None, Some(value.as_str())], std::array::from_fn(|_| Ok(())), [None; 7]);

    }
    assert!(notes.text().contains("Self Heal:"));
    let pointer = notes.text.as_ptr();
    let value =
        String::from("Pallet: No current Killer observation | Self Heal: No visible self-heal or recovery prompt");
    notes.update([None, None, None, None, Some(value.as_str())], std::array::from_fn(|_| Ok(())), [None; 7]);
    assert_eq!(notes.text.as_ptr(), pointer);
    notes.update(
        [
            None,
            None,
            None,
            None,
            Some("Self Heal: Current life state does not allow self healing"),
        ],
        std::array::from_fn(|_| Ok(())),
        [None; 7],
    );
    assert!(!notes.text().contains("Pallet:"));
    assert!(notes.text().contains("Current life state"));

}

#[test]
fn an_observation_failure_preserves_other_action_reasons_without_becoming_an_input_failure() {

    let mut notes = Notes::default();
    notes.update(
        [
            None,
            None,
            None,
            None,
            Some("Self Heal: No visible self-heal or recovery prompt"),
        ],
        [
            Ok(()),
            Ok(()),
            Ok(()),
            Ok(()),
            Err(Failure::Observation("Pallet prompt is unreadable".into())),
        ],
        [None; 7],
    );
    assert!(
        notes
            .text()
            .contains("Observer unavailable: Pallet prompt is unreadable")
    );
    assert!(
        notes
            .text()
            .contains("Self Heal: No visible self-heal or recovery prompt")
    );
    assert!(notes.result().is_ok());

}
