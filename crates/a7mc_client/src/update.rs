use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use semver::Version;
use serde_json::{Value, json};
use thiserror::Error;
use uuid::{Uuid, Variant, Version as UuidVersion};

const __MAX_CONTROL_BYTES: usize = 256 * 1024;
const __MAX_POLL_AFTER_S: u64 = 3_600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdatePurpose {
    App,
    Bootstrapper,
}

impl UpdatePurpose {
    pub fn discriminator(self) -> &'static str {
        match self {
            Self::App => "app_update",
            Self::Bootstrapper => "bootstrapper_update",
        }
    }

    pub fn max_tickets(self) -> u64 {
        match self {
            Self::App => 8,
            Self::Bootstrapper => 4,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PurposeState {
    running_deployment_id: Option<Uuid>,
    running_sequence: u64,
    highest_sequence: u64,
    running_release_id: Option<Uuid>,
    failed_deployment_id: Option<Uuid>,
    failed_release_id: Option<Uuid>,
}

impl PurposeState {
    pub fn new(
        running_deployment_id: Option<Uuid>,
        running_sequence: u64,
        highest_sequence: u64,
        running_release_id: Option<Uuid>,
        failed_deployment_id: Option<Uuid>,
        failed_release_id: Option<Uuid>,
    ) -> Result<Self, UpdateError> {
        if running_deployment_id.is_some() != running_release_id.is_some()
            || running_deployment_id.is_some() != (running_sequence != 0)
            || failed_deployment_id.is_some() != failed_release_id.is_some()
            || highest_sequence < running_sequence
        {
            return Err(UpdateError::Invalid("purpose state"));
        }
        for value in [
            running_deployment_id,
            running_release_id,
            failed_deployment_id,
            failed_release_id,
        ]
        .into_iter()
        .flatten()
        {
            validate_uuid(value, "purpose state UUID")?;
        }
        Ok(Self {
            running_deployment_id,
            running_sequence,
            highest_sequence,
            running_release_id,
            failed_deployment_id,
            failed_release_id,
        })
    }

    fn value(&self) -> Value {
        json!([
            optional_uuid(self.running_deployment_id),
            self.running_sequence.to_string(),
            self.highest_sequence.to_string(),
            optional_uuid(self.running_release_id),
            optional_uuid(self.failed_deployment_id),
            optional_uuid(self.failed_release_id)
        ])
    }
}

pub fn resolve_request(
    bootstrapper_semver: &str,
    app: &PurposeState,
    bootstrapper: &PurposeState,
    prior_lease_hash: &[u8; 32],
) -> Result<Vec<u8>, UpdateError> {
    let version =
        Version::parse(bootstrapper_semver).map_err(|_| UpdateError::Invalid("version"))?;
    if version.to_string() != bootstrapper_semver {
        return Err(UpdateError::Invalid("version"));
    }
    encode(json!([
        2,
        "stable",
        "windows",
        "x86_64",
        bootstrapper_semver,
        app.value(),
        bootstrapper.value(),
        URL_SAFE_NO_PAD.encode(prior_lease_hash)
    ]))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeaseRefresh {
    pub generation: u64,
    pub lease_raw: Vec<u8>,
    pub lease_kid: String,
    pub lease_signature: [u8; 64],
    pub server_time_s: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdatePlanWire {
    pub purpose: UpdatePurpose,
    pub update_lease_raw: Vec<u8>,
    pub update_lease_kid: String,
    pub update_lease_signature: [u8; 64],
    pub manifest_raw: Vec<u8>,
    pub manifest_leaf_kid: String,
    pub delegation_raw: Vec<u8>,
    pub delegation_root_kid: String,
    pub delegation_root_signature: [u8; 64],
    pub manifest_signature: [u8; 64],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolveResponse {
    Current {
        refresh: LeaseRefresh,
        poll_after_s: u64,
    },
    Update {
        refresh: LeaseRefresh,
        plan: Box<UpdatePlanWire>,
        poll_after_s: u64,
    },
}

pub fn parse_resolve_response(raw: &[u8]) -> Result<ResolveResponse, UpdateError> {
    let value = canonical(raw)?;
    let fields = value
        .as_array()
        .ok_or(UpdateError::Invalid("resolve shape"))?;
    if fields.first().and_then(Value::as_u64) != Some(1) {
        return Err(UpdateError::Invalid("resolve version"));
    }
    match fields.get(1).and_then(Value::as_str) {
        Some("current") if fields.len() == 9 => {
            let refresh = refresh(fields)?;
            let poll_after_s = poll_after(&fields[8])?;
            Ok(ResolveResponse::Current {
                refresh,
                poll_after_s,
            })
        }
        Some("app_update" | "bootstrapper_update") if fields.len() == 18 => {
            let purpose = if fields[1].as_str() == Some("app_update") {
                UpdatePurpose::App
            } else {
                UpdatePurpose::Bootstrapper
            };
            let refresh = refresh(fields)?;
            let update_lease_raw = b64(&fields[8], "update lease")?;
            let update_lease_kid = digest_text(&fields[9], "online kid")?;
            let update_lease_signature = array_b64(&fields[10], "update lease signature")?;
            let manifest_raw = b64(&fields[11], "manifest")?;
            let manifest_leaf_kid = digest_text(&fields[12], "manifest leaf kid")?;
            let delegation_raw = b64(&fields[13], "delegation")?;
            let delegation_root_kid = digest_text(&fields[14], "offline root kid")?;
            let delegation_root_signature = array_b64(&fields[15], "delegation root signature")?;
            let manifest_signature = array_b64(&fields[16], "manifest signature")?;
            let poll_after_s = poll_after(&fields[17])?;
            Ok(ResolveResponse::Update {
                refresh,
                plan: Box::new(UpdatePlanWire {
                    purpose,
                    update_lease_raw,
                    update_lease_kid,
                    update_lease_signature,
                    manifest_raw,
                    manifest_leaf_kid,
                    delegation_raw,
                    delegation_root_kid,
                    delegation_root_signature,
                    manifest_signature,
                }),
                poll_after_s,
            })
        }
        _ => Err(UpdateError::Invalid("resolve discriminator")),
    }
}

pub fn ticket_request(
    update_lease_id: Uuid,
    artifact_id: Uuid,
    offset: u64,
    prior_lease_hash: &[u8; 32],
) -> Result<Vec<u8>, UpdateError> {
    validate_uuid(update_lease_id, "update lease id")?;
    validate_artifact_uuid(artifact_id)?;
    encode(json!([
        1,
        update_lease_id.to_string(),
        artifact_id.to_string(),
        offset.to_string(),
        URL_SAFE_NO_PAD.encode(prior_lease_hash)
    ]))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TicketResponse {
    pub refresh: LeaseRefresh,
    pub ticket: [u8; 32],
    pub expires_at_s: u64,
}

pub fn parse_ticket_response(raw: &[u8]) -> Result<TicketResponse, UpdateError> {
    let value = canonical(raw)?;
    let fields = value
        .as_array()
        .filter(|fields| fields.len() == 10)
        .ok_or(UpdateError::Invalid("ticket shape"))?;
    if fields[0].as_u64() != Some(1) || fields[1].as_str() != Some("ok") {
        return Err(UpdateError::Invalid("ticket identity"));
    }
    let refresh = refresh(fields)?;
    let expires_at_s = positive_decimal(&fields[9], "ticket expiry")?;
    if expires_at_s <= refresh.server_time_s
        || expires_at_s.saturating_sub(refresh.server_time_s) > 60
    {
        return Err(UpdateError::Invalid("ticket expiry"));
    }
    Ok(TicketResponse {
        refresh,
        ticket: array_b64(&fields[8], "ticket")?,
        expires_at_s,
    })
}

pub fn download_request(
    ticket: &[u8; 32],
    artifact_id: Uuid,
    offset: u64,
) -> Result<Vec<u8>, UpdateError> {
    validate_artifact_uuid(artifact_id)?;
    encode(json!([
        1,
        URL_SAFE_NO_PAD.encode(ticket),
        artifact_id.to_string(),
        offset.to_string()
    ]))
}

pub struct TelemetryEvent<'a> {
    pub event_id: Uuid,
    pub attempt_id: Uuid,
    pub event_name: &'a str,
    pub deployment_id: Uuid,
    pub release_id: Uuid,
    pub error_code: Option<&'a str>,
    pub bytes: u64,
    pub duration_ms: u64,
}

pub fn telemetry_request(
    event: &TelemetryEvent<'_>,
    prior_lease_hash: &[u8; 32],
) -> Result<Vec<u8>, UpdateError> {
    for (value, field) in [
        (event.event_id, "event id"),
        (event.attempt_id, "attempt id"),
        (event.deployment_id, "deployment id"),
        (event.release_id, "release id"),
    ] {
        validate_uuid(value, field)?;
    }
    token(event.event_name, "event name")?;
    let error_code = event.error_code.unwrap_or_default();
    if !error_code.is_empty() {
        token(error_code, "error code")?;
    }
    encode(json!([
        1,
        event.event_id.to_string(),
        event.attempt_id.to_string(),
        event.event_name,
        event.deployment_id.to_string(),
        event.release_id.to_string(),
        error_code,
        event.bytes.to_string(),
        event.duration_ms.to_string(),
        URL_SAFE_NO_PAD.encode(prior_lease_hash)
    ]))
}

pub fn parse_telemetry_response(raw: &[u8]) -> Result<LeaseRefresh, UpdateError> {
    let value = canonical(raw)?;
    let fields = value
        .as_array()
        .filter(|fields| fields.len() == 8)
        .ok_or(UpdateError::Invalid("telemetry shape"))?;
    if fields[0].as_u64() != Some(1) || fields[1].as_str() != Some("ok") {
        return Err(UpdateError::Invalid("telemetry identity"));
    }
    refresh(fields)
}

fn refresh(fields: &[Value]) -> Result<LeaseRefresh, UpdateError> {
    if fields.get(7).and_then(Value::as_str) != Some("30") {
        return Err(UpdateError::Invalid("refresh interval"));
    }
    Ok(LeaseRefresh {
        generation: positive_decimal(&fields[2], "generation")?,
        lease_raw: b64(&fields[3], "lease")?,
        lease_kid: digest_text(&fields[4], "lease kid")?,
        lease_signature: array_b64(&fields[5], "lease signature")?,
        server_time_s: positive_decimal(&fields[6], "server time")?,
    })
}

fn encode(value: Value) -> Result<Vec<u8>, UpdateError> {
    serde_json::to_vec(&value).map_err(|_| UpdateError::Invalid("serialization"))
}

fn canonical(raw: &[u8]) -> Result<Value, UpdateError> {
    if raw.is_empty() || raw.len() > __MAX_CONTROL_BYTES {
        return Err(UpdateError::TooLarge);
    }
    let value: Value = serde_json::from_slice(raw).map_err(|_| UpdateError::Invalid("JSON"))?;
    if serde_json::to_vec(&value).map_err(|_| UpdateError::Invalid("JSON"))? != raw {
        return Err(UpdateError::NotCanonical);
    }
    Ok(value)
}

fn positive_decimal(value: &Value, field: &'static str) -> Result<u64, UpdateError> {
    let text = value.as_str().ok_or(UpdateError::Invalid(field))?;
    if text.is_empty()
        || text == "0"
        || (text.len() > 1 && text.starts_with('0'))
        || !text.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(UpdateError::Invalid(field));
    }
    text.parse().map_err(|_| UpdateError::Invalid(field))
}

fn poll_after(value: &Value) -> Result<u64, UpdateError> {
    let interval = positive_decimal(value, "poll interval")?;
    if interval > __MAX_POLL_AFTER_S {
        return Err(UpdateError::Invalid("poll interval"));
    }
    Ok(interval)
}

fn b64(value: &Value, field: &'static str) -> Result<Vec<u8>, UpdateError> {
    let text = value.as_str().ok_or(UpdateError::Invalid(field))?;
    let decoded = URL_SAFE_NO_PAD
        .decode(text)
        .map_err(|_| UpdateError::Invalid(field))?;
    if decoded.is_empty() || URL_SAFE_NO_PAD.encode(&decoded) != text {
        return Err(UpdateError::Invalid(field));
    }
    Ok(decoded)
}

fn array_b64<const N: usize>(value: &Value, field: &'static str) -> Result<[u8; N], UpdateError> {
    b64(value, field)?
        .try_into()
        .map_err(|_| UpdateError::Invalid(field))
}

fn digest_text(value: &Value, field: &'static str) -> Result<String, UpdateError> {
    let text = value.as_str().ok_or(UpdateError::Invalid(field))?;
    let _: [u8; 32] = array_b64(value, field)?;
    Ok(text.to_string())
}

fn token(value: &str, field: &'static str) -> Result<(), UpdateError> {
    if value.is_empty()
        || value.len() > 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
    {
        return Err(UpdateError::Invalid(field));
    }
    Ok(())
}

fn optional_uuid(value: Option<Uuid>) -> String {
    value.map(|value| value.to_string()).unwrap_or_default()
}

fn validate_artifact_uuid(value: Uuid) -> Result<(), UpdateError> {
    if value.get_variant() != Variant::RFC4122 || value.get_version() != Some(UuidVersion::Sha1) {
        return Err(UpdateError::Invalid("artifact id"));
    }
    Ok(())
}

fn validate_uuid(value: Uuid, field: &'static str) -> Result<(), UpdateError> {
    if value.get_variant() != Variant::RFC4122 || value.get_version() != Some(UuidVersion::Random) {
        return Err(UpdateError::Invalid(field));
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum UpdateError {
    #[error("update control document is too large")]
    TooLarge,
    #[error("update control document is not canonical")]
    NotCanonical,
    #[error("update control document {0} is invalid")]
    Invalid(&'static str),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(value: &str) -> Uuid {
        Uuid::parse_str(value).unwrap()
    }

    #[test]
    fn resolve_v2_separates_app_and_bootstrapper_watermarks() {
        let app = PurposeState::new(
            Some(id("11111111-1111-4111-8111-111111111111")),
            7,
            9,
            Some(id("22222222-2222-4222-8222-222222222222")),
            None,
            None,
        )
        .unwrap();
        let bootstrapper = PurposeState::default();

        let raw = resolve_request("1.0.0", &app, &bootstrapper, &[3; 32]).unwrap();
        let value: Value = serde_json::from_slice(&raw).unwrap();

        assert_eq!(value.as_array().unwrap().len(), 8);
        assert_eq!(value[5][1], "7");
        assert_eq!(value[5][2], "9");
        assert_eq!(value[6][1], "0");
        assert_eq!(serde_json::to_vec(&value).unwrap(), raw);
    }

    #[test]
    fn purpose_state_rejects_partial_identity_and_rollback() {
        let deployment = id("11111111-1111-4111-8111-111111111111");
        let release = id("22222222-2222-4222-8222-222222222222");

        assert!(PurposeState::new(Some(deployment), 0, 0, Some(release), None, None).is_err());
        assert!(PurposeState::new(Some(deployment), 8, 7, Some(release), None, None).is_err());
        assert!(PurposeState::new(None, 0, 0, None, Some(deployment), None).is_err());
    }

    #[test]
    fn telemetry_has_only_the_frozen_redacted_fields() {
        let event = TelemetryEvent {
            event_id: id("11111111-1111-4111-8111-111111111111"),
            attempt_id: id("22222222-2222-4222-8222-222222222222"),
            event_name: "verify_ok",
            deployment_id: id("33333333-3333-4333-8333-333333333333"),
            release_id: id("44444444-4444-4444-8444-444444444444"),
            error_code: None,
            bytes: 123,
            duration_ms: 45,
        };
        let raw = telemetry_request(&event, &[5; 32]).unwrap();
        let value: Value = serde_json::from_slice(&raw).unwrap();

        assert_eq!(value.as_array().unwrap().len(), 10);
        assert_eq!(value[3], "verify_ok");
        assert_eq!(value[6], "");
    }
}
