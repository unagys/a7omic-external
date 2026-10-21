use std::sync::Arc;

use super::*;

fn identity() -> Mat4 {

    Mat4 {
        data: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
    }

}

#[test]
fn baked_vertex_matches_the_overlay_skinning_order() {

    let vertex = MeshVertex {
        position: [1.0, 2.0, 3.0],
        normal: [0.0, 1.0, 0.0],
        joints: [0, 0, 0, 0],
        weights: [1.0, 0.0, 0.0, 0.0],
    };
    let mut bone = identity();
    bone.data[3] = 4.0;
    let mut model = identity();
    model.data[7] = 5.0;

    let (position, normal) = bake_vertex(&vertex, &[bone], model).unwrap();

    assert_eq!(position, [5.0, 7.0, 3.0]);
    assert_eq!(normal, [0.0, 1.0, 0.0]);

}

#[test]
fn preview_bake_canonicalizes_world_yaw() {

    let vertices = Arc::from([
        MeshVertex {
            position: [0.0, 0.0, 0.0],
            normal: [0.0, 1.0, 0.0],
            joints: [0; 4],
            weights: [1.0, 0.0, 0.0, 0.0],
        },
        MeshVertex {
            position: [1.0, 0.0, 0.0],
            normal: [1.0, 0.0, 0.0],
            joints: [0; 4],
            weights: [1.0, 0.0, 0.0, 0.0],
        },
        MeshVertex {
            position: [0.0, 1.0, 0.0],
            normal: [0.0, 1.0, 0.0],
            joints: [0; 4],
            weights: [1.0, 0.0, 0.0, 0.0],
        },
    ]);
    let avatar = EspPreviewAvatarCapture {
        user_id: None,
        model_key: "fixture".to_string(),
        username: "fixture".to_string(),
        display_name: "Fixture".to_string(),
        health: 100.0,
        max_health: 100.0,
        distance: 10.0,
        weapon: None,
        forward: [1.0, 0.0],
        meshes: Arc::from([SkinnedMesh {
            vertices,
            indices: Arc::from([0, 1, 2]),
            bones: Arc::from([identity()]),
            model: identity(),
            occluded_color: [255; 4],
            style: crate::shared::frame::ExactMeshStyle::OccludedFill,
        }]),
    };
    let baked = bake_avatar(&avatar).unwrap();
    let bytes = base64::engine::general_purpose::STANDARD.decode(&baked.meshes[0].positions).unwrap();
    let positions = bytemuck::try_cast_slice::<u8, f32>(&bytes).unwrap();

    assert!(positions[3].abs() < 0.001, "forward x was not aligned");
    assert!(positions[5] > 0.49, "forward z was not aligned");

}
