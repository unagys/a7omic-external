use super::*;

#[test]
fn aerodynamic_setting_survives_roundtrip_and_preserves_older_profiles() {

    let mut settings: BladeBallSettings = serde_json::from_str("{}").unwrap();
    assert!(settings.auto_parry.aerodynamic_slash_detection);
    let patch: BladeBallPatch =
        serde_json::from_str(r#"{"auto_parry":{"aerodynamic_slash_detection":false}}"#).unwrap();
    settings.apply(patch).unwrap();
    assert!(!settings.auto_parry.aerodynamic_slash_detection);

    let encoded = serde_json::to_string(&settings).unwrap();
    let decoded: BladeBallSettings = serde_json::from_str(&encoded).unwrap();
    assert_eq!(decoded, settings);

    let before = settings.clone();
    let invalid: BladeBallPatch =
        serde_json::from_str(r#"{"auto_parry":{"aerodynamic_slash_detection":true,"curve_multiplier":-1}}"#).unwrap();
    assert!(settings.apply(invalid).is_err());
    assert_eq!(settings, before);

}
