use super::*;

#[test]
fn detail_label_preserves_single_and_combined_values() {

    let player = PlayerData {
        equipped_tool: Some("  Sword  ".to_string()),
        team_name: Some("  Red  ".to_string()),
        ..Default::default()
    };
    let mut settings = UniversalEspSettings::default();

    assert_eq!(detail_label(&player, &settings), None);
    settings.weapons = true;
    assert_eq!(detail_label(&player, &settings).as_deref(), Some("Sword"));
    settings.weapons = false;
    settings.team_label = true;
    assert_eq!(detail_label(&player, &settings).as_deref(), Some("Red"));
    settings.weapons = true;
    assert_eq!(
        detail_label(&player, &settings).as_deref(),
        Some("Sword · Red")
    );

}
