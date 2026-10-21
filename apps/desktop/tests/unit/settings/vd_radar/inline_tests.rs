use super::*;

#[test]
fn old_configs_receive_the_new_radar_defaults() {

    let old: UniversalSettings =
        serde_json::from_str(r#"{"radar":{"enabled":true,"range":240.0,"objectives":false}}"#).unwrap();
    assert!(old.radar.enabled);
    assert_eq!(old.radar.range, 240.0);
    assert!(!old.radar.objectives);
    assert_eq!(old.radar.view, ViolenceDistrictRadarView::Chase);
    assert_eq!(
        old.radar.orientation,
        ViolenceDistrictRadarOrientation::Camera
    );
    assert!(old.radar.players);
    assert_eq!(
        old.radar.player_filter,
        ViolenceDistrictRadarPlayerFilter::All
    );
    assert!(old.radar.selected_players.is_empty());
    assert!(old.radar.pinned_player.is_empty());
    assert!(old.radar.generators && old.radar.pallets && old.radar.windows);
    assert!(old.radar.gates && old.radar.hooks && old.radar.hatch);
    assert!(old.radar.specials && old.radar.terrain && old.radar.distances);
    assert!(!old.radar.incomplete_only && !old.radar.standing_only);
    assert_eq!(
        old.radar.quick_layers,
        [
            ViolenceDistrictRadarQuickLayer::Players,
            ViolenceDistrictRadarQuickLayer::Generators,
            ViolenceDistrictRadarQuickLayer::Pallets,
        ]
    );

}

#[test]
fn radar_patch_rejects_invalid_values_without_partial_changes() {

    let mut settings = UniversalSettings::default();
    let before = settings.clone();
    for patch in [
        ViolenceDistrictRadarPatch {
            enabled: Some(true),
            range: Some(f32::NAN),
            ..Default::default()
        },
        ViolenceDistrictRadarPatch { enabled: Some(true), width: Some(2), ..Default::default() },
        ViolenceDistrictRadarPatch {
            enabled: Some(true),
            floor_y: Some(f32::INFINITY),
            ..Default::default()
        },
        ViolenceDistrictRadarPatch {
            enabled: Some(true),
            selected_players: Some(vec![String::new()]),
            ..Default::default()
        },
        ViolenceDistrictRadarPatch {
            enabled: Some(true),
            pinned_player: Some("12x".into()),
            ..Default::default()
        },
    ] {

        assert!(
            settings
                .apply(UniversalPatch {
                    radar: Some(patch),
                    ..Default::default()
                })
                .is_err()
        );
        assert_eq!(settings, before);

    }

}

#[test]
fn radar_patch_rejects_duplicate_quick_layers_atomically() {

    let mut settings = UniversalSettings::default();
    let before = settings.clone();
    let result = settings.apply(UniversalPatch {
        radar: Some(ViolenceDistrictRadarPatch {
            enabled: Some(true),
            quick_layers: Some([
                ViolenceDistrictRadarQuickLayer::Players,
                ViolenceDistrictRadarQuickLayer::Players,
                ViolenceDistrictRadarQuickLayer::Specials,
            ]),
            ..Default::default()
        }),
        ..Default::default()
    });
    assert!(result.is_err());
    assert_eq!(settings, before);

}

#[test]
fn radar_player_ids_are_bounded_decimal_and_unique() {

    let valid = (1..=256).map(|value| value.to_string()).collect();
    let mut settings = UniversalSettings::default();
    settings
        .apply(UniversalPatch {
            radar: Some(ViolenceDistrictRadarPatch {
                selected_players: Some(valid),
                pinned_player: Some("18446744073709551615".into()),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(settings.radar.selected_players.len(), 256);
    assert_eq!(settings.radar.pinned_player, "18446744073709551615");

    for selected_players in [
        vec!["42".into(), "42".into()],
        vec!["not-a-user".into()],
        vec!["123456789012345678901".into()],
        (0..257).map(|value| value.to_string()).collect(),
    ] {

        let before = settings.clone();
        assert!(
            settings
                .apply(UniversalPatch {
                    radar: Some(ViolenceDistrictRadarPatch {
                        selected_players: Some(selected_players),
                        ..Default::default()
                    }),
                    ..Default::default()
                })
                .is_err()
        );
        assert_eq!(settings, before);

    }

}

#[test]
fn radar_patch_round_trips_new_and_existing_fields() {

    let before = UniversalSettings::default();
    let mut settings = before.clone();
    settings
        .apply(UniversalPatch {
            radar: Some(ViolenceDistrictRadarPatch {
                enabled: Some(true),
                objectives: Some(false),
                view: Some(ViolenceDistrictRadarView::Explore),
                orientation: Some(ViolenceDistrictRadarOrientation::Player),
                player_filter: Some(ViolenceDistrictRadarPlayerFilter::Selected),
                selected_players: Some(vec!["42".into()]),
                pinned_player: Some("42".into()),
                x: Some(-1200),
                style: Some(ViolenceDistrictRadarStyle::Characters),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();
    let restored: UniversalSettings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
    assert_eq!(restored.radar, settings.radar);
    assert_eq!(restored.esp, before.esp);

}
