use super::*;

#[test]
fn parses_v4_skin_envelopes_and_bind_bones() {
    let mut data = b"version 4.00\n".to_vec();
    data.extend(24_u16.to_le_bytes());
    data.extend(0_u16.to_le_bytes());
    data.extend(3_u32.to_le_bytes());
    data.extend(1_u32.to_le_bytes());
    data.extend(0_u16.to_le_bytes());
    data.extend(1_u16.to_le_bytes());
    data.extend(5_u32.to_le_bytes());
    data.extend(0_u16.to_le_bytes());
    data.extend([0, 0]);
    for position in [[0.0_f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
        for value in position {
            data.extend(value.to_le_bytes());
        }
        data.extend([0; 28]);
    }
    for _ in 0..3 {
        data.extend([0, 0, 0, 0, 255, 0, 0, 0]);
    }
    data.extend(0_u32.to_le_bytes());
    data.extend(1_u32.to_le_bytes());
    data.extend(2_u32.to_le_bytes());
    data.extend(0_u32.to_le_bytes());
    data.extend(u16::MAX.to_le_bytes());
    data.extend(u16::MAX.to_le_bytes());
    data.extend(0.0_f32.to_le_bytes());
    for value in [
        1.0_f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0,
    ] {
        data.extend(value.to_le_bytes());
    }
    data.extend(b"Root\0");

    let mesh = parse_mesh(&data).unwrap();

    assert_eq!(mesh.vertices.len(), 3);
    assert_eq!(mesh.indices.as_ref(), &[0, 1, 2]);
    assert_eq!(mesh.vertices[0].weights, [1.0, 0.0, 0.0, 0.0]);
    assert_eq!(mesh.bones[0].name, "Root");
    assert_eq!(mesh.bones[0].parent, None);
    assert_eq!(mesh.bones[0].bind.data[0], 1.0);
}

#[test]
fn resolves_subset_slots_to_actual_bone_indices() {
    let mut vertices = vec![MeshVertex {
        position: [0.0; 3],
        normal: [0.0, 1.0, 0.0],
        joints: [0; 4],
        weights: [0.0; 4],
    }];
    let subset = MeshSubset {
        vertices_begin: 0,
        vertices_length: 1,
        bone_indices: {
            let mut values = [0; 26];
            values[0] = 7;
            values[1] = 3;
            values
        },
        bone_count: 2,
    };

    apply_skinning(&mut vertices, &[0, 1, 0, 0, 192, 63, 0, 0], &[subset], 8).unwrap();

    assert_eq!(vertices[0].joints, [7, 3, 0, 0]);
    assert_eq!(vertices[0].weights[0], 192.0 / 255.0);
    assert_eq!(vertices[0].weights[1], 63.0 / 255.0);
}

#[test]
fn parses_ascii_v1_faces() {
    let data = b"version 1.01\n1\n[0,0,0][0,1,0][0,0,0][1,0,0][0,1,0][1,0,0][0,1,0][0,1,0][0,1,0]";
    let mesh = parse_mesh(data).unwrap();
    assert_eq!(mesh.vertices.len(), 3);
    assert_eq!(mesh.indices.as_ref(), &[0, 1, 2]);
    assert_eq!(mesh.vertices[1].position, [1.0, 0.0, 0.0]);
}

#[test]
fn rejects_faces_outside_the_vertex_buffer() {
    let mut data = b"version 2.00\n".to_vec();
    data.extend(12_u16.to_le_bytes());
    data.extend([40, 12]);
    data.extend(3_u32.to_le_bytes());
    data.extend(1_u32.to_le_bytes());
    data.extend([0; 120]);
    data.extend(0_u32.to_le_bytes());
    data.extend(1_u32.to_le_bytes());
    data.extend(3_u32.to_le_bytes());

    assert_eq!(
        parse_mesh(&data).unwrap_err(),
        "mesh face references an invalid vertex"
    );
}

#[test]
#[ignore = "requires an active Roblox content-provider cache"]
fn parses_a_live_v7_cache_mesh() {
    let root = std::env::temp_dir().join("Roblox");
    let mut sample = None;
    for entry in std::fs::read_dir(root).unwrap() {
        let entry = entry.unwrap();
        if !entry
            .file_name()
            .to_string_lossy()
            .starts_with("ContentProvider_")
        {
            continue;
        }
        for file in std::fs::read_dir(entry.path()).unwrap() {
            let path = file.unwrap().path();
            let data = std::fs::read(&path).unwrap();
            if data.starts_with(b"version 7.00") {
                sample = Some(data);
                break;
            }
        }
        if sample.is_some() {
            break;
        }
    }
    let data = sample.expect("live Roblox cache has no v7 mesh sample");
    let mesh = parse_mesh(&data).unwrap();

    assert!(!mesh.vertices.is_empty());
    assert!(!mesh.indices.is_empty());
}

#[test]
#[ignore = "requires an active Roblox content-provider cache"]
fn parses_live_v7_skinning_data() {
    let root = std::env::temp_dir().join("Roblox");
    for entry in std::fs::read_dir(root).unwrap().flatten() {
        if !entry
            .file_name()
            .to_string_lossy()
            .starts_with("ContentProvider_")
        {
            continue;
        }
        for file in std::fs::read_dir(entry.path()).unwrap().flatten() {
            let data = std::fs::read(file.path()).unwrap();
            if !data.starts_with(b"version 7.00") || !data.windows(8).any(|tag| tag == b"SKINNING")
            {
                continue;
            }
            let mesh = parse_mesh(&data).unwrap();
            assert!(!mesh.bones.is_empty());
            assert!(mesh.vertices.iter().any(|vertex| vertex.joints != [0; 4]));
            return;
        }
    }
    panic!("live Roblox cache has no skinned v7 mesh sample");
}
