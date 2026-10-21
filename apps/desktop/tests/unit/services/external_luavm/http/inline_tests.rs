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
