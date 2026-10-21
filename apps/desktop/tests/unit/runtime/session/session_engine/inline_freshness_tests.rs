use super::*;

#[test]
fn local_position_must_be_current_and_not_from_the_future() {

    assert!(local_position_is_fresh(1_000, 2_000));
    assert!(!local_position_is_fresh(999, 2_000));
    assert!(!local_position_is_fresh(0, 2_000));
    assert!(!local_position_is_fresh(2_001, 2_000));

}

#[test]
fn job_id_requires_a_uuid_and_uses_one_format() {

    assert_eq!(
        normalize_job_id("{ABCDEF12-3456-4789-ABCD-EF1234567890}".to_string()).as_deref(),
        Some("abcdef12-3456-4789-abcd-ef1234567890")
    );
    assert_eq!(normalize_job_id("".to_string()), None);
    assert_eq!(normalize_job_id("not-a-server-id".to_string()), None);

}
