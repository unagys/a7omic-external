use super::*;

fn key(address: usize) -> PlayerKey {

    PlayerKey { player_address: address, generation: 7 }

}

#[test]
fn process_capabilities_share_one_live_write_check() {

    use std::cell::Cell;

    for (writable, alive, expected, alive_checks) in [
        (true, true, (true, true), 0),
        (false, true, (true, false), 1),
        (false, false, (false, false), 1),
    ] {

        let writes = Cell::new(0);
        let reads = Cell::new(0);
        let access = process_access(
            || {

                writes.set(writes.get() + 1);
                writable

            },
            || {

                reads.set(reads.get() + 1);
                alive

            },
        );

        assert_eq!(access, expected);
        assert_eq!(writes.get(), 1);
        assert_eq!(reads.get(), alive_checks);

    }

}

#[test]
fn process_capabilities_recheck_each_frame() {

    use std::cell::Cell;

    let checks = Cell::new(0);
    let live = Cell::new(true);
    let sample = || {
        process_access(
            || {

                checks.set(checks.get() + 1);
                live.get()

            },
            || live.get(),
        )
    };

    assert_eq!(sample(), (true, true));
    live.set(false);
    assert_eq!(sample(), (false, false));
    assert_eq!(checks.get(), 2);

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
