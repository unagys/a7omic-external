use super::*;

fn observed_fishstrap_target() -> ObservedTargetIdentity {

    ObservedTargetIdentity {
        executable_path: r"C:\Users\tester\AppData\Local\Fishstrap\Versions\version-test\RobloxPlayerBeta.exe"
            .to_string(),
        sha256: "a".repeat(64),
        build_id: "version-test".to_string(),
        start_time_100ns: 42,
    }

}

#[test]
fn debug_target_without_manifest_pins_the_exact_observed_identity() {

    let observed = observed_fishstrap_target();

    let (manifest, mode) = authorize_identity(None, &observed, "Roblox", true).unwrap();

    assert_eq!(mode, IdentityMode::DevPinned);
    assert_eq!(manifest.executable_path, observed.executable_path);
    assert_eq!(manifest.sha256, observed.sha256);
    assert_eq!(manifest.build_id, observed.build_id);
    assert_eq!(manifest.window_title, "Roblox");

}

#[test]
fn repeated_selection_reuses_the_verified_target() {

    let mut cache = None;
    let mut selections = 0;

    let first = select_cached(
        &mut cache,
        |_| true,
        || {

            selections += 1;
            Ok::<_, ()>(42)

        },
    )
    .unwrap();
    let second = select_cached(
        &mut cache,
        |_| true,
        || {

            selections += 1;
            Ok::<_, ()>(84)

        },
    )
    .unwrap();

    assert_eq!((first, second), (42, 42));
    assert_eq!(selections, 1);

}

#[test]
fn exact_identity_selection_rejects_ambiguity() {

    assert!(matches!(
        select_single::<u32>(Vec::new(), ProcessError::NotFound),
        Err(ProcessError::NotFound)
    ));
    assert_eq!(select_single(vec![42], ProcessError::NotFound).unwrap(), 42);
    assert!(matches!(
        select_single(vec![42, 84], ProcessError::NotFound),
        Err(ProcessError::Ambiguous)
    ));

}
