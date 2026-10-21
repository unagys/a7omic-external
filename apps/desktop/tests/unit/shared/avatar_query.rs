use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

fn request(user_id: u64) -> Request {

    Request {
        method: "GET".into(),
        path: format!("/v2/avatar/avatar-fetch/fixture?before=%2B+a&&userId={user_id}&empty=&after=%2f"),
        headers: vec![("if-none-match".into(), b"old".to_vec()), ("if-match".into(), b"old".to_vec()),
            ("if-range".into(), b"old".to_vec()), ("range".into(), b"bytes=0-1".to_vec()),
            ("cookie".into(), b"fixture=secret".to_vec())],
        body: Vec::new(),
    }

}

fn observe(query: &AvatarQuery, user_id: u64) {

    let trace = query.prepare("avatar.roblox.com", &mut request(user_id)).unwrap().unwrap();
    query.finish(trace, 200).unwrap();

}

#[test]
fn source_binding_and_phase_changes_preserve_identity_and_cancel_stale_work() {

    let query = AvatarQuery::new(2584360064).unwrap();
    assert!(query.restore().is_err());
    assert!(query.arm(8577118279, Arc::new(|| Ok(()))).is_err());
    observe(&query, 8577118279);
    let old = query.prepare("avatar.roblox.com", &mut request(8577118279)).unwrap().unwrap();
    let alive = Arc::new(AtomicBool::new(true));
    let guard = alive.clone();
    query
        .arm(
            8577118279,
            Arc::new(move || if guard.load(Ordering::Acquire) { Ok(()) } else { Err("source revoked".into()) }),
        )
        .unwrap();
    assert!(query.check(old).is_err());
    let mut target = request(8577118279);
    let target_trace = query.prepare("avatar.roblox.com", &mut target).unwrap().unwrap();
    assert_eq!(target.path, "/v2/avatar/avatar-fetch/fixture?before=%2B+a&&userId=2584360064&empty=&after=%2f");
    assert!(query.arm(123, Arc::new(|| Ok(()))).is_err());
    query.restore().unwrap();
    assert!(query.check(target_trace).is_err());
    let mut original = request(8577118279);
    let trace = query.prepare("avatar.roblox.com", &mut original).unwrap().unwrap();
    assert_eq!(original.path, request(8577118279).path);
    assert!(!original.headers.iter().any(|(name, _)| name == "if-none-match"));
    query.finish(trace, 200).unwrap();
    assert_eq!(query.state().unwrap().original_responses, 1);
    alive.store(false, Ordering::Release);
    assert!(query.prepare("avatar.roblox.com", &mut request(8577118279)).is_err());
    assert!(query.restore().is_err());
    assert!(query.arm(8577118279, Arc::new(|| Ok(()))).is_err());

}

#[test]
fn source_observations_are_bounded_and_never_retain_paths_headers_or_bodies() {

    let query = AvatarQuery::new(2584360064).unwrap();
    for user_id in 1..=64 {
        observe(&query, user_id);
    }
    assert_eq!(query.state.lock().unwrap().candidates.len(), 32);
    assert!(query.arm(1, Arc::new(|| Ok(()))).is_err());
    query.arm(64, Arc::new(|| Ok(()))).unwrap();
    for path in [
        "/v2/avatar/avatar-fetch/fixture?userId=64&USERID=3",
        "/v2/avatar/avatar-fetch/fixture?user%49d=64",
        "/v2/avatar/avatar-fetch/fixture?userId=064",
        "/v2/avatar/avatar-fetch/fixture?userId=64#private",
    ] {

        let mut native = request(64);
        native.path = path.into();
        assert!(query.prepare("avatar.roblox.com", &mut native).is_err());

    }
    let mut write = request(64);
    write.method = "POST".into();
    assert!(query.prepare("avatar.roblox.com", &mut write).is_err());
    assert!(query.prepare("sub.avatar.roblox.com", &mut request(64)).unwrap().is_none());
    let retained = serde_json::to_string(&query.state().unwrap()).unwrap();
    assert!(!retained.contains("fixture") && !retained.contains("cookie") && !retained.contains("secret"));
    assert!(!query.state().unwrap().full_avatar_verified);

}

#[tokio::test]
async fn weak_phase_control_reuses_the_bound_source_and_cannot_keep_a_closed_proxy_alive() {

    let proxy = AssetProxy::start_appearance(2584360064, Arc::new(|| Ok(()))).await.unwrap();
    let control = proxy.appearance_control().unwrap();
    assert!(!control.source_seen(8577118279).unwrap());
    observe(proxy.shared.appearance.as_ref().unwrap(), 8577118279);
    assert!(control.source_seen(8577118279).unwrap());
    assert!(control.set_target(true).is_err());
    proxy.arm_appearance(8577118279, Arc::new(|| Ok(()))).unwrap();
    assert!(matches!(control.set_target(false).unwrap().phase, QueryPhase::Original));
    assert!(matches!(control.set_target(true).unwrap().phase, QueryPhase::Target));
    assert_eq!(control.state().unwrap().source_user_id, Some(8577118279));
    proxy.stop().await.unwrap();
    assert!(control.set_target(false).is_err());
    assert!(control.state().is_err());

}

#[tokio::test]
async fn production_tls_query_applies_and_restores_exact_user_field() {

    let (tls, ca) = certificate(true, false).unwrap();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let client = Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .https_only(true)
        .http1_only()
        .gzip(false)
        .resolve("avatar.roblox.com", listener.local_addr().unwrap())
        .tls_certs_only([reqwest::Certificate::from_pem(ca.as_bytes()).unwrap()])
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    let proxy = AssetProxy::start_appearance(2584360064, Arc::new(|| Ok(()))).await.unwrap();
    assert!(!inspect_host(&proxy.shared, "assetdelivery.roblox.com"));
    assert!(!inspect_host(&proxy.shared, "t0.rbxcdn.com"));
    assert!(inspect_host(&proxy.shared, "avatar.roblox.com"));
    let shared = Shared {
        routes: Mutex::new(Routes::default()),
        state: Mutex::new(proxy.state().unwrap()),
        client,
        tls: tls.clone(),
        guard: Mutex::new(Some(Arc::new(|| Ok(())))),
        appearance: proxy.shared.appearance.clone(),
        avatar_probe: AtomicBool::new(false),
        avatar_schema_slots: std::sync::atomic::AtomicUsize::new(0),
        avatar_query: Mutex::new(avatar_transport::QueryProbe::default()),
        inventory: inventory_capture::Capture::default(),
        catalog: avatar_inventory::Catalog::default(),
    };
    let server = tokio::spawn(async move {
        for (index, user) in [8577118279, 2584360064, 8577118279].into_iter().enumerate() {

            let (stream, _) = listener.accept().await.unwrap();
            let mut stream = tls.accept(stream).await.unwrap();
            let received = super::super::request(&mut stream, &mut Vec::new()).await.unwrap().unwrap();
            assert_eq!(received.path, request(user).path);
            assert!(received.headers.iter().any(|(name, value)| name == "cookie" && value == b"fixture=secret"));
            if index > 0 {
                assert!(!received.headers.iter().any(|(name, _)| matches!(name.as_str(), "if-none-match" | "if-match" | "if-range" | "range")));
            }
            stream
                .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\netag: old\r\nconnection: close\r\n\r\n{}")
                .await
                .unwrap();
            stream.shutdown().await.unwrap();

        }
    });
    for index in 0..3 {

        if index == 1 {
            proxy.arm_appearance(8577118279, Arc::new(|| Ok(()))).unwrap();
        } else if index == 2 {
            proxy.restore_appearance().unwrap();
        }
        let (mut writer, mut reader) = tokio::io::duplex(4096);
        forward(&mut writer, &shared, "avatar.roblox.com", request(8577118279)).await.unwrap();
        writer.shutdown().await.unwrap();
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await.unwrap();
        assert!(bytes.ends_with(b"{}"));
        if index > 0 {

            let wire = String::from_utf8(bytes).unwrap();
            assert!(wire.contains("cache-control: no-store"));
            assert!(!wire.contains("etag:"));

        }

    }
    timeout(Duration::from_secs(5), server).await.unwrap().unwrap();
    let state = proxy.state().unwrap();
    let appearance = state.appearance.unwrap();
    assert_eq!(appearance.source_responses, 1);
    assert_eq!(appearance.target_responses, 1);
    assert_eq!(appearance.original_responses, 1);
    assert!(!appearance.full_avatar_verified && !state.full_avatar_verified);
    assert!(shared.routes.lock().unwrap().owners.is_empty());
    proxy.stop().await.unwrap();

}

#[tokio::test]
async fn late_upstream_200_is_rejected_before_any_native_response_headers() {

    for restoring in [false, true] {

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
        let proxy = AssetProxy::start_appearance(2584360064, Arc::new(|| Ok(()))).await.unwrap();
        observe(proxy.shared.appearance.as_ref().unwrap(), 8577118279);
        if restoring {
            proxy.arm_appearance(8577118279, Arc::new(|| Ok(()))).unwrap();
        }
        let shared = Arc::new(Shared {
            routes: Mutex::new(Routes::default()),
            state: Mutex::new(proxy.state().unwrap()),
            client,
            tls: tls.clone(),
            guard: Mutex::new(Some(Arc::new(|| Ok(())))),
            appearance: proxy.shared.appearance.clone(),
            avatar_probe: AtomicBool::new(false),
            avatar_schema_slots: std::sync::atomic::AtomicUsize::new(0),
            avatar_query: Mutex::new(avatar_transport::QueryProbe::default()),
            inventory: inventory_capture::Capture::default(),
            catalog: avatar_inventory::Catalog::default(),
        });
        let (seen, received) = tokio::sync::oneshot::channel();
        let (release, released) = tokio::sync::oneshot::channel();
        let server = tokio::spawn(async move {

            let (stream, _) = listener.accept().await.unwrap();
            let mut stream = tls.accept(stream).await.unwrap();
            super::super::request(&mut stream, &mut Vec::new()).await.unwrap().unwrap();
            seen.send(()).unwrap();
            released.await.unwrap();
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}").await;
            let _ = stream.shutdown().await;

        });
        let (mut writer, mut reader) = tokio::io::duplex(4096);
        let forwarding = tokio::spawn(async move {

            let result = forward(&mut writer, &shared, "avatar.roblox.com", request(8577118279)).await;
            writer.shutdown().await.unwrap();
            result

        });
        timeout(Duration::from_secs(5), received).await.unwrap().unwrap();
        if restoring {
            proxy.restore_appearance().unwrap();
        } else {
            proxy.arm_appearance(8577118279, Arc::new(|| Ok(()))).unwrap();
        }
        release.send(()).unwrap();
        assert!(timeout(Duration::from_secs(5), forwarding).await.unwrap().unwrap().is_err());
        let mut wire = Vec::new();
        reader.read_to_end(&mut wire).await.unwrap();
        assert!(wire.is_empty());
        timeout(Duration::from_secs(5), server).await.unwrap().unwrap();
        assert_eq!(proxy.state().unwrap().appearance.unwrap().target_responses, 0);
        proxy.stop().await.unwrap();

    }

}

#[tokio::test]
async fn incomplete_and_oversize_appearance_bodies_never_reach_the_native_reader() {

    for oversize in [false, true] {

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
        let proxy = AssetProxy::start_appearance(2584360064, Arc::new(|| Ok(()))).await.unwrap();
        observe(proxy.shared.appearance.as_ref().unwrap(), 8577118279);
        proxy.arm_appearance(8577118279, Arc::new(|| Ok(()))).unwrap();
        let shared = Arc::new(Shared {
            routes: Mutex::new(Routes::default()),
            state: Mutex::new(proxy.state().unwrap()),
            client,
            tls: tls.clone(),
            guard: Mutex::new(Some(Arc::new(|| Ok(())))),
            appearance: proxy.shared.appearance.clone(),
            avatar_probe: AtomicBool::new(false),
            avatar_schema_slots: std::sync::atomic::AtomicUsize::new(0),
            avatar_query: Mutex::new(avatar_transport::QueryProbe::default()),
            inventory: inventory_capture::Capture::default(),
            catalog: avatar_inventory::Catalog::default(),
        });
        let (seen, received) = tokio::sync::oneshot::channel();
        let (release, released) = tokio::sync::oneshot::channel();
        let server = tokio::spawn(async move {

            let (stream, _) = listener.accept().await.unwrap();
            let mut stream = tls.accept(stream).await.unwrap();
            super::super::request(&mut stream, &mut Vec::new()).await.unwrap().unwrap();
            let size = if oversize { max_body + 1 } else { 8 };
            stream
                .write_all(
                    format!("HTTP/1.1 200 OK\r\ncontent-length: {size}\r\nconnection: close\r\n\r\n{{").as_bytes(),
                )
                .await
                .unwrap();
            stream.flush().await.unwrap();
            seen.send(()).unwrap();
            released.await.unwrap();
            if !oversize {
                let _ = stream.write_all(b"\"ok\":1}").await;
            }
            let _ = stream.shutdown().await;

        });
        let (mut writer, mut reader) = tokio::io::duplex(4096);
        let forwarding = tokio::spawn(async move {

            let result = forward(&mut writer, &shared, "avatar.roblox.com", request(8577118279)).await;
            writer.shutdown().await.unwrap();
            result

        });
        timeout(Duration::from_secs(5), received).await.unwrap().unwrap();
        if !oversize {
            proxy.restore_appearance().unwrap();
        }
        release.send(()).unwrap();
        assert!(timeout(Duration::from_secs(5), forwarding).await.unwrap().unwrap().is_err());
        let mut wire = Vec::new();
        reader.read_to_end(&mut wire).await.unwrap();
        assert!(wire.is_empty());
        assert_eq!(proxy.state().unwrap().appearance.unwrap().target_responses, 0);
        timeout(Duration::from_secs(5), server).await.unwrap().unwrap();
        proxy.stop().await.unwrap();

    }

}
