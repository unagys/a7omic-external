use super::*;
use std::io::Cursor;
use std::net::TcpListener;
use std::sync::mpsc;
use std::thread;

fn server(status: &str, headers: &str, body: &[u8]) -> (Url, mpsc::Receiver<String>, thread::JoinHandle<()>) {

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = Url::parse(&format!("http://{}/asset", listener.local_addr().unwrap())).unwrap();
    let response = format!("HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n{headers}\r\n", body.len());
    let body = body.to_vec();
    let (sender, receiver) = mpsc::channel();
    let job = thread::spawn(move || {

        let (mut socket, _) = listener.accept().unwrap();
        socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut request = Vec::new();
        let mut byte = [0];
        while !request.ends_with(b"\r\n\r\n") && request.len() < 16 * 1024 {

            socket.read_exact(&mut byte).unwrap();
            request.push(byte[0]);

        }
        sender.send(String::from_utf8(request).unwrap()).unwrap();
        socket.write_all(response.as_bytes()).unwrap();
        socket.write_all(&body).unwrap();

    });
    (url, receiver, job)

}

#[test]
fn rejects_error_envelopes_and_untrusted_locations() {

    for value in [
        r#"{"errors":[{"code":401}],"location":"https://c1.rbxcdn.com/asset"}"#,
        r#"{"location":"https://rbxcdn.com.invalid/asset"}"#,
        r#"{"location":"https://c1.rbxcdn.com@invalid/asset"}"#,
        r#"{"location":"http://c1.rbxcdn.com/asset"}"#,
        r#"{"location":"https://user:secret@c1.rbxcdn.com/asset"}"#,
        r#"{"location":"https://c1.rbxcdn.com:8443/asset"}"#,
        r#"{"location":"https://127.0.0.1/asset"}"#,
        r#"{"location":"https://c1.rbxcdn.com/asset#fragment"}"#,
        r#"{}"#,
    ] {
        assert!(parse_location(value.as_bytes()).is_err(), "{value}");
    }
    assert!(parse_location(br#"{"location":"https://c1.rbxcdn.com/asset?token=temporary"}"#).is_ok());

}

#[test]
fn cdn_does_not_receive_the_api_key_and_preserves_gzip_content() {

    let original = b"<roblox>original asset data</roblox>";
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(original).unwrap();
    let compressed = encoder.finish().unwrap();
    let (url, request, job) = server("200 OK", "Content-Encoding: gzip\r\n", &compressed);
    let mut key = HeaderValue::from_static("fixture-secret");
    key.set_sensitive(true);
    let delivery = Delivery {
        api: client(false).unwrap(),
        cdn: client(false).unwrap(),
        key,
    };
    let (bytes, _) = delivery.content(url, 1024).unwrap();
    assert_eq!(bytes, original);
    let request = request.recv_timeout(Duration::from_secs(5)).unwrap().to_lowercase();
    assert!(!request.contains("x-api-key"));
    assert!(!request.contains("fixture-secret"));
    assert!(!request.contains("authorization:"));
    job.join().unwrap();

}

#[test]
fn rejects_redirects_and_bounds_decompressed_bytes() {

    let (url, request, job) = server("302 Found", "Location: http://127.0.0.1:1/never\r\n", b"");
    let response = client(false).unwrap().get(url).send().unwrap();
    assert_eq!(response_body(response, 16).unwrap_err(), "Asset request returned HTTP 302");
    request.recv_timeout(Duration::from_secs(5)).unwrap();
    job.join().unwrap();

    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(&[b'x'; 4096]).unwrap();
    let compressed = encoder.finish().unwrap();
    let (url, request, job) = server("200 OK", "Content-Encoding: gzip\r\n", &compressed);
    let response = client(false).unwrap().get(url).send().unwrap();
    assert_eq!(response_body(response, 64).unwrap_err(), "Asset response exceeds its byte bound");
    request.recv_timeout(Duration::from_secs(5)).unwrap();
    job.join().unwrap();
    assert!(bounded(Cursor::new([0u8; 9]), 8).is_err());

}

#[test]
fn api_key_cannot_be_sent_to_a_cdn_origin() {

    let key = HeaderValue::from_static("fixture-secret");
    let delivery = Delivery::new(key).unwrap();
    for url in [
        "https://c1.rbxcdn.com/asset",
        "https://user:password@apis.roblox.com/asset",
        "https://apis.roblox.com/asset#fragment",
        "http://apis.roblox.com/asset",
    ] {
        assert_eq!(delivery.location(Url::parse(url).unwrap()).unwrap_err(), "Asset API origin is unsupported");
    }

}

#[test]
fn rejects_partial_content_as_an_original_asset() {

    for (status, expected) in [
        ("206 Partial Content", "Asset request returned HTTP 206"),
        ("200 OK", "Asset response is partial"),
    ] {

        let (url, request, job) = server(status, "Content-Range: bytes 0-3/20\r\n", b"part");
        let response = client(false).unwrap().get(url).send().unwrap();
        assert_eq!(response_body(response, 1024).unwrap_err(), expected);
        request.recv_timeout(Duration::from_secs(5)).unwrap();
        job.join().unwrap();

    }

}

#[test]
fn duplicate_inputs_and_existing_outputs_are_preserved() {

    let directory = std::env::temp_dir().join(format!("a7omic-avatar-assets-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&directory).unwrap();
    let path = directory.join("fixture.json");
    let bytes = serde_json::to_vec(&serde_json::json!({
        "user_id": 2584360064u64,
        "profile_sha256": "0".repeat(64),
        "missing": [{"id": 6577947846u64}, {"id": 6577947846u64}],
    }))
    .unwrap();
    write_new(&path, &bytes).unwrap();
    assert!(read_input(&path).is_err());
    assert!(write_new(&path, b"replacement").is_err());
    assert_eq!(fs::read(&path).unwrap(), bytes);
    fs::remove_file(&path).unwrap();
    fs::remove_dir(&directory).unwrap();

}
