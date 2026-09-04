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
}

fn validate_a7mc_release() {
    const FIXTURE_SCRIPT: &str = "11111111-1111-4111-8111-111111111111";
    const FIXTURE_PIN: &str = "MCowBQYDK2VwAyEAA6EHv_POEL4dcN0Y50vAmWfk1jCbpQ1fHdyGZBJVMbg";
    const ED25519_SPKI_PREFIX: &[u8] = &[
        0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
    ];
    const RUNTIME_REQUIRED: [&str; 9] = [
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
    const RELEASE_REQUIRED: [&str; 2] = [
        "A7MC_WINDOWS_SIGNING_THUMBPRINT",
        "A7MC_WINDOWS_TIMESTAMP_URL",
    ];
    const AUTH_BODY_VERSION: &str = "A7MC_AUTH_BODY_VERSION";
    const APP_RELEASE_ID: &str = "A7MC_APP_RELEASE_ID";
    const PUBLISHER_POLICY: &str = "A7MC_WINDOWS_PUBLISHER_POLICY";
    for name in RUNTIME_REQUIRED.into_iter().chain(RELEASE_REQUIRED) {
        println!("cargo:rerun-if-env-changed={name}");
    }
    println!("cargo:rerun-if-env-changed={AUTH_BODY_VERSION}");
    println!("cargo:rerun-if-env-changed={APP_RELEASE_ID}");
    println!("cargo:rerun-if-env-changed={PUBLISHER_POLICY}");
    let runtime_present = RUNTIME_REQUIRED.map(|name| env::var_os(name).is_some());
    let release_present = RELEASE_REQUIRED.map(|name| env::var_os(name).is_some());
    let auth_body_version = env::var(AUTH_BODY_VERSION).ok();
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
    let app_release_id = env::var(APP_RELEASE_ID).ok();
    if is_release && app_release_id.is_none() {
        panic!("release builds require an A7MC app release id");
    }
    let publisher_policy = env::var(PUBLISHER_POLICY).ok();
    if is_release
        && !matches!(
            publisher_policy.as_deref(),
            Some("free" | "trusted_publisher")
        )
    {
        panic!("release builds require an explicit A7MC Windows publisher policy");
    }
    if publisher_policy.as_deref() == Some("free") && release_present.iter().any(|value| *value) {
        panic!("free publisher mode cannot use an Authenticode signing identity");
    }
    if publisher_policy.as_deref() == Some("trusted_publisher")
        && release_present.iter().any(|value| !*value)
    {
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
        script_id, FIXTURE_SCRIPT,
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
        "A7OMIC builds require runtime auth purpose"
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
        current_pin, FIXTURE_PIN,
        "the public A7MC fixture signing key cannot be compiled into a release"
    );
    let current_spki = decode_b64(&current_pin, "A7MC_SERVER_SPKI_CURRENT_B64");
    validate_ed25519_spki(&current_spki, ED25519_SPKI_PREFIX);
    let next_pin = env::var("A7MC_SERVER_SPKI_NEXT_B64").unwrap();
    assert_ne!(
        next_pin, FIXTURE_PIN,
        "the public A7MC fixture signing key cannot be compiled into a release"
    );
    let next_spki = decode_b64(&next_pin, "A7MC_SERVER_SPKI_NEXT_B64");
    validate_ed25519_spki(&next_spki, ED25519_SPKI_PREFIX);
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
    let core_bytes = fs::read(&core)
        .unwrap_or_else(|_| panic!("configured A7MC build is missing {}", core.display()));
    assert!(!core_bytes.is_empty(), "configured A7MC core is empty");
    assert!(
        !core_bytes.starts_with(b"\0asm"),
        "configured A7MC core is plaintext WebAssembly"
    );
    let expected_hash = decode_b64(
        &env::var("A7MC_AUTH_BINDING_HASH_B64").unwrap(),
        "A7MC_AUTH_BINDING_HASH_B64",
    );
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
    let decoded = URL_SAFE_NO_PAD
        .decode(value)
        .unwrap_or_else(|_| panic!("{field} must be unpadded base64url"));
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
    let raw = fs::read_to_string(path)
        .unwrap_or_else(|_| panic!("configured A7MC build is missing {}", path.display()));
    let manifest: Value = serde_json::from_str(&raw)
        .unwrap_or_else(|_| panic!("{} is not valid JSON", path.display()));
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
    println!("cargo:rerun-if-changed={}", source_path.display());
    println!("cargo:rerun-if-changed={}", fastflag_path.display());

    let source = fs::read_to_string(&source_path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", source_path.display()));
    let data: Value = serde_json::from_str(&source)
        .unwrap_or_else(|error| panic!("invalid offsets JSON: {error}"));
    let fastflag_source = fs::read_to_string(&fastflag_path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", fastflag_path.display()));
    let fastflag_data: Value = serde_json::from_str(&fastflag_source)
        .unwrap_or_else(|error| panic!("invalid FastFlag offsets JSON: {error}"));
    let version = data
        .get("Roblox Version")
        .and_then(Value::as_str)
        .expect("offsets JSON is missing Roblox Version");
    let fastflag_version = fastflag_data
        .get("Roblox Version")
        .and_then(Value::as_str)
        .expect("FastFlag offsets JSON is missing Roblox Version");
    assert_eq!(
        version, fastflag_version,
        "FastFlag offsets version does not match the main offset dump"
    );
    let mut output = String::new();
    writeln!(output, "pub const CLIENT_VERSION: &str = {version:?};").unwrap();

    add_module(
        &mut output,
        &data,
        "data_model",
        &[
            ("PLACE_ID", "DataModel", "PlaceId"),
            ("GAME_ID", "DataModel", "GameId"),
            ("GAME_LOADED", "DataModel", "GameLoaded"),
            ("TO_RENDER_VIEW_1", "DataModel", "ToRenderView1"),
            ("TO_RENDER_VIEW_2", "DataModel", "ToRenderView2"),
            ("TO_RENDER_VIEW_3", "DataModel", "ToRenderView3"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "fake_data_model",
        &[
            ("POINTER", "FakeDataModel", "Pointer"),
            ("REAL_DATA_MODEL", "FakeDataModel", "RealDataModel"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "visual_engine",
        &[
            ("POINTER", "VisualEngine", "Pointer"),
            ("FRAME_COUNTER", "VisualEngine", "FrameCounter"),
            ("VIEW_MATRIX", "VisualEngine", "ViewMatrix"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "render_view",
        &[("VISUAL_ENGINE", "RenderView", "VisualEngine")],
    );
    add_module(
        &mut output,
        &data,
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
        &data,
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
        &data,
        "model",
        &[("PRIMARY_PART", "Model", "PrimaryPart")],
    );
    add_module(
        &mut output,
        &data,
        "base_part",
        &[
            ("PRIMITIVE", "BasePart", "Primitive"),
            ("TRANSPARENCY", "BasePart", "Transparency"),
            ("SHAPE", "BasePart", "Shape"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "mesh_part",
        &[("MESH_ID", "MeshPart", "MeshId")],
    );
    add_module(
        &mut output,
        &data,
        "mesh_content_provider",
        &[
            ("CACHE", "MeshContentProvider", "Cache"),
            ("LRU_CACHE", "MeshContentProvider", "LRUCache"),
            ("HEAD", "MeshContentProvider", "Head"),
            ("COUNT", "MeshContentProvider", "Count"),
            ("CACHED_ITEM", "MeshContentProvider", "CachedItem"),
            ("CACHED_ITEM_REF", "MeshContentProvider", "CachedItemRef"),
            ("MESH_DATA", "MeshContentProvider", "MeshData"),
            ("MESH_DATA_REF", "MeshContentProvider", "MeshDataRef"),
            ("TO_MESH_DATA", "MeshContentProvider", "ToMeshData"),
            ("ASSET_ID", "MeshContentProvider", "AssetID"),
        ],
    );
    add_module(
        &mut output,
        &data,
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
        &data,
        "special_mesh",
        &[
            ("MESH_ID", "SpecialMesh", "MeshId"),
            ("SCALE", "SpecialMesh", "Scale"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "character_mesh",
        &[
            ("MESH_ID", "CharacterMesh", "MeshId"),
            ("BODY_PART", "CharacterMesh", "BodyPart"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "primitive",
        &[
            ("POSITION", "Primitive", "Position"),
            ("ROTATION", "Primitive", "Rotation"),
            ("SIZE", "Primitive", "Size"),
            (
                "ASSEMBLY_LINEAR_VELOCITY",
                "Primitive",
                "AssemblyLinearVelocity",
            ),
            ("FLAGS", "Primitive", "Flags"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "humanoid",
        &[
            ("HEALTH", "Humanoid", "Health"),
            ("MAX_HEALTH", "Humanoid", "MaxHealth"),
            ("WALKSPEED", "Humanoid", "Walkspeed"),
            ("WALKSPEED_CHECK", "Humanoid", "WalkspeedCheck"),
            ("JUMP_POWER", "Humanoid", "JumpPower"),
            ("JUMP_HEIGHT", "Humanoid", "JumpHeight"),
            ("USE_JUMP_POWER", "Humanoid", "UseJumpPower"),
            ("ROOT_PART", "Humanoid", "HumanoidRootPart"),
            ("CAMERA_OFFSET", "Humanoid", "CameraOffset"),
            ("AUTO_ROTATE", "Humanoid", "AutoRotate"),
            ("PLATFORM_STAND", "Humanoid", "PlatformStand"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "workspace",
        &[("CURRENT_CAMERA", "Workspace", "CurrentCamera")],
    );
    add_module(
        &mut output,
        &data,
        "user_input_service",
        &[("WINDOW_INPUT_STATE", "UserInputService", "WindowInputState")],
    );
    add_module(
        &mut output,
        &data,
        "window_input_state",
        &[("CURRENT_TEXT_BOX", "WindowInputState", "CurrentTextBox")],
    );
    add_module(
        &mut output,
        &data,
        "camera",
        &[
            ("POSITION", "Camera", "Position"),
            ("ROTATION", "Camera", "Rotation"),
            ("FIELD_OF_VIEW", "Camera", "FieldOfView"),
            ("CAMERA_TYPE", "Camera", "CameraType"),
            ("CAMERA_SUBJECT", "Camera", "CameraSubject"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "primitive_flags",
        &[("CAN_COLLIDE", "PrimitiveFlags", "CanCollide")],
    );
    add_module(
        &mut output,
        &data,
        "stats_item",
        &[("VALUE", "StatsItem", "Value")],
    );
    add_module(
        &mut output,
        &data,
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
    add_module(
        &mut output,
        &data,
        "gui_base_2d",
        &[
            ("ABSOLUTE_SIZE", "GuiBase2D", "AbsoluteSize"),
            ("ABSOLUTE_POSITION", "GuiBase2D", "AbsolutePosition"),
            ("ABSOLUTE_ROTATION", "GuiBase2D", "AbsoluteRotation"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "animator",
        &[("ACTIVE_ANIMATIONS", "Animator", "ActiveAnimations")],
    );
    add_module(
        &mut output,
        &data,
        "animation_track",
        &[
            ("ANIMATOR", "AnimationTrack", "Animator"),
            ("ANIMATION", "AnimationTrack", "Animation"),
            ("SPEED", "AnimationTrack", "Speed"),
            ("TIME_POSITION", "AnimationTrack", "TimePosition"),
            ("LOOPED", "AnimationTrack", "Looped"),
            ("IS_PLAYING", "AnimationTrack", "IsPlaying"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "lighting",
        &[
            ("CLOCK_TIME", "Lighting", "ClockTime"),
            ("BRIGHTNESS", "Lighting", "Brightness"),
            ("AMBIENT", "Lighting", "Ambient"),
            ("FOG_START", "Lighting", "FogStart"),
            ("FOG_END", "Lighting", "FogEnd"),
            ("GLOBAL_SHADOWS", "Lighting", "GlobalShadows"),
            ("OUTDOOR_AMBIENT", "Lighting", "OutdoorAmbient"),
            ("EXPOSURE_COMPENSATION", "Lighting", "ExposureCompensation"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "atmosphere",
        &[("DENSITY", "Atmosphere", "Density")],
    );
    add_module(
        &mut output,
        &data,
        "blur_effect",
        &[("ENABLED", "BlurEffect", "Enabled")],
    );
    add_module(
        &mut output,
        &data,
        "depth_of_field_effect",
        &[("ENABLED", "DepthOfFieldEffect", "Enabled")],
    );
    add_module(
        &mut output,
        &data,
        "misc",
        &[
            ("STRING_LENGTH", "Misc", "StringLength"),
            ("ANIMATION_ID", "Misc", "AnimationId"),
            ("VALUE", "Misc", "Value"),
        ],
    );
    add_fastflag_module(&mut output, &fastflag_data);

    let output_path = PathBuf::from(env::var("OUT_DIR").unwrap()).join("__offsets.rs");
    fs::write(&output_path, output)
        .unwrap_or_else(|error| panic!("failed to write {}: {error}", output_path.display()));
}

fn add_fastflag_module(output: &mut String, data: &Value) {
    let source = data
        .get("Source")
        .and_then(Value::as_str)
        .expect("FastFlag offsets JSON is missing Source");
    let version = data
        .get("Roblox Version")
        .and_then(Value::as_str)
        .expect("FastFlag offsets JSON is missing Roblox Version");
    let dumped_at = data
        .get("Dumped At")
        .and_then(Value::as_str)
        .expect("FastFlag offsets JSON is missing Dumped At");
    let list = data
        .get("FFlagList")
        .and_then(Value::as_object)
        .expect("FastFlag offsets JSON is missing FFlagList");
    let mut flags = data
        .get("Offsets")
        .and_then(Value::as_object)
        .expect("FastFlag offsets JSON is missing Offsets")
        .iter()
        .map(|(name, value)| {
            (
                name.as_str(),
                value
                    .as_u64()
                    .unwrap_or_else(|| panic!("FastFlag {name} has an invalid offset")),
            )
        })
        .collect::<Vec<_>>();
    flags.sort_unstable_by_key(|(name, _)| *name);

    writeln!(output, "\npub mod fastflags {{").unwrap();
    writeln!(output, "    pub const SOURCE: &str = {source:?};").unwrap();
    writeln!(output, "    pub const CLIENT_VERSION: &str = {version:?};").unwrap();
    writeln!(output, "    pub const DUMPED_AT: &str = {dumped_at:?};").unwrap();
    for (constant, key) in [
        ("LIST_POINTER", "Pointer"),
        ("TO_FLAG", "ToFlag"),
        ("TO_VALUE", "ToValue"),
    ] {
        let value = list
            .get(key)
            .and_then(Value::as_u64)
            .unwrap_or_else(|| panic!("FastFlag offsets JSON is missing FFlagList.{key}"));
        writeln!(output, "    pub const {constant}: usize = 0x{value:x};").unwrap();
    }
    writeln!(output, "    pub const FLAGS: &[(&str, usize)] = &[").unwrap();
    for (name, value) in flags {
        writeln!(output, "        ({name:?}, 0x{value:x}),").unwrap();
    }
    writeln!(output, "    ];").unwrap();
    writeln!(output, "    pub const MISSING: &[&str] = &[").unwrap();
    for name in data
        .get("Missing")
        .and_then(Value::as_array)
        .expect("FastFlag offsets JSON is missing Missing")
    {
        let name = name
            .as_str()
            .expect("FastFlag missing entry must be a string");
        writeln!(output, "        {name:?},").unwrap();
    }
    writeln!(output, "    ];").unwrap();
    writeln!(output, "}}").unwrap();
}

fn add_module(output: &mut String, data: &Value, module: &str, fields: &[(&str, &str, &str)]) {
    writeln!(output, "\npub mod {module} {{").unwrap();
    for (constant, group, key) in fields {
        let value = read_offset(data, group, key);
        writeln!(output, "    pub const {constant}: usize = 0x{value:x};").unwrap();
    }
    writeln!(output, "}}").unwrap();
}

fn read_offset(data: &Value, group: &str, key: &str) -> u64 {
    data.get("Offsets")
        .and_then(|offsets| offsets.get(group))
        .and_then(|section| section.get(key))
        .and_then(Value::as_u64)
        .unwrap_or_else(|| panic!("offsets JSON is missing Offsets.{group}.{key}"))
}
