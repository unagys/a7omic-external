use super::*;

fn fixture(address: usize, position: Vec3) -> VisibilityObb {

    VisibilityObb {
        address,
        primitive: address + 100,
        anchored: true,
        position,
        rotation: Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
        size: Vec3 { x: 2.0, y: 2.0, z: 2.0 },
    }

}

fn baseline(start: Vec3, end: Vec3, obb: VisibilityObb) -> bool {

    let local_start = to_local(start, obb);
    let local_end = to_local(end, obb);
    let direction = Vec3 {
        x: local_end.x - local_start.x,
        y: local_end.y - local_start.y,
        z: local_end.z - local_start.z,
    };
    let half = Vec3 {
        x: obb.size.x.abs() * 0.5,
        y: obb.size.y.abs() * 0.5,
        z: obb.size.z.abs() * 0.5,
    };
    let mut minimum = 0.0_f32;
    let mut maximum = 1.0_f32;
    for (origin, delta, extent) in [
        (local_start.x, direction.x, half.x),
        (local_start.y, direction.y, half.y),
        (local_start.z, direction.z, half.z),
    ] {

        if delta.abs() <= f32::EPSILON {

            if origin < -extent || origin > extent {
                return false;
            }
            continue;

        }
        let mut near = (-extent - origin) / delta;
        let mut far = (extent - origin) / delta;
        if near > far {
            std::mem::swap(&mut near, &mut far);
        }
        minimum = minimum.max(near);
        maximum = maximum.min(far);
        if minimum > maximum {
            return false;
        }

    }
    true

}

fn expected(start: Vec3, end: Vec3, geometry: &[VisibilityObb], ignored: &HashSet<usize>) -> bool {

    geometry.iter().any(|part| !ignored.contains(&part.address()) && baseline(start, end, *part))

}

#[test]
fn preserves_original_results_for_all_grid_endpoints_and_shapes() {

    let start = Vec3 { x: -4.0, y: 0.25, z: 2.0 };
    let mut geometry = [fixture(1, Vec3::default()), fixture(2, Vec3 { x: 2.0, y: 3.0, z: -1.0 })];
    geometry[1].rotation = Mat3 { data: [0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0] };
    geometry[1].size = Vec3 { x: -4.0, y: 0.0, z: 0.25 };
    let ignored = HashSet::new();
    let mut cache = VisibilityRays::default();
    let mut frame = cache.frame(&geometry, start, 1);
    for x in -8..=8 {
        for y in -8..=8 {
            for z in -4..=4 {

                let end = Vec3 { x: x as f32 * 0.5, y: y as f32 * 0.25, z: z as f32 };
                assert_eq!(frame.occluded(end, &ignored), expected(start, end, &geometry, &ignored));

            }
        }
    }

}

#[test]
fn prepares_each_visited_part_once_across_rays_and_unchanged_frames() {

    let geometry = (0..64)
        .map(|index| fixture(index + 1, Vec3 { x: index as f32, y: 100.0, z: 0.0 }))
        .collect::<Vec<_>>();
    let start = Vec3::default();
    let ignored = HashSet::new();
    let mut cache = VisibilityRays::default();
    for _ in 0..3 {

        let mut frame = cache.frame(&geometry, start, 9);
        for _ in 0..32 {
            assert!(!frame.occluded(Vec3 { x: 1.0, y: 0.0, z: 0.0 }, &ignored));
        }

    }
    assert_eq!(cache.preparations, 64);
    assert_eq!(cache.origins.len(), 64);

}

#[test]
fn invalidates_on_camera_bits_including_signed_zero() {

    let geometry = [fixture(1, Vec3 { x: 5.0, y: 1.0, z: 2.0 })];
    let end = Vec3 { x: 8.0, y: 1.0, z: 2.0 };
    let ignored = HashSet::new();
    let mut cache = VisibilityRays::default();
    for start in [
        Vec3::default(),
        Vec3 { x: -0.0, y: 0.0, z: 0.0 },
        Vec3 { x: 4.0, y: 1.0, z: 2.0 },
    ] {
        assert_eq!(cache.frame(&geometry, start, 1).occluded(end, &ignored), expected(start, end, &geometry, &ignored));
    }
    assert_eq!(cache.preparations, 3);

}

#[test]
fn invalidates_moved_geometry_and_a_different_snapshot_allocation() {

    let start = Vec3::default();
    let end = Vec3 { x: 3.0, y: 0.0, z: 0.0 };
    let ignored = HashSet::new();
    let mut geometry = [fixture(1, Vec3 { x: 1.0, y: 100.0, z: 0.0 })];
    let mut cache = VisibilityRays::default();
    assert!(!cache.frame(&geometry, start, 1).occluded(end, &ignored));
    geometry[0].position.y = 0.0;
    assert!(cache.frame(&geometry, start, 2).occluded(end, &ignored));
    let replacement = [fixture(1, Vec3 { x: 1.0, y: 100.0, z: 0.0 })];
    assert!(!cache.frame(&replacement, start, 2).occluded(end, &ignored));
    assert_eq!(cache.preparations, 3);

}

#[test]
fn keeps_ignored_parts_and_first_hit_order_without_eager_preparation() {

    let start = Vec3::default();
    let end = Vec3 { x: 3.0, y: 0.0, z: 0.0 };
    let geometry = [
        fixture(1, Vec3 { x: 1.0, y: 0.0, z: 0.0 }),
        fixture(2, Vec3 { x: 1.0, y: 100.0, z: 0.0 }),
        fixture(3, Vec3 { x: 2.0, y: 0.0, z: 0.0 }),
        fixture(4, Vec3 { x: 3.0, y: 0.0, z: 0.0 }),
    ];
    let ignored = HashSet::from([1]);
    let mut cache = VisibilityRays::default();
    for _ in 0..4 {
        assert_eq!(cache.frame(&geometry, start, 1).occluded(end, &ignored), expected(start, end, &geometry, &ignored));
    }
    assert_eq!(cache.preparations, 2);
    assert_eq!(cache.origins.len(), 3);
    assert_eq!(cache.origins[0].epoch, 0);

}

#[test]
fn epoch_wrap_discards_old_origins_before_reusing_an_epoch() {

    let geometry = [fixture(1, Vec3 { x: 2.0, y: 0.0, z: 0.0 })];
    let end = Vec3 { x: 3.0, y: 0.0, z: 0.0 };
    let ignored = HashSet::new();
    let mut cache = VisibilityRays::default();
    cache.frame(&geometry, Vec3::default(), 1).occluded(end, &ignored);
    cache.epoch = u64::MAX;
    let start = Vec3 { x: 7.0, y: 100.0, z: 0.0 };
    assert_eq!(cache.frame(&geometry, start, 1).occluded(end, &ignored), expected(start, end, &geometry, &ignored));
    assert_eq!(cache.epoch, 1);
    assert_eq!(cache.preparations, 2);

}

#[test]
fn preserves_original_nonfinite_and_degenerate_math() {

    let values = [
        0.0,
        -0.0,
        f32::EPSILON,
        -f32::EPSILON,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::from_bits(0x7fc00001),
        f32::from_bits(0xffc00002),
    ];
    let ignored = HashSet::new();
    let mut cache = VisibilityRays::default();
    for value in values {

        let mut geometry = [fixture(1, Vec3 { x: value, y: 1.0, z: 2.0 })];
        geometry[0].size.x = value;
        geometry[0].rotation.data[0] = value;
        let start = Vec3 { x: value, y: -0.0, z: 0.0 };
        for end in [Vec3::default(), Vec3 { x: value, y: value, z: value }] {

            let expected = expected(start, end, &geometry, &ignored);
            assert_eq!(cache.frame(&geometry, start, value.to_bits() as u64).occluded(end, &ignored), expected);
            assert_eq!(segment_intersects_obb(start, end, geometry[0]), expected);

        }

    }

}

#[test]
fn clear_releases_the_cache_and_empty_geometry_does_no_work() {

    let geometry = [fixture(1, Vec3 { x: 1.0, y: 100.0, z: 0.0 })];
    let mut cache = VisibilityRays::default();
    cache.frame(&geometry, Vec3::default(), 1).occluded(Vec3::default(), &HashSet::new());
    assert!(cache.origins.capacity() > 0);
    cache.clear();
    assert_eq!(cache.origins.capacity(), 0);
    assert_eq!(cache.geometry, None);
    assert_eq!(cache.preparations, 0);
    assert!(!cache.frame(&[], Vec3::default(), 0).occluded(Vec3::default(), &HashSet::new()));
    assert_eq!(cache.origins.capacity(), 0);

}

#[test]
fn a_shorter_snapshot_drops_the_old_index_layout() {

    let geometry = [
        fixture(1, Vec3 { x: 1.0, y: 100.0, z: 0.0 }),
        fixture(2, Vec3 { x: 2.0, y: 100.0, z: 0.0 }),
    ];
    let start = Vec3::default();
    let end = Vec3 { x: 3.0, y: 0.0, z: 0.0 };
    let ignored = HashSet::new();
    let mut cache = VisibilityRays::default();
    assert!(!cache.frame(&geometry, start, 1).occluded(end, &ignored));
    assert_eq!(cache.origins.len(), 2);
    assert!(!cache.frame(&geometry[..1], start, 1).occluded(end, &ignored));
    assert_eq!(cache.origins.len(), 1);
    assert_eq!(cache.preparations, 3);

}
