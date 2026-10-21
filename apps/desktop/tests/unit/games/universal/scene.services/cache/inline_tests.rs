use super::*;

#[test]
fn outline_keeps_loaded_body_meshes_when_one_body_asset_is_unavailable() {

    let mut cache = ExactSceneCache::default();
    let player = PlayerData {
        health: 100.0,
        part_addresses: HashMap::from([("Torso".into(), 1), ("Head".into(), 2)]),
        part_sizes: HashMap::from([
            ("Torso".into(), Vec3 { x: 2.0, y: 2.0, z: 1.0 }),
            ("Head".into(), Vec3 { x: 2.0, y: 1.0, z: 1.0 }),
        ]),
        ..Default::default()
    };
    cache.part_assets.insert(1, (Some(PartAsset::Native(NativeShape::Block)), Instant::now()));
    cache.poses.insert(
        1,
        PartPose {
            position: Vec3::default(),
            rotation: Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
        },
    );
    let settings = UniversalEspSettings { enabled: true, wallcheck: true, ..Default::default() };
    let color = [87, 199, 134, 255];
    let players = [player];
    for style in [ExactMeshStyle::Silhouette, ExactMeshStyle::Outline] {

        let colors = [(players[0].key, color, style)];
        let scene = cache
            .build_outlines(&players, Mat4::default(), &settings, &colors)
            .expect("a missing head asset must not erase the loaded torso outline");
        assert_eq!(scene.avatars.len(), 1);
        assert_eq!(scene.avatars[0].occluded_color, color);
        assert_eq!(scene.avatars[0].style, style);

    }
    assert!(
        cache
            .build(
                &players,
                None,
                Mat4::default(),
                &[],
                0,
                &settings,
                &[],
                None
            )
            .scene
            .is_none()
    );

}

#[test]
fn chams_builds_independent_fill_and_outline_layers_with_target_color() {

    let mut cache = ExactSceneCache::default();
    let player = PlayerData {
        key: crate::services::players::PlayerKey { player_address: 77, generation: 1 },
        health: 100.0,
        distance: 900.0,
        part_addresses: HashMap::from([("Torso".into(), 1)]),
        part_sizes: HashMap::from([("Torso".into(), Vec3 { x: 2.0, y: 2.0, z: 1.0 })]),
        ..Default::default()
    };
    cache.part_assets.insert(1, (Some(PartAsset::Native(NativeShape::Block)), Instant::now()));
    cache.poses.insert(
        1,
        PartPose {
            position: Vec3::default(),
            rotation: Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
        },
    );
    let settings = UniversalEspSettings {
        chams_enabled: true,
        chams_fill: true,
        chams_fill_opacity: 0.8,
        chams_outline: true,
        chams_outline_opacity: 1.0,
        chams_target_fill_color: "#112233".to_string(),
        enabled: false,
        fade_distance: 800.0,
        max_distance: 1_000.0,
        ..Default::default()
    };
    let target_key = player.key;

    let build = cache.build(&[player], None, Mat4::default(), &[], 0, &settings, &[], Some(target_key));
    let scene = build.scene.expect("chams must not depend on 2D ESP");

    assert_eq!(build.parts, 1);
    assert_eq!(scene.avatars.len(), 2);
    assert_eq!(scene.avatars[0].style, ExactMeshStyle::OccludedFill);
    assert_eq!(scene.avatars[0].occluded_color, [17, 34, 51, 102]);
    assert_eq!(scene.avatars[1].style, ExactMeshStyle::Outline);
    assert_eq!(scene.avatars[1].occluded_color, [17, 34, 51, 128]);

}

#[test]
fn complete_body_renders_while_optional_accessories_are_still_loading() {

    assert!(avatar_ready(15, 15, 15));
    assert!(avatar_ready(15, 15, 17));

}

#[test]
fn incomplete_body_never_becomes_a_boxy_partial_avatar() {

    assert!(!avatar_ready(15, 14, 20));
    assert!(!avatar_ready(0, 0, 2));

}
