use super::*;
use crate::services::input::output::{
    MouseButtonReceipt, PrimaryAcquireOutcome, PrimaryClaimToken, PrimaryInputOwner, PrimaryReleaseOutcome,
};

fn receipt(
    pressed: bool,
    applied: bool,
    acquisition: Option<PrimaryAcquireOutcome>,
    release: Option<PrimaryReleaseOutcome>,
) -> MouseButtonReceipt {

    MouseButtonReceipt {
        owner: PrimaryInputOwner::Legacy,
        pressed,
        applied,
        acquisition,
        release,
    }

}

#[test]
fn legacy_fallback_tracks_raw_down_and_next_frame_up_even_when_release_fails() {

    let mut engine = UniversalEngine::default();
    engine.replay_silent_button_with(true, Ok(InputDispatchReceipt::MouseButton(receipt(true, true, None, None))));

    assert!(engine.legacy_physical_down);
    assert!(engine.state.silent_aim_input_replayed);

    engine.state.silent_aim_input_replayed = false;
    engine.replay_silent_button_with(false, Err("release queued".to_string()));

    assert!(!engine.legacy_physical_down);
    assert!(!engine.state.silent_aim_input_replayed);
    assert_eq!(
        engine.state.silent_aim_restore_error.as_deref(),
        Some("release queued")
    );

}

#[test]
fn physical_replay_only_reconciles_an_exact_busy_down_or_vacant_up() {

    let legacy = PrimaryClaimToken { owner: PrimaryInputOwner::Legacy, generation: 7 };
    let foreign = PrimaryClaimToken { owner: PrimaryInputOwner::V2, generation: 8 };

    assert!(physical_replay_applied(
        true,
        receipt(true, false, Some(PrimaryAcquireOutcome::Busy(legacy)), None,),
        true,
    ));
    assert!(!physical_replay_applied(
        true,
        receipt(true, false, Some(PrimaryAcquireOutcome::Busy(legacy)), None,),
        false,
    ));
    assert!(!physical_replay_applied(
        true,
        receipt(
            true,
            false,
            Some(PrimaryAcquireOutcome::Busy(foreign)),
            None,
        ),
        true,
    ));
    assert!(physical_replay_applied(
        false,
        receipt(false, false, None, Some(PrimaryReleaseOutcome::Vacant),),
        false,
    ));

}
