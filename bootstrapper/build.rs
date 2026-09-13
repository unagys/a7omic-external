use std::env;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};
use uuid::{Uuid, Variant, Version};

const __fixture_script: &str = "11111111-1111-4111-8111-111111111111";
const __fixture_pin: &str = "MCowBQYDK2VwAyEAA6EHv_POEL4dcN0Y50vAmWfk1jCbpQ1fHdyGZBJVMbg";
const __ed25519_spki_prefix: &[u8] = &[
    0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
];

const __required: &[&str] = &[
    "A7MC_AUTH_PURPOSE",
    "A7MC_AUTH_RELEASE_ID",
    "A7MC_AUTH_BUILD_ID",
    "A7MC_AUTH_BINDING_HASH_B64",
    "A7MC_AUTH_SOURCE_SHA",
    "A7MC_SCRIPT_ID",
    "A7MC_CLIENT_RELEASE_ID",
    "A7MC_CLIENT_BUILD_ID",
    "A7MC_BOOTSTRAPPER_PUBLISHER_POLICY",
    "A7MC_SERVER_SPKI_CURRENT_B64",
    "A7MC_SERVER_SPKI_NEXT_B64",
    "A7MC_UPDATE_ROOT_CURRENT_KID",
    "A7MC_UPDATE_ROOT_CURRENT_SPKI_B64",
];

fn main() {
    for name in __required {
        println!("cargo:rerun-if-env-changed={name}");
    }
    for name in [
        "A7MC_UPDATE_ROOT_NEXT_KID",
        "A7MC_UPDATE_ROOT_NEXT_SPKI_B64",
        "A7MC_BOOTSTRAPPER_SIGNER_SPKI_SHA256_B64",
    ] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    if env::var("PROFILE").as_deref() != Ok("release") {
        return;
    }
    validate_release().unwrap_or_else(|error| panic!("bootstrapper release config: {error}"));
}

fn validate_release() -> Result<(), String> {
    let value = |name: &str| {
        env::var(name)
            .ok()
            .filter(|value| !value.is_empty())
            .ok_or_else(|| format!("{name} is missing"))
    };
    if value("A7MC_AUTH_PURPOSE")? != "bootstrapper" {
        return Err("A7MC_AUTH_PURPOSE must be bootstrapper".to_string());
    }
    let auth_release = uuid(&value("A7MC_AUTH_RELEASE_ID")?, "A7MC_AUTH_RELEASE_ID")?;
    let script = uuid(&value("A7MC_SCRIPT_ID")?, "A7MC_SCRIPT_ID")?;
    if script.to_string() == __fixture_script {
        return Err("the public fixture script cannot be compiled into a release".to_string());
    }
    let client_release = uuid(&value("A7MC_CLIENT_RELEASE_ID")?, "A7MC_CLIENT_RELEASE_ID")?;
    let _ = client_release;
    let source_sha = hex40(&value("A7MC_AUTH_SOURCE_SHA")?, "A7MC_AUTH_SOURCE_SHA")?;
    let auth_build = value("A7MC_AUTH_BUILD_ID")?;
    token(&auth_build, "A7MC_AUTH_BUILD_ID")?;
    let client_build = value("A7MC_CLIENT_BUILD_ID")?;
    let expected_prefix = format!("a7mc-bootstrapper-{}-", hex::encode(&source_sha));
    let run_id = client_build
        .strip_prefix(&expected_prefix)
        .ok_or_else(|| "A7MC_CLIENT_BUILD_ID is not bound to the source SHA".to_string())?;
    decimal(run_id, "A7MC_CLIENT_BUILD_ID run id")?;
    match value("A7MC_BOOTSTRAPPER_PUBLISHER_POLICY")?.as_str() {
        "free" => {
            if env::var("A7MC_BOOTSTRAPPER_SIGNER_SPKI_SHA256_B64")
                .ok()
                .is_some_and(|value| !value.is_empty())
            {
                return Err("free publisher policy must not configure a signer".to_string());
            }
        }
        "trusted_publisher" => {
            let signer = b64(
                &value("A7MC_BOOTSTRAPPER_SIGNER_SPKI_SHA256_B64")?,
                "bootstrapper signer",
            )?;
            if signer.len() != 32 {
                return Err("bootstrapper signer must be a SHA-256 digest".to_string());
            }
        }
        _ => return Err("bootstrapper publisher policy is invalid".to_string()),
    }

    let mut binding = Sha256::new();
    binding.update(b"A7MC-BOOTSTRAPPER-AUTH-BINDING-V1\0");
    binding.update(auth_release.as_bytes());
    binding.update(
        u32::try_from(auth_build.len())
            .map_err(|_| "A7MC_AUTH_BUILD_ID is too long".to_string())?
            .to_be_bytes(),
    );
    binding.update(auth_build.as_bytes());
    binding.update(source_sha);
    let expected_binding: [u8; 32] = binding.finalize().into();
    if b64(&value("A7MC_AUTH_BINDING_HASH_B64")?, "auth binding")? != expected_binding {
        return Err("A7MC_AUTH_BINDING_HASH_B64 does not match the frozen binding".to_string());
    }

    let current_pin = value("A7MC_SERVER_SPKI_CURRENT_B64")?;
    let next_pin = value("A7MC_SERVER_SPKI_NEXT_B64")?;
    if current_pin == __fixture_pin || next_pin == __fixture_pin {
        return Err("the public fixture server key cannot be compiled into a release".to_string());
    }
    let current_spki = b64(&current_pin, "A7MC_SERVER_SPKI_CURRENT_B64")?;
    let next_spki = b64(&next_pin, "A7MC_SERVER_SPKI_NEXT_B64")?;
    ed25519_spki(&current_spki, "current server SPKI")?;
    ed25519_spki(&next_spki, "next server SPKI")?;
    if current_spki == next_spki {
        return Err("current and next server pins must differ".to_string());
    }
    root(
        &value("A7MC_UPDATE_ROOT_CURRENT_KID")?,
        &value("A7MC_UPDATE_ROOT_CURRENT_SPKI_B64")?,
    )?;
    match (
        env::var("A7MC_UPDATE_ROOT_NEXT_KID").ok(),
        env::var("A7MC_UPDATE_ROOT_NEXT_SPKI_B64").ok(),
    ) {
        (None, None) => {}
        (Some(kid), Some(spki)) if !kid.is_empty() && !spki.is_empty() => root(&kid, &spki)?,
        _ => return Err("next update root must be configured as a complete pair".to_string()),
    }
    Ok(())
}

fn uuid(value: &str, field: &str) -> Result<Uuid, String> {
    let parsed = Uuid::parse_str(value).map_err(|_| format!("{field} is invalid"))?;
    if parsed.to_string() != value
        || parsed.get_variant() != Variant::RFC4122
        || parsed.get_version() != Some(Version::Random)
    {
        return Err(format!("{field} is not a canonical v4 UUID"));
    }
    Ok(parsed)
}

fn hex40(value: &str, field: &str) -> Result<[u8; 20], String> {
    if value.len() != 40
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(format!("{field} is not a lowercase SHA-1"));
    }
    let mut output = [0u8; 20];
    for (index, byte) in output.iter_mut().enumerate() {
        let high = value.as_bytes()[index * 2];
        let low = value.as_bytes()[index * 2 + 1];
        *byte = nibble(high) << 4 | nibble(low);
    }
    Ok(output)
}

fn nibble(value: u8) -> u8 {
    match value {
        b'0'..=b'9' => value - b'0',
        b'a'..=b'f' => value - b'a' + 10,
        _ => 0,
    }
}

fn b64(value: &str, field: &str) -> Result<Vec<u8>, String> {
    let decoded = URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| format!("{field} is invalid"))?;
    if URL_SAFE_NO_PAD.encode(&decoded) != value {
        return Err(format!("{field} is not canonical base64url"));
    }
    Ok(decoded)
}

fn root(kid: &str, spki: &str) -> Result<(), String> {
    let spki = b64(spki, "update root SPKI")?;
    ed25519_spki(&spki, "update root SPKI")?;
    if URL_SAFE_NO_PAD.encode(&spki) == __fixture_pin {
        return Err("the public fixture root cannot be compiled into a release".to_string());
    }
    let kid_bytes = b64(kid, "update root KID")?;
    if kid_bytes.len() != 32 || URL_SAFE_NO_PAD.encode(Sha256::digest(&spki)) != kid {
        return Err("update root KID does not match its SPKI".to_string());
    }
    Ok(())
}

fn ed25519_spki(value: &[u8], field: &str) -> Result<(), String> {
    if value.len() != __ed25519_spki_prefix.len() + 32 || !value.starts_with(__ed25519_spki_prefix)
    {
        return Err(format!("{field} is not a canonical Ed25519 SPKI"));
    }
    Ok(())
}

fn token(value: &str, field: &str) -> Result<(), String> {
    if value.is_empty()
        || value.len() > 128
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err(format!("{field} is invalid"));
    }
    Ok(())
}

fn decimal(value: &str, field: &str) -> Result<(), String> {
    if value.is_empty()
        || value == "0"
        || (value.len() > 1 && value.starts_with('0'))
        || !value.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(format!("{field} is not canonical decimal"));
    }
    Ok(())
}

mod hex {
    pub fn encode(value: &[u8]) -> String {
        const __alphabet: &[u8; 16] = b"0123456789abcdef";
        let mut output = String::with_capacity(value.len() * 2);
        for byte in value {
            output.push(__alphabet[(byte >> 4) as usize] as char);
            output.push(__alphabet[(byte & 0x0f) as usize] as char);
        }
        output
    }
}
