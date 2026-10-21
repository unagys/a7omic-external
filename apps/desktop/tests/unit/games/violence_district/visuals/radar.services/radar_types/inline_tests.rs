use super::*;

#[test]
fn actor_uses_the_snapshot_user_id_as_its_stable_identity() {

    let available = PlayerSnapshot {
        user_id: Some(42),
        position: Some(Vec3::default()),
        ..Default::default()
    };
    let unavailable = PlayerSnapshot { position: Some(Vec3::default()), ..Default::default() };
    assert_eq!(
        actor(&available, ViolenceDistrictRadarStyle::Markers, 1).user_id,
        "42"
    );
    assert!(
        actor(&unavailable, ViolenceDistrictRadarStyle::Markers, 1)
            .user_id
            .is_empty()
    );

}
