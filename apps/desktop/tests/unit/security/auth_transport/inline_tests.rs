use super::*;

#[test]
fn accepts_only_dedicated_header_safe_licenses() {

    assert!(validate_license("0123456789ABCDEF0123456789ABCDEF").is_ok());
    assert!(validate_license("short").is_err());
    assert!(validate_license("0123456789ABCDEF\r\nInjected: yes").is_err());
    assert!(validate_license("0123456789ABCDEF0123456789ABC!").is_err());

}

#[test]
fn transport_builds_with_tls_and_redirects_disabled() {

    assert!(AuthTransport::new().is_ok());

}

#[test]
fn session_locator_exists_only_on_refresh() {

    let transport = AuthTransport::new().unwrap();
    let session = Uuid::parse_str("22222222-2222-4222-8222-222222222222").unwrap();
    let init = transport
        .build_request(Operation::Init, None, b"wire", Some("0123456789ABCDEF0123456789ABCDEF"))
        .unwrap();
    let start = transport.build_request(Operation::Start, Some(session), b"wire", None).unwrap();
    let refresh = transport.build_request(Operation::Refresh, Some(session), b"wire", None).unwrap();

    assert!(!init.headers().contains_key(session_header));
    assert!(!start.headers().contains_key(session_header));
    assert_eq!(
        refresh
            .headers()
            .get_all(session_header)
            .iter()
            .map(|value| value.to_str().unwrap())
            .collect::<Vec<_>>(),
        vec![session.to_string()]
    );
    assert!(init.headers()[AUTHORIZATION].is_sensitive());
    assert!(
        transport
            .build_request(Operation::Refresh, None, b"wire", None)
            .is_err()
    );
    assert!(
        transport
            .build_request(
                Operation::Init,
                Some(session),
                b"wire",
                Some("0123456789ABCDEF0123456789ABCDEF"),
            )
            .is_err()
    );

}

#[test]
fn rejects_every_cors_header_and_redirect_location() {

    let mut headers = HeaderMap::new();
    assert!(!has_forbidden_browser_headers(&headers));

    headers.insert("access-control-allow-credentials", HeaderValue::from_static("true"));
    assert!(has_forbidden_browser_headers(&headers));

    headers.clear();
    headers.insert(LOCATION, HeaderValue::from_static("https://api.luaegis.net"));
    assert!(has_forbidden_browser_headers(&headers));

}
