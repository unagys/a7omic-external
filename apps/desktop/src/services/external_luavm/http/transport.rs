use std::io::Read;
use std::net::{SocketAddr, ToSocketAddrs};
use std::time::Duration;

use reqwest::Method;
use reqwest::blocking::Client;
use reqwest::header::{AUTHORIZATION, COOKIE, LOCATION, PROXY_AUTHORIZATION};

use super::{
    HttpRequest, HttpResponse, LuaVmHost, __http_dns_address_limit, __http_redirect_limit,
    __http_response_header_limit, __http_response_limit, __http_timeout, lua_error, parse_host_ip, same_origin,
    validate_resolved_addresses, validate_url,
};

impl LuaVmHost {
    pub(in super::super) fn http_request(&self, request: HttpRequest) -> mlua::Result<HttpResponse> {

        self.require_unsafe("HTTP requests")?;
        let connect_timeout =
            self.guard.bound(__http_timeout)?.min(Duration::from_secs(3)).max(Duration::from_millis(1));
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
                    || ((status.as_u16() == 301 || status.as_u16() == 302) && method == Method::POST)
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

    let host = url.host_str().ok_or_else(|| "external LuaVM HTTP host is required".to_string())?;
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

    let host = url.host_str().ok_or_else(|| "external LuaVM HTTP host is required".to_string())?;
    let port = url.port_or_known_default().ok_or_else(|| "external LuaVM HTTP port is invalid".to_string())?;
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
