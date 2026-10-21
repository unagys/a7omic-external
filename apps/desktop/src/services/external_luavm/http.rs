use std::net::{IpAddr, SocketAddr};
use std::str::FromStr;
use std::time::Duration;

use reqwest::Method;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};

use super::*;

#[path = "http/transport.rs"]
mod transport;

pub(super) const __http_response_limit: usize = 2 * 1_024 * 1_024;
const __http_body_limit: usize = 1 * 1_024 * 1_024;
const __http_url_limit: usize = 4_096;
const __http_header_limit: usize = 64;
const __http_header_value_limit: usize = 8 * 1_024;
const __http_response_header_limit: usize = 64 * 1_024;
const __http_dns_address_limit: usize = 16;
const __http_redirect_limit: usize = 4;
const __http_timeout: Duration = Duration::from_secs(15);

#[derive(Clone)]
pub(super) struct HttpRequest {
    method: Method,
    url: reqwest::Url,
    headers: HeaderMap,
    body: Vec<u8>,
}

pub(super) struct HttpResponse {
    pub(super) success: bool,
    pub(super) status_code: u16,
    pub(super) status_message: String,
    pub(super) headers: Vec<(String, Vec<u8>)>,
    pub(super) body: Vec<u8>,
}

fn validate_resolved_addresses(addresses: &[SocketAddr]) -> Result<(), String> {

    for address in addresses {
        validate_ip(address.ip())?;
    }

    Ok(())

}

fn same_origin(left: &reqwest::Url, right: &reqwest::Url) -> bool {

    left.scheme() == right.scheme()
        && left.host_str() == right.host_str()
        && left.port_or_known_default() == right.port_or_known_default()

}

pub(super) fn install_http(lua: &Lua, globals: &mlua::Table, host: LuaVmHost) -> mlua::Result<()> {

    let request_host = host.clone();
    let request = lua.create_function(move |lua, options: mlua::Table| {

        let request = request_from_table(&options)?;
        response_table(lua, request_host.http_request(request)?)

    })?;
    globals.set("request", request.clone())?;
    globals.set("http_request", request.clone())?;
    let http = lua.create_table()?;
    http.set("request", request)?;
    globals.set("http", http)?;

    let get_host = host.clone();
    globals.set(
        "httpget",
        lua.create_function(move |lua, (url, headers): (String, Option<mlua::Table>)| {
            response_body(lua, get_host.http_request(compat_request(Method::GET, &url, &[], None, headers.as_ref())?)?)
        })?,
    )?;
    globals.set(
        "httppost",
        lua.create_function(
            move |lua, (url, body, content_type, headers): (String, LuaString, Option<String>, Option<mlua::Table>)| {
                response_body(
                    lua,
                    host.http_request(compat_request(
                        Method::POST,
                        &url,
                        body.as_bytes().as_ref(),
                        Some(content_type.as_deref().unwrap_or("application/json")),
                        headers.as_ref(),
                    )?)?,
                )
            },
        )?,
    )?;

    Ok(())

}

pub(super) fn compat_request(
    method: Method,
    url: &str,
    body: &[u8],
    content_type: Option<&str>,
    header_values: Option<&mlua::Table>,
) -> mlua::Result<HttpRequest> {

    let mut request = simple_request(method, url, body)?;
    if let Some(content_type) = content_type {
        request
            .headers
            .insert(reqwest::header::CONTENT_TYPE, HeaderValue::from_str(content_type).map_err(lua_error)?);
    }
    if let Some(values) = header_values {
        append_headers(&mut request.headers, values)?;
    }

    Ok(request)

}

fn append_headers(headers: &mut HeaderMap, values: &mlua::Table) -> mlua::Result<()> {

    for pair in values.clone().pairs::<String, LuaString>() {

        let (name, value) = pair?;
        if headers.len() >= __http_header_limit {
            return Err(lua_error(format!(
                "external LuaVM HTTP exceeds {__http_header_limit} headers"
            )));
        }
        let name = HeaderName::from_bytes(name.trim().as_bytes()).map_err(lua_error)?;
        if matches!(
            name.as_str(),
            "host" | "content-length" | "transfer-encoding" | "connection" | "proxy-connection"
        )
        {
            return Err(lua_error(format!(
                "external LuaVM HTTP header {name} is unavailable"
            )));
        }
        if value.as_bytes().len() > __http_header_value_limit {
            return Err(lua_error(format!(
                "external LuaVM HTTP header exceeds {__http_header_value_limit} bytes"
            )));
        }
        headers.append(name, HeaderValue::from_bytes(value.as_bytes().as_ref()).map_err(lua_error)?);

    }

    Ok(())

}

pub(super) fn headers_option(value: Option<Value>) -> mlua::Result<Option<mlua::Table>> {

    match value {

        None | Some(Value::Nil) | Some(Value::Boolean(_)) => Ok(None),
        Some(Value::Table(table)) => Ok(Some(table)),
        Some(_) => Err(lua_error("HTTP headers must be a table")),

    }

}

pub(super) fn post_request(
    url: &str,
    body: &LuaString,
    content_type: Option<&str>,
    headers: Option<&mlua::Table>,
) -> mlua::Result<HttpRequest> {

    compat_request(
        Method::POST,
        url,
        body.as_bytes().as_ref(),
        Some(content_type.unwrap_or("application/json")),
        headers,
    )

}

pub(super) fn simple_request(method: Method, url: &str, body: &[u8]) -> mlua::Result<HttpRequest> {

    if body.len() > __http_body_limit {
        return Err(lua_error(format!(
            "external LuaVM HTTP body exceeds {__http_body_limit} bytes"
        )));
    }
    let url = parse_url(url).map_err(lua_error)?;

    Ok(HttpRequest { method, url, headers: HeaderMap::new(), body: body.to_vec() })

}

pub(super) fn request_from_table(options: &mlua::Table) -> mlua::Result<HttpRequest> {

    let url = options
        .get::<Option<String>>("Url")?
        .or(options.get::<Option<String>>("URL")?)
        .ok_or_else(|| lua_error("external LuaVM HTTP Url is required"))?;
    let method = options
        .get::<Option<String>>("Method")?
        .unwrap_or_else(|| "GET".to_string())
        .trim()
        .to_ascii_uppercase();
    let method = Method::from_str(&method).map_err(lua_error)?;
    if !matches!(
        method,
        Method::GET
            | Method::POST
            | Method::PUT
            | Method::PATCH
            | Method::DELETE
            | Method::HEAD
            | Method::OPTIONS
    ) {
        return Err(lua_error("external LuaVM HTTP method is unavailable"));
    }
    let body = options.get::<Option<LuaString>>("Body")?.map(|body| body.as_bytes().to_vec()).unwrap_or_default();
    if body.len() > __http_body_limit {
        return Err(lua_error(format!(
            "external LuaVM HTTP body exceeds {__http_body_limit} bytes"
        )));
    }
    let mut headers = HeaderMap::new();
    if let Some(values) = options.get::<Option<mlua::Table>>("Headers")? {
        append_headers(&mut headers, &values)?;
    }

    Ok(HttpRequest {
        method,
        url: parse_url(&url).map_err(lua_error)?,
        headers,
        body,
    })

}

fn parse_url(value: &str) -> Result<reqwest::Url, String> {

    let value = value.trim();
    if value.is_empty() || value.len() > __http_url_limit {
        return Err("external LuaVM HTTP URL is invalid".to_string());
    }
    let url = reqwest::Url::parse(value).map_err(|error| format!("invalid HTTP URL: {error}"))?;
    validate_url(&url)?;

    Ok(url)

}

fn validate_url(url: &reqwest::Url) -> Result<(), String> {

    if !matches!(url.scheme(), "http" | "https") {
        return Err("external LuaVM HTTP only supports http and https".to_string());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("external LuaVM HTTP URL credentials are unavailable".to_string());
    }
    let host = url.host_str().ok_or_else(|| "external LuaVM HTTP host is required".to_string())?;
    let host_lower = host.trim_end_matches('.').to_ascii_lowercase();
    if host_lower == "localhost"
        || host_lower.ends_with(".localhost")
        || host_lower.ends_with(".local")
        || host_lower.ends_with(".internal")
        || host_lower.ends_with(".home.arpa")
    {
        return Err("external LuaVM HTTP local hosts are unavailable".to_string());
    }
    if let Some(address) = parse_host_ip(&host_lower) {
        validate_ip(address)?;
    }

    Ok(())

}

fn parse_host_ip(host: &str) -> Option<IpAddr> {

    host.trim_start_matches('[').trim_end_matches(']').parse().ok()

}

fn validate_ip(address: IpAddr) -> Result<(), String> {

    let unavailable = match address {

        IpAddr::V4(address) => {

            let octets = address.octets();
            address.is_private()
                || address.is_loopback()
                || address.is_link_local()
                || address.is_broadcast()
                || address.is_documentation()
                || address.is_unspecified()
                || address.is_multicast()
                || octets[0] == 0
                || (octets[0] == 100 && (64..=127).contains(&octets[1]))
                || (octets[0] == 192 && octets[1] == 0 && octets[2] == 0)
                || (octets[0] == 198 && matches!(octets[1], 18 | 19))
                || octets[0] >= 240

        }
        IpAddr::V6(address) => {

            if let Some(address) = address.to_ipv4_mapped() {
                return validate_ip(IpAddr::V4(address));
            }
            let octets = address.octets();
            let segments = address.segments();
            address.is_loopback()
                || address.is_unspecified()
                || address.is_multicast()
                || octets[..12].iter().all(|octet| *octet == 0)
                || (segments[0] & 0xfe00) == 0xfc00
                || (segments[0] & 0xffc0) == 0xfe80
                || (segments[0] & 0xffc0) == 0xfec0
                || (segments[0] == 0x0064
                    && segments[1] == 0xff9b
                    && ((segments[2] == 0 && segments[3] == 0 && segments[4] == 0 && segments[5] == 0)
                        || segments[2] == 1))
                || segments[0] == 0x2002
                || (segments[0] == 0x2001 && matches!(segments[1], 0x0000 | 0x0db8))

        }

    };
    if unavailable {
        return Err("external LuaVM HTTP local and reserved addresses are unavailable".to_string());
    }

    Ok(())

}

pub(super) fn response_body(lua: &Lua, response: HttpResponse) -> mlua::Result<LuaString> {

    if !response.success {
        return Err(lua_error(format!(
            "external LuaVM HTTP returned {} {}",
            response.status_code, response.status_message
        )));
    }
    lua.create_string(response.body)

}

pub(super) fn response_table(lua: &Lua, response: HttpResponse) -> mlua::Result<mlua::Table> {

    let table = lua.create_table()?;
    table.set("Success", response.success)?;
    table.set("StatusCode", response.status_code)?;
    table.set("StatusMessage", response.status_message)?;
    table.set("Body", lua.create_string(response.body)?)?;
    let headers = lua.create_table_with_capacity(0, response.headers.len())?;
    for (name, value) in response.headers {
        headers.set(name, lua.create_string(value)?)?;
    }
    table.set("Headers", headers)?;

    Ok(table)

}

#[cfg(test)]
#[path = "../../../tests/unit/services/external_luavm/http/inline_tests.rs"]
mod tests;
