use std::env;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use semver::Version;
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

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
    const REQUIRED: [&str; 7] = [
        "A7MC_SCRIPT_ID",
        "A7MC_BUILD_ID",
        "A7MC_CORE_CIPHER_SHA256_B64",
        "A7MC_SERVER_SPKI_CURRENT_B64",
        "A7MC_SERVER_SPKI_NEXT_B64",
        "A7MC_WINDOWS_SIGNING_THUMBPRINT",
        "A7MC_WINDOWS_TIMESTAMP_URL",
    ];
    for name in REQUIRED {
        println!("cargo:rerun-if-env-changed={name}");
    }
    let present = REQUIRED.map(|name| env::var_os(name).is_some());
    if !present.iter().any(|value| *value) {
        assert_ne!(
            env::var("PROFILE").as_deref(),
            Ok("release"),
            "release builds require the complete A7MC identity, artifact hash, and server pin"
        );
        return;
    }
    if present.iter().any(|value| !*value) {
        panic!("configured A7MC builds require every release identity and server pin");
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
    let build_id = env::var("A7MC_BUILD_ID").unwrap();
    validate_build_id(&build_id);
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
        &env::var("A7MC_CORE_CIPHER_SHA256_B64").unwrap(),
        "A7MC_CORE_CIPHER_SHA256_B64",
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
        ],
    );
    add_module(
        &mut output,
        &data,
        "base_part",
        &[("PRIMITIVE", "BasePart", "Primitive")],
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
            ("ROOT_PART", "Humanoid", "HumanoidRootPart"),
            ("CAMERA_OFFSET", "Humanoid", "CameraOffset"),
            ("AUTO_ROTATE", "Humanoid", "AutoRotate"),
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
        "camera",
        &[
            ("POSITION", "Camera", "Position"),
            ("ROTATION", "Camera", "Rotation"),
            ("FIELD_OF_VIEW", "Camera", "FieldOfView"),
            ("CAMERA_TYPE", "Camera", "CameraType"),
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
        &data,
        "lighting",
        &[
            ("CLOCK_TIME", "Lighting", "ClockTime"),
            ("BRIGHTNESS", "Lighting", "Brightness"),
            ("FOG_START", "Lighting", "FogStart"),
            ("FOG_END", "Lighting", "FogEnd"),
            ("GLOBAL_SHADOWS", "Lighting", "GlobalShadows"),
            ("OUTDOOR_AMBIENT", "Lighting", "OutdoorAmbient"),
        ],
    );
    add_module(
        &mut output,
        &data,
        "misc",
        &[
            ("STRING_LENGTH", "Misc", "StringLength"),
            ("ANIMATION_ID", "Misc", "AnimationId"),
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
