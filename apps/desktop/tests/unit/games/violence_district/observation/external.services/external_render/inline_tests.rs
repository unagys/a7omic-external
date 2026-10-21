use super::*;
use std::sync::Arc;

use crate::services::players::PlayerKey;
use crate::services::world::{WorldEntityKey, WorldEntityKind};

fn matrix() -> Mat4 {

    Mat4 {
        data: [0.1, 0.0, 0.0, 0.0, 0.0, 0.1, 0.0, 0.0, 0.0, 0.0, 0.1, 0.0, 0.0, 0.0, 0.0, 1.0],
    }

}

fn bounds() -> WindowBounds {

    WindowBounds { x: 0, y: 0, width: 100, height: 100 }

}

#[test]
fn chase_receipt_must_match_current_character() {

    let local = PlayerSnapshot {
        key: PlayerKey { player_address: 1, generation: 1 },
        position: Some(Vec3::default()),
        character_address: 5,
        ..Default::default()
    };
    let recommendation = super::super::chase_assist::Recommendation {
        source_data_model: 0x1000,
        local: local.key,
        character: local.character_address,
        key: WorldEntityKey { address: 2, generation: 1 },
        kind: WorldEntityKind::Window,
        position: Vec3 { x: 2.0, y: 0.0, z: 0.0 },
        local_seconds: 0.5,
        killer_seconds: 1.0,
        margin_seconds: 0.5,
        roster_sequence: 3,
        world_sequence: 4,
        captured_at_ms: 1_000,
        route: Arc::from([Vec3::default(), Vec3 { x: 2.0, y: 0.0, z: 0.0 }]),
        route_kind: super::super::chase_assist::RouteKind::Direct,
        geometry_evidence: super::super::chase_assist::RouteGeometryEvidence::VisualMesh,
    };
    let mut frame = RenderFrame::default();

    chase(&mut frame, &recommendation, &local, Some(true), 0x1000, matrix(), bounds(), 1_050);
    assert_eq!(frame.commands.len(), 3);

    frame.commands.clear();
    let mut local = local;
    local.character_address = 6;
    chase(&mut frame, &recommendation, &local, Some(true), 0x1000, matrix(), bounds(), 1_050);
    assert!(frame.commands.is_empty());

}

#[test]
fn cure_preview_uses_the_measured_path_and_radius() {

    use super::super::cure_predictor::{
        EffectArea, GeometryKind, GeometryProvenance, Impact, Phase, PredictionRequest, Sample,
    };

    let geometry = GeometryProvenance {
        kind: GeometryKind::VisualEstimate,
        depth_generation: 1,
        depth_captured_at_ms: 1_000,
        world_sequence: 1,
        world_captured_at_ms: 1_000,
    };
    let effect = Some(EffectArea { radius: 2.0, source: 8, captured_at_ms: 1_000 });
    let identity = super::super::cure_predictor::Identity {
        phase: Phase::Flight { projectile: 1, generation: 1, lifecycle_source: 5 },
        owner_character: 2,
        owner_generation: 1,
        mode_source: 3,
        mode_value: 4,
    };
    let request = PredictionRequest {
        sample: Sample {
            identity,
            subtype: super::super::mechanic_observer::Killer::Cure,
            subtype_source: 10,
            subtype_captured_at_ms: 1_000,
            phase_captured_at_ms: 1_000,
            owner_captured_at_ms: 1_000,
            mode_captured_at_ms: 1_000,
            origin: Vec3 { x: -1.0, y: 1.0, z: 0.0 },
            origin_source: 6,
            velocity: Vec3 { x: 1.0, y: -1.0, z: 0.0 },
            velocity_source: 6,
            acceleration: Vec3::default(),
            model_source: 7,
            flight_limit_seconds: 1.0,
            flight_limit_source: 9,
            captured_at_ms: 1_000,
        },
        effect,
    };
    let prediction = super::super::cure_predictor::Prediction {
        identity,
        request_source: request.clone(),
        impact: Impact {
            point: Vec3::default(),
            normal: Vec3 { x: 0.0, y: 1.0, z: 0.0 },
            seconds: 1.0,
            geometry_kind: GeometryKind::VisualEstimate,
        },
        effect,
        path: Arc::from([Vec3 { x: -1.0, y: 1.0, z: 0.0 }, Vec3 { x: 0.0, y: 0.0, z: 0.0 }]),
        state_captured_at_ms: 1_000,
        predicted_at_ms: 1_000,
        model_source: 7,
        geometry,
    };
    let mut frame = RenderFrame::default();

    cure(&mut frame, &prediction, &request, geometry, matrix(), bounds(), 1_050);

    assert_eq!(frame.commands.len(), 3);

    frame.commands.clear();
    let mut without_area = prediction.clone();
    without_area.effect = None;
    let mut request_without_area = request.clone();
    request_without_area.effect = None;
    without_area.request_source = request_without_area.clone();
    cure(&mut frame, &without_area, &request_without_area, geometry, matrix(), bounds(), 1_050);
    assert_eq!(frame.commands.len(), 2);

    frame.commands.clear();
    cure(&mut frame, &prediction, &request, geometry, matrix(), bounds(), 1_101);
    assert!(frame.commands.is_empty());

}
