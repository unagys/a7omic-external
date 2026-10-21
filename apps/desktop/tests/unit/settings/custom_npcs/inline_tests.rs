use super::*;

fn npc(id: &str, name: &str) -> UniversalNpcSettings {

    UniversalNpcSettings {
        id: id.to_string(),
        name: name.to_string(),
        ..Default::default()
    }

}

#[test]
fn validates_bounded_unique_npc_profiles() {

    let mut settings = UniversalSettings::default();
    settings.npcs = vec![
        npc("abcdef12-3456-4789-abcd-ef1234567890", "Guards"),
        npc("12345678-1234-4789-abcd-ef1234567890", "Raiders"),
    ];

    assert!(settings.validate_custom_npcs().is_ok());
    settings.npcs[1].name = "guards".to_string();
    assert!(settings.validate_custom_npcs().is_err());

}

#[test]
fn rejects_invalid_visual_values_and_noncanonical_ids() {

    let mut settings = UniversalSettings::default();
    settings.npcs = vec![npc("ABCDEF12-3456-4789-ABCD-EF1234567890", "Guards")];
    assert!(settings.validate_custom_npcs().is_err());

    settings.npcs[0].id = "abcdef12-3456-4789-abcd-ef1234567890".to_string();
    settings.npcs[0].visuals.color = "red".to_string();
    assert!(settings.validate_custom_npcs().is_err());

    settings.npcs[0].visuals.color = "#FF4D5A".to_string();
    settings.npcs[0].visuals.max_distance = f32::NAN;
    assert!(settings.validate_custom_npcs().is_err());

}
