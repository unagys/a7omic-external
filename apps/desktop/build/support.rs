#![allow(non_upper_case_globals)]
use std::env;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use semver::Version;
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::{Uuid, Variant, Version as UuidVersion};

pub(crate) fn run() {

    validate_a7mc_release();
    generate_offsets();
    tauri_build::build();
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {

        // unit test executables need the same common-controls assembly as the app.
        println!("cargo:rustc-link-arg-tests=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-tests=/MANIFESTDEPENDENCY:\"type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'\"");

    }

}

fn validate_a7mc_release() {

    const fixture_script: &str = "11111111-1111-4111-8111-111111111111";
    const fixture_pin: &str = "MCowBQYDK2VwAyEAA6EHv_POEL4dcN0Y50vAmWfk1jCbpQ1fHdyGZBJVMbg";
    const ed25519_spki_prefix: &[u8] = &[0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00];
    const runtime_required: [&str; 9] = [
        "A7MC_SCRIPT_ID",
        "A7MC_AUTH_RELEASE_ID",
        "A7MC_AUTH_BUILD_ID",
        "A7MC_AUTH_BINDING_HASH_B64",
        "A7MC_CLIENT_RELEASE_ID",
        "A7MC_CLIENT_BUILD_ID",
        "A7MC_AUTH_PURPOSE",
        "A7MC_SERVER_SPKI_CURRENT_B64",
        "A7MC_SERVER_SPKI_NEXT_B64",
    ];
    const release_required: [&str; 2] = ["A7MC_WINDOWS_SIGNING_THUMBPRINT", "A7MC_WINDOWS_TIMESTAMP_URL"];
    const auth_body_version_key: &str = "A7MC_AUTH_BODY_VERSION";
    const app_release_id_key: &str = "A7MC_APP_RELEASE_ID";
    const publisher_policy_key: &str = "A7MC_WINDOWS_PUBLISHER_POLICY";
    for name in runtime_required.into_iter().chain(release_required) {
        println!("cargo:rerun-if-env-changed={name}");
    }
    println!("cargo:rerun-if-env-changed={auth_body_version_key}");
    println!("cargo:rerun-if-env-changed={app_release_id_key}");
    println!("cargo:rerun-if-env-changed={publisher_policy_key}");
    let runtime_present = runtime_required.map(|name| env::var_os(name).is_some());
    let release_present = release_required.map(|name| env::var_os(name).is_some());
    let auth_body_version = env::var(auth_body_version_key).ok();
    if let Some(value) = auth_body_version.as_deref() {
        assert!(
            matches!(value, "1" | "2" | "3"),
            "A7MC_AUTH_BODY_VERSION must be 1, 2, or 3"
        );
    }
    let is_release = env::var("PROFILE").as_deref() == Ok("release");
    if !runtime_present.iter().any(|value| *value) && !release_present.iter().any(|value| *value) {

        assert!(
            !is_release,
            "release builds require the complete A7MC identity, artifact hash, and server pin"
        );
        return;

    }
    if runtime_present.iter().any(|value| !*value) {
        panic!("configured A7MC builds require every runtime identity and server pin");
    }
    if release_present.iter().any(|value| *value) && release_present.iter().any(|value| !*value) {
        panic!("A7MC Windows signing identity and timestamp URL must be configured together");
    }
    if is_release && auth_body_version.is_none() {
        panic!("release builds require an explicit A7MC auth body version");
    }
    if is_release && auth_body_version.as_deref() != Some("3") {
        panic!("release builds require A7MC auth body version 3");
    }
    let app_release_id = env::var(app_release_id_key).ok();
    if is_release && app_release_id.is_none() {
        panic!("release builds require an A7MC app release id");
    }
    let publisher_policy = env::var(publisher_policy_key).ok();
    if is_release && !matches!(
            publisher_policy.as_deref(),
            Some("free" | "trusted_publisher")
        ) {
        panic!("release builds require an explicit A7MC Windows publisher policy");
    }
    if publisher_policy.as_deref() == Some("free") && release_present.iter().any(|value| *value) {
        panic!("free publisher mode cannot use an Authenticode signing identity");
    }
    if publisher_policy.as_deref() == Some("trusted_publisher") && release_present.iter().any(|value| !*value) {
        panic!("trusted publisher mode requires the signing identity and timestamp URL");
    }
    let script_id = env::var("A7MC_SCRIPT_ID").unwrap();
    let parsed_script = Uuid::parse_str(&script_id).expect("A7MC_SCRIPT_ID must be a UUID");
    assert_eq!(
        parsed_script.to_string(),
        script_id,
        "A7MC_SCRIPT_ID must be a canonical lowercase UUID"
    );
    assert!(!parsed_script.is_nil(), "A7MC_SCRIPT_ID cannot be nil");
    assert_ne!(
        script_id, fixture_script,
        "the public A7MC fixture script cannot be compiled into a release"
    );
    for name in ["A7MC_AUTH_RELEASE_ID", "A7MC_CLIENT_RELEASE_ID"] {

        let value = env::var(name).unwrap();
        let parsed = Uuid::parse_str(&value).unwrap_or_else(|_| panic!("{name} must be a UUID"));
        assert_eq!(
            parsed.to_string(),
            value,
            "{name} must be a canonical lowercase UUID"
        );
        assert!(
            parsed.get_variant() == Variant::RFC4122
                && parsed.get_version() == Some(UuidVersion::Random),
            "{name} must be an RFC 4122 version 4 UUID"
        );

    }
    if let Some(app_release_id) = app_release_id {
        assert_eq!(
            app_release_id,
            env::var("A7MC_CLIENT_RELEASE_ID").unwrap(),
            "A7MC app release id must match the client release id"
        );
    }
    assert_eq!(
        env::var("A7MC_AUTH_PURPOSE").unwrap(),
        "runtime",
        "Fatomic builds require runtime auth purpose"
    );
    let build_id = env::var("A7MC_AUTH_BUILD_ID").unwrap();
    validate_build_id(&build_id);
    validate_build_id(&env::var("A7MC_CLIENT_BUILD_ID").unwrap());
    if release_present.iter().all(|value| *value) {

        let signing_thumbprint = env::var("A7MC_WINDOWS_SIGNING_THUMBPRINT").unwrap();
        assert!(
            signing_thumbprint.len() == 40
                && signing_thumbprint
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || matches!(byte, b'A'..=b'F')),
            "A7MC Windows signing thumbprint must be 40 uppercase hexadecimal characters"
        );
        let timestamp_url = env::var("A7MC_WINDOWS_TIMESTAMP_URL").unwrap();
        assert!(
            timestamp_url.starts_with("https://")
                && timestamp_url.len() <= 2_048
                && timestamp_url.bytes().all(|byte| byte.is_ascii_graphic()),
            "A7MC Windows timestamp URL must be an HTTPS URL without whitespace"
        );

    }
    let current_pin = env::var("A7MC_SERVER_SPKI_CURRENT_B64").unwrap();
    assert_ne!(
        current_pin, fixture_pin,
        "the public A7MC fixture signing key cannot be compiled into a release"
    );
    let current_spki = decode_b64(&current_pin, "A7MC_SERVER_SPKI_CURRENT_B64");
    validate_ed25519_spki(&current_spki, ed25519_spki_prefix);
    let next_pin = env::var("A7MC_SERVER_SPKI_NEXT_B64").unwrap();
    assert_ne!(
        next_pin, fixture_pin,
        "the public A7MC fixture signing key cannot be compiled into a release"
    );
    let next_spki = decode_b64(&next_pin, "A7MC_SERVER_SPKI_NEXT_B64");
    validate_ed25519_spki(&next_spki, ed25519_spki_prefix);
    assert_ne!(next_spki, current_spki, "current and next pins must differ");

    let manifest_root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("assets")
        .join("a7mc")
        .join("releases")
        .join(&build_id);
    let core = manifest_root.join("core.bin");
    let manifest_path = manifest_root.join("release_manifest.json");
    println!("cargo:rerun-if-changed={}", core.display());
    println!("cargo:rerun-if-changed={}", manifest_path.display());
    let core_bytes = fs::read(&core).unwrap_or_else(|_| panic!("configured A7MC build is missing {}", core.display()));
    assert!(!core_bytes.is_empty(), "configured A7MC core is empty");
    assert!(
        !core_bytes.starts_with(b"\0asm"),
        "configured A7MC core is plaintext WebAssembly"
    );
    let expected_hash = decode_b64(&env::var("A7MC_AUTH_BINDING_HASH_B64").unwrap(), "A7MC_AUTH_BINDING_HASH_B64");
    assert_eq!(expected_hash.len(), 32, "A7MC core hash must be 32 bytes");
    let actual_hash: [u8; 32] = Sha256::digest(&core_bytes).into();
    assert_eq!(
        actual_hash.as_slice(),
        expected_hash.as_slice(),
        "bundled A7MC core does not match its compiled hash"
    );
    validate_release_manifest(&manifest_path, &build_id, &expected_hash);

}

fn decode_b64(value: &str, field: &str) -> Vec<u8> {

    let decoded = URL_SAFE_NO_PAD.decode(value).unwrap_or_else(|_| panic!("{field} must be unpadded base64url"));
    assert_eq!(
        URL_SAFE_NO_PAD.encode(&decoded),
        value,
        "{field} must be canonical unpadded base64url"
    );
    decoded

}

fn validate_ed25519_spki(spki: &[u8], prefix: &[u8]) {

    assert_eq!(spki.len(), 44, "A7MC server pin must be Ed25519 SPKI DER");
    assert_eq!(
        &spki[..prefix.len()],
        prefix,
        "A7MC server pin must be Ed25519 SPKI DER"
    );

}

fn validate_build_id(value: &str) {

    assert!(
        !value.is_empty()
            && value.len() <= 96
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')),
        "A7MC_BUILD_ID is invalid"
    );

}

fn manifest_string<'a>(manifest: &'a Value, field: &str) -> &'a str {

    manifest
        .get(field)
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("A7MC release manifest is missing {field}"))

}

fn validate_release_manifest(path: &Path, build_id: &str, expected_hash: &[u8]) {

    let raw =
        fs::read_to_string(path).unwrap_or_else(|_| panic!("configured A7MC build is missing {}", path.display()));
    let manifest: Value = serde_json::from_str(&raw).unwrap_or_else(|_| panic!("{} is not valid JSON", path.display()));
    assert_eq!(
        manifest.get("version").and_then(Value::as_u64),
        Some(1),
        "A7MC release manifest version is invalid"
    );
    assert_eq!(
        manifest_string(&manifest, "build_id"),
        build_id,
        "A7MC release manifest build id does not match"
    );
    assert_eq!(
        manifest_string(&manifest, "core_alg"),
        "aes-256-gcm",
        "A7MC release manifest cipher is invalid"
    );
    assert_eq!(
        decode_b64(
            manifest_string(&manifest, "core_cipher_sha256_b64url"),
            "manifest core cipher hash",
        ),
        expected_hash,
        "A7MC release manifest core hash does not match"
    );
    assert_eq!(
        decode_b64(
            manifest_string(&manifest, "core_plain_sha256_b64url"),
            "manifest core plain hash",
        )
        .len(),
        32,
        "manifest core plain hash must be 32 bytes"
    );
    assert_eq!(
        decode_b64(
            manifest_string(&manifest, "core_nonce_b64url"),
            "manifest core nonce",
        )
        .len(),
        12,
        "manifest core nonce must be 12 bytes"
    );
    assert_eq!(
        decode_b64(
            manifest_string(&manifest, "core_tag_b64url"),
            "manifest core tag",
        )
        .len(),
        16,
        "manifest core tag must be 16 bytes"
    );
    let client = manifest_string(&manifest, "client_version");
    let minimum = manifest_string(&manifest, "min_client_version");
    let client_version = Version::parse(client).expect("manifest client version is invalid");
    let minimum_version = Version::parse(minimum).expect("manifest minimum version is invalid");
    assert_eq!(
        client_version.to_string(),
        client,
        "client version is not canonical"
    );
    assert_eq!(
        minimum_version.to_string(),
        minimum,
        "minimum version is not canonical"
    );
    assert_eq!(
        client,
        env::var("CARGO_PKG_VERSION").unwrap(),
        "manifest client version does not match the package"
    );
    assert!(
        minimum_version <= client_version,
        "manifest minimum version exceeds the client version"
    );

}

fn generate_offsets() {

    let manifest_path = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let source_path = manifest_path.join("offsets").join("__offsets.json");
    let fastflag_path = manifest_path.join("offsets").join("__fastflags.json");
    let binary_hashes_path = manifest_path.join("offsets").join("__binary_hashes.json");
    let versions_path = manifest_path.join("offsets").join("versions");
    println!("cargo:rerun-if-changed={}", source_path.display());
    println!("cargo:rerun-if-changed={}", fastflag_path.display());
    println!("cargo:rerun-if-changed={}", binary_hashes_path.display());
    println!("cargo:rerun-if-changed={}", versions_path.display());

    let source = fs::read_to_string(&source_path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", source_path.display()));
    let data: Value = serde_json::from_str(&source).unwrap_or_else(|error| panic!("invalid offsets JSON: {error}"));
    let fastflag_source = fs::read_to_string(&fastflag_path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", fastflag_path.display()));
    let fastflag_data: Value =
        serde_json::from_str(&fastflag_source).unwrap_or_else(|error| panic!("invalid FastFlag offsets JSON: {error}"));
    let binary_hashes_source = fs::read_to_string(&binary_hashes_path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", binary_hashes_path.display()));
    let binary_hashes: Value = serde_json::from_str(&binary_hashes_source)
        .unwrap_or_else(|error| panic!("invalid binary hashes JSON: {error}"));
    let fastflag_versions_path = versions_path.join("fastflags");
    println!(
        "cargo:rerun-if-changed={}",
        fastflag_versions_path.display()
    );
    let version = data.get("Roblox Version").and_then(Value::as_str).expect("offsets JSON is missing Roblox Version");
    assert!(
        valid_offset_version(version),
        "offsets JSON has an invalid Roblox Version"
    );
    let mut snapshots = vec![data.clone()];
    if versions_path.exists() {

        let mut entries = fs::read_dir(&versions_path)
            .expect("failed to list historical offsets")
            .map(|entry| {
                entry
                    .expect("failed to read historical offset entry")
                    .path()
            })
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "json")
            })
            .collect::<Vec<_>>();
        entries.sort();
        for path in entries {

            let source =
                fs::read_to_string(&path).unwrap_or_else(|error| panic!("failed to read {}: {error}", path.display()));
            let snapshot: Value = serde_json::from_str(&source)
                .unwrap_or_else(|error| panic!("invalid historical offsets JSON: {error}"));
            let historical_version = snapshot
                .get("Roblox Version")
                .and_then(Value::as_str)
                .expect("historical offsets JSON is missing Roblox Version");
            assert!(
                valid_offset_version(historical_version),
                "historical Roblox Version is invalid"
            );
            assert_eq!(
                path.file_stem().and_then(|name| name.to_str()),
                Some(historical_version),
                "historical offset filename and Roblox Version differ"
            );
            if let Some(existing) = snapshots.iter().find(|existing| existing["Roblox Version"] == historical_version) {

                assert_eq!(
                    existing, &snapshot,
                    "duplicate Roblox offset version differs"
                );
                continue;

            }
            println!("cargo:rerun-if-changed={}", path.display());
            snapshots.push(snapshot);

        }

    }
    let mut output = String::new();
    writeln!(output, "pub const CLIENT_VERSION: &str = {version:?};").unwrap();
    writeln!(output, "pub const SUPPORTED_VERSIONS: &[&str] = &[").unwrap();
    for snapshot in &snapshots {
        writeln!(
            output,
            "    {:?},",
            snapshot["Roblox Version"].as_str().unwrap()
        ).unwrap();
    }
    writeln!(output, "];").unwrap();
    writeln!(
        output,
        "pub fn version_index(version: &str) -> Option<usize> {{"
    ).unwrap();
    writeln!(
        output,
        "    SUPPORTED_VERSIONS.iter().position(|candidate| *candidate == version)"
    ).unwrap();
    writeln!(output, "}}").unwrap();

    let hashes = binary_hashes.as_object().expect("binary hashes JSON must be an object");
    assert_eq!(
        hashes.len(),
        snapshots.len(),
        "binary hashes and offset snapshots differ"
    );
    writeln!(
        output,
        "pub fn version_for_binary_sha256(hash: &str) -> Option<&'static str> {{"
    ).unwrap();
    for snapshot in &snapshots {

        let version = snapshot["Roblox Version"].as_str().unwrap();
        let entry = &binary_hashes[version];
        let sha256 = entry["sha256"].as_str().unwrap_or_else(|| panic!("missing executable SHA-256 for {version}"));
        let package_md5 = entry["package_md5"].as_str().unwrap_or_else(|| panic!("missing package MD5 for {version}"));
        assert!(
            valid_hex_digest(sha256, 64),
            "invalid executable SHA-256 for {version}"
        );
        assert!(
            valid_hex_digest(package_md5, 32),
            "invalid package MD5 for {version}"
        );
        writeln!(
            output,
            "    if hash.eq_ignore_ascii_case({sha256:?}) {{ return Some({version:?}); }}"
        ).unwrap();

    }
    writeln!(output, "    None").unwrap();
    writeln!(output, "}}").unwrap();

    add_module(
        &mut output,
        &snapshots,
        "data_model",
        &[
            ("PLACE_ID", "DataModel", "PlaceId"),
            ("GAME_ID", "DataModel", "GameId"),
            ("GAME_LOADED", "DataModel", "GameLoaded"),
            ("JOB_ID", "DataModel", "JobId"),
            ("TO_RENDER_VIEW_1", "DataModel", "ToRenderView1"),
            ("TO_RENDER_VIEW_2", "DataModel", "ToRenderView2"),
            ("TO_RENDER_VIEW_3", "DataModel", "ToRenderView3"),
        ],
    );
    add_module(
        &mut output,
        &snapshots,
        "fake_data_model",
        &[
            ("POINTER", "FakeDataModel", "Pointer"),
            ("REAL_DATA_MODEL", "FakeDataModel", "RealDataModel"),
        ],
    );
    add_module(
        &mut output,
        &snapshots,
        "visual_engine",
        &[
            ("POINTER", "VisualEngine", "Pointer"),
            ("FRAME_COUNTER", "VisualEngine", "FrameCounter"),
            ("VIEW_MATRIX", "VisualEngine", "ViewMatrix"),
        ],
    );
    add_module(&mut output, &snapshots, "render_view", &[("VISUAL_ENGINE", "RenderView", "VisualEngine")]);
    add_module(
        &mut output,
        &snapshots,
        "instance",
        &[
            ("CHILDREN_END", "Instance", "ChildrenEnd"),
            ("CHILDREN_START", "Instance", "ChildrenStart"),
            ("CLASS_DESCRIPTOR", "Instance", "ClassDescriptor"),
            ("CLASS_NAME", "Instance", "ClassName"),
            ("NAME_CONTAINER", "Instance", "NameContainer"),
            ("NAME", "Instance", "Name"),
            ("PARENT", "Instance", "Parent"),
        ],
    );
    add_module(
        &mut output,
        &snapshots,
        "player",
        &[
            ("LOCAL_PLAYER", "Player", "LocalPlayer"),
            ("DISPLAY_NAME", "Player", "DisplayName"),
            ("USER_ID", "Player", "UserId"),
            ("MODEL_INSTANCE", "Player", "ModelInstance"),
            ("TEAM", "Player", "Team"),
            ("MIN_ZOOM_DISTANCE", "Player", "MinZoomDistance"),
            ("MAX_ZOOM_DISTANCE", "Player", "MaxZoomDistance"),
            ("CAMERA_MODE", "Player", "CameraMode"),
        ],
    );
    add_module(
        &mut output,
        &snapshots,
        "base_part",
        &[
            ("PRIMITIVE", "BasePart", "Primitive"),
            ("TRANSPARENCY", "BasePart", "Transparency"),
            ("COLOR3", "BasePart", "Color3"),
            ("LOCAL_TRANSPARENCY_MODIFIER", "BasePart", "LocalTransparencyModifier"),
        ],
    );
    add_module(
        &mut output,
        &snapshots,
        "mesh_part",
        &[("MESH_ID", "MeshPart", "MeshId"), ("TEXTURE", "MeshPart", "Texture")],
    );
    add_module(&mut output, &snapshots, "model", &[("PRIMARY_PART", "Model", "PrimaryPart")]);
    for (module, group) in [
        ("module_script", "ModuleScript"),
        ("local_script", "LocalScript"),
        ("script", "Script"),
    ] {
        add_module(&mut output, &snapshots, module, &[("BYTE_CODE", group, "ByteCode"), ("HASH", group, "Hash")]);
    }
    add_module(
        &mut output,
        &snapshots,
        "byte_code",
        &[("POINTER", "ByteCode", "Pointer"), ("SIZE", "ByteCode", "Size")],
    );
    add_module(
        &mut output,
        &snapshots,
        "mesh_content_provider",
        &[
            ("CACHE", "MeshContentProvider", "Cache"),
            ("LRU_CACHE", "MeshContentProvider", "LRUCache"),
            ("MESH_DATA", "MeshContentProvider", "MeshData"),
            ("TO_MESH_DATA", "MeshContentProvider", "ToMeshData"),
            ("ASSET_ID", "MeshContentProvider", "AssetID"),
        ],
    );
    add_module(
        &mut output,
        &snapshots,
        "mesh_data",
        &[
            ("VERTEX_START", "MeshData", "VertexStart"),
            ("VERTEX_END", "MeshData", "VertexEnd"),
            ("FACE_START", "MeshData", "FaceStart"),
            ("FACE_END", "MeshData", "FaceEnd"),
        ],
    );
    add_module(
        &mut output,
        &snapshots,
        "special_mesh",
        &[("MESH_ID", "SpecialMesh", "MeshId"), ("SCALE", "SpecialMesh", "Scale")],
    );
    add_module(
        &mut output,
        &snapshots,
        "character_mesh",
        &[
            ("MESH_ID", "CharacterMesh", "MeshId"),
            ("BODY_PART", "CharacterMesh", "BodyPart"),
        ],
    );
    add_module(
        &mut output,
        &snapshots,
        "primitive",
        &[
            ("POSITION", "Primitive", "Position"),
            ("ROTATION", "Primitive", "Rotation"),
            ("SIZE", "Primitive", "Size"),
            ("ASSEMBLY_LINEAR_VELOCITY", "Primitive", "AssemblyLinearVelocity"),
            ("FLAGS", "Primitive", "Flags"),
        ],
    );
    add_module(
        &mut output,
        &snapshots,
        "humanoid",
        &[
            ("HEALTH", "Humanoid", "Health"),
            ("MAX_HEALTH", "Humanoid", "MaxHealth"),
            ("WALKSPEED", "Humanoid", "Walkspeed"),
            ("WALKSPEED_CHECK", "Humanoid", "WalkspeedCheck"),
            ("JUMP_POWER", "Humanoid", "JumpPower"),
            ("ROOT_PART", "Humanoid", "HumanoidRootPart"),
            ("CAMERA_OFFSET", "Humanoid", "CameraOffset"),
            ("AUTO_ROTATE", "Humanoid", "AutoRotate"),
        ],
    );
    add_module(&mut output, &snapshots, "workspace", &[("CURRENT_CAMERA", "Workspace", "CurrentCamera")]);
    add_module(
        &mut output,
        &snapshots,
        "camera",
        &[
            ("POSITION", "Camera", "Position"),
            ("ROTATION", "Camera", "Rotation"),
            ("FIELD_OF_VIEW", "Camera", "FieldOfView"),
            ("CAMERA_TYPE", "Camera", "CameraType"),
            ("CAMERA_SUBJECT", "Camera", "CameraSubject"),
        ],
    );
    add_module(&mut output, &snapshots, "primitive_flags", &[("CAN_COLLIDE", "PrimitiveFlags", "CanCollide")]);
    add_module(&mut output, &snapshots, "stats_item", &[("VALUE", "StatsItem", "Value")]);
    add_module(
        &mut output,
        &snapshots,
        "gui_object",
        &[
            ("ENABLED", "GuiObject", "ScreenGui_Enabled"),
            ("POSITION", "GuiObject", "Position"),
            ("SIZE", "GuiObject", "Size"),
            ("VISIBLE", "GuiObject", "Visible"),
            ("IMAGE", "GuiObject", "Image"),
            ("TEXT", "GuiObject", "Text"),
            ("ROTATION", "GuiObject", "Rotation"),
        ],
    );
    add_module(&mut output, &snapshots, "linear_velocity", &[("VECTOR_VELOCITY", "LinearVelocity", "VectorVelocity")]);
    add_module(&mut output, &snapshots, "ui_gradient", &[("OFFSET", "UIGradient", "Offset")]);
    add_module(
        &mut output,
        &snapshots,
        "gui_base_2d",
        &[
            ("ABSOLUTE_SIZE", "GuiBase2D", "AbsoluteSize"),
            ("ABSOLUTE_POSITION", "GuiBase2D", "AbsolutePosition"),
            ("ABSOLUTE_ROTATION", "GuiBase2D", "AbsoluteRotation"),
        ],
    );
    add_module(
        &mut output,
        &snapshots,
        "animation_track",
        &[
            ("ANIMATION", "AnimationTrack", "Animation"),
            ("SPEED", "AnimationTrack", "Speed"),
            ("TIME_POSITION", "AnimationTrack", "TimePosition"),
            ("IS_PLAYING", "AnimationTrack", "IsPlaying"),
        ],
    );
    add_module(
        &mut output,
        &snapshots,
        "lighting",
        &[
            ("CLOCK_TIME", "Lighting", "ClockTime"),
            ("BRIGHTNESS", "Lighting", "Brightness"),
            ("FOG_START", "Lighting", "FogStart"),
            ("FOG_END", "Lighting", "FogEnd"),
            ("GLOBAL_SHADOWS", "Lighting", "GlobalShadows"),
            ("OUTDOOR_AMBIENT", "Lighting", "OutdoorAmbient"),
            ("AMBIENT", "Lighting", "Ambient"),
            ("EXPOSURE_COMPENSATION", "Lighting", "ExposureCompensation"),
        ],
    );
    add_module(
        &mut output,
        &snapshots,
        "misc",
        &[
            ("STRING_LENGTH", "Misc", "StringLength"),
            ("ANIMATION_ID", "Misc", "AnimationId"),
            ("VALUE", "Misc", "Value"),
        ],
    );
    let mut fastflag_snapshots = Vec::with_capacity(snapshots.len());
    for snapshot in &snapshots {

        let version = snapshot["Roblox Version"].as_str().unwrap();
        let flags = if fastflag_data["Roblox Version"] == version {
            fastflag_data.clone()
        } else {

            let path = fastflag_versions_path.join(format!("{version}.json"));
            println!("cargo:rerun-if-changed={}", path.display());
            let source = fs::read_to_string(&path).unwrap_or_else(|error| {
                panic!(
                    "missing FastFlag offsets for {version} at {}: {error}",
                    path.display()
                )
            });
            serde_json::from_str::<Value>(&source)
                .unwrap_or_else(|error| panic!("invalid FastFlag offsets JSON: {error}"))

        };
        assert_eq!(
            flags["Roblox Version"], version,
            "FastFlag version mismatch"
        );
        fastflag_snapshots.push(flags);

    }
    add_fastflag_module(&mut output, &fastflag_snapshots);

    let runtime_path = manifest_path.join("offsets").join("__runtime.json");
    println!("cargo:rerun-if-changed={}", runtime_path.display());
    let runtime_source = fs::read_to_string(&runtime_path).expect("runtime offsets source is unavailable");
    let runtime_data: Value = serde_json::from_str(&runtime_source).expect("runtime offsets JSON is invalid");
    add_runtime_module(&mut output, &runtime_data);

    let output_path = PathBuf::from(env::var("OUT_DIR").unwrap()).join("__offsets.rs");
    fs::write(&output_path, output)
        .unwrap_or_else(|error| panic!("failed to write {}: {error}", output_path.display()));

}

fn add_runtime_module(output: &mut String, data: &Value) {

    let version = data
        .get("Roblox Version")
        .and_then(Value::as_str)
        .expect("runtime offsets JSON is missing Roblox Version");
    let executable_sha256 = data
        .get("Executable SHA256")
        .and_then(Value::as_str)
        .expect("runtime offsets JSON is missing Executable SHA256");
    assert!(
        executable_sha256.len() == 64
            && executable_sha256
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase()),
        "runtime offsets executable SHA256 is invalid"
    );
    let world_step_override = data
        .get("Offsets")
        .and_then(|offsets| offsets.get("WorldStepOverride"))
        .and_then(Value::as_u64)
        .expect("runtime offsets JSON is missing Offsets.WorldStepOverride");

    writeln!(output, "\npub mod universal_runtime {{").unwrap();
    writeln!(
        output,
        "    pub const client_version: &str = {version:?};"
    ).unwrap();
    writeln!(
        output,
        "    pub const executable_sha256: &str = {executable_sha256:?};"
    ).unwrap();
    writeln!(
        output,
        "    pub const world_step_override: usize = 0x{world_step_override:x};"
    ).unwrap();
    writeln!(output, "\n    pub mod lua_gc {{").unwrap();
    for (constant, key) in [
        ("state_primary", "StatePrimary"),
        ("state_alternate", "StateAlternate"),
        ("state_global", "StateGlobal"),
        ("state_base", "StateBase"),
        ("state_top", "StateTop"),
        ("global_gc_state", "GlobalGcState"),
        ("global_total_bytes", "GlobalTotalBytes"),
        ("global_all_gc_pages", "GlobalAllGcPages"),
        ("page_next_all", "PageNextAll"),
        ("page_size", "PageSize"),
        ("page_block_size", "PageBlockSize"),
        ("page_blocks", "PageBlocks"),
        ("tvalue_size", "TValueSize"),
        ("tvalue_tag", "TValueTag"),
        ("node_size", "NodeSize"),
        ("node_key", "NodeKey"),
        ("node_key_tag_next", "NodeKeyTagNext"),
        ("table_node_mask", "TableNodeMask"),
        ("table_readonly", "TableReadOnly"),
        ("table_safeenv", "TableSafeEnv"),
        ("table_lsize_node", "TableLsizeNode"),
        ("table_size_array", "TableSizeArray"),
        ("table_node", "TableNode"),
        ("tstring_hash", "TStringHash"),
        ("tstring_length", "TStringLength"),
        ("tstring_data", "TStringData"),
        ("object_type", "ObjectType"),
    ] {

        let value = data
            .get("Offsets")
            .and_then(|offsets| offsets.get("LuaGc"))
            .and_then(|section| section.get(key))
            .and_then(Value::as_u64)
            .unwrap_or_else(|| panic!("runtime offsets JSON is missing Offsets.LuaGc.{key}"));
        writeln!(output, "        pub const {constant}: usize = 0x{value:x};").unwrap();

    }
    writeln!(output, "    }}").unwrap();
    writeln!(output, "}}").unwrap();

}

fn add_fastflag_module(output: &mut String, snapshots: &[Value]) {

    writeln!(output, "\npub mod fastflags {{").unwrap();
    writeln!(
        output,
        "    pub fn client_version() -> &'static str {{ super::active_version() }}"
    ).unwrap();
    for (constant, key) in [("LIST_POINTER", "Pointer"), ("TO_FLAG", "ToFlag"), ("TO_VALUE", "ToValue")] {

        writeln!(
            output,
            "    pub fn {}() -> usize {{",
            constant.to_ascii_lowercase()
        ).unwrap();
        writeln!(output, "        match super::active_index() {{").unwrap();
        for (index, snapshot) in snapshots.iter().enumerate().skip(1) {

            let value = snapshot["FFlagList"][key]
                .as_u64()
                .unwrap_or_else(|| panic!("FastFlag offsets JSON is missing FFlagList.{key}"));
            writeln!(output, "            {index} => 0x{value:x},").unwrap();

        }
        let value = snapshots[0]["FFlagList"][key]
            .as_u64()
            .unwrap_or_else(|| panic!("FastFlag offsets JSON is missing FFlagList.{key}"));
        writeln!(output, "            _ => 0x{value:x},").unwrap();
        writeln!(output, "        }}").unwrap();
        writeln!(output, "    }}").unwrap();

    }
    for (index, snapshot) in snapshots.iter().enumerate() {

        let mut flags = snapshot["Offsets"]
            .as_object()
            .expect("FastFlag offsets JSON is missing Offsets")
            .iter()
            .map(|(name, value)| {
                (name.as_str(), value.as_u64().unwrap_or_else(|| panic!("FastFlag {name} has an invalid offset")))
            })
            .collect::<Vec<_>>();
        flags.sort_unstable_by_key(|(name, _)| *name);
        writeln!(output, "    const FLAGS_{index}: &[(&str, usize)] = &[").unwrap();
        for (name, value) in flags {
            writeln!(output, "        ({name:?}, 0x{value:x}),").unwrap();
        }
        writeln!(output, "    ];").unwrap();
        writeln!(output, "    const MISSING_{index}: &[&str] = &[").unwrap();
        for name in snapshot["Missing"].as_array().expect("FastFlag offsets JSON is missing Missing") {
            writeln!(
                output,
                "        {:?},",
                name.as_str()
                    .expect("FastFlag missing entry must be a string")
            ).unwrap();
        }
        writeln!(output, "    ];").unwrap();

    }
    for (name, ty) in [
        ("flags", "&'static [(&'static str, usize)]"),
        ("missing", "&'static [&'static str]"),
    ] {

        writeln!(output, "    pub fn {name}() -> {ty} {{").unwrap();
        writeln!(output, "        match super::active_index() {{").unwrap();
        for index in 1..snapshots.len() {
            writeln!(
                output,
                "            {index} => {}_{index},",
                name.to_ascii_uppercase()
            ).unwrap();
        }
        writeln!(output, "            _ => {}_0,", name.to_ascii_uppercase()).unwrap();
        writeln!(output, "        }}").unwrap();
        writeln!(output, "    }}").unwrap();

    }
    writeln!(output, "}}").unwrap();

}

fn add_module(output: &mut String, snapshots: &[Value], module: &str, fields: &[(&str, &str, &str)]) {

    writeln!(output, "\npub mod {module} {{").unwrap();
    for (constant, group, key) in fields {

        writeln!(output, "    #[inline]").unwrap();
        writeln!(
            output,
            "    pub fn {}() -> usize {{",
            constant.to_ascii_lowercase()
        ).unwrap();
        writeln!(output, "        match super::active_index() {{").unwrap();
        for (index, snapshot) in snapshots.iter().enumerate().skip(1) {

            let value = read_offset(snapshot, group, key);
            writeln!(output, "            {index} => 0x{value:x},").unwrap();

        }
        let value = read_offset(&snapshots[0], group, key);
        writeln!(output, "            _ => 0x{value:x},").unwrap();
        writeln!(output, "        }}").unwrap();
        writeln!(output, "    }}").unwrap();

    }
    writeln!(output, "}}").unwrap();

}

fn valid_offset_version(version: &str) -> bool {

    version.len() == 24
        && version.starts_with("version-")
        && version[8..].bytes().all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())

}

fn valid_hex_digest(value: &str, length: usize) -> bool {

    value.len() == length && value.bytes().all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())

}

fn read_offset(data: &Value, group: &str, key: &str) -> u64 {

    data.get("Offsets")
        .and_then(|offsets| offsets.get(group))
        .and_then(|section| section.get(key))
        .and_then(Value::as_u64)
        .unwrap_or_else(|| panic!("offsets JSON is missing Offsets.{group}.{key}"))

}
