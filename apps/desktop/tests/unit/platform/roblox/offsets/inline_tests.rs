use super::*;

#[test]
fn archived_build_has_its_own_index() {

    assert_eq!(version_index(CLIENT_VERSION), Some(0));
    assert!(version_index("version-4310300497aa4917").is_some());
    assert_eq!(version_index("version-ffffffffffffffff"), None);

}

#[test]
fn executable_hash_selects_its_actual_build() {

    assert_eq!(
        version_for_binary_sha256(
            "9518fb1d796961118e849129d9108d5ecccd8e977e711a263de124dca90e72ec"
        ),
        Some("version-4310300497aa4917")
    );
    assert_eq!(
        version_for_binary_sha256(
            "8e249c4fd24df55ee589b522dd8c389a9b78fad2bbd900d0744ae68964f6ea2d"
        ),
        Some("version-2366ba214ec740ca")
    );
    assert_eq!(version_for_binary_sha256("unknown"), None);

}

#[test]
fn current_executable_hash_selects_its_build() {

    assert_eq!(
        version_for_binary_sha256("11a30ada177d15a9ec1c1dc30957b28b46839c9c6407e53be6138d2f12f6f2fe"),
        Some("version-cec3ad5889b447cf")
    );
    assert_eq!(
        version_for_binary_sha256("079449981533a8a369345256b6b3f28c570f1da31a42cd066135529f952273a2"),
        Some("version-02c37bc51a384b8f")
    );

}
