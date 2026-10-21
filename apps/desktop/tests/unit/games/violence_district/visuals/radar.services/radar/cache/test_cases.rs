use super::*;

#[test]
fn cache_key_tracks_map_content_without_runtime_generations() {

    let mut geometry = Geometry {
        epoch: 3,
        revision: 8,
        sampled_at_ms: 1_000,
        floor_y: 12.0,
        levels: vec![0.0, 12.0],
        bounds: [-20.0, -40.0, 20.0, 40.0],
        walls: vec![[-20.0, -40.0, 20.0, 40.0]],
        partial: true,
        ..Default::default()
    };
    finish(&mut geometry, "0000000000000001-0000000000000002");
    let key = geometry.cache_key.clone();
    let mut another_generation = geometry.clone();
    another_generation.epoch = 99;
    another_generation.revision = 101;
    another_generation.sampled_at_ms = 50_000;
    another_generation.cached = true;
    assert_eq!(content_key(&another_generation), key);
    another_generation.walls[0][0] += 1.0;
    assert_ne!(content_key(&another_generation), key);

}
