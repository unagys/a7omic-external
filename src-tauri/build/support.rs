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
    const __fixture_script: &str = "11111111-1111-4111-8111-111111111111";
    const __fixture_pin: &str = "MCowBQYDK2VwAyEAA6EHv_POEL4dcN0Y50vAmWfk1jCbpQ1fHdyGZBJVMbg";
    const __ed25519_spki_prefix: &[u8] = &[
        0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
    ];
    const __runtime_required: [&str; 9] = [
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
    const __release_required: [&str; 2] = [
        "A7MC_WINDOWS_SIGNING_THUMBPRINT",
        "A7MC_WINDOWS_TIMESTAMP_URL",
    ];
    const __auth_body_version: &str = "A7MC_AUTH_BODY_VERSION";
    const __app_release_id: &str = "A7MC_APP_RELEASE_ID";
    const __publisher_policy: &str = "A7MC_WINDOWS_PUBLISHER_POLICY";
    for name in __runtime_required.into_iter().chain(__release_required) {
        println!("cargo:rerun-if-env-changed={name}");
    }
    println!("cargo:rerun-if-env-changed={__auth_body_version}");
    println!("cargo:rerun-if-env-changed={__app_release_id}");
    println!("cargo:rerun-if-env-changed={__publisher_policy}");
    let runtime_present = __runtime_required.map(|name| env::var_os(name).is_some());
    let release_present = __release_required.map(|name| env::var_os(name).is_some());
    let auth_body_version = env::var(__auth_body_version).ok();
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
    let app_release_id = env::var(__app_release_id).ok();
    if is_release && app_release_id.is_none() {
        panic!("release builds require an A7MC app release id");
    }
    let publisher_policy = env::var(__publisher_policy).ok();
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
        script_id, __fixture_script,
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
        current_pin, __fixture_pin,
        "the public A7MC fixture signing key cannot be compiled into a release"
    );
    let current_spki = decode_b64(&current_pin, "A7MC_SERVER_SPKI_CURRENT_B64");
    validate_ed25519_spki(&current_spki, __ed25519_spki_prefix);
    let next_pin = env::var("A7MC_SERVER_SPKI_NEXT_B64").unwrap();
    assert_ne!(
        next_pin, __fixture_pin,
        "the public A7MC fixture signing key cannot be compiled into a release"
    );
    let next_spki = decode_b64(&next_pin, "A7MC_SERVER_SPKI_NEXT_B64");
    validate_ed25519_spki(&next_spki, __ed25519_spki_prefix);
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
    validate_release_manifest(
        &manifest_path,
        &script_id,
        &build_id,
        core_bytes.len(),
        &expected_hash,
    );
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

fn validate_release_manifest(
    path: &Path,
    script_id: &str,
    build_id: &str,
    ciphertext_size: usize,
    expected_hash: &[u8],
) {
    let raw = fs::read_to_string(path)
        .unwrap_or_else(|_| panic!("configured A7MC build is missing {}", path.display()));
    let manifest: Value = serde_json::from_str(&raw)
        .unwrap_or_else(|_| panic!("{} is not valid JSON", path.display()));
    let object = manifest
        .as_object()
        .unwrap_or_else(|| panic!("{} must contain a JSON object", path.display()));
    let expected_fields = [
        "schema",
        "script_id",
        "build_id",
        "algorithm",
        "client_version",
        "min_client_version",
        "ciphertext_size",
        "cipher_hash",
        "plain_hash",
        "core_nonce",
        "core_tag",
    ];
    assert_eq!(
        object.len(),
        expected_fields.len(),
        "A7MC release manifest field count is invalid"
    );
    assert!(
        expected_fields
            .iter()
            .all(|field| object.contains_key(*field)),
        "A7MC release manifest fields are invalid"
    );
    assert_eq!(
        manifest_string(&manifest, "schema"),
        "a7mc-release/1",
        "A7MC release manifest schema is invalid"
    );
    assert_eq!(
        manifest_string(&manifest, "script_id"),
        script_id,
        "A7MC release manifest script id does not match"
    );
    assert_eq!(
        manifest_string(&manifest, "build_id"),
        build_id,
        "A7MC release manifest build id does not match"
    );
    assert_eq!(
        manifest_string(&manifest, "algorithm"),
        "aes-256-gcm",
        "A7MC release manifest cipher is invalid"
    );
    assert_eq!(
        manifest.get("ciphertext_size").and_then(Value::as_u64),
        u64::try_from(ciphertext_size).ok(),
        "A7MC release manifest ciphertext size does not match"
    );
    assert_eq!(
        decode_b64(
            manifest_string(&manifest, "cipher_hash"),
            "manifest core cipher hash",
        ),
        expected_hash,
        "A7MC release manifest core hash does not match"
    );
    assert_eq!(
        decode_b64(
            manifest_string(&manifest, "plain_hash"),
            "manifest core plain hash",
        )
        .len(),
        32,
        "manifest core plain hash must be 32 bytes"
    );
    assert_eq!(
        decode_b64(
            manifest_string(&manifest, "core_nonce"),
            "manifest core nonce",
        )
        .len(),
        12,
        "manifest core nonce must be 12 bytes"
    );
    assert_eq!(
        decode_b64(manifest_string(&manifest, "core_tag"), "manifest core tag",).len(),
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
    let runtime_path = manifest_path.join("offsets").join("__runtime.json");
    println!("cargo:rerun-if-changed={}", source_path.display());
    println!("cargo:rerun-if-changed={}", fastflag_path.display());
    println!("cargo:rerun-if-changed={}", runtime_path.display());

    let source = fs::read_to_string(&source_path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", source_path.display()));
    let data: Value = serde_json::from_str(&source)
        .unwrap_or_else(|error| panic!("invalid offsets JSON: {error}"));
    let fastflag_source = fs::read_to_string(&fastflag_path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", fastflag_path.display()));
    let fastflag_data: Value = serde_json::from_str(&fastflag_source)
        .unwrap_or_else(|error| panic!("invalid FastFlag offsets JSON: {error}"));
    let runtime_source = fs::read_to_string(&runtime_path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", runtime_path.display()));
    let runtime_data: Value = serde_json::from_str(&runtime_source)
        .unwrap_or_else(|error| panic!("invalid runtime offsets JSON: {error}"));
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
    let runtime_version = runtime_data
        .get("Roblox Version")
        .and_then(Value::as_str)
        .expect("runtime offsets JSON is missing Roblox Version");
    assert_eq!(
        version, runtime_version,
        "runtime offsets version does not match the main offset dump"
    );
    let mut output = String::new();
    writeln!(output, "pub const __client_version: &str = {version:?};").unwrap();

    add_module(
        &mut output,
        &data,
        "data_model",
        &[
            ("__place_id", "DataModel", "PlaceId"),
            ("__game_id", "DataModel", "GameId"),
            ("__job_id", "DataModel", "JobId"),
            ("__game_loaded", "DataModel", "GameLoaded"),
            ("__to_render_view_1", "DataModel", "ToRenderView1"),
            ("__to_render_view_2", "DataModel", "ToRenderView2"),
            ("__to_render_view_3", "DataModel", "ToRenderView3"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "fake_data_model",
        &[
            ("__pointer", "FakeDataModel", "Pointer"),
            ("__real_data_model", "FakeDataModel", "RealDataModel"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "visual_engine",
        &[
            ("__pointer", "VisualEngine", "Pointer"),
            ("__frame_counter", "VisualEngine", "FrameCounter"),
            ("__view_matrix", "VisualEngine", "ViewMatrix"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "render_view",
        &[("__visual_engine", "RenderView", "VisualEngine")],
    );
    add_module(
        &mut output,
        &data,
        "instance",
        &[
            ("__children_end", "Instance", "ChildrenEnd"),
            ("__children_start", "Instance", "ChildrenStart"),
            ("__class_descriptor", "Instance", "ClassDescriptor"),
            ("__class_name", "Instance", "ClassName"),
            ("__name_container", "Instance", "NameContainer"),
            ("__name", "Instance", "Name"),
            ("__parent", "Instance", "Parent"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "module_script",
        &[
            ("__byte_code", "ModuleScript", "ByteCode"),
            ("__hash", "ModuleScript", "Hash"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "local_script",
        &[
            ("__byte_code", "LocalScript", "ByteCode"),
            ("__hash", "LocalScript", "Hash"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "script",
        &[
            ("__byte_code", "Script", "ByteCode"),
            ("__hash", "Script", "Hash"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "byte_code",
        &[
            ("__pointer", "ByteCode", "Pointer"),
            ("__size", "ByteCode", "Size"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "player",
        &[
            ("__local_player", "Player", "LocalPlayer"),
            ("__display_name", "Player", "DisplayName"),
            ("__user_id", "Player", "UserId"),
            ("__model_instance", "Player", "ModelInstance"),
            ("__team", "Player", "Team"),
            ("__min_zoom_distance", "Player", "MinZoomDistance"),
            ("__max_zoom_distance", "Player", "MaxZoomDistance"),
            ("__camera_mode", "Player", "CameraMode"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "model",
        &[("__primary_part", "Model", "PrimaryPart")],
    );
    add_module(
        &mut output,
        &data,
        "base_part",
        &[
            ("__primitive", "BasePart", "Primitive"),
            ("__transparency", "BasePart", "Transparency"),
            ("__color3", "BasePart", "Color3"),
            ("__shape", "BasePart", "Shape"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "mesh_part",
        &[
            ("__mesh_id", "MeshPart", "MeshId"),
            ("__texture", "MeshPart", "Texture"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "mesh_content_provider",
        &[
            ("__cache", "MeshContentProvider", "Cache"),
            ("__lru_cache", "MeshContentProvider", "LRUCache"),
            ("__head", "MeshContentProvider", "Head"),
            ("__count", "MeshContentProvider", "Count"),
            ("__cached_item", "MeshContentProvider", "CachedItem"),
            ("__cached_item_ref", "MeshContentProvider", "CachedItemRef"),
            ("__mesh_data", "MeshContentProvider", "MeshData"),
            ("__mesh_data_ref", "MeshContentProvider", "MeshDataRef"),
            ("__to_mesh_data", "MeshContentProvider", "ToMeshData"),
            ("__asset_id", "MeshContentProvider", "AssetID"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "mesh_data",
        &[
            ("__vertex_start", "MeshData", "VertexStart"),
            ("__vertex_end", "MeshData", "VertexEnd"),
            ("__face_start", "MeshData", "FaceStart"),
            ("__face_end", "MeshData", "FaceEnd"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "special_mesh",
        &[
            ("__mesh_id", "SpecialMesh", "MeshId"),
            ("__scale", "SpecialMesh", "Scale"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "character_mesh",
        &[
            ("__mesh_id", "CharacterMesh", "MeshId"),
            ("__body_part", "CharacterMesh", "BodyPart"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "primitive",
        &[
            ("__position", "Primitive", "Position"),
            ("__rotation", "Primitive", "Rotation"),
            ("__size", "Primitive", "Size"),
            (
                "__assembly_angular_velocity",
                "Primitive",
                "AssemblyAngularVelocity",
            ),
            (
                "__assembly_linear_velocity",
                "Primitive",
                "AssemblyLinearVelocity",
            ),
            ("__flags", "Primitive", "Flags"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "humanoid",
        &[
            ("__health", "Humanoid", "Health"),
            ("__max_health", "Humanoid", "MaxHealth"),
            ("__walkspeed", "Humanoid", "Walkspeed"),
            ("__walkspeed_check", "Humanoid", "WalkspeedCheck"),
            ("__jump_power", "Humanoid", "JumpPower"),
            ("__jump_height", "Humanoid", "JumpHeight"),
            ("__jump", "Humanoid", "Jump"),
            ("__use_jump_power", "Humanoid", "UseJumpPower"),
            ("__root_part", "Humanoid", "HumanoidRootPart"),
            ("__camera_offset", "Humanoid", "CameraOffset"),
            ("__auto_rotate", "Humanoid", "AutoRotate"),
            ("__platform_stand", "Humanoid", "PlatformStand"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "workspace",
        &[("__current_camera", "Workspace", "CurrentCamera")],
    );
    add_module(
        &mut output,
        &data,
        "user_input_service",
        &[(
            "__window_input_state",
            "UserInputService",
            "WindowInputState",
        )],
    );
    add_module(
        &mut output,
        &data,
        "mouse_service",
        &[
            ("__input_object", "MouseService", "InputObject"),
            ("__input_object_2", "MouseService", "InputObject2"),
            ("__mouse_position", "MouseService", "MousePosition"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "window_input_state",
        &[("__current_text_box", "WindowInputState", "CurrentTextBox")],
    );
    add_module(
        &mut output,
        &data,
        "camera",
        &[
            ("__position", "Camera", "Position"),
            ("__rotation", "Camera", "Rotation"),
            ("__field_of_view", "Camera", "FieldOfView"),
            ("__camera_type", "Camera", "CameraType"),
            ("__camera_subject", "Camera", "CameraSubject"),
            ("__viewport", "Camera", "Viewport"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "primitive_flags",
        &[("__can_collide", "PrimitiveFlags", "CanCollide")],
    );
    add_module(
        &mut output,
        &data,
        "stats_item",
        &[("__value", "StatsItem", "Value")],
    );
    add_module(
        &mut output,
        &data,
        "gui_object",
        &[
            ("__enabled", "GuiObject", "ScreenGui_Enabled"),
            ("__position", "GuiObject", "Position"),
            ("__size", "GuiObject", "Size"),
            ("__visible", "GuiObject", "Visible"),
            ("__image", "GuiObject", "Image"),
            ("__text", "GuiObject", "Text"),
            ("__rotation", "GuiObject", "Rotation"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "gui_base_2d",
        &[
            ("__absolute_size", "GuiBase2D", "AbsoluteSize"),
            ("__absolute_position", "GuiBase2D", "AbsolutePosition"),
            ("__absolute_rotation", "GuiBase2D", "AbsoluteRotation"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "animator",
        &[("__active_animations", "Animator", "ActiveAnimations")],
    );
    add_module(
        &mut output,
        &data,
        "animation_track",
        &[
            ("__animator", "AnimationTrack", "Animator"),
            ("__animation", "AnimationTrack", "Animation"),
            ("__speed", "AnimationTrack", "Speed"),
            ("__time_position", "AnimationTrack", "TimePosition"),
            ("__looped", "AnimationTrack", "Looped"),
            ("__is_playing", "AnimationTrack", "IsPlaying"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "lighting",
        &[
            ("__clock_time", "Lighting", "ClockTime"),
            ("__brightness", "Lighting", "Brightness"),
            ("__ambient", "Lighting", "Ambient"),
            ("__fog_start", "Lighting", "FogStart"),
            ("__fog_end", "Lighting", "FogEnd"),
            ("__fog_color", "Lighting", "FogColor"),
            ("__global_shadows", "Lighting", "GlobalShadows"),
            ("__outdoor_ambient", "Lighting", "OutdoorAmbient"),
            ("__sky", "Lighting", "Sky"),
            (
                "__exposure_compensation",
                "Lighting",
                "ExposureCompensation",
            ),
        ],
    );
    add_module(
        &mut output,
        &data,
        "sky",
        &[
            ("__skybox_bk", "Sky", "SkyboxBk"),
            ("__skybox_dn", "Sky", "SkyboxDn"),
            ("__skybox_ft", "Sky", "SkyboxFt"),
            ("__skybox_lf", "Sky", "SkyboxLf"),
            ("__skybox_rt", "Sky", "SkyboxRt"),
            ("__skybox_up", "Sky", "SkyboxUp"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "atmosphere",
        &[("__density", "Atmosphere", "Density")],
    );
    add_module(
        &mut output,
        &data,
        "blur_effect",
        &[("__enabled", "BlurEffect", "Enabled")],
    );
    add_module(
        &mut output,
        &data,
        "depth_of_field_effect",
        &[("__enabled", "DepthOfFieldEffect", "Enabled")],
    );
    add_module(
        &mut output,
        &data,
        "color_correction_effect",
        &[("__enabled", "ColorCorrectionEffect", "Enabled")],
    );
    add_module(
        &mut output,
        &data,
        "misc",
        &[
            ("__string_length", "Misc", "StringLength"),
            ("__animation_id", "Misc", "AnimationId"),
            ("__value", "Misc", "Value"),
        ],
    );
    add_runtime_module(&mut output, &runtime_data);
    add_fastflag_module(&mut output, &fastflag_data);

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
        "    pub const __client_version: &str = {version:?};"
    )
    .unwrap();
    writeln!(
        output,
        "    pub const __executable_sha256: &str = {executable_sha256:?};"
    )
    .unwrap();
    writeln!(
        output,
        "    pub const __world_step_override: usize = 0x{world_step_override:x};"
    )
    .unwrap();
    writeln!(output, "\n    pub mod lua_gc {{").unwrap();
    for (constant, key) in [
        ("__state_primary", "StatePrimary"),
        ("__state_alternate", "StateAlternate"),
        ("__state_global", "StateGlobal"),
        ("__state_base", "StateBase"),
        ("__state_top", "StateTop"),
        ("__global_gc_state", "GlobalGcState"),
        ("__global_total_bytes", "GlobalTotalBytes"),
        ("__global_all_gc_pages", "GlobalAllGcPages"),
        ("__page_next_all", "PageNextAll"),
        ("__page_size", "PageSize"),
        ("__page_block_size", "PageBlockSize"),
        ("__page_blocks", "PageBlocks"),
        ("__tvalue_size", "TValueSize"),
        ("__tvalue_tag", "TValueTag"),
        ("__node_size", "NodeSize"),
        ("__node_key", "NodeKey"),
        ("__node_key_tag_next", "NodeKeyTagNext"),
        ("__table_node_mask", "TableNodeMask"),
        ("__table_readonly", "TableReadOnly"),
        ("__table_safeenv", "TableSafeEnv"),
        ("__table_lsize_node", "TableLsizeNode"),
        ("__table_size_array", "TableSizeArray"),
        ("__table_node", "TableNode"),
        ("__tstring_hash", "TStringHash"),
        ("__tstring_length", "TStringLength"),
        ("__tstring_data", "TStringData"),
        ("__object_type", "ObjectType"),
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
    writeln!(output, "    pub const __source: &str = {source:?};").unwrap();
    writeln!(
        output,
        "    pub const __client_version: &str = {version:?};"
    )
    .unwrap();
    writeln!(output, "    pub const __dumped_at: &str = {dumped_at:?};").unwrap();
    for (constant, key) in [
        ("__list_pointer", "Pointer"),
        ("__to_flag", "ToFlag"),
        ("__to_value", "ToValue"),
    ] {
        let value = list
            .get(key)
            .and_then(Value::as_u64)
            .unwrap_or_else(|| panic!("FastFlag offsets JSON is missing FFlagList.{key}"));
        writeln!(output, "    pub const {constant}: usize = 0x{value:x};").unwrap();
    }
    writeln!(output, "    pub const __flags: &[(&str, usize)] = &[").unwrap();
    for (name, value) in flags {
        writeln!(output, "        ({name:?}, 0x{value:x}),").unwrap();
    }
    writeln!(output, "    ];").unwrap();
    writeln!(output, "    pub const __missing: &[&str] = &[").unwrap();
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
