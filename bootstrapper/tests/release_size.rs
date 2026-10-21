use std::fs;

#[test]
fn release_profile_is_size_bounded_and_optional_artifact_gate_is_exact() {

    let manifest = include_str!("../Cargo.toml");
    for setting in [
        "opt-level = \"z\"",
        "lto = \"fat\"",
        "codegen-units = 1",
        "panic = \"abort\"",
        "strip = \"symbols\"",
    ] {
        assert!(
            manifest.contains(setting),
            "missing release setting: {setting}"
        );
    }

    let Ok(path) = std::env::var("A7MC_BOOTSTRAPPER_RELEASE_EXE") else {
        return;
    };
    let bytes = fs::read(&path).expect("release bootstrapper artifact");
    assert!(!bytes.is_empty() && bytes.len() <= 10 * 1024 * 1024);
    for forbidden in [
        b"BEGIN PRIVATE KEY".as_slice(),
        b"OPENSSH PRIVATE KEY".as_slice(),
        b"BEGIN EC PRIVATE KEY".as_slice(),
    ] {
        assert!(
            !bytes
                .windows(forbidden.len())
                .any(|window| window == forbidden)
        );
    }

}
