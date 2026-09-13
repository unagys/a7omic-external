use std::io::Read;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::str::FromStr;
use std::time::Duration;

use reqwest::Method;
use reqwest::blocking::Client;
use reqwest::header::{
    AUTHORIZATION, COOKIE, HeaderMap, HeaderName, HeaderValue, LOCATION, PROXY_AUTHORIZATION,
};

use super::*;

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

impl LuaVmHost {
    pub(super) fn http_request(&self, request: HttpRequest) -> mlua::Result<HttpResponse> {
        self.require_unsafe("HTTP requests")?;
        let connect_timeout = self
            .guard
            .bound(__http_timeout)?
            .min(Duration::from_secs(3))
            .max(Duration::from_millis(1));
        let mut method = request.method;
        let mut url = request.url;
        let mut headers = request.headers;
        let mut body = request.body;
        for redirect in 0..=__http_redirect_limit {
            self.guard.check()?;
            self.target.require_current().map_err(lua_error)?;
            validate_url(&url).map_err(lua_error)?;
            let client = client_for_url(&url, connect_timeout).map_err(lua_error)?;
            let mut builder = client
                .request(method.clone(), url.clone())
                .headers(headers.clone())
                .timeout(self.guard.bound(__http_timeout)?);
            if !body.is_empty() {
                builder = builder.body(body.clone());
            }
            let response = builder.send().map_err(lua_error)?;
            let status = response.status();
            if status.is_redirection() {
                if redirect == __http_redirect_limit {
                    return Err(lua_error(format!(
                        "external LuaVM HTTP exceeds {__http_redirect_limit} redirects"
                    )));
                }
                let location = response
                    .headers()
                    .get(LOCATION)
                    .ok_or_else(|| lua_error("external LuaVM HTTP redirect has no location"))?
                    .to_str()
                    .map_err(lua_error)?;
                let next = url.join(location).map_err(lua_error)?;
                validate_url(&next).map_err(lua_error)?;
                if !same_origin(&url, &next) {
                    if !body.is_empty() || !matches!(method, Method::GET | Method::HEAD) {
                        return Err(lua_error(
                            "external LuaVM HTTP cross-origin redirects cannot forward a request body",
                        ));
                    }
                    headers.remove(AUTHORIZATION);
                    headers.remove(PROXY_AUTHORIZATION);
                    headers.remove(COOKIE);
                }
                url = next;
                if status.as_u16() == 303
                    || ((status.as_u16() == 301 || status.as_u16() == 302)
                        && method == Method::POST)
                {
                    method = Method::GET;
                    body.clear();
                }
                continue;
            }
            let mut response_header_bytes = 0_usize;
            let mut response_headers = Vec::with_capacity(response.headers().len());
            for (name, value) in response.headers() {
                response_header_bytes = response_header_bytes
                    .checked_add(name.as_str().len())
                    .and_then(|size| size.checked_add(value.as_bytes().len()))
                    .ok_or_else(|| lua_error("external LuaVM HTTP response headers overflow"))?;
                if response_header_bytes > __http_response_header_limit {
                    return Err(lua_error(format!(
                        "external LuaVM HTTP response headers exceed {__http_response_header_limit} bytes"
                    )));
                }
                response_headers.push((name.as_str().to_string(), value.as_bytes().to_vec()));
            }
            let mut response_body = Vec::new();
            response
                .take((__http_response_limit + 1) as u64)
                .read_to_end(&mut response_body)
                .map_err(lua_error)?;
            if response_body.len() > __http_response_limit {
                return Err(lua_error(format!(
                    "external LuaVM HTTP response exceeds {__http_response_limit} bytes"
                )));
            }
            self.guard.check()?;
            self.target.require_current().map_err(lua_error)?;

            return Ok(HttpResponse {
                success: status.is_success(),
                status_code: status.as_u16(),
                status_message: status.canonical_reason().unwrap_or("").to_string(),
                headers: response_headers,
                body: response_body,
            });
        }

        Err(lua_error("external LuaVM HTTP redirect failed"))
    }
}

fn client_for_url(url: &reqwest::Url, connect_timeout: Duration) -> Result<Client, String> {
    let host = url
        .host_str()
        .ok_or_else(|| "external LuaVM HTTP host is required".to_string())?;
    let addresses = resolve_public_addresses(url)?;
    let mut builder = Client::builder()
        .connect_timeout(connect_timeout)
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .user_agent("A7OMIC-External-LuaVM/0.1");
    if parse_host_ip(host).is_none() {
        builder = builder.resolve_to_addrs(host, &addresses);
    }
    builder.build().map_err(|error| error.to_string())
}

fn resolve_public_addresses(url: &reqwest::Url) -> Result<Vec<SocketAddr>, String> {
    let host = url
        .host_str()
        .ok_or_else(|| "external LuaVM HTTP host is required".to_string())?;
    let port = url
        .port_or_known_default()
        .ok_or_else(|| "external LuaVM HTTP port is invalid".to_string())?;
    let mut addresses = if let Some(address) = parse_host_ip(host) {
        vec![SocketAddr::new(address, port)]
    } else {
        (host, port)
            .to_socket_addrs()
            .map_err(|error| format!("external LuaVM HTTP DNS lookup failed: {error}"))?
            .collect::<Vec<_>>()
    };
    addresses.sort_unstable();
    addresses.dedup();
    if addresses.is_empty() || addresses.len() > __http_dns_address_limit {
        return Err(format!(
            "external LuaVM HTTP DNS must return 1 to {__http_dns_address_limit} addresses"
        ));
    }
    validate_resolved_addresses(&addresses)?;

    Ok(addresses)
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
            response_body(
                lua,
                get_host.http_request(compat_request(
                    Method::GET,
                    &url,
                    &[],
                    None,
                    headers.as_ref(),
                )?)?,
            )
        })?,
    )?;
    globals.set(
        "httppost",
        lua.create_function(
            move |lua,
                  (url, body, content_type, headers): (
                String,
                LuaString,
                Option<String>,
                Option<mlua::Table>,
            )| {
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
        request.headers.insert(
            reqwest::header::CONTENT_TYPE,
            HeaderValue::from_str(content_type).map_err(lua_error)?,
        );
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
        ) {
            return Err(lua_error(format!(
                "external LuaVM HTTP header {name} is unavailable"
            )));
        }
        if value.as_bytes().len() > __http_header_value_limit {
            return Err(lua_error(format!(
                "external LuaVM HTTP header exceeds {__http_header_value_limit} bytes"
            )));
        }
        headers.append(
            name,
            HeaderValue::from_bytes(value.as_bytes().as_ref()).map_err(lua_error)?,
        );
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

    Ok(HttpRequest {
        method,
        url,
        headers: HeaderMap::new(),
        body: body.to_vec(),
    })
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
    let body = options
        .get::<Option<LuaString>>("Body")?
        .map(|body| body.as_bytes().to_vec())
        .unwrap_or_default();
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
    let host = url
        .host_str()
        .ok_or_else(|| "external LuaVM HTTP host is required".to_string())?;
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
    host.trim_start_matches('[')
        .trim_end_matches(']')
        .parse()
        .ok()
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
                    && ((segments[2] == 0
                        && segments[3] == 0
                        && segments[4] == 0
                        && segments[5] == 0)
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
mod tests {
    use super::*;

    #[test]
    fn http_urls_reject_local_reserved_and_non_http_targets() {
        assert!(parse_url("https://example.com/path").is_ok());
        assert!(parse_url("file:///C:/Windows/win.ini").is_err());
        assert!(parse_url("http://127.0.0.1:8080").is_err());
        assert!(parse_url("http://[::1]/").is_err());
        assert!(parse_url("http://router.local/").is_err());
        assert!(parse_url("https://user:secret@example.com/").is_err());
        assert!(parse_url("http://100.64.0.1/").is_err());
        assert!(parse_url("http://198.18.0.1/").is_err());
        assert!(parse_url("http://240.0.0.1/").is_err());
        assert!(parse_url("http://[::ffff:127.0.0.1]/").is_err());
        assert!(parse_url("http://[::127.0.0.1]/").is_err());
        assert!(parse_url("http://[64:ff9b::7f00:1]/").is_err());
        assert!(parse_url("http://[64:ff9b:1::7f00:1]/").is_err());
        assert!(parse_url("http://[2002:7f00:1::]/").is_err());
        assert!(parse_url("http://[2001::1]/").is_err());
        assert!(parse_url("http://[fec0::1]/").is_err());
        assert!(
            validate_resolved_addresses(&[
                "93.184.216.34:443".parse().unwrap(),
                "127.0.0.1:443".parse().unwrap(),
            ])
            .is_err()
        );
    }

    #[test]
    fn http_request_tables_enforce_methods_headers_and_body_limits() {
        let lua = Lua::new();
        let options = lua.create_table().unwrap();
        options.set("Url", "https://example.com").unwrap();
        options.set("Method", "TRACE").unwrap();
        assert!(request_from_table(&options).is_err());

        options.set("Method", "POST").unwrap();
        let headers = lua.create_table().unwrap();
        headers.set("Host", "wrong.example").unwrap();
        options.set("Headers", headers).unwrap();
        assert!(request_from_table(&options).is_err());
    }

    #[test]
    fn resolved_http_addresses_reject_dns_rebinding_targets() {
        let public = "93.184.216.34:443".parse::<SocketAddr>().unwrap();
        let private = "127.0.0.1:443".parse::<SocketAddr>().unwrap();
        let metadata = "169.254.169.254:80".parse::<SocketAddr>().unwrap();
        let mapped = "[::ffff:127.0.0.1]:443".parse::<SocketAddr>().unwrap();

        assert!(validate_resolved_addresses(&[public]).is_ok());
        assert!(validate_resolved_addresses(&[public, private]).is_err());
        assert!(validate_resolved_addresses(&[metadata]).is_err());
        assert!(validate_resolved_addresses(&[mapped]).is_err());
    }
}
