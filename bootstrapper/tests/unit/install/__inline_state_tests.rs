use super::*;

fn evidence() -> SignedInstallEvidence {

    SignedInstallEvidence {
        update_lease_raw: vec![1],
        update_lease_kid: "A".repeat(43),
        update_lease_signature: [1; 64],
        manifest_raw: vec![2],
        manifest_leaf_kid: "B".repeat(43),
        manifest_signature: [2; 64],
        delegation_raw: vec![3],
        delegation_root_kid: "C".repeat(43),
        delegation_root_signature: [3; 64],
    }

}

fn pointer(sequence: u64, release: &str, build: &str) -> BootstrapperPointer {

    BootstrapperPointer {
        deployment_id: Uuid::new_v4(),
        deployment_sequence: sequence,
        release_id: Uuid::parse_str(release).unwrap(),
        build_id: build.to_string(),
        manifest_sha256: [sequence as u8; 32],
        artifact_size: 1024 * 1024,
        artifact_sha256: [sequence as u8 + 1; 32],
        signer_spki_sha256: None,
        evidence: evidence(),
    }

}

fn store() -> (PathBuf, InstallStore) {

    let root = std::env::temp_dir().join(format!(
        "a7omic-bootstrap-state-{}-{}",
        std::process::id(),
        Uuid::new_v4()
    ));
    let store = InstallStore::new(root.join("program"), root.join("state")).unwrap();
    (root, store)

}

#[test]
fn old_process_keeps_a_recorded_pending_swap_for_resume() {

    let (root, store) = store();
    let old = pointer(
        1,
        "11111111-1111-4111-8111-111111111111",
        "a7mc-bootstrapper-0123456789abcdef0123456789abcdef01234567-1",
    );
    let new = pointer(
        2,
        "22222222-2222-4222-8222-222222222222",
        "a7mc-bootstrapper-0123456789abcdef0123456789abcdef01234567-2",
    );
    let state = InstalledState {
        highest_seen_bootstrapper_deployment_sequence: 2,
        bootstrapper_current: Some(old.clone()),
        bootstrapper_pending: Some(new.clone()),
        ..Default::default()
    };
    store.write_state(&state).unwrap();

    let recovered = store.reconcile_bootstrapper(old.release_id, &old.build_id).unwrap();
    assert_eq!(recovered.bootstrapper_current(), Some(&old));
    assert_eq!(recovered.bootstrapper_pending(), Some(&new));
    fs::remove_dir_all(root).unwrap();

}

#[test]
fn failed_child_restores_old_current_and_records_only_the_exact_pending() {

    let (root, store) = store();
    let old = pointer(
        1,
        "11111111-1111-4111-8111-111111111111",
        "a7mc-bootstrapper-0123456789abcdef0123456789abcdef01234567-1",
    );
    let new = pointer(
        2,
        "22222222-2222-4222-8222-222222222222",
        "a7mc-bootstrapper-0123456789abcdef0123456789abcdef01234567-2",
    );
    let state = InstalledState {
        highest_seen_bootstrapper_deployment_sequence: 2,
        bootstrapper_current: Some(old.clone()),
        bootstrapper_pending: Some(new.clone()),
        ..Default::default()
    };
    store.write_state(&state).unwrap();

    store.fail_bootstrapper_swap(&new).unwrap();
    let recovered = store.inspect().unwrap();
    assert_eq!(recovered.bootstrapper_current(), Some(&old));
    assert!(recovered.bootstrapper_pending().is_none());
    assert_eq!(recovered.bootstrapper_failed(), Some(&new));
    fs::remove_dir_all(root).unwrap();

}
