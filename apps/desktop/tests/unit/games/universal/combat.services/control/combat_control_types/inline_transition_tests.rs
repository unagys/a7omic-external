use super::*;

#[test]
fn initial_mode_matrix_applies_without_cleanup() {

    for mode in [
        UniversalCombatRuntimeMode::Legacy,
        UniversalCombatRuntimeMode::Shadow,
        UniversalCombatRuntimeMode::V2,
    ] {

        let mut transition = CombatModeTransition::default();
        let mut state = UniversalStateDto::default();

        assert_eq!(transition.begin(mode), CombatModeStep::Ready);
        transition.apply(mode, &mut state);

        assert_eq!(state.requested_combat_mode, mode);
        assert_eq!(state.applied_combat_mode, Some(mode));
        assert!(!state.combat_mode_transition_pending);
        assert_eq!(state.combat_mode_transition_error, None);

    }

}

#[test]
fn same_family_changes_are_visible_without_starting_cleanup() {

    let mut transition = CombatModeTransition::default();
    assert_eq!(
        transition.begin(UniversalCombatRuntimeMode::Legacy),
        CombatModeStep::Ready
    );
    assert_eq!(
        transition.begin(UniversalCombatRuntimeMode::Shadow),
        CombatModeStep::SameFamilyChanged
    );
    assert!(!transition.pending());
    assert_eq!(
        transition.begin(UniversalCombatRuntimeMode::Legacy),
        CombatModeStep::SameFamilyChanged
    );
    assert!(!transition.pending());

}

#[test]
fn pending_cleanup_finishes_the_original_family_then_commits_current_request() {

    let mut transition = CombatModeTransition::default();
    let mut state = UniversalStateDto::default();
    assert_eq!(
        transition.begin(UniversalCombatRuntimeMode::Legacy),
        CombatModeStep::Ready
    );
    assert_eq!(
        transition.begin(UniversalCombatRuntimeMode::V2),
        CombatModeStep::Cleanup(UniversalCombatRuntimeMode::Legacy)
    );
    transition.fail("restore failed".to_string());
    transition.apply(UniversalCombatRuntimeMode::V2, &mut state);
    assert_eq!(
        state.applied_combat_mode,
        Some(UniversalCombatRuntimeMode::Legacy)
    );
    assert!(state.combat_mode_transition_pending);
    assert_eq!(
        state.combat_mode_transition_error.as_deref(),
        Some("restore failed")
    );

    assert_eq!(
        transition.begin(UniversalCombatRuntimeMode::Shadow),
        CombatModeStep::Cleanup(UniversalCombatRuntimeMode::Legacy)
    );
    transition.complete(UniversalCombatRuntimeMode::Shadow);
    transition.apply(UniversalCombatRuntimeMode::Shadow, &mut state);

    assert_eq!(
        state.requested_combat_mode,
        UniversalCombatRuntimeMode::Shadow
    );
    assert_eq!(
        state.applied_combat_mode,
        Some(UniversalCombatRuntimeMode::Shadow)
    );
    assert!(!state.combat_mode_transition_pending);
    assert_eq!(state.combat_mode_transition_error, None);

}
