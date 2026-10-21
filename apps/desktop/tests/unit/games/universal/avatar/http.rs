use super::*;
use serde_json::json;
use std::io::{Read, Write};
use std::net::TcpListener;

fn user() -> AvatarDescription {

    serde_json::from_str(include_str!("fixtures/user_v2.json")).unwrap()

}

fn user_v4() -> Value {

    serde_json::from_str(include_str!("fixtures/user_v4.json")).unwrap()

}

#[test]
fn user_import_preserves_both_api_views_and_configuration() {

    let mut original = user();
    original.extra.insert("legacyExtension".to_string(), json!(true));
    original.assets[0].extra.insert("legacyAssetExtension".to_string(), json!(true));
    original.emotes = vec![json!({"assetId": 1234, "assetName": "Fixture emote", "position": 1})];
    let mut current = user_v4();
    current["avatarConfigurations"] = json!({"future": "value"});
    current["avatarModel"]["futureModelField"] = json!([1, 2, 3]);
    let merged = merge_current(original.clone(), current, "avatarModel", &AvatarSource::User(1)).unwrap();
    assert_eq!(merged.emotes, original.emotes);
    assert_eq!(merged.extra["sourceV4"]["avatarConfigurations"], json!({"future": "value"}));
    assert_eq!(merged.extra["futureModelField"], json!([1, 2, 3]));
    assert_eq!(merged.extra["legacyExtension"], json!(true));
    assert_eq!(merged.assets[0].extra["legacyAssetExtension"], json!(true));

}

#[test]
fn outfit_import_normalizes_scale_and_checks_response_identity() {

    let original: AvatarDescription = serde_json::from_str(include_str!("fixtures/outfit_v3.json")).unwrap();
    let current: Value = serde_json::from_str(include_str!("fixtures/outfit_v4.json")).unwrap();
    let source = AvatarSource::Outfit(132923185);
    let merged = merge_current(original, current, "outfitModel", &source).unwrap();
    assert_eq!(merged.scales.height, 1.0);
    assert_eq!(merged.assets.len(), 6);
    let original = serde_json::from_str(include_str!("fixtures/outfit_v3.json")).unwrap();
    let current = serde_json::from_str(include_str!("fixtures/outfit_v4.json")).unwrap();
    assert!(merge_current(original, current, "outfitModel", &AvatarSource::Outfit(1)).is_err());

}

#[test]
fn changing_assets_versions_colors_or_scales_rejects_mixed_snapshot() {

    for path in [
        vec!["assets", "0", "id"],
        vec!["assets", "0", "currentVersionId"],
        vec!["scales", "height"],
        vec!["bodyColors", "headColor"],
    ] {

        let mut current = user_v4();
        let mut field = &mut current["avatarModel"];
        for part in path {
            field = if let Ok(index) = part.parse::<usize>() {
                &mut field[index]
            } else {
                &mut field[part]
            };
        }
        *field = if field.is_string() { json!("FFFFFF") } else { json!(2) };
        assert!(merge_current(user(), current, "avatarModel", &AvatarSource::User(1)).is_err());

    }

}

#[test]
fn missing_v4_fields_are_errors_without_substituting_defaults() {

    assert!(merge_current(user(), json!({}), "avatarModel", &AvatarSource::User(1)).is_err());
    let mut current = user_v4();
    current["avatarModel"].as_object_mut().unwrap().remove("bodyColors");
    assert!(merge_current(user(), current, "avatarModel", &AvatarSource::User(1)).is_err());

}

fn response(bytes: Vec<u8>) -> (AvatarApi, String, std::thread::JoinHandle<()>) {

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/fixture", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {

        let (mut stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut request = [0; 4096];
        stream.read(&mut request).unwrap();
        let _ = stream.write_all(&bytes);

    });
    let api = AvatarApi::default();
    api.client
        .set(Ok(Client::builder()
            .no_proxy()
            .redirect(Policy::none())
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap()))
        .unwrap();
    (api, url, server)

}

#[test]
fn chunked_response_is_bounded_without_content_length() {

    let chunk = vec![b'a'; 8192];
    let mut bytes = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n".to_vec();
    for _ in 0..=max_body_bytes / chunk.len() {

        bytes.extend_from_slice(b"2000\r\n");
        bytes.extend_from_slice(&chunk);
        bytes.extend_from_slice(b"\r\n");

    }
    bytes.extend_from_slice(b"0\r\n\r\n");
    let (api, url, server) = response(bytes);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    assert!(matches!(runtime.block_on(api.get::<Value>(&url)), Err(AvatarError::TooLarge)));
    server.join().unwrap();

}

#[test]
fn rate_limit_preserves_retry_after_without_retrying() {

    let (api, url, server) = response(
        b"HTTP/1.1 429 Too Many Requests\r\nRetry-After: 7\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
    );
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    assert!(matches!(runtime.block_on(api.get::<Value>(&url)), Err(AvatarError::Http { status: 429, retry_after: Some(7) })));
    server.join().unwrap();

}

#[test]
fn redirect_is_rejected_without_following_its_location() {

    let (api, url, server) = response(b"HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec());
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    assert!(matches!(runtime.block_on(api.get::<Value>(&url)), Err(AvatarError::Http { status: 302, .. })));
    server.join().unwrap();

}

#[test]
#[ignore = "explicit public API smoke check; requires network"]
fn live_user_outfit_hat_and_bundle_resolve() {

    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {

        let api = AvatarApi::default();
        let user = api.load(&AvatarSource::User(1)).await.unwrap();
        let outfit = api.load(&AvatarSource::Outfit(132923185)).await.unwrap();
        let hat = api.asset(1029025).await.unwrap();
        let bundle = api.bundle(17).await.unwrap();
        assert!(!user.assets.is_empty());
        assert_eq!(outfit.assets.len(), 6);
        assert_eq!(hat.asset_type.id, 8);
        assert_eq!(bundle.len(), 6);

    });

}
