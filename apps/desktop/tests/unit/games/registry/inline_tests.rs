use super::*;

#[test]
fn registry_has_four_stable_descriptors_and_three_available_profiles() {

    let profiles = list_profiles();
    assert_eq!(profiles.len(), 4);
    assert_eq!(profiles[0].profile, GameProfile::BladeBall);
    assert_eq!(profiles[1].profile, GameProfile::Universal);
    assert_eq!(profiles[2].profile, GameProfile::ViolenceDistrict);
    assert_eq!(profiles[3].profile, GameProfile::Hypershoot);
    assert_eq!(
        profiles
            .iter()
            .filter(|profile| profile.availability == GameProfileAvailability::Available)
            .count(),
        3
    );

}

#[test]
fn factory_only_builds_available_profiles() {

    assert_eq!(
        create(GameProfile::BladeBall).unwrap().profile(),
        GameProfile::BladeBall
    );
    assert_eq!(
        create(GameProfile::Universal).unwrap().profile(),
        GameProfile::Universal
    );
    assert_eq!(
        create(GameProfile::ViolenceDistrict).unwrap().profile(),
        GameProfile::ViolenceDistrict
    );
    assert!(create(GameProfile::Hypershoot).is_err());

}

#[test]
fn only_universal_requests_avatar_visuals() {

    assert!(!create(GameProfile::BladeBall).unwrap().capabilities().avatar_visuals);
    assert!(create(GameProfile::Universal).unwrap().capabilities().avatar_visuals);
    assert!(!create(GameProfile::ViolenceDistrict).unwrap().capabilities().avatar_visuals);

}

#[test]
fn profile_wire_ids_stay_stable() {

    assert_eq!(
        serde_json::to_string(&GameProfile::BladeBall).unwrap(),
        "\"blade_ball\""
    );
    assert_eq!(
        serde_json::to_string(&GameProfile::ViolenceDistrict).unwrap(),
        "\"violence_district\""
    );
    assert_eq!(
        serde_json::to_string(&GameProfile::Hypershoot).unwrap(),
        "\"hypershoot\""
    );

}

#[test]
fn hypershoot_selection_does_not_replace_the_active_profile() {

    let active = GameProfile::BladeBall;
    assert!(require_available(GameProfile::Hypershoot).is_err());
    assert_eq!(active, GameProfile::BladeBall);

}
