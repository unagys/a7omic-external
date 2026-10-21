use super::*;
use super::super::pack::Payload;

fn fixture(body: Body) -> (Pack, Vec<AssetBinding>) {

    let names = [
        "head_mesh",
        "head_texture",
        "cap_mesh",
        "cap_texture",
        "shirt",
        "pants",
        "axe_mesh",
        "axe_texture",
        "torso_mesh",
        "left_arm_mesh",
        "right_arm_mesh",
        "left_leg_mesh",
        "right_leg_mesh",
    ];
    let mut assets = BTreeMap::new();
    let mut bindings = Vec::new();
    for (index, name) in names.iter().take(if body == Body::Target { 13 } else { 8 }).enumerate() {

        let role = serde_json::from_value(serde_json::Value::String((*name).into())).unwrap();
        assets.insert(
            role,
            Payload {
                filename: String::new(),
                sha256: String::new(),
                bytes: Vec::new(),
            },
        );
        bindings.push(AssetBinding { asset_id: index as u64 + 1, role: (*name).into() });

    }
    let pack = Pack {
        user_id: 2584360064,
        profile_sha256: "0".repeat(64),
        body,
        assets,
        appearance: None,
        body_texture: (body == Body::Target).then_some(Role::HeadTexture),
    };
    (pack, bindings)

}

#[test]
fn full_body_reuses_the_validated_atlas_and_requires_every_payload() {

    let (pack, mut bindings) = fixture(Body::Target);
    assert!(resolve(&pack, bindings.clone()).is_err());
    bindings.push(AssetBinding { asset_id: 14, role: "body_texture".into() });
    let resolved = resolve(&pack, bindings.clone()).unwrap();
    assert_eq!(resolved.len(), 14);
    assert_eq!(resolved[13], (14, Role::HeadTexture));
    bindings.remove(8);
    assert!(resolve(&pack, bindings).is_err());

}

#[test]
fn repeated_sources_roles_and_unvalidated_aliases_are_rejected() {

    let (pack, mut bindings) = fixture(Body::Stock);
    bindings.truncate(2);
    assert!(resolve(&pack, bindings.clone()).is_ok());
    bindings[1].asset_id = bindings[0].asset_id;
    assert!(resolve(&pack, bindings.clone()).is_err());
    bindings[1].asset_id = 2;
    bindings[1].role = bindings[0].role.clone();
    assert!(resolve(&pack, bindings.clone()).is_err());
    bindings[1].role = "body_texture".into();
    assert!(resolve(&pack, bindings.clone()).is_err());
    bindings[1].role = "unknown".into();
    assert!(resolve(&pack, bindings.clone()).is_err());
    bindings[1].role = "torso_mesh".into();
    assert!(resolve(&pack, bindings.clone()).is_err());
    bindings[1].role = "head_texture".into();
    bindings[1].asset_id = 9_007_199_254_740_992;
    assert!(resolve(&pack, bindings).is_err());

}

#[test]
fn full_body_cannot_duplicate_its_atlas_to_hide_a_missing_accessory() {

    let (pack, mut bindings) = fixture(Body::Target);
    bindings[6].role = "body_texture".into();
    bindings.push(AssetBinding { asset_id: 14, role: "body_texture".into() });
    assert!(resolve(&pack, bindings).is_err());

}

#[test]
fn a_shared_head_and_body_atlas_is_deduplicated_in_either_binding_order() {

    let (pack, mut bindings) = fixture(Body::Target);
    bindings.push(AssetBinding { asset_id: 2, role: "body_texture".into() });
    let resolved = resolve(&pack, bindings.clone()).unwrap();
    assert_eq!(resolved.len(), 13);
    assert_eq!(resolved.iter().filter(|(id, role)| *id == 2 && *role == Role::HeadTexture).count(), 1);
    bindings.reverse();
    let reversed = resolve(&pack, bindings.clone()).unwrap();
    assert_eq!(reversed.len(), 13);
    assert_eq!(reversed.iter().filter(|(id, role)| *id == 2 && *role == Role::HeadTexture).count(), 1);
    bindings[0].asset_id = 1;
    assert!(resolve(&pack, bindings).is_err());

}
