use super::*;

fn claim(release: &PrimaryRelease, owner: PrimaryInputOwner) -> PrimaryClaim {

    let PrimaryAcquireOutcome::Acquired(token) = release.claim(owner) else {
        panic!("primary owner was not acquired");
    };
    PrimaryClaim { owner: token.owner, generation: token.generation }

}

#[test]
fn stale_claim_cannot_release_replacement_or_later_same_owner() {

    let first_client = PrimaryRelease::default();
    let second_client = first_client.sibling();
    let first = claim(&first_client, PrimaryInputOwner::Legacy);
    assert_eq!(first_client.begin_release(first), Ok(()));
    first_client.finish_release(first, true);

    let second = claim(&second_client, PrimaryInputOwner::V2);
    assert_eq!(
        first_client.begin_release(first),
        Err(PrimaryReleaseOutcome::Foreign(second.into()))
    );
    first_client.finish_release(first, true);
    assert_eq!(second_client.current(), Some(second));
    assert_eq!(second_client.begin_release(second), Ok(()));
    second_client.finish_release(second, true);

    let third = claim(&second_client, PrimaryInputOwner::Legacy);
    assert_eq!(
        first_client.begin_release(first),
        Err(PrimaryReleaseOutcome::Foreign(third.into()))
    );
    first_client.finish_release(first, true);
    assert_eq!(second_client.current(), Some(third));

}

#[test]
fn failed_matching_release_keeps_the_exact_claim_for_retry() {

    let release = PrimaryRelease::default();
    let claim = claim(&release, PrimaryInputOwner::SessionTools);

    assert_eq!(release.begin_release(claim), Ok(()));
    release.finish_release(claim, false);
    assert_eq!(release.local_current(), Some(claim));
    assert_eq!(release.current(), Some(claim));
    assert_eq!(release.begin_release(claim), Ok(()));
    release.finish_release(claim, true);
    assert_eq!(release.local_current(), None);
    assert_eq!(release.current(), None);

}

#[test]
fn sibling_clients_share_busy_state_but_keep_exact_local_ownership() {

    let first = PrimaryRelease::default();
    let second = first.sibling();
    let first_claim = claim(&first, PrimaryInputOwner::V2);

    assert_eq!(
        second.claim(PrimaryInputOwner::Legacy),
        PrimaryAcquireOutcome::Busy(first_claim.into())
    );
    assert_eq!(second.owner(), Some(PrimaryInputOwner::V2));
    assert!(second.busy());
    assert_eq!(second.local_current(), None);
    assert_eq!(
        second.begin_release(first_claim),
        Err(PrimaryReleaseOutcome::Foreign(first_claim.into()))
    );
    assert_eq!(first.current(), Some(first_claim));

}

#[test]
fn idle_client_cleanup_cannot_release_a_sibling_claim() {

    let first = PrimaryRelease::default();
    let second = first.sibling();
    let second_claim = claim(&second, PrimaryInputOwner::MousePulse);

    assert_eq!(first.local_current(), None);
    assert_eq!(first.current(), Some(second_claim));
    assert_eq!(
        first.begin_release(second_claim),
        Err(PrimaryReleaseOutcome::Foreign(second_claim.into()))
    );
    assert_eq!(second.local_current(), Some(second_claim));
    assert_eq!(second.current(), Some(second_claim));

}

#[test]
fn cross_client_hold_and_replay_block_every_exact_primary_owner_as_held() {

    for blocker in [PrimaryBlocker::GameHold, PrimaryBlocker::MacroReplay] {

        let blocker_client = PrimaryRelease::default();
        let exact_client = blocker_client.sibling();
        let claim = blocker_client.claim_blocker(blocker).expect("left-button blocker was not acquired");

        for owner in [
            PrimaryInputOwner::Legacy,
            PrimaryInputOwner::V2,
            PrimaryInputOwner::GameRuntime,
            PrimaryInputOwner::SessionTools,
            PrimaryInputOwner::MousePulse,
        ] {

            assert_eq!(exact_client.claim(owner), PrimaryAcquireOutcome::Held);
            assert!(blocker_client.owns_blocker(claim));

        }
        assert!(
            exact_client
                .claim_blocker(PrimaryBlocker::GameHold)
                .is_none()
        );
        exact_client.finish_blocker(claim);
        assert!(blocker_client.owns_blocker(claim));
        blocker_client.finish_blocker(claim);
        assert!(!blocker_client.busy());

    }

}

#[test]
fn production_shared_constructor_connects_independent_clients() {

    let first = PrimaryRelease::shared();
    let second = PrimaryRelease::shared();
    let claim = claim(&first, PrimaryInputOwner::GameRuntime);

    assert_eq!(
        second.claim(PrimaryInputOwner::V2),
        PrimaryAcquireOutcome::Busy(claim.into())
    );
    assert_eq!(second.local_current(), None);
    assert_eq!(first.begin_release(claim), Ok(()));
    first.finish_release(claim, true);
    assert!(!second.busy());

}
