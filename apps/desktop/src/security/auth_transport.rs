#![allow(non_upper_case_globals)]

use std::io::Read;
use std::time::Duration;

use reqwest::blocking::{Client, Request, Response};
use reqwest::header::{
    ACCEPT, AUTHORIZATION, CACHE_CONTROL, CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue, LOCATION, PRAGMA,
};
use reqwest::redirect::Policy;
use reqwest::tls::Version;
use uuid::Uuid;

use crate::protocol::{Operation, auth_host};

const auth_origin: &str = "https://ext.luaegis.net";
const protocol_value: &str = "a7mc-desktop/1";
const content_type: &str = "text/plain; charset=utf-8";
const max_wire_bytes: usize = 48 * 1024;
const session_header: &str = "X-A7MC-Session";

pub struct WireResponse {
    pub status: u16,
    pub wire: Vec<u8>,
}

pub struct AuthTransport {
    client: Client,
}

impl AuthTransport {
    pub fn new() -> Result<Self, String> {

        let client = Client::builder()
            .https_only(true)
            .min_tls_version(Version::TLS_1_2)
            .no_proxy()
            .redirect(Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|error| format!("auth HTTP client initialization failed: {error}"))?;
        Ok(Self { client })

    }

    pub fn post(
        &self,
        operation: Operation,
        session_id: Option<Uuid>,
        wire: &[u8],
        license: Option<&str>,
    ) -> Result<WireResponse, String> {

        let request = self.build_request(operation, session_id, wire, license)?;
        let response = self.client.execute(request).map_err(|error| format!("auth request failed: {error}"))?;
        read_response(response)

    }

    fn build_request(
        &self,
        operation: Operation,
        session_id: Option<Uuid>,
        wire: &[u8],
        license: Option<&str>,
    ) -> Result<Request, String> {

        if wire.len() > max_wire_bytes {
            return Err("auth request is too large".to_string());
        }
        match (operation, session_id) {

            (Operation::Init, None) | (Operation::Start, Some(_)) | (Operation::Refresh, Some(_)) => {}
            _ => return Err("auth request session locator is invalid".to_string()),

        }
        match (operation, license) {

            (Operation::Init, Some(value)) => validate_license(value)?,
            (Operation::Init, None) => return Err("auth license is missing".to_string()),
            (_, Some(_)) => return Err("auth license header is only valid during init".to_string()),
            (_, None) => {}

        }
        let path = operation.path(session_id)?;
        let url = format!("https://{auth_host}{path}");
        let mut request = self
            .client
            .post(&url)
            .header("X-A7MC-Protocol", protocol_value)
            .header(CONTENT_TYPE, content_type)
            .header(ACCEPT, "text/plain")
            .body(wire.to_vec());
        if let Some(license) = license {

            let mut authorization = HeaderValue::from_str(&format!("A7MC1 {license}"))
                .map_err(|_| "auth license header is invalid".to_string())?;
            authorization.set_sensitive(true);
            request = request.header(AUTHORIZATION, authorization);

        }
        if operation == Operation::Refresh {

            let session_id = session_id.ok_or_else(|| "refresh session locator is missing".to_string())?;
            request = request.header(session_header, session_id.to_string());

        }
        request.build().map_err(|error| format!("auth request creation failed: {error}"))

    }
}

fn read_response(response: Response) -> Result<WireResponse, String> {

    let status = response.status().as_u16();
    if response.url().scheme() != "https" || response.url().host_str() != Some(auth_host) {
        return Err("auth response origin is invalid".to_string());
    }
    if !has_exact_header(&response, CACHE_CONTROL, "no-store") || !has_exact_header(&response, PRAGMA, "no-cache") {
        return Err("auth response cache policy is invalid".to_string());
    }
    if !has_exact_header(&response, CONTENT_TYPE, content_type) {
        return Err("auth response content type is invalid".to_string());
    }
    if has_forbidden_browser_headers(response.headers()) {
        return Err("auth response contains forbidden browser headers".to_string());
    }
    if response.content_length().is_some_and(|length| length > max_wire_bytes as u64) {
        return Err("auth response is too large".to_string());
    }
    let mut wire = Vec::with_capacity(response.content_length().unwrap_or_default() as usize);
    response
        .take((max_wire_bytes + 1) as u64)
        .read_to_end(&mut wire)
        .map_err(|error| format!("auth response read failed: {error}"))?;
    if wire.len() > max_wire_bytes {
        return Err("auth response is too large".to_string());
    }
    Ok(WireResponse { status, wire })

}

fn has_exact_header(response: &Response, name: HeaderName, expected: &str) -> bool {

    let values = response.headers().get_all(name);
    let mut iter = values.iter();
    iter.next().and_then(|value| value.to_str().ok()) == Some(expected) && iter.next().is_none()

}

fn has_forbidden_browser_headers(headers: &HeaderMap) -> bool {

    headers.contains_key(LOCATION) || headers.keys().any(|name| name.as_str().starts_with("access-control-"))

}

fn validate_license(value: &str) -> Result<(), String> {

    if value.len() != 32 || !value.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("auth license format is invalid".to_string());
    }
    Ok(())

}

#[cfg(test)]
#[path = "../../tests/unit/security/auth_transport/inline_tests.rs"]
mod tests;
