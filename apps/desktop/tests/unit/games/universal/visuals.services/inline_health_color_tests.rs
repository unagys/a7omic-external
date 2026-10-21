use super::*;

#[test]
fn health_color_interpolates_between_configured_endpoints() {

    let player = PlayerData { health: 50.0, max_health: 100.0, ..Default::default() };
    let settings = UniversalEspSettings {
        health_based_color: true,
        health_low_color: "#FF0000".to_string(),
        health_high_color: "#00FF00".to_string(),
        ..Default::default()
    };

    assert_eq!(health_color(&player, &settings), [128, 128, 0, 255]);

}
