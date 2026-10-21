use super::*;
use std::collections::HashMap;
use std::thread;
use std::time::Duration;

use crate::services::players::{PlayerKey, PlayerLifeState};
use crate::services::world::{WorldEntitySnapshot, WorldPartGeometry};
use crate::shared::frame::MeshVertex;
use crate::shared::shared_math::{Mat3, Mat4};

const __now: u64 = 10_000;

fn player(address: usize, team: &str, position: Vec3, velocity: Vec3) -> PlayerSnapshot {

    PlayerSnapshot {
        key: PlayerKey { player_address: address, generation: 1 },
        address,
        character_address: address + 1,
        team_name: Some(team.to_string()),
        health: 100.0,
        max_health: 100.0,
        life_state: PlayerLifeState::Alive,
        position: Some(position),
        root_velocity: Some(velocity),
        part_addresses: HashMap::from([("HumanoidRootPart".to_string(), address + 2)]),
        part_sizes: HashMap::from([("HumanoidRootPart".to_string(), Vec3 { x: 2.0, y: 4.0, z: 2.0 })]),
        state_updated_at_ms: __now,
        updated_at_ms: __now,
        sequence: 7,
        ..Default::default()
    }

}

fn identity() -> Mat4 {

    Mat4 {
        data: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
    }

}

fn floor(wall: bool) -> Arc<[DepthMesh]> {

    let mut vertices = vec![
        Vec3 {
            x: -20.0,
            y: 0.0,
            z: -20.0,
        },
        Vec3 {
            x: 20.0,
            y: 0.0,
            z: -20.0,
        },
        Vec3 {
            x: 20.0,
            y: 0.0,
            z: 20.0,
        },
        Vec3 {
            x: -20.0,
            y: 0.0,
            z: 20.0,
        },
    ];
    let mut indices = vec![0, 1, 2, 0, 2, 3];
    if wall {

        let base = vertices.len() as u32;
        vertices.extend([
            Vec3 { x: -3.0, y: 0.0, z: -2.0 },
            Vec3 { x: -3.0, y: 6.0, z: -2.0 },
            Vec3 { x: -3.0, y: 6.0, z: 2.0 },
            Vec3 { x: -3.0, y: 0.0, z: 2.0 },
        ]);
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);

    }
    Arc::from([DepthMesh {
        vertices: Arc::from(vertices),
        indices: Arc::from(indices),
        model: identity(),
    }])

}

fn floor_with_narrow_wall() -> Arc<[DepthMesh]> {

    let mut depth = floor(false).to_vec();
    let mut vertices = depth[0].vertices.to_vec();
    let mut indices = depth[0].indices.to_vec();
    let base = vertices.len() as u32;
    vertices.extend([
        Vec3 { x: -3.0, y: 0.1, z: 0.7 },
        Vec3 { x: -3.0, y: 3.9, z: 0.7 },
        Vec3 { x: -3.0, y: 3.9, z: 0.8 },
        Vec3 { x: -3.0, y: 0.1, z: 0.8 },
    ]);
    indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    depth[0].vertices = Arc::from(vertices);
    depth[0].indices = Arc::from(indices);

    Arc::from(depth)

}

fn stacked_floor_with_lower_wall() -> Arc<[DepthMesh]> {

    let mut depth = floor(false).to_vec();
    let mut vertices = depth[0].vertices.to_vec();
    let mut indices = depth[0].indices.to_vec();
    let upper = vertices.len() as u32;
    vertices.extend([
        Vec3 { x: -20.0, y: 5.0, z: -20.0 },
        Vec3 { x: 20.0, y: 5.0, z: -20.0 },
        Vec3 { x: 20.0, y: 5.0, z: 20.0 },
        Vec3 { x: -20.0, y: 5.0, z: 20.0 },
    ]);
    indices.extend([upper, upper + 1, upper + 2, upper, upper + 2, upper + 3]);
    let wall = vertices.len() as u32;
    vertices.extend([
        Vec3 { x: -3.0, y: 0.0, z: -20.0 },
        Vec3 { x: -3.0, y: 4.0, z: -20.0 },
        Vec3 { x: -3.0, y: 4.0, z: 20.0 },
        Vec3 { x: -3.0, y: 0.0, z: 20.0 },
    ]);
    indices.extend([wall, wall + 1, wall + 2, wall, wall + 2, wall + 3]);
    depth[0].vertices = Arc::from(vertices);
    depth[0].indices = Arc::from(indices);

    Arc::from(depth)

}

fn geometry(position: Vec3) -> Arc<[WorldPartGeometry]> {

    let vertices = Arc::from([
        Vec3 { x: -0.5, y: -0.5, z: -0.5 },
        Vec3 { x: 0.5, y: -0.5, z: -0.5 },
        Vec3 { x: 0.0, y: 0.5, z: 0.0 },
    ]);
    let indices = Arc::from([0_u32, 1, 2]);
    let render_vertices = Arc::from([
        MeshVertex {
            position: [-0.5, -0.5, -0.5],
            normal: [0.0; 3],
            joints: [0; 4],
            weights: [0.0; 4],
        },
        MeshVertex {
            position: [0.5, -0.5, -0.5],
            normal: [0.0; 3],
            joints: [0; 4],
            weights: [0.0; 4],
        },
        MeshVertex {
            position: [0.0, 0.5, 0.0],
            normal: [0.0; 3],
            joints: [0; 4],
            weights: [0.0; 4],
        },
    ]);
    Arc::from([WorldPartGeometry {
        address: position.x.abs() as usize + 100,
        position,
        rotation: Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
        size: Vec3 { x: 1.0, y: 1.0, z: 1.0 },
        authored_scale: None,
        mesh_id: None,
        mesh: Some(Arc::new(crate::services::world::WorldMeshGeometry {
            vertices,
            triangles: Arc::from([crate::services::world::WorldMeshTriangle { vertices: [0, 1, 2] }]),
            edges: Arc::from([]),
            render_vertices,
            render_indices: indices,
            center: Vec3::default(),
            extent: Vec3 { x: 1.0, y: 1.0, z: 1.0 },
        })),
    }])

}

fn entity(address: usize, kind: WorldEntityKind, x: f32) -> WorldEntitySnapshot {

    let position = Vec3 { x, y: 2.0, z: 0.0 };

    WorldEntitySnapshot {
        key: WorldEntityKey { address, generation: 1 },
        kind,
        name: format!("{kind:?}"),
        position,
        distance: x.abs(),
        geometry: geometry(position),
        occlusion_parts: Arc::from([]),
        generator_activity: Default::default(),
        generator_progress: None,
        pallet_state: (kind == WorldEntityKind::Pallet).then_some(PalletState::Available),
    }

}

pub(crate) fn request(wall: bool) -> Request {

    let local = Arc::new(player(10, "Survivors", Vec3 { x: 0.0, y: 2.0, z: 0.0 }, Vec3 { x: -4.0, y: 0.0, z: 0.0 }));
    let killer = player(20, "Killer", Vec3 { x: 4.0, y: 2.0, z: 0.0 }, Vec3 { x: -4.0, y: 0.0, z: 0.0 });

    Request {
        source_data_model: 0x1000,
        roster: PlayerRosterSnapshot {
            sequence: 7,
            updated_at_ms: __now,
            status: PlayerRosterStatus::Ready,
            players: Arc::from([local.as_ref().clone(), killer]),
            ..Default::default()
        },
        world: WorldSnapshot {
            sequence: 8,
            updated_at_ms: __now,
            entities: Arc::from([
                entity(30, WorldEntityKind::Pallet, 3.0),
                entity(40, WorldEntityKind::Window, -6.0),
            ]),
        },
        local: Arc::clone(&local),
        depth: floor(wall),
        depth_observed_at: Instant::now(),
        support: Some(SupportObservation {
            source_data_model: 0x1000,
            local: local.key,
            character: local.character_address,
            humanoid: local.character_address + 10,
            root: local.part_addresses["HumanoidRootPart"],
            root_position: local.position.expect("fixture root"),
            root_clearance: 2.0,
            body_center_from_root: Vec3::default(),
            body_half_extents: Vec3 { x: 1.0, y: 2.0, z: 1.0 },
            max_slope_degrees: 45.0,
            grounded: true,
            observed_at_ms: __now,
        }),
        chased: Some(true),
        mechanic_updated_at_ms: __now,
        now_ms: __now,
    }

}

#[test]
fn chooses_the_visual_route_that_beats_interception_not_the_nearest_resource() {

    let result = recommend(&request(false)).expect("a visual route estimate");

    assert_eq!(result.key.address, 40);
    assert_eq!(result.kind, WorldEntityKind::Window);
    assert_eq!(result.route_kind, RouteKind::Direct);
    assert_eq!(result.geometry_evidence, RouteGeometryEvidence::VisualMesh);
    assert_eq!(result.route.len(), 2);
    assert!(result.margin_seconds > 0.0);

}

#[test]
fn chase_accepts_the_independent_current_local_snapshot() {

    let mut value = request(false);
    let local = Arc::make_mut(&mut value.local);
    local.sequence = 29;
    local.updated_at_ms = __now - 1;
    local.state_updated_at_ms = __now - 150;
    Arc::make_mut(&mut value.roster.players).swap(0, 1);
    value.roster.players = Arc::from([value.roster.players[0].clone()]);
    let result = recommend(&value).expect("independent local and remote publications are current");
    assert_eq!(result.key.address, 40);

}

#[test]
fn independent_local_motion_and_state_still_expire() {

    for change in 0..5 {

        let mut value = request(false);
        let local = Arc::make_mut(&mut value.local);
        match change {

            0 => local.updated_at_ms = __now - 101,
            1 => local.updated_at_ms = __now + 1,
            2 => local.state_updated_at_ms = __now - 501,
            3 => local.state_updated_at_ms = __now + 1,
            _ => local.sequence = 0,

        }
        assert_eq!(
            recommend(&value),
            Err(Unavailable::LocalState),
            "local change {change}"
        );

    }

}

#[test]
fn connected_search_routes_around_a_wall_instead_of_rejecting_the_endpoint() {

    let value = request(true);
    let current = || true;
    let geometry = build_geometry(&value.depth, &value.world, &current).expect("visual geometry");
    let route = find_route(
        value.local.position.expect("local position"),
        value.world.entities[1].position,
        value.support.expect("support"),
        value.world.entities[1].key,
        &geometry,
        &current,
    )
    .expect("connected visual route");

    assert_eq!(route.kind, RouteKind::Connected);
    assert!(route.points.len() > 2);
    assert!(route.distance > planar_distance(route.points[0], value.world.entities[1].position));

}

#[test]
fn a_stacked_floor_cannot_move_the_player_route_to_an_unreachable_upper_corridor() {

    let mut value = request(false);
    value.depth = stacked_floor_with_lower_wall();
    value.world.entities = Arc::from([value.world.entities[1].clone()]);

    assert_eq!(recommend(&value), Err(Unavailable::RouteSearch));

}

#[test]
fn lateral_interception_between_the_endpoints_rejects_the_route() {

    let mut value = request(false);
    Arc::make_mut(&mut value.local).root_velocity = Some(Vec3 { x: 10.0, y: 0.0, z: 0.0 });
    let killer = &mut Arc::make_mut(&mut value.roster.players)[1];
    killer.position = Some(Vec3 { x: 5.0, y: 2.0, z: 1.0 });
    killer.root_velocity = Some(Vec3 { x: 0.0, y: 0.0, z: 3.0 });
    value.world.entities = Arc::from([entity(50, WorldEntityKind::Window, 20.0)]);

    let contact =
        first_interception(Vec3 { x: -5.0, y: 0.0, z: -1.0 }, Vec3 { x: 10.0, y: 0.0, z: 0.0 }, 3.0, 2.0).unwrap();
    assert!((contact - 0.42224).abs() < 0.0001);
    assert_eq!(recommend(&value), Err(Unavailable::NoWinningRoute));

}

#[test]
fn stale_mechanic_source_is_rejected() {

    let mut value = request(false);
    value.mechanic_updated_at_ms = __now - __player_max_age_ms - 1;

    assert_eq!(recommend(&value), Err(Unavailable::NotChased));

}

#[test]
fn swept_root_volume_rejects_a_narrow_obstacle_between_point_rays() {

    let mut value = request(false);
    value.depth = floor_with_narrow_wall();
    let current = || true;
    let geometry = build_geometry(&value.depth, &value.world, &current).expect("visual geometry");
    let route = find_route(
        value.local.position.expect("local position"),
        value.world.entities[1].position,
        value.support.expect("support"),
        value.world.entities[1].key,
        &geometry,
        &current,
    )
    .expect("detour around the swept obstacle");

    assert_eq!(route.kind, RouteKind::Connected);

}

#[test]
fn target_geometry_blocks_before_the_final_contact_stride() {

    let mut value = request(false);
    let mut entities = value.world.entities.to_vec();
    entities[1].geometry = geometry(Vec3 { x: -3.0, y: 2.0, z: 0.0 });
    value.world.entities = Arc::from(entities);

    let result = recommend(&value).expect("a visual approach outside target geometry");
    let approach = *result.route.last().expect("route approach");
    assert!(planar_distance(approach, result.position) > 0.5);

}

#[test]
fn local_motion_away_from_a_resource_is_not_a_winning_route() {

    let mut value = request(false);
    value.world.entities = Arc::from([value.world.entities[1].clone()]);
    Arc::make_mut(&mut value.local).root_velocity = Some(Vec3 { x: 4.0, y: 0.0, z: 0.0 });
    value.roster.players = Arc::from([value.local.as_ref().clone(), value.roster.players[1].clone()]);

    assert_eq!(recommend(&value), Err(Unavailable::NoWinningRoute));

}

fn wait_result(worker: &Worker, sequence: u64) -> Option<Result<Recommendation, Unavailable>> {

    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while std::time::Instant::now() < deadline {

        if let Some((result_sequence, result)) = worker.take()
            && result_sequence == sequence
        {
            return Some(result.result);
        }
        thread::sleep(Duration::from_millis(5));

    }

    None

}

#[test]
fn worker_reuses_geometry_for_the_same_world_and_depth_generation() {

    let mut worker = Worker::spawn().expect("chase worker");
    let mut source = request(false);
    let first = worker.submit(source.clone());
    assert!(wait_result(&worker, first).is_some());
    assert_eq!(worker.geometry_builds(), 1);

    source.world.sequence += 1;
    let second = worker.submit(source);
    assert!(wait_result(&worker, second).is_some());
    assert_eq!(worker.geometry_builds(), 1);

}

#[test]
fn chase_and_motion_evidence_fail_closed() {

    let mut value = request(false);
    value.chased = None;
    assert_eq!(recommend(&value), Err(Unavailable::NotChased));

    value.chased = Some(true);
    Arc::make_mut(&mut value.local).root_velocity = Some(Vec3::default());
    value.roster.players = Arc::from([value.local.as_ref().clone(), value.roster.players[1].clone()]);
    assert_eq!(recommend(&value), Err(Unavailable::Motion));

}

#[test]
fn dropped_pallets_are_not_candidates() {

    let mut value = request(false);
    let mut entities = value.world.entities.to_vec();
    entities[1].geometry = Arc::from([]);
    entities[0].pallet_state = Some(PalletState::Dropped);
    value.world.entities = Arc::from(entities);

    assert_eq!(recommend(&value), Err(Unavailable::RouteGeometry));

}

#[test]
fn completed_routes_reject_changed_sources_and_expired_evidence() {

    let source = request(false);
    for change in 0..16 {

        let mut current = source.clone();
        let mut now_ms = __now;
        match change {

            0 => Arc::make_mut(&mut current.local).character_address += 1,
            1 => Arc::make_mut(&mut current.local).key.generation += 1,
            2 => current.roster.players = Arc::from([]),
            3 => Arc::make_mut(&mut current.roster.players)[1].character_address += 1,
            4 => Arc::make_mut(&mut current.roster.players)[1].key.generation += 1,
            5 => current.world.entities = Arc::from([]),
            6 => Arc::make_mut(&mut current.world.entities)[1].position.x -= 1.0,
            7 => {
                Arc::make_mut(&mut current.world.entities)[0].pallet_state =
                    Some(PalletState::Dropped)
            }
            8 => current.depth = floor(true),
            9 => now_ms += 101,
            10 => now_ms -= 1,
            11 => Arc::make_mut(&mut current.roster.players)[1].state_updated_at_ms -= 501,
            12 => {

                let parts = Arc::make_mut(&mut Arc::make_mut(&mut current.world.entities)[1].geometry);
                parts[0].position.x += 1.0;

            }
            13 => current.support.as_mut().expect("support").root_clearance += 0.5,
            14 => current.support.as_mut().expect("support").body_half_extents.x += 0.5,
            _ => current.support = None,

        }
        assert!(
            !super::super::chase_source::valid(
                &source,
                &current.local,
                &current.roster,
                &current.world,
                &current.depth,
                current.support,
                now_ms
            ),
            "source change {change}"
        );

    }

}

#[test]
fn continuous_publication_finishes_active_work_and_replaces_pending_work() {

    for cancel in [false, true] {

        let mut worker = Worker::spawn().expect("chase worker");
        let (started, waiting) = std::sync::mpsc::sync_channel(1);
        let (resume, paused) = std::sync::mpsc::sync_channel(1);
        worker.pause(started, paused);
        let source = request(false);
        worker.submit(source.clone());
        waiting.recv_timeout(Duration::from_secs(2)).expect("worker started the first request");
        if cancel {
            worker.cancel();
        }
        let mut latest = 0;
        for _ in 0..500 {
            latest = worker.submit(source.clone());
        }
        resume.send(()).expect("resume active request");
        assert!(
            wait_result(&worker, latest)
                .expect("latest request completed")
                .is_ok()
        );
        assert_eq!(worker.completions(), if cancel { 1 } else { 2 });
        assert_eq!(worker.geometry_builds(), 1);

    }

}

#[test]
fn fresh_players_cannot_freshen_an_expired_geometry_snapshot() {

    let now = Instant::now();
    assert!(super::super::chase_source::geometry_fresh(
        now - Duration::from_millis(750),
        now
    ));
    for observed_at in [now - Duration::from_millis(751), now + Duration::from_secs(1)] {

        let mut source = request(false);
        source.depth_observed_at = observed_at;
        assert_eq!(recommend(&source), Err(Unavailable::RouteGeometry));
        assert!(!super::super::chase_source::valid(
            &source,
            &source.local,
            &source.roster,
            &source.world,
            &source.depth,
            source.support,
            __now
        ));

    }

}

#[test]
fn rig_correct_root_clearance_selects_the_observed_standing_plane() {

    let mut value = request(false);
    let local = Arc::make_mut(&mut value.local);
    local.position = Some(Vec3 { x: 0.0, y: 3.0, z: 0.0 });
    let support = value.support.as_mut().expect("support");
    support.root_position = local.position.expect("root position");
    support.root_clearance = 3.0;
    support.body_half_extents.y = 3.0;

    assert!(recommend(&value).is_ok());

}

#[test]
fn stale_translated_or_airborne_support_fails_closed() {

    for change in 0..2 {

        let mut value = request(false);
        let support = value.support.as_mut().expect("support");
        if change == 0 {
            support.root_position.x += 2.0;
        } else {
            support.grounded = false;
        }

        assert_eq!(recommend(&value), Err(Unavailable::SupportState));

    }

}

#[test]
fn interception_on_a_later_connected_segment_is_not_skipped() {

    let route = [
        Vec3 { x: 0.0, y: 2.0, z: 0.0 },
        Vec3 { x: 10.0, y: 2.0, z: 0.0 },
        Vec3 { x: 10.0, y: 2.0, z: 10.0 },
    ];
    let killer = Vec3 { x: 10.0, y: 2.0, z: 5.0 };

    assert_eq!(route_margin(&route, 10.0, killer, 3.0), Some(0.0));

}
