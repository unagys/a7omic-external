use super::*;

#[test]
fn home_requires_the_current_published_incarnation() {

    assert!(require_target(Some("current-attach"), "current-attach").is_ok());
    assert!(require_target(Some("current-attach"), "old-attach").is_err());
    assert!(require_target(Some("current-attach"), "pid:42").is_err());
    assert!(require_target(None, "current-attach").is_err());
    assert!(require_target(Some(""), "").is_err());

}
