use super::*;

#[test]
fn missing_mesh_never_downgrades_to_a_native_proxy() {

    let part = PartAsset::Mesh { id: 42, fit: MeshFit::Bounds };

    assert!(ready_part(part, &HashMap::new()).is_none());

}

#[test]
fn real_native_part_keeps_its_actual_shape() {

    let assets = HashMap::new();
    let part = ready_part(PartAsset::Native(NativeShape::Cylinder), &assets);

    assert!(matches!(
        part,
        Some(ReadyPart::Native(NativeShape::Cylinder))
    ));

}
