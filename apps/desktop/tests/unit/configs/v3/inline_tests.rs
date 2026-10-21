use super::*;

#[test]
fn bundle_round_trip_keeps_all_scopes() {

    let settings = AppSettings::default();
    let value = envelope("bundle", ConfigScope::Bundle, &settings);
    validate_envelope(&value).expect("valid bundle");
    assert_eq!(affected_scopes(&value).len(), 4);
    let mut applied = AppSettings::default();
    apply_envelope(value, &mut applied);
    assert_eq!(applied, settings);

}

#[test]
fn scope_mismatch_is_rejected() {

    let mut value = envelope("settings", ConfigScope::Settings, &AppSettings::default());
    value.profiles.universal = Some(UniversalSettings::default());
    assert!(validate_envelope(&value).is_err());

}

#[test]
fn known_invalid_field_reports_its_path() {

    let mut content =
        serde_json::to_value(envelope("settings", ConfigScope::Settings, &AppSettings::default())).expect("serialize");
    *content.pointer_mut("/application/preferences/interface/scale").expect("scale") =
        serde_json::Value::String("huge".to_string());
    let invalid = serde_json::to_vec(&content).expect("serialize invalid");
    let error = decode_import(&invalid).expect_err("invalid scale");
    assert!(error.contains("application.preferences.interface.scale"));

}
