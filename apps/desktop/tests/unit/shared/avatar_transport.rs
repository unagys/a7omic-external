use super::*;
use std::sync::atomic::Ordering;

#[derive(Clone, Default, Serialize)]
pub(crate) struct EndpointCount {
    requests: u64,
    statuses: BTreeMap<u16, u64>,
    schemas: Vec<BodyShape>,
}

const max_schema: usize = 1024 * 1024;

#[derive(Default)]
pub(super) struct QueryProbe {
    pub(super) source_user: u64,
    pub(super) active: bool,
}

#[derive(Clone, Copy, Default)]
pub(super) struct RequestTrace {
    user_query: &'static str,
    action: &'static str,
    target_phase: bool,
}

pub(super) fn prepare(shared: &Shared, host: &str, request: &mut Request) -> Result<RequestTrace, String> {

    if !enabled(shared, host) {
        return Ok(RequestTrace::default());
    }
    let query = shared.avatar_query.lock().map_err(|_| "Avatar query phase is unavailable")?;
    let target = shared.state.lock().map_err(|_| "Avatar query target is unavailable")?.user_id;
    let url =
        Url::parse(&format!("https://avatar.roblox.com{}", request.path)).map_err(|_| "Avatar query URL is invalid")?;
    let users: Vec<_> = url.query_pairs().filter(|(key, _)| key.eq_ignore_ascii_case("userId")).collect();
    let user_query = match users.as_slice() {

        [] => "absent",
        [(_, user)] => match user.parse::<u64>() {

            Ok(user) if user == target => "target",
            Ok(user) if user > 0 && user == query.source_user => "source",
            Ok(user) if user > 0 => "other",
            _ => "invalid",

        },
        _ => "ambiguous",

    };
    let mut trace = RequestTrace { user_query, action: "unchanged", target_phase: query.active };
    if !query.active || request.method != "GET" || endpoint(&request.method, &request.path) != "native_avatar_fetch" {
        return Ok(trace);
    }
    if user_query == "ambiguous" {
        return Err("Target query refuses duplicate user fields".into());
    }
    if user_query != "source" {
        return Ok(trace);
    }
    check_owner(shared)?;
    avatar_query::rewrite(request, query.source_user, target)?;
    request
        .headers
        .retain(|(name, _)| !matches!(name.as_str(), "if-none-match" | "if-modified-since" | "cache-control"));
    request.headers.push(("cache-control".into(), b"no-cache".to_vec()));
    trace.action = "target_query";
    Ok(trace)

}

pub(super) fn response_headers(
    mut headers: reqwest::header::HeaderMap,
    trace: RequestTrace,
) -> reqwest::header::HeaderMap {

    if trace.action == "target_query" {

        headers.remove("etag");
        headers.remove("last-modified");
        headers.insert("cache-control", "no-store".parse().unwrap());

    }
    headers

}

pub(super) fn enable_target(shared: &Shared) -> Result<(), String> {

    check_owner(shared)?;
    let mut query = shared.avatar_query.lock().map_err(|_| "Avatar target phase is unavailable")?;
    let state = shared.state.lock().map_err(|_| "Avatar source observation is unavailable")?;
    let source_seen = state.avatar_endpoints.get("native_avatar_fetch").is_some_and(|endpoint| {
        endpoint.schemas.iter().any(|schema| schema.user_query == "source" && schema.action == "unchanged" && schema.format == "json_object")
    });
    if query.active || query.source_user == 0 || !source_seen {
        return Err("Target query requires a completed matching native source observation".into());
    }
    shared.avatar_schema_slots.store(4, Ordering::Release);
    query.active = true;
    Ok(())

}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct BodyShape {
    format: &'static str,
    wire_bytes: usize,
    decoded_bytes: Option<usize>,
    known_keys: Vec<&'static str>,
    other_keys: usize,
    resolved_avatar_type: Option<&'static str>,
    asset_count: Option<usize>,
    user_query: &'static str,
    action: &'static str,
    target_asset_matches: Option<usize>,
}

pub(super) struct BodyProbe {
    route: &'static str,
    encoding: &'static [u8],
    bytes: Vec<u8>,
    wire_bytes: usize,
    overflow: bool,
    trace: RequestTrace,
}

impl BodyProbe {
    pub(super) fn start(
        shared: &Shared,
        host: &str,
        method: &str,
        path: &str,
        status: u16,
        headers: &reqwest::header::HeaderMap,
        trace: RequestTrace,
    ) -> Option<Self> {

        let route = endpoint(method, path);
        if !enabled(shared, host)
            || method != "GET"
            || status != 200
            || headers.contains_key("content-range")
            || !matches!(route, "avatar_fetch" | "native_avatar_fetch")
            || check_owner(shared).is_err()
        {
            return None;
        }
        let query = shared.avatar_query.lock().ok()?;
        if trace.target_phase != query.active {
            return None;
        }
        shared
            .avatar_schema_slots
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |slots| slots.checked_sub(1))
            .ok()?;
        let encoding = match headers.get("content-encoding").map(|value| value.as_bytes().trim_ascii()) {

            None => b"identity".as_slice(),
            Some(value) if value.eq_ignore_ascii_case(b"identity") => b"identity",
            Some(value) if value.eq_ignore_ascii_case(b"gzip") => b"gzip",
            Some(value) if value.eq_ignore_ascii_case(b"zstd") => b"zstd",
            _ => b"unsupported",

        };
        Some(Self {
            route,
            encoding,
            bytes: Vec::new(),
            wire_bytes: 0,
            overflow: false,
            trace,
        })

    }

    pub(super) fn push(&mut self, chunk: &[u8]) {

        self.wire_bytes = self.wire_bytes.saturating_add(chunk.len());
        if self.overflow {
            return;
        }
        if chunk.len() > max_schema.saturating_sub(self.bytes.len()) {

            self.overflow = true;
            self.bytes = Vec::new();

        } else {
            self.bytes.extend_from_slice(chunk);
        }

    }

    pub(super) fn finish(self, shared: &Shared) -> Result<(), String> {

        let mut shape = BodyShape {
            format: "invalid_json",
            wire_bytes: self.wire_bytes,
            decoded_bytes: None,
            known_keys: Vec::new(),
            other_keys: 0,
            resolved_avatar_type: None,
            asset_count: None,
            user_query: self.trace.user_query,
            action: self.trace.action,
            target_asset_matches: None,
        };
        let decoded = if self.overflow { Err("oversize") } else { self.decode() };
        match decoded {

            Err(reason) => shape.format = reason,
            Ok(bytes) => {

                shape.decoded_bytes = Some(bytes.len());
                if let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) {

                    shape.format = "other_json";
                    if let Some(object) = value.as_object() {

                        shape.format = "json_object";
                        for key in [
                            "resolvedAvatarType",
                            "staticFacialAnimation",
                            "currentVersionId",
                            "accessoryVersionIds",
                            "assetAndAssetTypeIds",
                            "scales",
                            "bodyColors",
                            "assets",
                            "emotes",
                        ] {
                            if object.contains_key(key) {
                                shape.known_keys.push(key);
                            }
                        }
                        shape.other_keys = object.len().saturating_sub(shape.known_keys.len());
                        shape.resolved_avatar_type =
                            object.get("resolvedAvatarType").map(|value| match value.as_str() {

                                Some("R6") => "R6",
                                Some("R15") => "R15",
                                Some(_) => "other_string",
                                None => "non_string",

                            });
                        shape.asset_count =
                            object.get("assetAndAssetTypeIds").and_then(|value| value.as_array()).map(Vec::len);
                        shape.target_asset_matches =
                            object.get("assetAndAssetTypeIds").and_then(|value| value.as_array()).and_then(|rows| {

                                let ids = rows
                                    .iter()
                                    .map(|row| {
                                        row.get("assetId")
                                            .or_else(|| row.as_array().and_then(|values| values.first()))?
                                            .as_u64()
                                    })
                                    .collect::<Option<Vec<_>>>()?;
                                let target = [4794155342, 5700845177, 6577947846, 7356983459, 12937095639, 12937097684];
                                Some(target.iter().filter(|id| ids.contains(id)).count())

                            });

                    }

                }

            }

        }
        check_owner(shared)?;
        let query = shared.avatar_query.lock().map_err(|_| "Avatar schema phase is unavailable")?;
        if self.trace.target_phase != query.active {
            return Ok(());
        }
        let mut state = shared.state.lock().map_err(|_| "Avatar schema state is unavailable")?;
        state.avatar_endpoints.entry(self.route).or_default().schemas.push(shape);
        Ok(())

    }

    fn decode(&self) -> Result<Vec<u8>, &'static str> {

        let decoder: Box<dyn Read + '_> = match self.encoding {

            b"identity" => Box::new(self.bytes.as_slice()),
            b"gzip" => Box::new(flate2::read::MultiGzDecoder::new(self.bytes.as_slice())),
            b"zstd" => Box::new(zstd::stream::read::Decoder::new(self.bytes.as_slice()).map_err(|_| "invalid_encoding")?),
            _ => return Err("unsupported_encoding"),

        };
        let mut bytes = Vec::new();
        decoder.take((max_schema + 1) as u64).read_to_end(&mut bytes).map_err(|_| "invalid_encoding")?;
        if bytes.len() > max_schema {
            return Err("oversize");
        }
        Ok(bytes)

    }
}

pub(super) fn enabled(shared: &Shared, host: &str) -> bool {

    host == "avatar.roblox.com" && shared.avatar_probe.load(Ordering::Acquire)

}

fn endpoint(method: &str, path: &str) -> &'static str {

    if !matches!(method, "GET" | "HEAD") {
        return "non_read";
    }
    let path = path.split(['?', '#']).next().unwrap_or_default();
    if path.starts_with("https://avatar.roblox.com/") {
        return "absolute_form";
    }
    match path {

        "/v1/avatar-rules" => "rules",
        "/v1/avatar/metadata" => "metadata",
        "/v1/game-start-info" => "game_start",
        "/v1/avatar-fetch" | "/v2/avatar-fetch" | "/v1.1/avatar-fetch" => "avatar_fetch",
        _ if path.starts_with("/v2/avatar/avatar-fetch/") => "native_avatar_fetch",
        "/v1/avatar" | "/v2/avatar/avatar" | "/v4/avatar" => "account_avatar",
        _ => {

            let parts: Vec<_> = path.split('/').collect();
            let id = |value: &str| !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit());
            match parts.as_slice() {

                ["", "v1", "users", user, "avatar"] if id(user) => "user_avatar",
                ["", "v2", "avatar", "users", user, "avatar"] if id(user) => "user_avatar",
                ["", "v4", "avatar", "users", user] if id(user) => "user_avatar",
                ["", "v1", "users", user, "currently-wearing"] if id(user) => "currently_wearing",
                ["", "v1", "users", user, "outfits"] if id(user) => "outfits",
                ["", "v2", "avatar", "users", user, "outfits"] if id(user) => "outfits",
                ["", "v1" | "v2" | "v3" | "v4", "outfits", outfit, "details"] if id(outfit) => "outfit_details",
                _ => "other_read",

            }

        }

    }

}

pub(super) fn observe_request(shared: &Shared, method: &str, path: &str) -> Result<(), String> {

    let mut state = shared.state.lock().map_err(|_| "Avatar observation state is unavailable")?;
    let count = state.avatar_endpoints.entry(endpoint(method, path)).or_default();
    count.requests = count.requests.saturating_add(1);
    Ok(())

}

pub(super) fn observe_response(shared: &Shared, method: &str, path: &str, status: u16) -> Result<(), String> {

    check_owner(shared)?;
    let mut state = shared.state.lock().map_err(|_| "Avatar observation state is unavailable")?;
    let count = state
        .avatar_endpoints
        .entry(endpoint(method, path))
        .or_default()
        .statuses
        .entry(status)
        .or_default();
    *count = count.saturating_add(1);
    Ok(())

}

fn body_probe(
    shared: &Shared,
    host: &str,
    method: &str,
    path: &str,
    status: u16,
    headers: &reqwest::header::HeaderMap,
) -> Option<BodyProbe> {

    let mut request = Request {
        method: method.into(),
        path: path.into(),
        headers: Vec::new(),
        body: Vec::new(),
    };
    let trace = prepare(shared, host, &mut request).ok()?;
    BodyProbe::start(shared, host, method, &request.path, status, headers, trace)

}

#[tokio::test]
async fn target_query_requires_source_and_preserves_unrelated_wire_fields() {

    let proxy = AssetProxy::start_capture(2584360064, vec![12345], Arc::new(|| Ok(()))).await.unwrap();
    let shared = &proxy.shared;
    shared.avatar_probe.store(true, Ordering::Release);
    shared.avatar_schema_slots.store(4, Ordering::Release);
    shared.avatar_query.lock().unwrap().source_user = 8577118279;
    let headers = reqwest::header::HeaderMap::new();
    let path = "/v2/avatar/avatar-fetch/opaque?before=%2B+a&&userId=8577118279&empty=&after=%2f";
    assert!(enable_target(shared).is_err());
    let mut body = body_probe(shared, "avatar.roblox.com", "GET", path, 200, &headers).unwrap();
    body.push(br#"{"resolvedAvatarType":"R15","assetAndAssetTypeIds":[[12345,8]]}"#);
    body.finish(shared).unwrap();
    let late = body_probe(shared, "avatar.roblox.com", "GET", path, 200, &headers).unwrap();
    enable_target(shared).unwrap();
    late.finish(shared).unwrap();
    assert_eq!(shared.avatar_schema_slots.load(Ordering::Acquire), 4);
    let mut request = Request {
        method: "GET".into(),
        path: path.into(),
        body: Vec::new(),
        headers: vec![("if-none-match".into(), b"old".to_vec()), ("cookie".into(), b"fixture=secret".to_vec())],
    };
    let trace = prepare(shared, "avatar.roblox.com", &mut request).unwrap();
    assert_eq!(trace.user_query, "source");
    assert_eq!(trace.action, "target_query");
    assert_eq!(request.path, "/v2/avatar/avatar-fetch/opaque?before=%2B+a&&userId=2584360064&empty=&after=%2f");
    assert!(!request.headers.iter().any(|(name, _)| name == "if-none-match"));
    assert!(request.headers.iter().any(|(name, value)| name == "cookie" && value == b"fixture=secret"));
    let mut response = reqwest::header::HeaderMap::new();
    response.insert("etag", "old".parse().unwrap());
    let response = response_headers(response, trace);
    assert!(!response.contains_key("etag"));
    assert_eq!(response["cache-control"], "no-store");
    let mut body = BodyProbe::start(shared, "avatar.roblox.com", "GET", &request.path, 200, &headers, trace).unwrap();
    body.push(br#"{"resolvedAvatarType":"R15","assetAndAssetTypeIds":[[4794155342,46],[5700845177,8]]}"#);
    body.finish(shared).unwrap();
    for query in ["userId=8577118279&USERID=3", "user%49d=8577118279", "userId=08577118279"] {

        request.path = format!("/v2/avatar/avatar-fetch/opaque?{query}");
        assert!(prepare(shared, "avatar.roblox.com", &mut request).is_err());

    }
    for (host, method, path) in [
        ("avatar.roblox.com", "HEAD", path),
        ("sub.avatar.roblox.com", "GET", path),
        ("avatar.roblox.com", "GET", "/v2/avatar-fetch?userId=8577118279"),
        ("avatar.roblox.com", "GET", "/v2/avatar/avatar-fetch/opaque?userId=12345"),
    ] {

        request.method = method.into();
        request.path = path.into();
        assert_ne!(prepare(shared, host, &mut request).unwrap().action, "target_query");
        assert_eq!(request.path, path);

    }
    {

        let state = shared.state.lock().unwrap();
        let schemas = &state.avatar_endpoints["native_avatar_fetch"].schemas;
        assert_eq!(schemas.len(), 2);
        assert_eq!(schemas[0].action, "unchanged");
        assert_eq!(schemas[1].action, "target_query");
        assert_eq!(schemas[1].target_asset_matches, Some(2));
        let retained = serde_json::to_string(schemas).unwrap();
        assert!(!retained.contains("opaque") && !retained.contains("secret") && !retained.contains("8577118279"));

    }
    proxy.stop().await.unwrap();

}

#[test]
fn endpoint_labels_discard_identifiers_queries_and_unknown_paths() {

    for user in ["2584360064", "8577118279"] {

        assert_eq!(endpoint("GET", &format!("/v4/avatar/users/{user}?private=secret")), "user_avatar");
        assert_eq!(endpoint("GET", &format!("/v1/users/{user}/avatar")), "user_avatar");
        assert_eq!(endpoint("GET", &format!("/v2/avatar/users/{user}/avatar")), "user_avatar");

    }
    for index in 0..512 {
        assert_eq!(endpoint("GET", &format!("/private-{index}?token=secret")), "other_read");
    }
    assert_eq!(endpoint("GET", "/v1/users/not-a-number/avatar"), "other_read");
    assert_eq!(endpoint("GET", "/v2/avatar-fetch?userId=2584360064"), "avatar_fetch");
    assert_eq!(endpoint("GET", "/v2/avatar/avatar-fetch/2584360064?private=fixture"), "native_avatar_fetch");
    assert_eq!(endpoint("GET", "/v2/avatar/avatar-fetch/not-a-public-id"), "native_avatar_fetch");
    assert_eq!(endpoint("GET", "/v2/avatar/avatar-fetch-unrelated"), "other_read");
    assert_eq!(endpoint("GET", "https://avatar.roblox.com/v4/avatar?private=fixture"), "absolute_form");
    assert_eq!(endpoint("GET", "/v1/avatar-rules?any=value"), "rules");
    assert_eq!(endpoint("PATCH", "/v4/avatar"), "non_read");

}

#[tokio::test]
async fn opted_in_avatar_reads_stream_unchanged_and_reject_writes() {

    let (tls, ca) = certificate(true, false).unwrap();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let client = Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .https_only(true)
        .gzip(false)
        .http1_only()
        .resolve("avatar.roblox.com", listener.local_addr().unwrap())
        .tls_certs_only([reqwest::Certificate::from_pem(ca.as_bytes()).unwrap()])
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    let proxy = AssetProxy::start_capture(2584360064, vec![12345], Arc::new(|| Ok(()))).await.unwrap();
    assert!(!enabled(&proxy.shared, "avatar.roblox.com"));
    let shared = Shared {
        appearance: None,
        routes: Mutex::new(Routes::capture(vec![12345]).unwrap()),
        state: Mutex::new(proxy.state().unwrap()),
        client,
        tls: tls.clone(),
        avatar_probe: std::sync::atomic::AtomicBool::new(true),
        avatar_schema_slots: std::sync::atomic::AtomicUsize::new(1),
        avatar_query: Mutex::new(QueryProbe::default()),
        inventory: inventory_capture::Capture::default(),
        catalog: avatar_inventory::Catalog::default(),
        guard: Mutex::new(Some(Arc::new(|| Ok(())))),
    };
    assert!(enabled(&shared, "avatar.roblox.com"));
    assert!(!enabled(&shared, "apis.roblox.com") && !enabled(&shared, "sub.avatar.roblox.com"));
    proxy.stop().await.unwrap();
    let expected = b"{\"publicFixture\":true}";
    let server = tokio::spawn(async move {

        let (stream, _) = listener.accept().await.unwrap();
        let mut stream = tls.accept(stream).await.unwrap();
        let native = request(&mut stream, &mut Vec::new()).await.unwrap().unwrap();
        assert_eq!(native.path, "/v2/avatar/avatar-fetch/fixture?userId=2584360064&private=fixture");
        assert!(native.headers.iter().any(|(name, value)| name == "cookie" && value == b"fixture=secret"));
        stream
            .write_all(
                format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", expected.len())
                    .as_bytes(),
            )
            .await
            .unwrap();
        stream.write_all(expected).await.unwrap();
        stream.shutdown().await.unwrap();

    });
    let (mut writer, mut reader) = tokio::io::duplex(4096);
    let native = Request {
        method: "GET".into(),
        path: "/v2/avatar/avatar-fetch/fixture?userId=2584360064&private=fixture".into(),
        headers: vec![("cookie".into(), b"fixture=secret".to_vec())],
        body: Vec::new(),
    };
    forward(&mut writer, &shared, "avatar.roblox.com", native).await.unwrap();
    writer.shutdown().await.unwrap();
    let mut wire = Vec::new();
    reader.read_to_end(&mut wire).await.unwrap();
    let body = wire.windows(4).position(|bytes| bytes == b"\r\n\r\n").unwrap() + 4;
    assert_eq!(&wire[body..], expected);
    timeout(Duration::from_secs(5), server).await.unwrap().unwrap();
    let write = Request {
        method: "POST".into(),
        path: "/v1/avatar/set-scales".into(),
        headers: Vec::new(),
        body: b"private body".to_vec(),
    };
    assert!(forward(&mut tokio::io::sink(), &shared, "avatar.roblox.com", write).await.is_err());
    let state = shared.state.lock().unwrap();
    assert_eq!(state.asset_requests, 0);
    assert_eq!(state.avatar_endpoints["native_avatar_fetch"].requests, 1);
    assert_eq!(state.avatar_endpoints["native_avatar_fetch"].statuses, BTreeMap::from([(200, 1)]));
    assert_eq!(state.avatar_endpoints["native_avatar_fetch"].schemas.len(), 1);
    assert_eq!(state.avatar_endpoints["native_avatar_fetch"].schemas[0].user_query, "target");
    assert_eq!(state.avatar_endpoints["non_read"].requests, 1);
    assert!(state.avatar_endpoints["non_read"].statuses.is_empty());
    let retained = serde_json::to_string(&state.avatar_endpoints).unwrap();
    for excluded in ["2584360064", "private", "cookie", "secret", "publicFixture", "set-scales"] {
        assert!(!retained.contains(excluded));
    }
    assert!(shared.routes.lock().unwrap().captured.is_empty());

}

#[tokio::test]
async fn revoked_owner_response_is_not_counted() {

    use std::sync::atomic::AtomicBool;

    let (tls, ca) = certificate(true, false).unwrap();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let client = Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .https_only(true)
        .http1_only()
        .resolve("avatar.roblox.com", listener.local_addr().unwrap())
        .tls_certs_only([reqwest::Certificate::from_pem(ca.as_bytes()).unwrap()])
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    let proxy = AssetProxy::start_capture(2584360064, vec![12345], Arc::new(|| Ok(()))).await.unwrap();
    let alive = Arc::new(AtomicBool::new(true));
    let guard = alive.clone();
    let shared = Shared {
        appearance: None,
        routes: Mutex::new(Routes::capture(vec![12345]).unwrap()),
        state: Mutex::new(proxy.state().unwrap()),
        client,
        tls: tls.clone(),
        avatar_probe: AtomicBool::new(true),
        avatar_schema_slots: std::sync::atomic::AtomicUsize::new(0),
        avatar_query: Mutex::new(QueryProbe::default()),
        inventory: inventory_capture::Capture::default(),
        catalog: avatar_inventory::Catalog::default(),
        guard: Mutex::new(Some(Arc::new(move || {
            if guard.load(Ordering::Acquire) {
                Ok(())
            } else {
                Err("fixture owner revoked".into())
            }
        }))),
    };
    proxy.stop().await.unwrap();
    let server = tokio::spawn(async move {

        let (stream, _) = listener.accept().await.unwrap();
        let mut stream = tls.accept(stream).await.unwrap();
        request(&mut stream, &mut Vec::new()).await.unwrap().unwrap();
        alive.store(false, Ordering::Release);
        stream
            .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\nconnection: close\r\n\r\n")
            .await
            .unwrap();
        let _ = stream.shutdown().await;

    });
    let native = Request {
        method: "GET".into(),
        path: "/v1/avatar-rules".into(),
        headers: Vec::new(),
        body: Vec::new(),
    };
    let result = forward(&mut tokio::io::sink(), &shared, "avatar.roblox.com", native).await;
    assert_eq!(result.unwrap_err(), "fixture owner revoked");
    timeout(Duration::from_secs(5), server).await.unwrap().unwrap();
    let state = shared.state.lock().unwrap();
    assert_eq!(state.avatar_endpoints["rules"].requests, 1);
    assert!(state.avatar_endpoints["rules"].statuses.is_empty());

}

#[tokio::test]
async fn schema_probe_bounds_payloads_slots_and_retained_fields() {

    use std::io::Write as _;
    use std::sync::atomic::AtomicBool;

    let proxy = AssetProxy::start_capture(2584360064, vec![12345], Arc::new(|| Ok(()))).await.unwrap();
    proxy.shared.avatar_probe.store(true, Ordering::Release);
    proxy.shared.avatar_schema_slots.store(4, Ordering::Release);
    let path = "/v2/avatar/avatar-fetch/opaque?userId=2584360064&token=secret";
    let mut headers = reqwest::header::HeaderMap::new();
    for (host, method, status) in [
        ("apis.roblox.com", "GET", 200),
        ("avatar.roblox.com", "HEAD", 200),
        ("avatar.roblox.com", "GET", 206),
    ] {
        assert!(body_probe(&proxy.shared, host, method, path, status, &headers).is_none());
    }
    headers.insert("content-range", "bytes 0-1/2".parse().unwrap());
    assert!(body_probe(&proxy.shared, "avatar.roblox.com", "GET", path, 200, &headers).is_none());
    headers.clear();
    assert_eq!(proxy.shared.avatar_schema_slots.load(Ordering::Acquire), 4);
    let gzip = |bytes: &[u8]| {

        let mut writer = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        writer.write_all(bytes).unwrap();
        writer.finish().unwrap()

    };
    let original = serde_json::to_vec(&serde_json::json!({
        "resolvedAvatarType":"R15", "assetAndAssetTypeIds":[[12345,8],[67890,12]], "scales":{"height":1},
        "cookie":"secret", "secret-field":"private"
    }))
    .unwrap();
    headers.insert("content-encoding", "gzip".parse().unwrap());
    let compressed = gzip(&original);
    let mut body = body_probe(&proxy.shared, "avatar.roblox.com", "GET", path, 200, &headers).unwrap();
    body.push(&compressed[..5]);
    body.push(&compressed[5..]);
    body.finish(&proxy.shared).unwrap();
    headers.clear();
    let mut body = body_probe(&proxy.shared, "avatar.roblox.com", "GET", path, 200, &headers).unwrap();
    body.push(&vec![b'a'; max_schema + 1]);
    assert!(body.bytes.is_empty() && body.overflow);
    body.finish(&proxy.shared).unwrap();
    headers.insert("content-encoding", "gzip".parse().unwrap());
    let mut body = body_probe(&proxy.shared, "avatar.roblox.com", "GET", path, 200, &headers).unwrap();
    let mut concatenated = gzip(&original);
    concatenated.extend_from_slice(&gzip(&vec![b'a'; max_schema + 1]));
    body.push(&concatenated);
    body.finish(&proxy.shared).unwrap();
    let alive = Arc::new(AtomicBool::new(true));
    let guard = alive.clone();
    proxy
        .bind(Arc::new(move || if guard.load(Ordering::Acquire) { Ok(()) } else { Err("schema owner revoked".into()) }))
        .unwrap();
    let body = body_probe(&proxy.shared, "avatar.roblox.com", "GET", path, 200, &headers).unwrap();
    assert!(body_probe(&proxy.shared, "avatar.roblox.com", "GET", path, 200, &headers).is_none());
    alive.store(false, Ordering::Release);
    assert_eq!(body.finish(&proxy.shared).unwrap_err(), "schema owner revoked");
    let retained = {

        let state = proxy.shared.state.lock().unwrap();
        let schemas = &state.avatar_endpoints["native_avatar_fetch"].schemas;
        assert_eq!(schemas.len(), 3);
        assert_eq!(schemas[0].format, "json_object");
        assert_eq!(schemas[0].resolved_avatar_type, Some("R15"));
        assert_eq!(schemas[0].asset_count, Some(2));
        assert_eq!(schemas[0].user_query, "target");
        assert_eq!(schemas[0].other_keys, 2);
        assert_eq!(schemas[1].format, "oversize");
        assert_eq!(schemas[2].format, "oversize");
        serde_json::to_string(schemas).unwrap()

    };
    for excluded in ["opaque", "2584360064", "token", "cookie", "secret", "private", "12345", "67890"] {
        assert!(!retained.contains(excluded));
    }
    proxy.stop().await.unwrap();

}
