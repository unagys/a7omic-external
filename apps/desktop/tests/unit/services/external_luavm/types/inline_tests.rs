use super::*;

#[test]
fn output_serializes_its_run_id_for_event_routing() {

    let output = ExternalLuaVmOutputDto {
        run_id: "run-42".to_string(),
        sequence: 1,
        timestamp_ms: 2,
        level: ExternalLuaVmOutputLevel::Info,
        message: "hello".to_string(),
    };
    let value = serde_json::to_value(output).expect("output should serialize");

    assert_eq!(value["runId"], "run-42");
    assert!(value.get("run_id").is_none());

}
