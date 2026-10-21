use super::*;

fn mesh() -> Vec<u8> {

    let mut bytes = b"version 2.00\n".to_vec();
    bytes.extend_from_slice(&[12, 0, 40, 12]);
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(&[0; 52]);
    bytes

}

#[test]
fn invalid_mesh_indices_and_non_finite_vertices_are_rejected() {

    let mut bytes = mesh();
    assert!(check_mesh(&bytes).is_ok());
    bytes[65..69].copy_from_slice(&1u32.to_le_bytes());
    assert!(check_mesh(&bytes).is_err());
    bytes[65..69].copy_from_slice(&0u32.to_le_bytes());
    bytes[25..29].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(check_mesh(&bytes).is_err());
    assert!(check_mesh(&bytes[..24]).is_err());

}

#[test]
fn corrupt_png_and_oversized_dimensions_are_rejected_before_native_loading() {

    let mut encoded = Cursor::new(Vec::new());
    image::DynamicImage::new_rgba8(2, 2).write_to(&mut encoded, image::ImageFormat::Png).unwrap();
    let mut bytes = encoded.into_inner();
    assert!(check_png(&bytes).is_ok());
    assert!(check_png(&bytes[..33]).is_err());
    bytes[16..20].copy_from_slice(&2049u32.to_be_bytes());
    assert!(check_png(&bytes).is_err());
    assert!(check_png(&bytes[..24]).is_err());

}

#[test]
fn target_body_requires_five_valid_meshes_and_a_distinct_manifest_version() {

    let directory = std::env::temp_dir().join(format!("a7mc_full_avatar_{}", uuid::Uuid::new_v4()));
    fs::create_dir(&directory).unwrap();
    let roles = [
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
    let mut encoded = Cursor::new(Vec::new());
    image::DynamicImage::new_rgba8(2, 2).write_to(&mut encoded, image::ImageFormat::Png).unwrap();
    let mut assets = Vec::new();
    for (index, role) in roles.into_iter().enumerate() {

        let is_mesh = role.ends_with("mesh");
        let filename = format!("f{index}.{}", if is_mesh { "mesh" } else { "png" });
        let bytes = if is_mesh { mesh() } else { encoded.get_ref().clone() };
        fs::write(directory.join(&filename), &bytes).unwrap();
        assets.push(serde_json::json!({"role":role,"filename":filename,
            "sha256":format!("{:x}",Sha256::digest(&bytes)),"bytes":bytes.len()}));

    }
    let colors: BTreeMap<_, _> = ["Head", "Torso", "Left Arm", "Right Arm", "Left Leg", "Right Leg"]
        .into_iter()
        .map(|name| (name, [234, 184, 146]))
        .collect();
    let manifest = serde_json::json!({"format":3,"user_id":2584360064u64,"rig":"R6","body":"target","body_texture":"head_texture",
        "profile_sha256":"0".repeat(64),"assets":assets,"appearance":{"colors":colors,"cap_scale":[1.0,1.0,1.0]}});
    let path = directory.join("pack.json");
    fs::write(&path, serde_json::to_vec(&manifest).unwrap()).unwrap();
    let pack = Pack::load(&directory, 2584360064).unwrap();
    assert_eq!(pack.body, Body::Target);
    assert_eq!(pack.assets.len(), 13);
    assert_eq!(pack.body_texture, Some(Role::HeadTexture));
    for role in [
        Role::TorsoMesh,
        Role::LeftArmMesh,
        Role::RightArmMesh,
        Role::LeftLegMesh,
        Role::RightLegMesh,
    ] {
        assert!(role.mesh() && pack.assets.contains_key(&role));
    }
    let mut invalid = manifest.clone();
    invalid["format"] = 2.into();
    fs::write(&path, serde_json::to_vec(&invalid).unwrap()).unwrap();
    assert!(Pack::load(&directory, 2584360064).is_err());
    invalid = manifest.clone();
    invalid["body_texture"] = "torso_mesh".into();
    fs::write(&path, serde_json::to_vec(&invalid).unwrap()).unwrap();
    assert!(Pack::load(&directory, 2584360064).is_err());
    invalid = manifest.clone();
    invalid["body_texture"] = serde_json::Value::Null;
    fs::write(&path, serde_json::to_vec(&invalid).unwrap()).unwrap();
    assert!(Pack::load(&directory, 2584360064).is_err());
    invalid = manifest.clone();
    invalid["assets"].as_array_mut().unwrap().pop();
    fs::write(&path, serde_json::to_vec(&invalid).unwrap()).unwrap();
    assert!(Pack::load(&directory, 2584360064).is_err());
    invalid = manifest.clone();
    invalid["body"] = "source".into();
    fs::write(&path, serde_json::to_vec(&invalid).unwrap()).unwrap();
    assert!(Pack::load(&directory, 2584360064).is_err());
    invalid = manifest.clone();
    let bad_mesh = vec![0u8; mesh().len()];
    fs::write(directory.join("f8.mesh"), &bad_mesh).unwrap();
    invalid["assets"][8]["sha256"] = format!("{:x}", Sha256::digest(&bad_mesh)).into();
    fs::write(&path, serde_json::to_vec(&invalid).unwrap()).unwrap();
    assert!(Pack::load(&directory, 2584360064).is_err());
    for asset in assets {
        fs::remove_file(directory.join(asset["filename"].as_str().unwrap())).unwrap();
    }
    fs::remove_file(path).unwrap();
    fs::remove_dir(directory).unwrap();

}

#[test]
#[ignore = "explicit retained full-pack validation; requires a pinned owned pack directory"]
fn retained_full_pack_validates_every_body_and_accessory_payload() {

    let directory = PathBuf::from(std::env::var_os("A7MC_AVATAR_FULL_PACK").expect("Full pack directory is required"));
    let pack = Pack::load(&directory, 2584360064).unwrap();
    assert_eq!(pack.body, Body::Target);
    assert_eq!(pack.assets.len(), 13);
    let mut body_faces = 0usize;
    assert_eq!(pack.body_texture, Some(Role::HeadTexture));
    for role in [
        Role::TorsoMesh,
        Role::LeftArmMesh,
        Role::RightArmMesh,
        Role::LeftLegMesh,
        Role::RightLegMesh,
    ] {

        let mesh = &pack.assets[&role];
        check_mesh(&mesh.bytes).unwrap();
        body_faces += u32::from_le_bytes(mesh.bytes[21..25].try_into().unwrap()) as usize;

    }
    assert_eq!(body_faces, 3428);
    assert_eq!(pack.assets[&Role::HeadMesh].sha256, "d3dd6a8626802c15c023d160d93b1bcbedcf18c0c42762eba2ed5826e999f7d8");
    assert_eq!(pack.assets[&Role::AxeMesh].sha256, "b11c9496befc3e330591392f0b05330fe47240dc9931773021edba266cdf80bc");
    assert_eq!(pack.assets[&Role::AxeTexture].sha256, "dc01069ab149aa37542d34229cb8123e956f399e7ae9a5d4480962a20bc2b24b");
    println!("Validated 13 frozen payloads and {body_faces} target body triangles; native pivots and mount remain unverified");

}

#[test]
fn appearance_requires_complete_colors_a_valid_scale_and_its_manifest_version() {

    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let directory = std::env::temp_dir().join(format!("a7mc_avatar_pack_{}_{nonce}", std::process::id()));
    fs::create_dir(&directory).unwrap();
    let mut encoded = Cursor::new(Vec::new());
    image::DynamicImage::new_rgba8(2, 2).write_to(&mut encoded, image::ImageFormat::Png).unwrap();
    let mut assets = Vec::new();
    for (index, role) in [
        "head_mesh",
        "head_texture",
        "cap_mesh",
        "cap_texture",
        "shirt",
        "pants",
        "axe_mesh",
        "axe_texture",
    ]
    .into_iter()
    .enumerate()
    {

        let is_mesh = role.ends_with("_mesh");
        let filename = format!("p{index}.{}", if is_mesh { "mesh" } else { "png" });
        let bytes = if is_mesh { mesh() } else { encoded.get_ref().clone() };
        fs::write(directory.join(&filename), &bytes).unwrap();
        assets.push(serde_json::json!({
            "role": role, "filename": filename, "sha256": format!("{:x}", Sha256::digest(&bytes)), "bytes": bytes.len(),
        }));

    }
    let colors: BTreeMap<_, _> = ["Head", "Torso", "Left Arm", "Right Arm", "Left Leg", "Right Leg"]
        .into_iter()
        .map(|name| (name, [234, 184, 146]))
        .collect();
    let appearance = serde_json::json!({"colors": colors, "cap_scale": [1.0, 1.0, 1.0]});
    let mut manifest = serde_json::json!({
        "format": 1, "user_id": 2584360064u64, "rig": "R6", "body": "stock",
        "profile_sha256": "0".repeat(64), "assets": assets,
    });
    let path = directory.join("pack.json");
    fs::write(&path, serde_json::to_vec(&manifest).unwrap()).unwrap();
    assert!(Pack::load(&directory, 2584360064).unwrap().appearance.is_none());
    let mut missing_role = manifest.clone();
    missing_role["assets"][6]["role"] = "torso_mesh".into();
    fs::write(&path, serde_json::to_vec(&missing_role).unwrap()).unwrap();
    assert!(Pack::load(&directory, 2584360064).is_err());
    manifest["body"] = "source".into();
    fs::write(&path, serde_json::to_vec(&manifest).unwrap()).unwrap();
    assert!(Pack::load(&directory, 2584360064).is_err());
    manifest["body"] = "stock".into();
    manifest["appearance"] = appearance.clone();
    fs::write(&path, serde_json::to_vec(&manifest).unwrap()).unwrap();
    assert!(Pack::load(&directory, 2584360064).is_err());
    manifest["format"] = 2.into();
    fs::write(&path, serde_json::to_vec(&manifest).unwrap()).unwrap();
    let pack = Pack::load(&directory, 2584360064).unwrap();
    assert_eq!(pack.body, Body::Stock);
    assert_eq!(pack.appearance.unwrap().colors["Left Arm"], [234, 184, 146]);
    manifest["body"] = "source".into();
    fs::write(&path, serde_json::to_vec(&manifest).unwrap()).unwrap();
    assert_eq!(Pack::load(&directory, 2584360064).unwrap().body, Body::Source);
    manifest["body"] = "unknown".into();
    fs::write(&path, serde_json::to_vec(&manifest).unwrap()).unwrap();
    assert!(Pack::load(&directory, 2584360064).is_err());
    manifest["body"] = "source".into();

    for invalid in [
        serde_json::Value::Null,
        serde_json::json!({"colors": {"Head": [234, 184, 146]}, "cap_scale": [1.0, 1.0, 1.0]}),
        serde_json::json!({"colors": colors, "cap_scale": [0.0, 1.0, 1.0]}),
        serde_json::json!({"colors": colors, "cap_scale": [-1.0, 1.0, 1.0]}),
        serde_json::json!({"colors": colors, "cap_scale": [17.0, 1.0, 1.0]}),
        serde_json::json!({"colors": colors, "cap_scale": [1.0e100, 1.0, 1.0]}),
        serde_json::json!({"colors": colors, "cap_scale": [null, 1.0, 1.0]}),
        serde_json::json!({"colors": colors, "cap_scale": [1.0, 1.0, 1.0], "extra": true}),
    ] {

        manifest["appearance"] = invalid;
        fs::write(&path, serde_json::to_vec(&manifest).unwrap()).unwrap();
        assert!(Pack::load(&directory, 2584360064).is_err());

    }
    manifest["appearance"] = appearance;
    manifest["appearance"]["colors"]["Head"] = serde_json::json!([-1, 184, 146]);
    fs::write(&path, serde_json::to_vec(&manifest).unwrap()).unwrap();
    assert!(Pack::load(&directory, 2584360064).is_err());
    for asset in assets {
        fs::remove_file(directory.join(asset["filename"].as_str().unwrap())).unwrap();
    }
    fs::remove_file(path).unwrap();
    fs::remove_dir(directory).unwrap();

}

fn installed_fixture() -> (PathBuf, Pack) {

    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let directory = std::env::temp_dir().join(format!("a7mc_avatar_test_{}_{nonce}", std::process::id()));
    fs::create_dir(&directory).unwrap();
    fs::create_dir(directory.join("content")).unwrap();
    let bytes = b"owned avatar fixture".to_vec();
    let payload = Payload {
        filename: "original.png".into(),
        sha256: format!("{:x}", Sha256::digest(&bytes)),
        bytes,
    };
    let pack = Pack {
        user_id: 2584360064,
        profile_sha256: "0".repeat(64),
        body: Body::Stock,
        assets: BTreeMap::from([(Role::Shirt, payload)]),
        appearance: None,
        body_texture: None,
    };
    (directory, pack)

}

fn remove_fixture(directory: &Path) {

    fs::remove_dir(directory.join("content/avatar")).unwrap();
    fs::remove_dir(directory.join("content")).unwrap();
    fs::remove_dir(directory).unwrap();

}

#[test]
fn native_readers_can_open_owned_assets_and_cleanup_removes_only_the_created_file() {

    let (directory, mut pack) = installed_fixture();
    let mut installed = Installed::prepare(&directory.join("client.exe"), &mut pack).unwrap();
    let path = PathBuf::from(&installed.paths()[0]);
    assert_eq!(fs::read(&path).unwrap(), pack.assets[&Role::Shirt].bytes);
    assert!(installed.check().is_ok());
    assert!(pack.assets[&Role::Shirt].filename.len() <= 14);
    #[cfg(windows)]
    {

        use std::os::windows::fs::OpenOptionsExt;
        let mut reader = OpenOptions::new().read(true).share_mode(1).open(&path).unwrap();
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, pack.assets[&Role::Shirt].bytes);
        assert!(OpenOptions::new().write(true).open(&path).is_err());
        assert!(fs::remove_file(&path).is_err());

    }
    installed.cleanup().unwrap();
    assert!(!path.exists());
    remove_fixture(&directory);

}

#[test]
fn an_identical_replacement_file_is_preserved_by_identity() {

    let (directory, mut pack) = installed_fixture();
    let mut installed = Installed::prepare(&directory.join("client.exe"), &mut pack).unwrap();
    let path = PathBuf::from(&installed.paths()[0]);
    installed.files[0].handle.take();
    let moved = path.with_extension("owned");
    fs::rename(&path, &moved).unwrap();
    fs::write(&path, &pack.assets[&Role::Shirt].bytes).unwrap();
    assert!(installed.cleanup().is_err());
    assert_eq!(fs::read(&path).unwrap(), pack.assets[&Role::Shirt].bytes);
    drop(installed);
    fs::remove_file(path).unwrap();
    fs::remove_file(moved).unwrap();
    remove_fixture(&directory);

}

#[test]
fn partial_owned_writes_remain_cleanupable() {

    let (directory, mut pack) = installed_fixture();
    let mut installed = Installed::prepare(&directory.join("client.exe"), &mut pack).unwrap();
    let path = PathBuf::from(&installed.paths()[0]);
    installed.files[0].handle.take();
    let mut options = OpenOptions::new();
    options.read(true).write(true);
    #[cfg(windows)]
    {

        use std::os::windows::fs::OpenOptionsExt;
        options.access_mode(0x8000_0000 | 0x4000_0000 | 0x0001_0000).share_mode(1);

    }
    let file = options.open(&path).unwrap();
    file.set_len(3).unwrap();
    installed.files[0].complete = false;
    installed.files[0].handle = Some(file);
    installed.cleanup().unwrap();
    assert!(!path.exists());
    remove_fixture(&directory);

}

#[test]
#[ignore = "Requires the frozen native avatar pack in A7MC_AVATAR_PACK"]
fn frozen_native_payloads_pass_the_production_loader() {

    let directory = PathBuf::from(std::env::var_os("A7MC_AVATAR_PACK").expect("A7MC_AVATAR_PACK is required"));
    let pack = Pack::load(&directory, 2584360064).unwrap();
    assert_eq!(pack.user_id, 2584360064);
    assert_eq!(pack.profile_sha256, "b2765e11630f143016783d4cd48ede662d80abec0a47f3a8e300679307bc2c57");
    assert_eq!(pack.assets.len(), 8);
    assert_eq!(pack.assets[&Role::HeadMesh].bytes.len(), 73937);
    assert_eq!(pack.assets[&Role::CapMesh].bytes.len(), 94561);
    assert_eq!(pack.assets[&Role::AxeMesh].bytes.len(), 26113);
    assert!(Pack::load(&directory, 2584360065).is_err());

}
