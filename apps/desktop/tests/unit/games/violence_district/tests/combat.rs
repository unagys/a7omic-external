use crate::games::violence_district::combat::{aim, parry, spear};
use crate::services::players::PlayerSnapshot;
use crate::shared::math::Vec3;

#[test]
fn closing_threat_inside_range_is_parryable() {

    let threat = PlayerSnapshot {
        distance: Some(10.0),
        position: Some(Vec3 { x: 10.0, y: 0.0, z: 0.0 }),
        root_velocity: Some(Vec3 { x: -8.0, y: 0.0, z: 0.0 }),
        ..Default::default()
    };
    assert!(parry::should_parry(
        &threat,
        Vec3::default(),
        Some(Vec3 {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        }),
        15.0,
        30.0,
    ));

}

#[test]
fn missing_distance_is_not_selected_or_parried() {

    let threat = PlayerSnapshot {
        health: 100.0,
        position: Some(Vec3 { x: 1.0, y: 0.0, z: 0.0 }),
        root_velocity: Some(Vec3 { x: -8.0, y: 0.0, z: 0.0 }),
        distance: None,
        ..Default::default()
    };

    assert!(aim::nearest_threat(std::slice::from_ref(&threat)).is_none());
    assert!(!parry::should_parry(&threat, Vec3::default(), Some(Vec3 { x: 1.0, y: 0.0, z: 0.0 }), 15.0, 30.0));
    let valid = PlayerSnapshot { distance: Some(5.0), ..threat.clone() };
    let players = [threat, valid];
    assert_eq!(aim::nearest_threat(&players), Some(&players[1]));

}

#[test]
fn parry_rejects_a_threat_outside_the_facing_angle() {

    assert!(!parry::is_facing(
        Vec3 {
            x: 0.0,
            y: 0.0,
            z: -1.0,
        },
        Vec3::default(),
        Vec3 {
            x: 10.0,
            y: 0.0,
            z: 0.0,
        },
        30.0,
    ));

}

#[test]
fn spear_prediction_leads_and_compensates_drop() {

    let predicted = spear::predict(
        Vec3::default(),
        Vec3 { x: 100.0, y: 0.0, z: 0.0 },
        Vec3 { x: 0.0, y: 0.0, z: 10.0 },
        100.0,
        50.0,
    )
    .unwrap();
    assert_eq!(
        predicted,
        Vec3 {
            x: 100.0,
            y: 25.0,
            z: 10.0
        }
    );

}
