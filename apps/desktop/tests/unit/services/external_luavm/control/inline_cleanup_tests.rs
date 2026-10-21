use super::*;

#[test]
fn cleanup_errors_cannot_hide_behind_a_successful_run() {

    let succeeded = RunOutcome {
        status: ExternalLuaVmRunStatus::Succeeded,
        used_memory_bytes: Some(42),
        error: None,
    };
    let outcome = finish_input_cleanup(succeeded, Err("release failed".to_string()));
    assert_eq!(outcome.status, ExternalLuaVmRunStatus::Failed);
    assert_eq!(
        outcome.error.as_deref(),
        Some("input cleanup failed: release failed")
    );

    let failed = RunOutcome {
        status: ExternalLuaVmRunStatus::Failed,
        used_memory_bytes: Some(42),
        error: Some("script failed".to_string()),
    };
    let outcome = finish_input_cleanup(failed, Err("release failed".to_string()));
    assert_eq!(
        outcome.error.as_deref(),
        Some("script failed; input cleanup failed: release failed")
    );

}
