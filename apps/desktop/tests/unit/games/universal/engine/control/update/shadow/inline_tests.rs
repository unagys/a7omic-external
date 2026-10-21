use super::*;

fn key(address: usize) -> PlayerKey {

    PlayerKey { player_address: address, generation: 7 }

}

#[test]
fn shadow_target_comparison_explains_every_difference() {

    assert_eq!(
        compare_shadow_target(None, None, None),
        CombatShadowReason::BothIdle
    );
    assert_eq!(
        compare_shadow_target(Some((key(1), UniversalAimPart::Head)), None, None),
        CombatShadowReason::V2Only
    );
    assert_eq!(
        compare_shadow_target(
            None,
            Some((key(1), UniversalAimPart::Head)),
            Some(CombatDropReason::WorldStale),
        ),
        CombatShadowReason::V2Dropped
    );
    assert_eq!(
        compare_shadow_target(
            Some((key(1), UniversalAimPart::Head)),
            Some((key(2), UniversalAimPart::Head)),
            None,
        ),
        CombatShadowReason::TargetMismatch
    );
    assert_eq!(
        compare_shadow_target(
            Some((key(1), UniversalAimPart::Head)),
            Some((key(1), UniversalAimPart::UpperTorso)),
            None,
        ),
        CombatShadowReason::PartMismatch
    );
    assert_eq!(
        compare_shadow_target(
            Some((key(1), UniversalAimPart::Head)),
            Some((key(1), UniversalAimPart::Head)),
            None,
        ),
        CombatShadowReason::Match
    );

}

#[test]
fn shadow_key_comparison_never_uses_untyped_error_text() {

    assert_eq!(
        compare_shadow_key(Some(key(1)), Some(key(2)), None),
        CombatShadowReason::TargetMismatch
    );
    assert_eq!(
        compare_shadow_key(None, Some(key(1)), None),
        CombatShadowReason::LegacyOnly
    );
    assert_eq!(
        compare_shadow_key(Some(key(1)), Some(key(1)), None),
        CombatShadowReason::Match
    );

}
