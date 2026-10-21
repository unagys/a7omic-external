use std::sync::Arc;

use super::*;

fn mesh(points: &[[f32; 3]]) -> DepthMesh {

    let mut model = Mat4::default();
    for index in [0, 5, 10, 15] {
        model.data[index] = 1.0;
    }
    DepthMesh {
        vertices: points.iter().map(|p| Vec3 { x: p[0], y: p[1], z: p[2] }).collect::<Vec<_>>().into(),
        indices: (0..points.len() as u32).collect::<Vec<_>>().into(),
        model,
    }

}

#[test]
fn wall_slice_preserves_the_doorway_and_rejects_the_lintel() {

    let wall = mesh(&[
        [-10.0, 0.0, 0.0],
        [-2.0, 0.0, 0.0],
        [-2.0, 10.0, 0.0],
        [-10.0, 0.0, 0.0],
        [-2.0, 10.0, 0.0],
        [-10.0, 10.0, 0.0],
        [2.0, 0.0, 0.0],
        [10.0, 0.0, 0.0],
        [10.0, 10.0, 0.0],
        [2.0, 0.0, 0.0],
        [10.0, 10.0, 0.0],
        [2.0, 10.0, 0.0],
        [-2.0, 8.0, 0.0],
        [2.0, 8.0, 0.0],
        [2.0, 10.0, 0.0],
    ]);
    let scene = Scene::read(&[wall]);
    let floor = scene.slice([0.0, 0.0], 20.0, 0.0);
    assert_eq!(floor.walls.len(), 4);
    assert!(
        floor
            .walls
            .iter()
            .all(|line| line[2] <= -2.0 || line[0] >= 2.0)
    );
    assert!(floor.surfaces.is_empty());
    assert!(floor.raised_surfaces.is_empty());
    assert!(floor.partial);
    assert!(!floor.truncated);

}

#[test]
fn raised_top_keeps_observed_height_separate_from_selected_floor() {

    let scene = Scene::read(&[mesh(&[
        [-4.0, 0.0, -4.0],
        [4.0, 0.0, -4.0],
        [-4.0, 0.0, 4.0],
        [6.0, 1.5, -4.0],
        [14.0, 1.5, -4.0],
        [6.0, 1.5, 4.0],
    ])]);
    let floor = scene.slice([0.0, 0.0], 20.0, 0.0);

    assert_eq!(floor.surfaces.len(), 1);
    assert_eq!(floor.raised_surfaces.len(), 1);
    assert_eq!(floor.raised_surfaces[0][6], 1.5);

}

#[test]
fn near_floor_surface_stays_in_the_floor_layer() {

    let scene = Scene::read(&[mesh(&[[-4.0, 0.2, -4.0], [4.0, 0.2, -4.0], [-4.0, 0.2, 4.0]])]);
    let floor = scene.slice([0.0, 0.0], 20.0, 0.0);

    assert_eq!(floor.surfaces.len(), 1);
    assert!(floor.raised_surfaces.is_empty());

}

#[test]
fn clipped_raised_surface_reports_the_emitted_height() {

    let scene = Scene::read(&[mesh(&[[0.0, 4.0, 0.0], [100.0, 6.0, 0.0], [0.0, 6.0, 100.0]])]);
    let floor = scene.slice([0.0, 0.0], 100.0, 0.0);

    assert!(floor.surfaces.is_empty());
    assert_eq!(floor.raised_surfaces.len(), 1);
    assert_eq!(
        &floor.raised_surfaces[0][..6],
        &[0.0, 0.0, 50.0, 0.0, 0.0, 50.0]
    );
    assert!((floor.raised_surfaces[0][6] - 14.0 / 3.0).abs() < 0.0001);
    assert!(floor.raised_surfaces[0][6] <= 5.0);

}

#[test]
fn floor_follows_actual_support_on_stairs_and_hides_the_roof() {

    let surfaces = mesh(&[
        [-10.0, 0.0, -10.0],
        [10.0, 0.0, -10.0],
        [0.0, 0.0, 10.0],
        [-10.0, 16.0, -10.0],
        [10.0, 16.0, -10.0],
        [0.0, 16.0, 10.0],
        [10.0, 0.0, 0.0],
        [20.0, 10.0, 0.0],
        [10.0, 0.0, 10.0],
    ]);
    let scene = Scene::read(&[surfaces]);
    assert_eq!(
        scene.floor(Vec3 {
            x: 0.0,
            y: 3.0,
            z: 0.0
        }),
        Some(0.0)
    );
    assert_eq!(
        scene.floor_near(
            Vec3 {
                x: 0.0,
                y: 3.0,
                z: 0.0,
            },
            &[2.0],
        ),
        Some(0.0)
    );
    assert_eq!(
        scene.floor(Vec3 {
            x: 0.0,
            y: 19.0,
            z: 0.0
        }),
        Some(16.0)
    );
    assert_eq!(
        scene.floor(Vec3 {
            x: 15.0,
            y: 8.0,
            z: 2.0
        }),
        Some(5.0)
    );
    assert_eq!(
        scene.floor(Vec3 {
            x: 100.0,
            y: 3.0,
            z: 100.0
        }),
        None
    );
    let floor = scene.slice([0.0, 0.0], 20.0, 0.0);
    assert_eq!(floor.surfaces.len(), 3);
    assert!(floor.raised_surfaces.is_empty());
    assert!(floor.walls.is_empty());

}

#[test]
fn model_transform_and_bad_indices_never_invent_geometry() {

    let mut source = mesh(&[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]]);
    source.model.data[3] = 100.0;
    source.model.data[7] = 50.0;
    source.model.data[11] = -20.0;
    source.indices = Arc::from([0, 1, 2, 0, 1, 999]);
    let scene = Scene::read(&[source]);
    let geometry = scene.slice([100.0, -20.0], 20.0, 50.0);
    assert_eq!(geometry.walls, vec![[100.0, -20.0, 107.0, -20.0]]);
    assert!(geometry.truncated);
    assert!(scene.slice([0.0, 0.0], 20.0, 50.0).walls.is_empty());
    assert!(
        Scene::read(&[])
            .slice([0.0, 0.0], 20.0, 0.0)
            .walls
            .is_empty()
    );

}

#[test]
fn nearby_levels_remain_selectable_when_local_support_is_missing() {

    let scene = Scene::read(&[mesh(&[
        [0.0, 12.0, 0.0],
        [10.0, 12.0, 0.0],
        [0.0, 12.0, 10.0],
        [1_000.0, 250.0, 0.0],
        [1_010.0, 250.0, 0.0],
        [1_000.0, 250.0, 10.0],
    ])]);
    let local = Vec3 { x: 20.0, y: 15.0, z: 20.0 };
    let nearby = scene.levels([20.0, 20.0], 50.0);
    let distant = scene.levels([1_000.0, 0.0], 50.0);

    assert_eq!(scene.floor(local), None);
    assert_eq!(nearby, vec![12.0]);
    assert_eq!(scene.floor_near(local, &nearby), Some(12.0));
    assert_eq!(distant, vec![250.0]);
    assert_eq!(scene.floor_near(local, &distant), None);
    assert!(scene.levels([500.0, 0.0], 50.0).is_empty());

}

#[test]
fn slices_keep_only_real_adjacent_floor_walls_for_3d_ghosts() {

    let scene = Scene::read(&[mesh(&[
        [-10.0, 0.0, -10.0],
        [10.0, 0.0, -10.0],
        [-10.0, 0.0, 10.0],
        [-10.0, 12.0, -10.0],
        [10.0, 12.0, -10.0],
        [-10.0, 12.0, 10.0],
        [-10.0, 0.0, -10.0],
        [10.0, 0.0, -10.0],
        [-10.0, 6.0, -10.0],
        [-10.0, 12.0, -10.0],
        [10.0, 12.0, -10.0],
        [-10.0, 18.0, -10.0],
    ])]);

    let lower = scene.slice([0.0, 0.0], 20.0, 0.0);
    assert_eq!(lower.ghost_levels.len(), 1);
    assert_eq!(lower.ghost_levels[0].floor_y, 12.0);
    assert!(!lower.ghost_levels[0].walls.is_empty());
    let upper = scene.slice([0.0, 0.0], 20.0, 12.0);
    assert_eq!(upper.ghost_levels.len(), 1);
    assert_eq!(upper.ghost_levels[0].floor_y, 0.0);
    assert!(!upper.ghost_levels[0].walls.is_empty());

}

#[test]
fn stepped_levels_keep_both_landings_and_ignore_triangle_order() {

    let mut triangles = Vec::new();
    for height in 0..=16 {

        let y = height as f32;
        triangles.extend([[-4.0, y, -4.0], [4.0, y, -4.0], [-4.0, y, 4.0]]);

    }
    triangles.extend([[-4.0, 0.2, -4.0], [4.0, 0.2, -4.0], [-4.0, 0.2, 4.0]]);
    let forward = Scene::read(&[mesh(&triangles)]).levels([0.0, 0.0], 20.0);
    triangles.reverse();
    for triangle in triangles.chunks_exact_mut(3) {
        triangle.swap(0, 2);
    }
    let reversed = Scene::read(&[mesh(&triangles)]).levels([0.0, 0.0], 20.0);
    assert_eq!(forward.first(), Some(&0.0));
    assert_eq!(forward.last(), Some(&16.0));
    assert_eq!(reversed, forward);

}

#[test]
fn level_support_is_translation_and_winding_invariant_near_the_threshold() {

    let level = |offset: f32, reverse: bool| {

        let mut points = [[offset, 7.0, offset], [offset + 10.0, 7.0, offset], [offset, 7.0, offset + 4.0]];
        if reverse {
            points.swap(0, 2);
        }
        Scene::read(&[mesh(&points)]).levels([offset + 5.0, offset + 2.0], 20.0)

    };
    assert_eq!(level(0.0, false), vec![7.0]);
    assert_eq!(level(50_000.0, false), vec![7.0]);
    assert_eq!(level(50_000.0, true), vec![7.0]);

    let clipped = Scene::read(&[mesh(&[
        [49_990.0, 9.0, 49_990.0],
        [50_010.0, 9.0, 49_990.0],
        [49_990.0, 9.0, 50_010.0],
    ])]);
    assert!(clipped.levels([50_010.0, 50_010.0], 1.0).is_empty());

}

fn assert_mesh_valid(geometry: &Geometry) {

    assert!(!geometry.mesh_vertices.is_empty());
    assert_eq!(geometry.mesh_indices.len() % 3, 0);
    assert_eq!(geometry.roof_indices.len() % 3, 0);
    assert!(geometry.mesh_vertices.len() + geometry.roof_vertices.len() <= __max_mesh_vertices);
    assert!(geometry.mesh_indices.len() + geometry.roof_indices.len() <= __max_mesh_indices);
    assert!(
        geometry
            .mesh_vertices
            .iter()
            .flatten()
            .all(|value| value.is_finite())
    );
    assert!(
        geometry
            .roof_vertices
            .iter()
            .flatten()
            .all(|value| value.is_finite())
    );
    assert!(
        geometry
            .mesh_indices
            .iter()
            .all(|index| (*index as usize) < geometry.mesh_vertices.len())
    );
    assert!(
        geometry
            .roof_indices
            .iter()
            .all(|index| (*index as usize) < geometry.roof_vertices.len())
    );

}

#[test]
fn mesh_keeps_stacked_walls_corners_slopes_and_a_table_top() {

    let scene = Scene::read(&[mesh(&[
        [-10.0, 0.0, -10.0],
        [10.0, 0.0, -10.0],
        [-10.0, 0.0, 10.0],
        [10.0, 0.0, -10.0],
        [10.0, 0.0, 10.0],
        [-10.0, 0.0, 10.0],
        [-3.0, 4.0, -3.0],
        [3.0, 4.0, -3.0],
        [-3.0, 4.0, 3.0],
        [3.0, 4.0, -3.0],
        [3.0, 4.0, 3.0],
        [-3.0, 4.0, 3.0],
        [-8.0, 0.0, 8.0],
        [8.0, 0.0, 8.0],
        [-8.0, 6.0, 8.0],
        [8.0, 0.0, 8.0],
        [8.0, 6.0, 8.0],
        [-8.0, 6.0, 8.0],
        [-8.0, 6.0, 8.0],
        [8.0, 6.0, 8.0],
        [-8.0, 12.0, 8.0],
        [8.0, 6.0, 8.0],
        [8.0, 12.0, 8.0],
        [-8.0, 12.0, 8.0],
        [8.0, 0.0, -8.0],
        [8.0, 9.0, -8.0],
        [8.0, 0.0, 8.0],
        [8.0, 9.0, -8.0],
        [8.0, 9.0, 8.0],
        [8.0, 0.0, 8.0],
        [-4.0, 0.0, -8.0],
        [4.0, 0.0, -8.0],
        [-4.0, 4.0, -4.0],
    ])]);
    let geometry = scene.slice([0.0, 0.0], 20.0, 0.0);

    assert_mesh_valid(&geometry);
    assert_eq!(geometry.mesh_top_y, None);
    assert!(geometry.mesh_vertices.contains(&[-8.0, 12.0, 8.0]));
    assert!(geometry.mesh_vertices.contains(&[8.0, 9.0, -8.0]));
    assert!(geometry.mesh_vertices.contains(&[-4.0, 4.0, -4.0]));
    assert!(geometry.mesh_vertices.contains(&[-3.0, 4.0, -3.0]));
    assert!(geometry.roof_vertices.is_empty());
    assert!(geometry.roof_indices.is_empty());

}

#[test]
fn mesh_uses_only_a_broad_upper_sheet_as_its_open_roof_cut() {

    let scene = Scene::read(&[mesh(&[
        [-10.0, 0.0, -10.0],
        [10.0, 0.0, -10.0],
        [-10.0, 0.0, 10.0],
        [10.0, 0.0, -10.0],
        [10.0, 0.0, 10.0],
        [-10.0, 0.0, 10.0],
        [-10.0, 12.0, -10.0],
        [10.0, 12.0, -10.0],
        [-10.0, 12.0, 10.0],
        [10.0, 12.0, -10.0],
        [10.0, 12.0, 10.0],
        [-10.0, 12.0, 10.0],
        [-8.0, 0.0, 8.0],
        [8.0, 0.0, 8.0],
        [-8.0, 16.0, 8.0],
        [8.0, 0.0, 8.0],
        [8.0, 16.0, 8.0],
        [-8.0, 16.0, 8.0],
        [-8.0, -10.0, -8.0],
        [8.0, -10.0, -8.0],
        [-8.0, -10.0, 8.0],
    ])]);
    let geometry = scene.slice([0.0, 0.0], 20.0, 0.0);

    assert_mesh_valid(&geometry);
    assert_eq!(geometry.mesh_top_y, Some(12.0));
    assert!(
        geometry
            .mesh_vertices
            .iter()
            .all(|point| point[1] >= -__floor_surface_tolerance && point[1] <= 12.0)
    );
    assert!(geometry.mesh_vertices.iter().any(|point| point[1] == 12.0));
    assert!(geometry.mesh_indices.chunks_exact(3).all(|indices| {
        indices
            .iter()
            .map(|index| geometry.mesh_vertices[*index as usize][1])
            .any(|height| height < 12.0)
    }));
    assert!(!geometry.roof_vertices.is_empty());
    assert!(!geometry.roof_indices.is_empty());
    assert!(geometry.roof_vertices.iter().all(|point| point[1] == 12.0));

}

#[test]
fn mesh_roof_payload_keeps_actual_height_and_clips_to_the_slice() {

    let scene = Scene::read(&[mesh(&[
        [-100.0, 0.0, -100.0],
        [100.0, 0.0, -100.0],
        [-100.0, 0.0, 100.0],
        [100.0, 0.0, -100.0],
        [100.0, 0.0, 100.0],
        [-100.0, 0.0, 100.0],
        [-100.0, 12.0, -100.0],
        [100.0, 12.0, -100.0],
        [-100.0, 12.0, 100.0],
        [100.0, 12.0, -100.0],
        [100.0, 12.0, 100.0],
        [-100.0, 12.0, 100.0],
    ])]);
    let geometry = scene.slice([0.0, 0.0], 20.0, 0.0);

    assert_mesh_valid(&geometry);
    assert_eq!(geometry.mesh_top_y, Some(12.0));
    assert!(!geometry.roof_indices.is_empty());
    assert!(geometry.roof_vertices.iter().all(|point| {
        point[0] >= geometry.bounds[0]
            && point[0] <= geometry.bounds[2]
            && point[1] == 12.0
            && point[2] >= geometry.bounds[1]
            && point[2] <= geometry.bounds[3]
    }));

}

#[test]
fn mesh_roof_clip_welds_adjacent_cells_at_large_coordinates() {

    let roof = [
        Vec3 { x: 643.2226, y: 12.0, z: -417.47427 },
        Vec3 { x: 1_138.1279, y: 12.0, z: 983.97925 },
        Vec3 { x: 643.2226, y: 12.0, z: 983.97925 },
    ];
    let left = clip_roof_bounds(&roof, [992.0, -2_000.0, 1_024.0, 2_000.0]);
    let right = clip_roof_bounds(&roof, [1_024.0, -2_000.0, 1_056.0, 2_000.0]);
    let edge = |polygon: &[Vec3]| {
        polygon
            .iter()
            .filter(|point| point.x.to_bits() == 1_024.0_f32.to_bits())
            .map(|point| [point.y.to_bits(), point.z.to_bits()])
            .collect::<HashSet<_>>()
    };
    let left_edge = edge(&left);
    let right_edge = edge(&right);

    assert_eq!(left_edge.len(), 2);
    assert_eq!(right_edge, left_edge);

}

#[test]
fn mesh_local_roofs_do_not_require_a_global_roof_cut() {

    let scene = Scene::read(&[mesh(&[
        [-128.0, 0.0, -128.0],
        [128.0, 0.0, -128.0],
        [-128.0, 0.0, 128.0],
        [128.0, 0.0, -128.0],
        [128.0, 0.0, 128.0],
        [-128.0, 0.0, 128.0],
        [40.0, 12.0, 0.0],
        [48.0, 12.0, 0.0],
        [40.0, 12.0, 8.0],
        [48.0, 12.0, 0.0],
        [48.0, 12.0, 8.0],
        [40.0, 12.0, 8.0],
        [72.0, 20.0, 0.0],
        [80.0, 20.0, 0.0],
        [72.0, 20.0, 8.0],
        [80.0, 20.0, 0.0],
        [80.0, 20.0, 8.0],
        [72.0, 20.0, 8.0],
    ])]);
    let geometry = scene.slice([0.0, 0.0], 64.0, 0.0);

    assert_mesh_valid(&geometry);
    assert_eq!(geometry.mesh_top_y, None);
    assert!(geometry.roof_vertices.iter().any(|point| point[1] == 12.0));
    assert!(geometry.roof_vertices.iter().any(|point| point[1] == 20.0));

}

#[test]
fn mesh_roof_cells_do_not_leak_a_higher_overlapping_sheet() {

    let scene = Scene::read(&[mesh(&[
        [-128.0, 0.0, -128.0],
        [128.0, 0.0, -128.0],
        [-128.0, 0.0, 128.0],
        [128.0, 0.0, -128.0],
        [128.0, 0.0, 128.0],
        [-128.0, 0.0, 128.0],
        [0.0, 12.0, 0.0],
        [32.0, 12.0, 0.0],
        [0.0, 12.0, 32.0],
        [32.0, 12.0, 0.0],
        [32.0, 12.0, 32.0],
        [0.0, 12.0, 32.0],
        [0.0, 24.0, 0.0],
        [64.0, 24.0, 0.0],
        [0.0, 24.0, 32.0],
        [64.0, 24.0, 0.0],
        [64.0, 24.0, 32.0],
        [0.0, 24.0, 32.0],
    ])]);
    let geometry = scene.slice([32.0, 16.0], 64.0, 0.0);

    assert_mesh_valid(&geometry);
    assert_eq!(geometry.mesh_top_y, None);
    assert!(geometry.roof_vertices.iter().any(|point| point[1] == 12.0));
    assert!(geometry.roof_vertices.iter().any(|point| point[1] == 24.0));
    assert!(
        geometry
            .roof_vertices
            .iter()
            .filter(|point| point[1] == 24.0)
            .all(|point| point[0] >= 32.0)
    );

}

#[test]
fn mesh_tiny_upper_surface_is_not_a_roof() {

    let scene = Scene::read(&[mesh(&[
        [-64.0, 0.0, -64.0],
        [64.0, 0.0, -64.0],
        [-64.0, 0.0, 64.0],
        [64.0, 0.0, -64.0],
        [64.0, 0.0, 64.0],
        [-64.0, 0.0, 64.0],
        [40.0, 12.0, 0.0],
        [44.0, 12.0, 0.0],
        [40.0, 12.0, 4.0],
        [44.0, 12.0, 0.0],
        [44.0, 12.0, 4.0],
        [40.0, 12.0, 4.0],
    ])]);
    let geometry = scene.slice([0.0, 0.0], 64.0, 0.0);

    assert_mesh_valid(&geometry);
    assert_eq!(geometry.mesh_top_y, None);
    assert!(geometry.roof_vertices.is_empty());
    assert!(geometry.roof_indices.is_empty());

}

#[test]
fn mesh_shared_budget_rejects_a_partial_roof_polygon() {

    let polygon = [
        Vec3 { x: 0.0, y: 12.0, z: 0.0 },
        Vec3 { x: 1.0, y: 12.0, z: 0.0 },
        Vec3 { x: 0.0, y: 12.0, z: 1.0 },
    ];
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut vertex_map = HashMap::new();

    assert!(!push_mesh_polygon(
        &mut vertices,
        &mut indices,
        &mut vertex_map,
        &polygon,
        __max_mesh_vertices - 2,
        __max_mesh_indices - 2,
    ));
    assert!(vertices.is_empty());
    assert!(indices.is_empty());
    assert!(vertex_map.is_empty());

}

#[test]
fn nearby_geometry_is_not_starved_by_the_global_triangle_order() {

    let mut far = mesh(&[[5_000.0, 0.0, 5_000.0], [5_010.0, 0.0, 5_000.0], [5_000.0, 0.0, 5_010.0]]);
    far.indices = (0..=__max_triangles).flat_map(|_| [0, 1, 2]).collect::<Vec<_>>().into();
    let local = mesh(&[
        [-100.0, 0.0, -100.0],
        [100.0, 0.0, -100.0],
        [0.0, 0.0, 100.0],
        [-5.0, 0.0, 5.0],
        [5.0, 0.0, 5.0],
        [-5.0, 8.0, 5.0],
    ]);
    let moved = mesh(&[
        [995.0, 0.0, 995.0],
        [1_005.0, 0.0, 995.0],
        [995.0, 0.0, 1_005.0],
        [995.0, 0.0, 1_005.0],
        [1_005.0, 0.0, 1_005.0],
        [995.0, 8.0, 1_005.0],
    ]);
    let meshes = [far, local, moved];

    let local_scene = Scene::read_near(&meshes, [0.0, 0.0], 20.0);
    let local_geometry = local_scene.slice([0.0, 0.0], 20.0, 0.0);
    assert!(!local_geometry.surfaces.is_empty());
    assert!(!local_geometry.walls.is_empty());
    assert!(!local_geometry.truncated);

    let moved_scene = Scene::read_near(&meshes, [1_000.0, 1_000.0], 20.0);
    let moved_geometry = moved_scene.slice([1_000.0, 1_000.0], 20.0, 0.0);
    assert!(!moved_geometry.surfaces.is_empty());
    assert!(!moved_geometry.walls.is_empty());
    assert!(!moved_geometry.truncated);

}
