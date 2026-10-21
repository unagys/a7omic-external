use super::*;
use sha2::Digest;
use serde_json::json;

#[test]
fn home_avatar_read_keeps_query_bytes_and_does_not_normalize_other_targets() {

    for query in ["", "?opaque=%2f+a&&empty=&userId=8577118279"] {

        let mut request = Request {
            method: "GET".into(),
            path: format!("//v2/avatar/avatar{query}"),
            headers: vec![("x-native-fixture".into(), b"preserved".to_vec())],
            body: b"preserved".to_vec(),
        };
        let headers = request.headers.clone();
        let body = request.body.clone();
        request.normalize("avatar.roblox.com");
        assert_eq!(request.path, format!("/v2/avatar/avatar{query}"));
        assert_eq!(request.headers, headers);
        assert_eq!(request.body, body);
        request.normalize("avatar.roblox.com");
        assert_eq!(request.path, format!("/v2/avatar/avatar{query}"));

    }
    for (host, method, path) in [
        ("avatar.roblox.com", "POST", "//v2/avatar/avatar"),
        ("avatar.roblox.com", "HEAD", "//v2/avatar/avatar"),
        ("users.roblox.com", "GET", "//v2/avatar/avatar"),
        ("avatar.roblox.com", "GET", "//v2/avatar/avatar/"),
        ("avatar.roblox.com", "GET", "//v2/avatar/avatar-evil"),
        ("avatar.roblox.com", "GET", "///v2/avatar/avatar"),
        ("avatar.roblox.com", "GET", "//other.roblox.com/v2/avatar/avatar"),
        ("avatar.roblox.com", "GET", "https://avatar.roblox.com/v2/avatar/avatar"),
        ("avatar.roblox.com", "GET", "/v2/avatar/avatar"),
    ] {

        let mut request = Request {
            method: method.into(),
            path: path.into(),
            headers: Vec::new(),
            body: Vec::new(),
        };
        request.normalize(host);
        assert_eq!(request.path, path);

    }

}

#[test]
fn upstream_targets_preserve_native_paths_without_changing_authority() {

    for (host, target) in [
        ("catalog.roblox.com", "//v1/catalog/metadata"),
        ("avatar.roblox.com", "/v2/avatar/avatar?opaque=%2f+a&&empty=&userId=8577118279"),
        ("inventory.roblox.com", "/v1/users/42/items/asset/123/is-owned?"),
        ("catalog.roblox.com", "//outside.example:8443/@name?url=https://outside.example/a%23encoded"),
        ("catalog.roblox.com", "///v1/catalog/metadata?value=%23%5c%20"),
    ] {

        let url = upstream_url(host, target).unwrap();
        let (path, query) = target.split_once('?').map_or((target, None), |(path, query)| (path, Some(query)));
        assert_eq!(url.host_str(), Some(host));
        assert_eq!(url.scheme(), "https");
        assert_eq!(url.port_or_known_default(), Some(443));
        assert_eq!(url.path(), path);
        assert_eq!(url.query(), query);
        assert_eq!(url.as_str(), format!("https://{host}{target}"));

    }
    for target in [
        "https://outside.example/path",
        "outside.example/path",
        "",
        "?id=123",
        "/path#fragment",
        "/path?key=#fragment",
        "/path\\other",
        "/path\r\nheader:value",
        "/path\tname",
        "/path name",
        "/path\u{7f}",
        "/a/../path",
        "/%2e/path",
        "/a/%2E%2e/path",
        "/caf\u{e9}",
    ] {
        assert!(upstream_url("catalog.roblox.com", target).is_err(), "target accepted: {target:?}");
    }
    for host in [
        "outside.example",
        "catalog.roblox.com:443",
        "name@catalog.roblox.com",
        "catalog.roblox.com/path",
        "CATALOG.roblox.com",
    ] {
        assert!(upstream_url(host, "/v1/catalog/metadata").is_err(), "host accepted: {host}");
    }

}

fn replacements() -> Vec<AssetReplacement> {

    let mut bytes = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgba8(2, 2).write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    let bytes = bytes.into_inner();
    let digest = format!("{:x}", sha2::Sha256::digest(&bytes));
    vec![AssetReplacement::new(12345, AssetKind::Image, Arc::from(bytes), &digest).unwrap()]

}

#[test]
fn catalog_model_routes_keep_native_request_context_and_exact_identity() {

    let bytes: Arc<[u8]> = Arc::from(b"retained model routing fixture".as_slice());
    let payload = Arc::new(Payload {
        asset_id: 63690008,
        sha256: format!("{:x}", Sha256::digest(&bytes)),
        bytes: bytes.clone(),
        mime: "application/octet-stream",
        kind: "Model",
        request_type: None,
    });
    for context in [None, Some(json!("Model")), Some(json!("Avatar")), Some(json!(0))] {

        let mut routes = Routes::new(vec![AssetReplacement { asset_id: 63690008, payload: payload.clone() }]).unwrap();
        let mut body = json!([{"assetId":63690008,"requestId":"source"},{"assetId":777,"requestId":"unrelated","assetType":"Image"}]);
        if let Some(context) = context {
            body[0]["assetType"] = context;
        }
        let original = serde_json::to_vec(&body).unwrap();
        let mut native = Request {
            method: "POST".into(),
            path: "/v1/assets/batch".into(),
            headers: Vec::new(),
            body: original.clone(),
        };
        assert!(routes.rewrite("assetdelivery.roblox.com", &mut native).unwrap().is_empty());
        assert_eq!(native.body, original);
        let response = json!([
            {"requestId":"source","location":"https://t1.rbxcdn.com/catalog-model"},
            {"requestId":"unrelated","location":"https://t1.rbxcdn.com/other"}
        ]);
        routes.batch(&native.body, &serde_json::to_vec(&response).unwrap()).unwrap();
        let served = routes.payload("t1.rbxcdn.com", "/catalog-model").unwrap();
        assert_eq!(served.bytes.as_ref(), bytes.as_ref());
        assert_eq!(served.kind, "Model");
        assert!(routes.payload("t1.rbxcdn.com", "/other").is_none());
        assert!(routes.payload("assetdelivery.roblox.com", "/v1/asset?id=777").is_none());

    }

}

#[test]
fn redirects_preserve_native_types_texturepack_slots_and_request_identities() {

    use std::io::Write;

    let routes =
        Routes::redirects(vec![AssetRedirect::new(100, 200).unwrap(), AssetRedirect::new(200, 300).unwrap()], vec![])
            .unwrap();
    let original = json!([
        {"assetId":100,"requestId":"mesh","assetType":"Mesh","fidelity":1},
        {"assetId":"100","requestId":"normal","assetType":"TexturePack","fidelity":2,"mapIndex":1},
        {"assetId":100,"requestId":"animation","assetType":"Animation","assetVersionId":null},
        {"assetId":200,"requestId":"model","assetType":"Model"},
        {"assetId":777,"requestId":"unrelated","assetType":"Image"}
    ]);
    for encoding in ["identity", "gzip", "zstd"] {

        let bytes = serde_json::to_vec(&original).unwrap();
        let body = match encoding {

            "gzip" => {

                let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
                encoder.write_all(&bytes).unwrap();
                encoder.finish().unwrap()

            }
            "zstd" => zstd::stream::encode_all(bytes.as_slice(), 1).unwrap(),
            _ => bytes,

        };
        let mut native = Request {
            method: "POST".into(),
            path: "/v1/assets/batch".into(),
            headers: vec![("content-encoding".into(), encoding.as_bytes().to_vec()),
                ("content-length".into(), body.len().to_string().into_bytes()),
                ("x-native-fixture".into(), b"preserved".to_vec())],
            body,
        };
        assert_eq!(routes.rewrite("assetdelivery.roblox.com", &mut native).unwrap(), vec![(100,200),(100,200),(100,200),(200,300)]);
        let rewritten: serde_json::Value = serde_json::from_slice(&native.body).unwrap();
        let mut expected = original.clone();
        expected[0]["assetId"] = json!(200);
        expected[1]["assetId"] = json!("200");
        expected[2]["assetId"] = json!(200);
        expected[3]["assetId"] = json!(300);
        assert_eq!(rewritten, expected);
        assert_eq!(native.headers, vec![("x-native-fixture".into(), b"preserved".to_vec())]);

    }
    assert!(routes.assets.is_empty());
    assert_eq!(routes.capture_ids, BTreeSet::from([200,300]));

}

#[test]
fn redirects_fail_atomically_on_version_pins_and_preserve_unselected_requests() {

    assert!(AssetRedirect::new(1, 1).is_err());
    assert!(AssetRedirect::new(0, 2).is_err());
    assert!(Routes::redirects(vec![AssetRedirect::new(1,2).unwrap(), AssetRedirect::new(1,3).unwrap()], vec![]).is_err());
    let routes = Routes::redirects(vec![AssetRedirect::new(100,200).unwrap()], vec![]).unwrap();
    let body = serde_json::to_vec(&json!([
        {"assetId":100,"requestId":"first"},
        {"assetId":100,"requestId":"pinned","assetVersionId":999}
    ]))
    .unwrap();
    let mut native = Request {
        method: "POST".into(),
        path: "/v1/assets/batch".into(),
        headers: Vec::new(),
        body: body.clone(),
    };
    assert!(routes.rewrite("assetdelivery.roblox.com", &mut native).is_err());
    assert_eq!(native.body, body);
    assert!(routes.rewrite("other.roblox.com", &mut native).unwrap().is_empty());
    let mut native = Request {
        method: "GET".into(),
        path: "/v1/asset?id=100&id=777".into(),
        headers: Vec::new(),
        body: Vec::new(),
    };
    assert!(routes.rewrite("assetdelivery.roblox.com", &mut native).unwrap().is_empty());
    assert_eq!(native.path, "/v1/asset?id=100&id=777");
    native.path = "/v1/asset?id=100&version=2".into();
    assert!(routes.rewrite("assetdelivery.roblox.com", &mut native).is_err());
    native.path = "/v1/asset?id=777".into();
    assert!(routes.rewrite("assetdelivery.roblox.com", &mut native).unwrap().is_empty());

}

#[test]
fn batch_decoding_bounds_compressed_expansion_and_rejects_invalid_frames() {

    let oversized = vec![0; max_body + 1];
    let encoded = zstd::stream::encode_all(oversized.as_slice(), 1).unwrap();
    assert!(decoded_body(&encoded, Some(b"zstd")).is_err());
    assert!(decoded_body(&oversized, None).is_err());
    assert!(decoded_body(b"invalid", Some(b"zstd")).is_err());
    assert!(decoded_body(b"invalid", Some(b"gzip")).is_err());
    assert_eq!(decoded_body(b"[]", Some(b" Identity ")).unwrap(), b"[]");

}

#[test]
fn direct_redirects_retain_query_context_and_drop_old_resource_conditionals() {

    let routes = Routes::redirects(vec![AssetRedirect::new(100,200).unwrap()], vec![]).unwrap();
    let mut native = Request {
        method: "GET".into(),
        path: "/v1/asset/?id=100&placeId=123&format=mesh".into(),
        headers: vec![("if-none-match".into(), b"old-hash".to_vec()), ("range".into(), b"bytes=50-60".to_vec()),
            ("x-native-fixture".into(), b"preserved".to_vec())],
        body: Vec::new(),
    };
    assert_eq!(routes.rewrite("assetdelivery.roblox.com", &mut native).unwrap(), vec![(100,200)]);
    let url = Url::parse(&format!("https://assetdelivery.roblox.com{}", native.path)).unwrap();
    assert_eq!(url.query_pairs().collect::<Vec<_>>(), vec![("id".into(),"200".into()),("placeId".into(),"123".into()),("format".into(),"mesh".into())]);
    assert_eq!(native.headers, vec![("x-native-fixture".into(), b"preserved".to_vec())]);
    assert_eq!(routes.capture_id("assetdelivery.roblox.com", &native.path), Some(200));

}

#[tokio::test]
async fn redirected_native_batch_reaches_verified_upstream_and_captures_target_bytes() {

    let (tls, ca) = certificate(false, false).unwrap();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let address = listener.local_addr().unwrap();
    let client = Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .https_only(true)
        .gzip(false)
        .http1_only()
        .resolve("assetdelivery.roblox.com", address)
        .resolve("t1.rbxcdn.com", address)
        .tls_certs_only([reqwest::Certificate::from_pem(ca.as_bytes()).unwrap()])
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    let proxy = AssetProxy::start_redirects(2584360064, vec![AssetRedirect::new(100,200).unwrap()], vec![])
        .await
        .unwrap();
    let shared = Shared {
        appearance: None,
        routes: Mutex::new(Routes::redirects(vec![AssetRedirect::new(100,200).unwrap()], vec![]).unwrap()),
        state: Mutex::new(proxy.state().unwrap()),
        client,
        tls: tls.clone(),
        avatar_probe: std::sync::atomic::AtomicBool::new(false),
        avatar_schema_slots: std::sync::atomic::AtomicUsize::new(0),
        avatar_query: Mutex::new(avatar_transport::QueryProbe::default()),
        inventory: inventory_capture::Capture::default(),
        catalog: avatar_inventory::Catalog::default(),
        guard: Mutex::new(Some(Arc::new(|| Ok(())))),
    };
    proxy.stop().await.unwrap();
    let target_bytes = b"<roblox!\x89\xff\r\n\x1a\noriginal native model fixture".to_vec();
    let expected_bytes = target_bytes.clone();
    let server = tokio::spawn(async move {
        for index in 0..2 {

            let (stream, _) = listener.accept().await.unwrap();
            let mut stream = tls.accept(stream).await.unwrap();
            let native = request(&mut stream, &mut Vec::new()).await.unwrap().unwrap();
            let body = if index == 0 {

                let batch: serde_json::Value = serde_json::from_slice(&native.body).unwrap();
                assert_eq!(native.path, "/v1/assets/batch");
                assert_eq!(batch, json!([{"assetId":200,"requestId":"native","assetType":"Model"}]));
                serde_json::to_vec(&json!([{"requestId":"native","location":"https://t1.rbxcdn.com/target"}])).unwrap()

            } else {

                assert_eq!(native.path, "/target");
                target_bytes.clone()

            };
            stream
                .write_all(
                    format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len())
                        .as_bytes(),
                )
                .await
                .unwrap();
            stream.write_all(&body).await.unwrap();
            stream.shutdown().await.unwrap();

        }
    });
    for index in 0..2 {

        let (mut writer, mut reader) = tokio::io::duplex(4096);
        let (host, native) = if index == 0 {
            (
                "assetdelivery.roblox.com",
                Request {
                    method: "POST".into(),
                    path: "/v1/assets/batch".into(),
                    headers: Vec::new(),
                    body: serde_json::to_vec(&json!([{"assetId":100,"requestId":"native","assetType":"Model"}]))
                        .unwrap(),
                },
            )
        } else {
            (
                "t1.rbxcdn.com",
                Request {
                    method: "GET".into(),
                    path: "/target".into(),
                    headers: Vec::new(),
                    body: Vec::new(),
                },
            )
        };
        forward(&mut writer, &shared, host, native).await.unwrap();
        writer.shutdown().await.unwrap();
        let mut wire = Vec::new();
        reader.read_to_end(&mut wire).await.unwrap();
        if index == 1 {

            let start = wire.windows(4).position(|bytes| bytes == b"\r\n\r\n").unwrap() + 4;
            assert_eq!(&wire[start..], expected_bytes.as_slice());

        }

    }
    timeout(Duration::from_secs(5), server).await.unwrap().unwrap();
    let routes = shared.routes.lock().unwrap();
    assert_eq!(capture_at(&routes, 200).bytes.as_ref(), expected_bytes.as_slice());
    let state = shared.state.lock().unwrap();
    assert_eq!(state.redirected_requests,1);
    assert_eq!(state.redirected_assets[&100].target_id,200);
    assert_eq!(state.redirected_assets[&100].requests,1);
    assert_eq!(state.served_requests,0);
    assert!(!state.full_avatar_verified);

}

#[test]
fn response_identity_controls_cdn_routing_and_conflicts_are_atomic() {

    let mut routes = Routes::new(replacements()).unwrap();
    let request = json!([{"assetId":12345,"requestId":"selected","assetType":"Image"},
        {"assetId":99999,"requestId":"other","assetType":"Image"}]);
    let response = json!([{"requestId":"other","location":"https://t1.rbxcdn.com/other"},
        {"requestId":"selected","location":"https://t1.rbxcdn.com/selected?token=opaque"}]);
    routes
        .batch(&serde_json::to_vec(&request).unwrap(), &serde_json::to_vec(&response).unwrap())
        .unwrap();
    assert!(routes.payload("t1.rbxcdn.com", "/selected?token=different").is_some());
    assert!(routes.payload("t1.rbxcdn.com", "/other").is_none());
    let invalid = json!([{"requestId":"selected","location":"https://t1.rbxcdn.com/new"},
        {"requestId":"selected","location":"https://t1.rbxcdn.com/duplicate"}]);
    assert!(routes.batch(&serde_json::to_vec(&request).unwrap(), &serde_json::to_vec(&invalid).unwrap()).is_err());
    assert_eq!(routes.locations.len(), 1);
    assert!(routes.payload("t1.rbxcdn.com", "/new").is_none());

}

#[test]
fn rejects_foreign_locations_types_duplicate_ids_and_non_asset_connects() {

    let mut routes = Routes::new(replacements()).unwrap();
    for location in [
        "http://t1.rbxcdn.com/a",
        "https://evil.example/a",
        "https://user@t1.rbxcdn.com/a",
        "https://t1.rbxcdn.com:444/a",
        "https://t1.rbxcdn.com/a#fragment",
        "https://a.b.rbxcdn.com/a",
    ] {

        let request = json!([{"assetId":12345,"requestId":"1","assetType":"Image"}]);
        let response = json!([{"requestId":"1","location":location}]);
        assert!(routes.batch(&serde_json::to_vec(&request).unwrap(), &serde_json::to_vec(&response).unwrap()).is_err());
        assert!(routes.locations.is_empty());

    }
    let request = json!([{"assetId":12345,"requestId":"1","assetType":"Mesh"}]);
    assert!(routes.batch(&serde_json::to_vec(&request).unwrap(), b"[]").is_err());
    let mut duplicated = replacements();
    duplicated.extend(replacements());
    assert!(Routes::new(duplicated).is_err());
    for host in [
        "example.com:443",
        "localhost:443",
        "t1.rbxcdn.com:80",
        "rbxcdn.com.evil.example:443",
    ] {
        assert!(connect_host(host).is_err());
    }
    assert!(connect_host("assetdelivery.roblox.com:443").is_ok());
    assert!(connect_host("gamejoin.roblox.com:443").is_ok());
    assert!(routes.payload("assetdelivery.roblox.com", "/v1/asset?id=12345&id=99999").is_none());

}

#[test]
fn connect_host_groups_do_not_retain_arbitrary_subdomains() {

    let mut groups = BTreeMap::new();
    for number in 0..512 {
        for authority in [
            format!("private-{number}.roblox.com:443"),
            format!("private-{number}.rbxcdn.com:443"),
        ] {

            let host = connect_host(&authority).unwrap();
            *groups.entry(host_group(&host)).or_insert(0_u64) += 1;

        }
    }
    assert_eq!(groups, BTreeMap::from([("assets", 512), ("other", 512)]));
    let encoded = serde_json::to_string(&groups).unwrap();
    assert!(!encoded.contains("private-") && !encoded.contains("roblox.com") && !encoded.contains("rbxcdn.com"));
    for (authority, group) in [
        ("avatar.roblox.com:443", "avatar"),
        ("apis.roblox.com:443", "apis"),
        ("users.roblox.com:443", "users"),
        ("thumbnails.roblox.com:443", "thumbnails"),
    ] {
        assert_eq!(host_group(&connect_host(authority).unwrap()), group);
    }

}

#[test]
fn rust_tls_proxy_serves_exact_payload_and_stops_existing_connections() {

    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {

        let replacements = replacements();
        let expected = replacements[0].payload.bytes.clone();
        let proxy = AssetProxy::start(2584360064, replacements).await.unwrap();
        let state = proxy.state().unwrap();
        let address = state.endpoint.strip_prefix("http://").unwrap().to_string();
        let client = Client::builder()
            .no_proxy()
            .proxy(reqwest::Proxy::all(&state.endpoint).unwrap())
            .tls_certs_only([reqwest::Certificate::from_pem(state.ca_pem.as_bytes()).unwrap()])
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap();
        let response = client.get("https://assetdelivery.roblox.com/v1/asset?id=12345").send().await.unwrap();
        assert_eq!(response.status(), 200);
        assert_eq!(response.headers()["content-type"], "image/png");
        assert_eq!(response.bytes().await.unwrap().as_ref(), expected.as_ref());
        let state = proxy.state().unwrap();
        assert_eq!(state.connect_hosts, BTreeMap::from([("assets", 1)]));
        assert_eq!(state.served_requests, 1);
        assert_eq!(state.served_bytes, expected.len() as u64);
        assert_eq!(state.served_assets.len(), 1);
        let delivered = &state.served_assets[&12345];
        assert_eq!(delivered.kind, "Image");
        assert_eq!(delivered.sha256, format!("{:x}", sha2::Sha256::digest(&expected)));
        assert_eq!(delivered.requests, 1);
        assert_eq!(delivered.bytes, expected.len() as u64);
        assert!(!state.native_image_loaded);
        assert!(!state.full_avatar_verified);
        let mut idle = TcpStream::connect(&address).await.unwrap();
        proxy.stop().await.unwrap();
        assert!(TcpStream::connect(&address).await.is_err());
        let closed = timeout(Duration::from_secs(2), idle.read_u8()).await.unwrap();
        assert!(closed.is_err());

    });

}

#[test]
fn partial_requests_are_bounded_and_duplicate_lengths_are_rejected() {

    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        for wire in [
            b"POST /v1/assets/batch HTTP/1.1\r\ncontent-length: 0\r\ncontent-length: 0\r\n\r\n".as_slice(),
            b"POST /v1/assets/batch HTTP/1.1\r\ntransfer-encoding: chunked\r\n\r\n".as_slice(),
            b"POST /v1/assets/batch HTTP/1.1\r\ncontent-length: 12582913\r\n\r\n".as_slice(),
        ] {

            let (mut writer, mut reader) = tokio::io::duplex(1024);
            writer.write_all(wire).await.unwrap();
            let mut pending = Vec::new();
            assert!(request(&mut reader, &mut pending).await.is_err());

        }
    });

}

#[test]
fn fully_renumbered_batches_correlate_by_order_but_mixed_ids_and_shared_urls_are_rejected() {

    let request = json!([{"assetId":12345,"requestId":"10","assetType":"Image"},
        {"assetId":99999,"requestId":"11","assetType":"Image"}]);
    let mut routes = Routes::new(replacements()).unwrap();
    let renumbered = json!([{"requestId":"100","location":"https://t1.rbxcdn.com/selected"},
        {"requestId":"101","location":"https://t1.rbxcdn.com/other"}]);
    routes
        .batch(&serde_json::to_vec(&request).unwrap(), &serde_json::to_vec(&renumbered).unwrap())
        .unwrap();
    assert!(routes.payload("t1.rbxcdn.com", "/selected").is_some());
    assert!(routes.payload("t1.rbxcdn.com", "/other").is_none());
    let mixed = json!([{"requestId":"10","location":"https://t1.rbxcdn.com/new"},
        {"requestId":"100","location":"https://t1.rbxcdn.com/other"}]);
    assert!(routes.batch(&serde_json::to_vec(&request).unwrap(), &serde_json::to_vec(&mixed).unwrap()).is_err());
    assert!(routes.payload("t1.rbxcdn.com", "/new").is_none());
    let shared = json!([{"requestId":"10","location":"https://t1.rbxcdn.com/shared"},
        {"requestId":"11","location":"https://t1.rbxcdn.com/shared"}]);
    assert!(routes.batch(&serde_json::to_vec(&request).unwrap(), &serde_json::to_vec(&shared).unwrap()).is_err());
    assert!(routes.payload("t1.rbxcdn.com", "/shared").is_none());

}

#[test]
fn changed_target_owner_closes_listener_and_keeps_native_acceptance_false() {

    use std::sync::atomic::{AtomicBool, Ordering};

    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {

        let proxy = AssetProxy::start(2584360064, replacements()).await.unwrap();
        let alive = Arc::new(AtomicBool::new(true));
        let current = alive.clone();
        proxy
            .bind(Arc::new(move || if current.load(Ordering::Acquire) { Ok(()) } else { Err("Target changed".into()) }))
            .unwrap();
        let address = proxy.state().unwrap().endpoint.strip_prefix("http://").unwrap().to_string();
        alive.store(false, Ordering::Release);
        timeout(Duration::from_secs(2), async {
            while proxy.state().unwrap().active {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        assert!(TcpStream::connect(&address).await.is_err());
        let state = proxy.state().unwrap();
        assert_eq!(state.error.as_deref(), Some("Target changed"));
        assert!(!state.native_image_loaded);
        assert!(!state.full_avatar_verified);
        proxy.stop().await.unwrap();

    });

}

#[test]
fn replacement_hash_and_served_format_are_checked_before_listening() {

    let payload = replacements();
    let bytes = payload[0].payload.bytes.clone();
    assert!(AssetReplacement::new(12345, AssetKind::Image, bytes.clone(), &"0".repeat(64)).is_err());
    assert!(AssetReplacement::new(0, AssetKind::Image, bytes.clone(), &payload[0].payload.sha256).is_err());
    assert!(AssetReplacement::new(12345, AssetKind::Mesh, bytes, &payload[0].payload.sha256).is_err());
    let mesh: Arc<[u8]> = Arc::from(b"version 4.01\nopaque validated mesh fixture".as_slice());
    let digest = format!("{:x}", sha2::Sha256::digest(&mesh));
    assert!(AssetReplacement::new(15295911948, AssetKind::Mesh, mesh, &digest).is_ok());

}

#[test]
fn session_ca_rollover_preserves_certificate_checks_and_platform_verification() {

    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {

        let first = AssetProxy::start(2584360064, replacements()).await.unwrap();
        let old_ca = first.state().unwrap().ca_pem;
        first.stop().await.unwrap();
        let proxy = AssetProxy::start(2584360064, replacements()).await.unwrap();
        let state = proxy.state().unwrap();
        assert_ne!(old_ca, state.ca_pem);
        let old_client = Client::builder()
            .no_proxy()
            .proxy(reqwest::Proxy::all(&state.endpoint).unwrap())
            .tls_certs_only([reqwest::Certificate::from_pem(old_ca.as_bytes()).unwrap()])
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap();
        assert!(old_client.get("https://assetdelivery.roblox.com/v1/asset?id=12345").send().await.is_err());
        let client = Client::builder()
            .no_proxy()
            .proxy(reqwest::Proxy::all(&state.endpoint).unwrap())
            .add_root_certificate(reqwest::Certificate::from_pem(state.ca_pem.as_bytes()).unwrap())
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap();
        assert_eq!(client.get("https://assetdelivery.roblox.com/v1/asset?id=12345").send().await.unwrap().status(), 200);
        proxy.stop().await.unwrap();

    });

}

#[test]
fn unrelated_named_assets_and_external_locations_do_not_poison_selected_routes() {

    let mut routes = Routes::new(replacements()).unwrap();
    let request = json!([
        {"assetId":12345,"requestId":"selected","assetType":"Image"},
        {"assetName":"builtin-font","requestId":"named","assetType":"Font"},
        {"assetId":99999,"requestId":"unselected","assetType":"Image"}
    ]);
    let response = json!([
        {"requestId":"selected","location":"https://t1.rbxcdn.com/selected"},
        {"requestId":"named","location":"rbxasset://fonts/builtin"},
        {"requestId":"unselected","location":"https://example.com/unselected"}
    ]);
    routes
        .batch(&serde_json::to_vec(&request).unwrap(), &serde_json::to_vec(&response).unwrap())
        .unwrap();
    assert_eq!(routes.locations.len(), 1);
    assert!(routes.payload("t1.rbxcdn.com", "/selected").is_some());
    assert_eq!(routes.owners.len(), 1);
    let malformed = json!([{"assetId":"invalid","requestId":"selected","assetType":"Image"}]);
    assert!(routes.batch(&serde_json::to_vec(&malformed).unwrap(), b"[]").is_err());
    let selected_foreign = json!([{"requestId":"selected","location":"https://example.com/selected"}]);
    assert!(routes.batch(&serde_json::to_vec(&json!([request[0]])).unwrap(),
        &serde_json::to_vec(&selected_foreign).unwrap()).is_err());
    assert_eq!(routes.locations.len(), 1);

}

#[test]
fn startup_connections_leave_capacity_for_native_asset_requests() {

    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {

        let proxy = AssetProxy::start(2584360064, replacements()).await.unwrap();
        let state = proxy.state().unwrap();
        let address = state.endpoint.strip_prefix("http://").unwrap();
        let mut idle = Vec::new();
        for _ in 0..40 {
            idle.push(TcpStream::connect(address).await.unwrap());
        }
        let client = Client::builder()
            .no_proxy()
            .proxy(reqwest::Proxy::all(&state.endpoint).unwrap())
            .tls_certs_only([reqwest::Certificate::from_pem(state.ca_pem.as_bytes()).unwrap()])
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap();
        assert_eq!(client.get("https://assetdelivery.roblox.com/v1/asset?id=12345")
            .send().await.unwrap().status(), 200);
        let state = proxy.state().unwrap();
        assert!(state.connections >= 41);
        assert_eq!(state.served_requests, 1);
        proxy.stop().await.unwrap();
        for mut connection in idle {
            assert!(timeout(Duration::from_secs(2), connection.read_u8()).await.unwrap().is_err());
        }

    });

}

#[test]
fn native_contentdelivery_routes_preserve_resource_query_identity() {

    let mut routes = Routes::new(replacements()).unwrap();
    let request = json!([{"assetId":12345,"requestId":"selected","assetType":"Image"}]);
    let response = json!([{"requestId":"selected","location":"https://contentdelivery.roblox.com/resource?id=12345"}]);
    routes
        .batch(&serde_json::to_vec(&request).unwrap(), &serde_json::to_vec(&response).unwrap())
        .unwrap();
    assert!(routes.payload("contentdelivery.roblox.com", "/resource?id=12345").is_some());
    assert!(routes.payload("contentdelivery.roblox.com", "/resource?id=99999").is_none());
    assert!(connect_host("contentdelivery.roblox.com:443").is_ok());
    assert!(!asset_host("other.roblox.com"));
    assert!(!asset_host("contentdelivery.roblox.com.evil.example"));

}

#[test]
fn large_native_catalog_preserves_selected_routes_and_alias_detection() {

    let mut routes = Routes::new(replacements()).unwrap();
    for batch in 0..20 {

        let request = (0..80)
            .map(|index| json!({"assetId":100000+batch*80+index,
            "requestId":index.to_string(),"assetType":"Mesh"}))
            .collect::<Vec<_>>();
        let response = (0..80)
            .map(|index| json!({"requestId":index.to_string(),
            "location":format!("https://contentdelivery.roblox.com/resource?id={}",100000+batch*80+index)}))
            .collect::<Vec<_>>();
        routes
            .batch(&serde_json::to_vec(&request).unwrap(), &serde_json::to_vec(&response).unwrap())
            .unwrap();

    }
    let request = json!([{"assetId":12345,"requestId":"selected","assetType":"Image"}]);
    let response = json!([{"requestId":"selected","location":"https://contentdelivery.roblox.com/resource?id=12345"}]);
    routes
        .batch(&serde_json::to_vec(&request).unwrap(), &serde_json::to_vec(&response).unwrap())
        .unwrap();
    assert_eq!(routes.owners.len(), 1601);
    assert_eq!(routes.locations.len(), 1);
    assert!(routes.payload("contentdelivery.roblox.com", "/resource?id=12345").is_some());
    let alias = json!([{"requestId":"selected","location":"https://contentdelivery.roblox.com/resource?id=100000"}]);
    assert!(routes.batch(&serde_json::to_vec(&request).unwrap(), &serde_json::to_vec(&alias).unwrap()).is_err());
    assert!(cdn_url(&format!("https://t1.rbxcdn.com/{}", "a".repeat(4096))).is_err());

}

#[test]
fn large_native_batches_keep_selected_routes_when_unselected_ids_share_a_cdn_location() {

    let mut routes = Routes::capture(vec![12345]).unwrap();
    let mut request = (0..512)
        .map(|index| json!({"assetId":100000+index,"requestId":index.to_string(),"assetType":"TexturePack"}))
        .collect::<Vec<_>>();
    let mut response = (0..512)
        .map(|index| json!({"requestId":index.to_string(),"location":"https://t1.rbxcdn.com/shared_native"}))
        .collect::<Vec<_>>();
    request.push(json!({"assetId":12345,"requestId":"selected","assetType":"Model"}));
    response.push(json!({"requestId":"selected","location":"https://t1.rbxcdn.com/selected"}));
    let request = serde_json::to_vec(&request).unwrap();
    let response = serde_json::to_vec(&response).unwrap();
    routes.batch(&request, &response).unwrap();
    assert_eq!(routes.capture_id("t1.rbxcdn.com", "/selected"), Some(12345));
    assert_eq!(routes.capture_id("t1.rbxcdn.com", "/shared_native"), None);
    assert_eq!(routes.owners.len(), 2);
    assert!(routes.blocked_capture_ids.is_empty());
    routes.batch(&request, &response).unwrap();
    assert_eq!(routes.owners.len(), 2);

    let mut routes = Routes::new(replacements()).unwrap();
    let request: serde_json::Value = serde_json::from_slice(&request).unwrap();
    let mut request = request.as_array().unwrap().clone();
    request.last_mut().unwrap()["assetType"] = json!("Image");
    routes.batch(&serde_json::to_vec(&request).unwrap(), &response).unwrap();
    assert!(routes.payload("t1.rbxcdn.com", "/selected").is_some());
    assert!(routes.payload("t1.rbxcdn.com", "/shared_native").is_none());
    let selected_alias = json!([{"requestId":"selected","location":"https://t1.rbxcdn.com/shared_native"}]);
    assert!(routes.batch(&serde_json::to_vec(&json!([request.last().unwrap()])).unwrap(),
        &serde_json::to_vec(&selected_alias).unwrap()).is_err());
    assert!(routes.payload("t1.rbxcdn.com", "/shared_native").is_none());

}

#[test]
fn native_batch_redirects_support_large_requests_and_reject_overflow_atomically() {

    let routes = Routes::redirects(vec![AssetRedirect::new(100, 200).unwrap()], vec![777]).unwrap();
    assert_eq!(routes.capture_ids, BTreeSet::from([200, 777]));
    assert!(Routes::redirects(vec![AssetRedirect::new(100,200).unwrap()], vec![0]).is_err());
    assert!(Routes::redirects(vec![AssetRedirect::new(100,200).unwrap()], vec![777,777]).is_err());
    assert!(Routes::redirects(vec![AssetRedirect::new(100,200).unwrap()], (1000..1128).collect()).is_err());
    let mut entries = (0..512)
        .map(|index| json!({"assetId":1000+index,"requestId":index.to_string(),"assetType":"TexturePack"}))
        .collect::<Vec<_>>();
    entries[400]["assetId"] = json!(100);
    let mut request = Request {
        method: "POST".into(),
        path: "/v1/assets/batch".into(),
        headers: Vec::new(),
        body: serde_json::to_vec(&entries).unwrap(),
    };
    assert_eq!(routes.rewrite("assetdelivery.roblox.com", &mut request).unwrap(), vec![(100, 200)]);
    entries[400]["assetId"] = json!(200);
    assert_eq!(serde_json::from_slice::<serde_json::Value>(&request.body).unwrap(), json!(entries));
    entries.resize(max_routes + 1, json!({"assetId":100,"requestId":"overflow"}));
    request.body = serde_json::to_vec(&entries).unwrap();
    let original = request.body.clone();
    assert!(routes.rewrite("assetdelivery.roblox.com", &mut request).is_err());
    assert_eq!(request.body, original);
    let mut capture = Routes::capture(vec![100]).unwrap();
    assert!(capture.batch(&request.body, b"[]").is_err());
    assert!(capture.owners.is_empty());
    assert!(capture.batch(&vec![b' '; max_body + 1], b"[]").is_err());

}

#[test]
fn a_later_alias_blocks_an_already_published_selected_location() {

    let mut routes = Routes::new(replacements()).unwrap();
    let selected = json!([{"assetId":12345,"requestId":"selected","assetType":"Image"}]);
    let location = "https://contentdelivery.roblox.com/shared";
    let response = json!([{"requestId":"selected","location":location}]);
    routes
        .batch(&serde_json::to_vec(&selected).unwrap(), &serde_json::to_vec(&response).unwrap())
        .unwrap();
    assert!(routes.payload("contentdelivery.roblox.com", "/shared").is_some());
    let other = json!([{"assetId":99999,"requestId":"other","assetType":"Image"}]);
    let response = json!([{"requestId":"other","location":location}]);
    let error = routes
        .batch(&serde_json::to_vec(&other).unwrap(), &serde_json::to_vec(&response).unwrap())
        .unwrap_err();
    assert!(error.contains("12345") && error.contains("99999"));
    assert!(routes.payload("contentdelivery.roblox.com", "/shared").is_none());
    assert!(routes.batch(&serde_json::to_vec(&other).unwrap(), &serde_json::to_vec(&response).unwrap()).is_err());

}

fn original_asset(id: u64, bytes: Arc<[u8]>) -> CapturedAsset {

    CapturedAsset {
        asset_id: id,
        variant: String::new(),
        mime: "application/octet-stream".into(),
        encoding: "identity".into(),
        sha256: format!("{:x}", Sha256::digest(&bytes)),
        bytes,
        requests: 1,
    }

}

fn capture_at(routes: &Routes, id: u64) -> &CapturedAsset {

    routes.captured.values().find(|asset| asset.asset_id == id).unwrap()

}

fn capture_route(routes: &mut Routes, id: u64, path: &str) {

    let request = serde_json::to_vec(&json!([{"assetId":id,"requestId":"selected","assetType":"Image"}])).unwrap();
    let response =
        serde_json::to_vec(&json!([{"requestId":"selected","location":format!("https://t1.rbxcdn.com{path}")}]))
            .unwrap();
    routes.batch(&request, &response).unwrap();

}

#[test]
fn original_capture_requires_exact_ids_and_preserves_response_bytes() {

    for ids in [vec![], vec![0], vec![1, 1], vec![9_007_199_254_740_992], vec![1; 129]] {
        assert!(Routes::capture(ids).is_err());
    }
    let mut routes = Routes::capture(vec![12345]).unwrap();
    capture_route(&mut routes, 12345, "/original?token=private");
    assert!(routes.payload("t1.rbxcdn.com", "/original").is_none());
    assert_eq!(routes.capture_id("t1.rbxcdn.com", "/original?token=changed"), Some(12345));
    assert_eq!(routes.capture_id("t1.rbxcdn.com", "/unrelated"), None);
    assert_eq!(routes.capture_id("assetdelivery.roblox.com", "/v2/assetId/12345"), None);
    let bytes: Arc<[u8]> = Arc::from(b"native original bytes".as_slice());
    let hash = format!("{:x}", Sha256::digest(&bytes));
    routes.record("t1.rbxcdn.com", "/original", original_asset(12345, bytes.clone())).unwrap();
    routes.record("t1.rbxcdn.com", "/original", original_asset(12345, bytes.clone())).unwrap();
    let asset = capture_at(&routes, 12345);
    assert_eq!(asset.asset_id, 12345);
    assert_eq!(asset.bytes.as_ref(), bytes.as_ref());
    assert_eq!(asset.sha256, hash);
    assert_eq!(asset.requests, 2);
    assert_eq!(routes.captured_bytes, bytes.len());
    assert!(routes.record("t1.rbxcdn.com", "/original", original_asset(99999, bytes)).is_err());

}

#[test]
fn original_capture_keeps_distinct_locations_and_encodings_without_accepting_changed_variant_bytes() {

    let mut routes = Routes::capture(vec![12345]).unwrap();
    capture_route(&mut routes, 12345, "/binary");
    capture_route(&mut routes, 12345, "/xml");
    let binary: Arc<[u8]> = Arc::from(b"binary model".as_slice());
    let xml: Arc<[u8]> = Arc::from(b"xml model".as_slice());
    routes.record("t1.rbxcdn.com", "/binary", original_asset(12345, binary.clone())).unwrap();
    routes.record("t1.rbxcdn.com", "/xml", original_asset(12345, xml.clone())).unwrap();
    assert_eq!(routes.captured.len(), 2);
    assert_eq!(routes.captured_bytes, binary.len() + xml.len());
    routes
        .record("t1.rbxcdn.com", "/binary?token=changed", original_asset(12345, binary.clone()))
        .unwrap();
    assert_eq!(routes.captured.len(), 2);
    let mut compressed = original_asset(12345, Arc::from(b"compressed binary model".as_slice()));
    compressed.encoding = "gzip".into();
    routes.record("t1.rbxcdn.com", "/binary", compressed).unwrap();
    assert_eq!(routes.captured.len(), 3);
    assert!(routes.captured.values().all(|asset| asset.variant.len() == 64));
    assert_eq!(routes.captured.values().filter(|asset| asset.encoding == "identity")
        .map(|asset| asset.requests).sum::<u64>(), 3);
    let mut invalid_metadata = original_asset(12345, binary.clone());
    invalid_metadata.encoding = "x".repeat(33);
    assert!(routes.record("t1.rbxcdn.com", "/binary", invalid_metadata).is_err());
    assert_eq!(routes.captured.len(), 3);
    assert!(routes.record("t1.rbxcdn.com", "/binary", original_asset(12345, xml)).is_err());
    assert!(routes.captured.is_empty());
    assert_eq!(routes.captured_bytes, 0);
    assert!(routes.blocked_capture_ids.contains(&12345));
    assert!(routes.record("t1.rbxcdn.com", "/xml", original_asset(12345, binary)).is_err());

}

#[test]
fn original_capture_invalidates_aliases_changed_bodies_and_late_results() {

    let mut routes = Routes::capture(vec![12345]).unwrap();
    capture_route(&mut routes, 12345, "/original");
    let original: Arc<[u8]> = Arc::from(b"original".as_slice());
    routes.record("t1.rbxcdn.com", "/original", original_asset(12345, original.clone())).unwrap();
    let request = serde_json::to_vec(&json!([{"assetId":99999,"requestId":"other","assetType":"Image"}])).unwrap();
    let response =
        serde_json::to_vec(&json!([{"requestId":"other","location":"https://t1.rbxcdn.com/original"}])).unwrap();
    assert!(routes.batch(&request, &response).is_err());
    assert_eq!(routes.capture_id("t1.rbxcdn.com", "/original"), None);
    assert!(routes.captured.is_empty());
    assert_eq!(routes.captured_bytes, 0);
    assert!(routes.record("t1.rbxcdn.com", "/original", original_asset(12345, original.clone())).is_err());
    capture_route(&mut routes, 12345, "/new");
    assert_eq!(routes.capture_id("t1.rbxcdn.com", "/new"), None);
    let mut routes = Routes::capture(vec![12345]).unwrap();
    capture_route(&mut routes, 12345, "/original");
    routes.record("t1.rbxcdn.com", "/original", original_asset(12345, original)).unwrap();
    assert!(routes.record("t1.rbxcdn.com", "/original", original_asset(12345, Arc::from(b"changed".as_slice()))).is_err());
    assert!(routes.captured.is_empty());
    assert_eq!(routes.captured_bytes, 0);
    assert_eq!(routes.capture_id("t1.rbxcdn.com", "/original"), None);

}

#[test]
fn original_capture_bounds_each_body_and_total_retention() {

    let mut routes = Routes::capture(vec![1, 2, 3, 4]).unwrap();
    for id in 1..=4 {
        capture_route(&mut routes, id, &format!("/asset_{id}"));
    }
    assert!(routes.record("t1.rbxcdn.com", "/asset_1", original_asset(1, Arc::from([]))).is_err());
    let too_large: Arc<[u8]> = Arc::from(vec![0; max_capture_body + 1]);
    assert!(routes.record("t1.rbxcdn.com", "/asset_1", original_asset(1, too_large)).is_err());
    let bytes: Arc<[u8]> = Arc::from(vec![0; max_capture_body]);
    for id in 1..=3 {
        routes.record("t1.rbxcdn.com", &format!("/asset_{id}"), original_asset(id, bytes.clone())).unwrap();
    }
    assert_eq!(routes.captured_bytes, max_body);
    assert!(routes.record("t1.rbxcdn.com", "/asset_4", original_asset(4, Arc::from([1]))).is_err());
    assert_eq!(routes.captured.len(), 3);
    assert_eq!(routes.captured_bytes, max_body);

}

#[tokio::test]
async fn original_capture_is_guarded_and_has_no_replacement_routes() {

    use std::sync::atomic::{AtomicBool, Ordering};

    assert!(AssetProxy::start_capture(8577118279, vec![12345], Arc::new(|| Err("owner changed".into()))).await.is_err());
    let valid = Arc::new(AtomicBool::new(true));
    let owner = valid.clone();
    let proxy = AssetProxy::start_capture(
        8577118279,
        vec![12345],
        Arc::new(move || {
            if owner.load(Ordering::Acquire) {
                Ok(())
            } else {
                Err("owner changed".into())
            }
        }),
    )
    .await
    .unwrap();
    assert!(proxy.shared.routes.lock().unwrap().assets.is_empty());
    assert!(proxy.captured().unwrap().is_empty());
    assert_eq!(proxy.state().unwrap().served_requests, 0);
    valid.store(false, Ordering::Release);
    assert!(proxy.captured().is_err());
    proxy.stop().await.unwrap();

}

#[tokio::test]
async fn original_capture_forwards_tls_bytes_and_rejects_changed_bodies() {

    use std::io::Write;
    use std::sync::atomic::{AtomicBool, Ordering};

    let (tls, ca) = certificate(false, false).unwrap();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let address = listener.local_addr().unwrap();
    let client = Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .https_only(true)
        .gzip(false)
        .http1_only()
        .resolve("assetdelivery.roblox.com", address)
        .resolve("t1.rbxcdn.com", address)
        .tls_certs_only([reqwest::Certificate::from_pem(ca.as_bytes()).unwrap()])
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    let proxy = AssetProxy::start_capture(8577118279, vec![12345], Arc::new(|| Ok(()))).await.unwrap();
    let alive = Arc::new(AtomicBool::new(true));
    let owner = alive.clone();
    let shared = Shared {
        appearance: None,
        routes: Mutex::new(Routes::capture(vec![12345]).unwrap()),
        state: Mutex::new(proxy.state().unwrap()),
        client,
        tls: tls.clone(),
        avatar_probe: std::sync::atomic::AtomicBool::new(false),
        avatar_schema_slots: std::sync::atomic::AtomicUsize::new(0),
        avatar_query: Mutex::new(avatar_transport::QueryProbe::default()),
        inventory: inventory_capture::Capture::default(),
        catalog: avatar_inventory::Catalog::default(),
        guard: Mutex::new(Some(Arc::new(move || {
            if owner.load(Ordering::Acquire) {
                Ok(())
            } else {
                Err("owner changed".into())
            }
        }))),
    };
    proxy.stop().await.unwrap();
    let batch = serde_json::to_vec(&json!([
        {"requestId":"1","location":"https://t1.rbxcdn.com/original"},
        {"requestId":"2","location":"https://t1.rbxcdn.com/other"},
    ]))
    .unwrap();
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(&replacements()[0].payload.bytes).unwrap();
    let original = encoder.finish().unwrap();
    let changed = b"changed original body".to_vec();
    let requests = [
        ("POST", "/v1/assets/batch", batch.clone(), "application/json", ""),
        ("GET", "/original", original.clone(), "image/png", "content-encoding: gzip\r\n"),
        ("GET", "/other", b"unselected body".to_vec(), "application/octet-stream", ""),
        ("GET", "/original", changed.clone(), "image/png", "content-encoding: gzip\r\n"),
        ("GET", "/original", original.clone(), "image/png", "content-encoding: gzip\r\n"),
    ];
    let responses = requests.clone();
    let server = tokio::spawn(async move {
        for (method, path, body, mime, extra) in responses {

            let (stream, _) = listener.accept().await.unwrap();
            let mut stream = tls.accept(stream).await.unwrap();
            let native = request(&mut stream, &mut Vec::new()).await.unwrap().unwrap();
            assert_eq!((native.method.as_str(), native.path.as_str()), (method, path));
            let header = format!("HTTP/1.1 200 OK\r\ncontent-type: {mime}\r\n{extra}content-length: {}\r\nconnection: close\r\n\r\n", body.len());
            stream.write_all(header.as_bytes()).await.unwrap();
            stream.write_all(&body).await.unwrap();
            stream.shutdown().await.unwrap();

        }
    });
    for (index, (method, path, expected, _, extra)) in requests.into_iter().enumerate() {

        let body = if method == "POST" {
            serde_json::to_vec(&json!([
                {"assetId":12345,"requestId":"1","assetType":"Image"},
                {"assetId":99999,"requestId":"2","assetType":"Image"},
            ]))
            .unwrap()
        } else {
            Vec::new()
        };
        let host = if method == "POST" {
            "assetdelivery.roblox.com"
        } else {
            "t1.rbxcdn.com"
        };
        let (mut writer, mut reader) = tokio::io::duplex(1024 * 1024);
        forward(
            &mut writer,
            &shared,
            host,
            Request {
                method: method.into(),
                path: path.into(),
                headers: Vec::new(),
                body,
            },
        )
        .await
        .unwrap();
        writer.shutdown().await.unwrap();
        let mut wire = Vec::new();
        reader.read_to_end(&mut wire).await.unwrap();
        let body_start = wire.windows(4).position(|bytes| bytes == b"\r\n\r\n").unwrap() + 4;
        assert_eq!(&wire[body_start..], expected.as_slice());
        assert!(wire.starts_with(b"HTTP/1.1 200 Upstream\r\n"));
        if !extra.is_empty() {
            assert!(String::from_utf8_lossy(&wire[..body_start]).contains(extra));
        }
        let routes = shared.routes.lock().unwrap();
        if index == 1 || index == 2 {

            assert_eq!(routes.captured.len(), 1);
            assert_eq!(capture_at(&routes, 12345).bytes.as_ref(), original.as_slice());
            assert_eq!(capture_at(&routes, 12345).sha256, format!("{:x}", Sha256::digest(&original)));

        } else {
            assert!(routes.captured.is_empty());
        }

    }
    timeout(Duration::from_secs(5), server).await.unwrap().unwrap();
    let state = shared.state.lock().unwrap();
    assert_eq!(state.served_requests, 0);
    assert_eq!(state.error.as_deref(), Some("Asset capture body changed for its resource variant"));
    drop(state);
    alive.store(false, Ordering::Release);
    let (mut writer, _) = tokio::io::duplex(1024);
    assert!(forward(&mut writer, &shared, "t1.rbxcdn.com", Request {
        method: "GET".into(), path: "/original".into(), headers: Vec::new(), body: Vec::new(),
    }).await.is_err());

}

#[tokio::test]
async fn upstream_streams_large_bodies_and_preserves_http_framing() {

    use std::io::Write;
    use tokio::sync::Notify;

    let large = vec![0xa7; max_body + 17];
    let captured = vec![0x39; max_capture_body + 1];
    let mut chunked = format!("{:x}\r\n", captured.len()).into_bytes();
    chunked.extend_from_slice(&captured);
    chunked.extend_from_slice(b"\r\n0\r\n\r\n");
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(b"original encoded resource").unwrap();
    let encoded = encoder.finish().unwrap();
    let cases = vec![
        ("GET", "/large", 200, format!("content-length: {}\r\n", large.len()), large.clone(), Some(large)),
        ("GET", "/v1/asset?id=12345", 200, "transfer-encoding: chunked\r\n".into(), chunked, Some(captured)),
        ("HEAD", "/large", 200, format!("content-length: {}\r\n", max_body + 100), vec![], Some(vec![])),
        ("GET", "/cached", 304, "content-length: 700\r\n".into(), vec![], Some(vec![])),
        ("GET", "/empty", 204, String::new(), vec![], Some(vec![])),
        ("GET", "/v1/asset?id=12345", 206, "content-range: bytes 0-3/100\r\ncontent-length: 4\r\n".into(), b"part".to_vec(), Some(b"part".to_vec())),
        ("GET", "/encoded", 200, "content-encoding: gzip\r\n".into(), encoded.clone(), Some(encoded)),
        ("POST", "/v1/assets/batch", 200, format!("content-length: {}\r\n", max_body + 1), vec![], None),
    ];
    let (tls, ca) = certificate(false, false).unwrap();
    let upstream = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let client = Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .https_only(true)
        .gzip(false)
        .http1_only()
        .resolve("assetdelivery.roblox.com", upstream.local_addr().unwrap())
        .tls_certs_only([reqwest::Certificate::from_pem(ca.as_bytes()).unwrap()])
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap();
    let proxy = AssetProxy::start_capture(8577118279, vec![12345], Arc::new(|| Ok(()))).await.unwrap();
    let shared = Arc::new(Shared {
        appearance: None,
        routes: Mutex::new(Routes::capture(vec![12345]).unwrap()),
        state: Mutex::new(proxy.state().unwrap()),
        client,
        tls: tls.clone(),
        avatar_probe: std::sync::atomic::AtomicBool::new(false),
        avatar_schema_slots: std::sync::atomic::AtomicUsize::new(0),
        avatar_query: Mutex::new(avatar_transport::QueryProbe::default()),
        inventory: inventory_capture::Capture::default(),
        catalog: avatar_inventory::Catalog::default(),
        guard: Mutex::new(None),
    });
    proxy.stop().await.unwrap();
    let release = Arc::new(Notify::new());
    let ready = release.clone();
    let responses = cases.clone();
    let server = tokio::spawn(async move {
        for (index, (method, path, status, headers, body, _)) in responses.into_iter().enumerate() {

            let (stream, _) = upstream.accept().await.unwrap();
            let mut stream = tls.accept(stream).await.unwrap();
            let native = request(&mut stream, &mut Vec::new()).await.unwrap().unwrap();
            assert_eq!((native.method.as_str(), native.path.as_str()), (method, path));
            let headers = format!("HTTP/1.1 {status} Fixture\r\n{headers}connection: close, x-local-only\r\nx-local-only: hidden\r\ncontent-type: application/octet-stream\r\n\r\n");
            stream.write_all(headers.as_bytes()).await.unwrap();
            if index == 0 {

                stream.write_all(&body[..1]).await.unwrap();
                stream.flush().await.unwrap();
                timeout(Duration::from_secs(10), ready.notified()).await.unwrap();
                stream.write_all(&body[1..]).await.unwrap();

            } else {
                stream.write_all(&body).await.unwrap();
            }
            stream.shutdown().await.unwrap();

        }
    });
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let count = cases.len();
    let owner = shared.clone();
    let relay = tokio::spawn(async move {

        let mut results = Vec::new();
        for _ in 0..count {

            let (mut stream, _) = listener.accept().await.unwrap();
            let native = request(&mut stream, &mut Vec::new()).await.unwrap().unwrap();
            results.push(forward(&mut stream, &owner, "assetdelivery.roblox.com", native).await);
            stream.shutdown().await.unwrap();

        }
        results

    });
    let client = Client::builder()
        .no_proxy()
        .gzip(false)
        .http1_only()
        .pool_max_idle_per_host(0)
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap();
    for (index, (method, path, status, _, _, expected)) in cases.into_iter().enumerate() {

        let method = Method::from_bytes(method.as_bytes()).unwrap();
        let response = client.request(method, format!("{endpoint}{path}")).body("[]").send().await;
        let Some(expected) = expected else {

            assert!(response.is_err());
            continue;

        };
        let mut response = response.unwrap();
        assert_eq!(response.status().as_u16(), status);
        assert!(!response.headers().contains_key("x-local-only"));
        if index == 2 {
            assert_eq!(response.headers()["content-length"], (max_body + 100).to_string());
        }
        if index == 2 || matches!(status, 204 | 304) {
            assert!(!response.headers().contains_key("transfer-encoding"));
        }
        if index == 6 {
            assert_eq!(response.headers()["content-encoding"], "gzip");
        }
        let mut received = Vec::new();
        if index == 0 {

            received.extend_from_slice(&response.chunk().await.unwrap().unwrap());
            assert_eq!(received, expected[..1]);
            release.notify_one();

        }
        while let Some(chunk) = response.chunk().await.unwrap() {
            received.extend_from_slice(&chunk);
        }
        assert_eq!(received, expected);

    }
    timeout(Duration::from_secs(10), server).await.unwrap().unwrap();
    let results = timeout(Duration::from_secs(10), relay).await.unwrap().unwrap();
    assert!(results[..7].iter().all(Result::is_ok), "{results:?}");
    assert_eq!(results[7], Err("Asset response exceeds its bound".into()));
    assert!(shared.routes.lock().unwrap().captured.is_empty());
    assert_eq!(shared.state.lock().unwrap().error.as_deref(), Some("Asset capture body exceeds its bound"));

}
