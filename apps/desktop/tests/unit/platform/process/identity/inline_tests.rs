use super::*;

fn manifest() -> TargetIdentityManifest {

    TargetIdentityManifest {
        executable_path: r"D:\lab\target\RobloxPlayerBeta.exe".to_string(),
        sha256: "a".repeat(64),
        build_id: "target".to_string(),
        window_title: "Roblox".to_string(),
    }

}

#[test]
fn exact_manifest_identity_is_accepted_case_insensitively() {

    assert!(
        verify_observed_identity(
            &manifest(),
            r"d:\LAB\target\RobloxPlayerBeta.exe",
            &"A".repeat(64),
            "target",
        )
        .is_ok()
    );

}

#[test]
fn fishstrap_and_official_version_locations_are_always_rejected() {

    let result = verify_observed_identity(
        &manifest(),
        r"C:\Users\tester\AppData\Local\Fishstrap\Versions\version-x\RobloxPlayerBeta.exe",
        &"a".repeat(64),
        "target",
    );

    assert!(result.unwrap_err().contains("third-party Roblox location"));

}

#[test]
fn same_executable_name_with_another_hash_is_rejected() {

    let result =
        verify_observed_identity(&manifest(), r"D:\lab\target\RobloxPlayerBeta.exe", &"b".repeat(64), "target");

    assert!(result.unwrap_err().contains("SHA-256"));

}

#[test]
fn official_versions_location_is_rejected_too() {

    let result = verify_observed_identity(
        &manifest(),
        r"C:\Users\tester\AppData\Local\Roblox\Versions\version-x\RobloxPlayerBeta.exe",
        &"a".repeat(64),
        "target",
    );

    assert!(result.unwrap_err().contains("third-party Roblox location"));

}
