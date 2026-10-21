use super::valid_version;

#[test]
fn version_must_be_canonical_and_nonzero() {

    assert!(valid_version("123.0.2420.65"));
    for invalid in ["0.0.0.0", "1", "01.2.3.4", "1.2.x.4", "1.2.3.4.5"] {
        assert!(!valid_version(invalid));
    }

}
