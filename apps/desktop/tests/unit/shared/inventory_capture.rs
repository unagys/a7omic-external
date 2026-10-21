use super::*;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const max_records: usize = 48;
const max_bytes: usize = 256 * 1024;

pub(super) struct Capture {
    active: AtomicBool,
    remaining: AtomicUsize,
    skipped: AtomicUsize,
    records: Mutex<Vec<Value>>,
}

impl Default for Capture {
    fn default() -> Self {

        Self {
            active: AtomicBool::new(false),
            remaining: AtomicUsize::new(max_records),
            skipped: AtomicUsize::new(0),
            records: Mutex::new(Vec::new()),
        }

    }
}

impl Capture {
    pub(super) fn enable(&self) {

        self.active.store(true, Ordering::Release);

    }

    pub(super) fn snapshot(&self) -> Result<Value, String> {

        Ok(json!({"records":self.records.lock().map_err(|_| "Inventory records unavailable")?.clone(),
            "reserved":max_records-self.remaining.load(Ordering::Acquire),
            "skipped":self.skipped.load(Ordering::Acquire),
            "maxRecords":max_records,"maxWireBytesPerResponse":max_bytes,
            "producerRedactions":["all headers","query strings except validated numeric category structure; bounded category labels are hashed","all body JSON strings; validated avatar hex colors are exposed separately","JSON beyond 12 levels or 4096 nodes"],
            "responseBytesAreOriginal":false,"scriptExecution":0,"engineCalls":0,"fullAvatarVerified":false}))

    }
}

pub(super) fn enabled(shared: &Shared, host: &str) -> bool {

    shared.inventory.active.load(Ordering::Acquire)
        && matches!(host, "avatar.roblox.com" | "inventory.roblox.com" | "catalog.roblox.com" | "apis.roblox.com")

}

fn selected(host: &str, path: &str) -> bool {

    if host != "apis.roblox.com" {
        return true;
    }
    let path = path.split('?').next().unwrap_or_default().to_ascii_lowercase();
    ["inventory", "owned", "avatar", "catalog"].iter().any(|word| path.contains(word))

}

fn query_shape(target: &str) -> Value {

    let Some((_, query)) = target.split_once('?') else {
        return json!([]);
    };
    let Ok(url) = Url::parse(&format!("https://avatar.roblox.com/?{query}")) else {
        return Value::Null;
    };
    Value::Array(
        url.query_pairs()
            .take(64)
            .map(|(key, value)| {

                let public = avatar_inventory::category_key(&key)
                    || matches!(key.to_ascii_lowercase().as_str(),
                    "limit"|"pagesize"|"pagelimit"|"pagenumber"|"sorttype"|"sortorder"|"sortoption");
                let parsed = if public && value.len() <= 4096 {
                    serde_json::from_str::<Value>(&value).ok().filter(category_value)
                } else {
                    None
                };
                let category_label = if avatar_inventory::category_key(&key) && key.to_ascii_lowercase().ends_with(".itemtype")
                    && !value.is_empty() && value.len() <= 48 && value.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
                    Some(format!("{:x}", Sha256::digest(value.as_bytes())))
                } else {
                    None
                };
                let key = if key.len() <= 64
                    && key.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte,b'_'|b'['|b']'|b'.'))
                {
                    key.into_owned()
                } else {
                    "[redacted key]".into()
                };
                json!({"key":key,"empty":value.is_empty(),"numericCategoryStructure":parsed,"categoryLabelSha256":category_label})

            })
            .collect(),
    )

}

fn category_value(value: &Value) -> bool {

    match value {

        Value::Number(number) => number.as_u64().is_some_and(|value| value <= 10000),
        Value::Array(items) => items.len() <= 100 && items.iter().all(category_value),
        Value::Object(items) => items.len() <= 4 && items.iter().all(|(key,value)|
            matches!(key.as_str(),"itemType"|"itemSubType"|"type"|"subType") && category_value(value)),
        _ => false,

    }

}

#[test]
fn query_labels_retain_comparable_hashes_without_their_original_values() {

    let shape = query_shape(
        "/v1/avatar-inventory?itemCategories[0].itemType=NativeAssetLabel&itemCategories[0].itemSubType=2&pageToken=private-cursor",
    );
    assert_eq!(shape[0]["categoryLabelSha256"], format!("{:x}", Sha256::digest(b"NativeAssetLabel")));
    assert_eq!(shape[1]["numericCategoryStructure"], 2);
    assert_eq!(shape[2]["categoryLabelSha256"], Value::Null);
    assert!(!shape.to_string().contains("NativeAssetLabel"));
    assert!(!shape.to_string().contains("private-cursor"));
    assert_eq!(query_shape("/?itemCategories[0].itemType=invalid_label")[0]["categoryLabelSha256"], Value::Null);

}

fn color_values(value: &Value) -> Value {

    let sections = [
        ("avatar", value.get("bodyColor3s")),
        ("outfit", value.pointer("/outfitModel/bodyColors")),
    ];
    let mut output = Vec::new();
    for (label, colors) in sections.into_iter().chain(
        value
            .get("avatarInventoryItems")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .take(128)
            .map(|item| ("inventory", item.pointer("/outfitDetail/bodyColor3s"))),
    ) {

        let Some(colors) = colors.and_then(Value::as_object) else {
            continue;
        };
        let mut fields = serde_json::Map::new();
        for (key, color) in colors {

            if !matches!(key.as_str(), "headColor"|"torsoColor"|"leftArmColor"|"rightArmColor"|"leftLegColor"|"rightLegColor"
                |"headColor3"|"torsoColor3"|"leftArmColor3"|"rightArmColor3"|"leftLegColor3"|"rightLegColor3") {
                continue;
            }
            let hex = color
                .as_str()
                .filter(|value| value.len() == 6 && value.bytes().all(|byte| byte.is_ascii_hexdigit()));
            fields.insert(key.clone(), hex.map_or(Value::Null, |hex| json!(hex)));

        }
        output.push(json!({"section":label,"colors":fields}));

    }
    json!(output)

}

fn redact(value: Value, depth: usize, nodes: &mut usize) -> Value {

    if *nodes >= 4096 {
        return Value::Null;
    }
    *nodes += 1;
    if depth > 12 {
        return Value::String("[capture structural bound]".into());
    }
    match value {

        Value::String(_) => Value::String("[redacted string]".into()),
        Value::Array(values) => {

            let mut output = Vec::new();
            for value in values {

                if *nodes >= 4096 {
                    break;
                }
                output.push(redact(value, depth + 1, nodes));

            }
            Value::Array(output)

        }
        Value::Object(values) => {

            let mut output = serde_json::Map::new();
            for (key, value) in values {

                if *nodes >= 4096 {
                    break;
                }
                let key = if key.len() <= 80 { key } else { "_captureLongKey".into() };
                output.insert(key, redact(value, depth + 1, nodes));

            }
            Value::Object(output)

        }
        value => value,

    }

}

pub(super) struct Probe<'a> {
    shared: &'a Shared,
    entry: Value,
    bytes: Vec<u8>,
    encoding: Vec<u8>,
    overflow: bool,
    pub(super) complete: bool,
}

impl<'a> Probe<'a> {
    pub(super) fn start(shared: &'a Shared, host: &str, request: &Request) -> Result<Option<Self>, String> {

        if !enabled(shared, host) || !selected(host, &request.path) {
            return Ok(None);
        }
        check_owner(shared)?;
        let read = matches!(request.method.as_str(), "GET" | "HEAD") || avatar_inventory::read_batch(host, request);
        let available = shared
            .inventory
            .remaining
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |v| v.checked_sub(1))
            .is_ok();
        if !available {

            shared.inventory.skipped.fetch_add(1, Ordering::Relaxed);
            if !read {
                return Err("Scoped inventory observation refuses non-read requests".into());
            }
            return Ok(None);

        }
        let timestamp =
            SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_| "Inventory capture clock unavailable")?;
        let body = if request.body.len() <= max_bytes {
            serde_json::from_slice::<Value>(&request.body).ok().map(|value| redact(value, 0, &mut 0))
        } else {
            None
        };
        let probe = Self {
            shared,
            entry: json!({"unixSeconds":timestamp.as_secs(),"nanoseconds":timestamp.subsec_nanos(),
                "host":host,"method":request.method,"path":request.path.split('?').next().unwrap_or_default(),
                "requestQueryShape":query_shape(&request.path),
                "requestQueryOmitted":request.path.contains('?'),"requestBodyShape":body,
                "blockedNonRead":!read,"status":null,"response":null}),
            bytes: Vec::new(),
            encoding: Vec::new(),
            overflow: false,
            complete: false,
        };
        if !read {
            return Err("Scoped inventory observation refuses non-read requests".into());
        }
        Ok(Some(probe))

    }

    pub(super) fn response(&mut self, status: u16, headers: &reqwest::header::HeaderMap) {

        self.entry["status"] = json!(status);
        self.encoding = headers.get("content-encoding").map(|v| v.as_bytes().to_vec()).unwrap_or_default();

    }

    pub(super) fn push(&mut self, chunk: &[u8]) {

        if self.overflow {
            return;
        }
        if chunk.len() > max_bytes.saturating_sub(self.bytes.len()) {

            self.bytes.clear();
            self.overflow = true;

        } else {
            self.bytes.extend_from_slice(chunk);
        }

    }

    pub(super) fn rewritten(&mut self, bytes: &[u8]) {

        self.entry["clientResponseRewritten"] = json!(true);
        self.entry["clientResponseSha256"] = json!(format!("{:x}", Sha256::digest(bytes)));
        self.entry["clientResponse"] = if bytes.len() <= max_bytes {
            serde_json::from_slice::<Value>(bytes)
                .ok()
                .map(|value| {

                    self.entry["clientColorValues"] = color_values(&value);
                    redact(value, 0, &mut 0)

                })
                .unwrap_or(Value::Null)
        } else {
            Value::Null
        };

    }
}

impl Drop for Probe<'_> {
    fn drop(&mut self) {

        if check_owner(self.shared).is_err() {
            return;
        }
        self.entry["complete"] = json!(self.complete);
        self.entry["wireOverflow"] = json!(self.overflow);
        if self.complete && !self.overflow {

            let encoding = self.encoding.trim_ascii();
            let reader: Option<Box<dyn Read + '_>> =
                if encoding.is_empty() || encoding.eq_ignore_ascii_case(b"identity") {
                    Some(Box::new(std::io::Cursor::new(&self.bytes)))
                } else if encoding.eq_ignore_ascii_case(b"gzip") {
                    Some(Box::new(flate2::read::MultiGzDecoder::new(self.bytes.as_slice())))
                } else if encoding.eq_ignore_ascii_case(b"zstd") {
                    zstd::stream::read::Decoder::new(self.bytes.as_slice())
                        .ok()
                        .map(|value| Box::new(value) as Box<dyn Read>)
                } else {
                    None
                };
            if let Some(reader) = reader {

                let mut decoded = Vec::new();
                if reader.take((max_bytes + 1) as u64).read_to_end(&mut decoded).is_ok()
                    && decoded.len() <= max_bytes
                    && let Ok(value) = serde_json::from_slice::<Value>(&decoded)
                {

                    self.entry["responseColorValues"] = color_values(&value);
                    self.entry["response"] = redact(value, 0, &mut 0);

                }

            }

        }
        if let Ok(mut records) = self.shared.inventory.records.lock()
            && check_owner(self.shared).is_ok()
        {
            records.push(self.entry.take());
        }

    }
}

#[tokio::test]
async fn capture_excludes_credentials_blocks_mutations_and_keeps_owned_values() {

    let proxy = AssetProxy::start_capture(2584360064, vec![63690008], Arc::new(|| Ok(()))).await.unwrap();
    let request = Request {
        method: "GET".into(),
        path: "/v1/inventory?cookie=query-secret".into(),
        headers: vec![("cookie".into(), b"header-secret".to_vec())],
        body: Vec::new(),
    };
    assert!(Probe::start(&proxy.shared, "inventory.roblox.com", &request).unwrap().is_none());
    proxy.shared.inventory.enable();
    assert!(!enabled(&proxy.shared, "auth.roblox.com"));
    assert!(Probe::start(&proxy.shared, "apis.roblox.com", &Request { path:"/presence/user".into(), ..request }).unwrap().is_none());
    let request = Request {
        method: "GET".into(),
        path: "/v1/inventory?cookie=query-secret".into(),
        headers: vec![("cookie".into(), b"header-secret".to_vec())],
        body: Vec::new(),
    };
    let mut probe = Probe::start(&proxy.shared, "inventory.roblox.com", &request).unwrap().unwrap();
    probe.response(200, &reqwest::header::HeaderMap::new());
    probe.push(br#"{"Owned":false,"id":42,"name":"response-secret"}"#);
    probe.complete = true;
    drop(probe);
    let snapshot = proxy.shared.inventory.snapshot().unwrap();
    assert_eq!(snapshot["records"][0]["response"]["Owned"], false);
    assert_eq!(snapshot["records"][0]["response"]["id"], 42);
    let text = snapshot.to_string();
    for secret in ["query-secret", "header-secret", "response-secret"] {
        assert!(!text.contains(secret));
    }
    proxy.shared.inventory.remaining.store(0, Ordering::Release);
    let write = Request {
        method: "POST".into(),
        path: "/v1/inventory".into(),
        headers: Vec::new(),
        body: Vec::new(),
    };
    assert!(Probe::start(&proxy.shared, "inventory.roblox.com", &write).is_err());
    proxy.stop().await.unwrap();

}

#[tokio::test]
async fn capture_retains_distinct_upstream_and_rewritten_client_layers() {

    let proxy = AssetProxy::start_inventory(2584360064, Arc::new(|| Ok(()))).await.unwrap();
    proxy.shared.inventory.enable();
    let request = Request {
        method: "POST".into(),
        path: "/v1/catalog/items/details".into(),
        headers: Vec::new(),
        body: br#"{"items":[{"id":201,"itemType":"Bundle"}]}"#.to_vec(),
    };
    let mut probe = Probe::start(&proxy.shared, "catalog.roblox.com", &request).unwrap().unwrap();
    probe.response(200, &reqwest::header::HeaderMap::new());
    probe.push(br#"{"id":201,"itemType":"Bundle","owned":false,"name":"original-name"}"#);
    probe.rewritten(br#"{"id":201,"itemType":"Bundle","owned":true,"name":"client-name"}"#);
    probe.complete = true;
    drop(probe);
    let record = proxy.shared.inventory.snapshot().unwrap()["records"][0].clone();
    assert_eq!(record["response"]["owned"], false);
    assert_eq!(record["clientResponse"]["owned"], true);
    assert_eq!(record["clientResponseRewritten"], true);
    assert_eq!(record["blockedNonRead"], false);
    assert!(!record.to_string().contains("original-name"));
    assert!(!record.to_string().contains("client-name"));
    proxy.stop().await.unwrap();

}

#[test]
fn redaction_stops_at_the_output_node_bound() {

    let input = Value::Array((0..12).map(|_| Value::Array(vec![Value::Bool(false); 4095])).collect());
    let mut nodes = 0;
    let output = redact(input, 0, &mut nodes);
    let mut pending = vec![&output];
    let mut count = 0;
    while let Some(value) = pending.pop() {

        count += 1;
        match value {

            Value::Array(values) => pending.extend(values),
            Value::Object(values) => pending.extend(values.values()),
            _ => {},

        }

    }
    assert_eq!(nodes, 4096);
    assert_eq!(count, 4096);

}

#[test]
fn query_shape_retains_numeric_categories_and_never_raw_tokens() {

    let shape = query_shape(
        "/v1/avatar-inventory?itemCategories=%5B%7B%22itemType%22%3A2%2C%22itemSubType%22%3A1%7D%5D&pageToken=cursor-secret&cookie=cookie-secret&itemType=2&itemType=3",
    );
    assert_eq!(shape[0]["numericCategoryStructure"], json!([{"itemType":2,"itemSubType":1}]));
    assert_eq!(shape[1]["empty"], false);
    assert_eq!(shape[3]["numericCategoryStructure"], 2);
    assert_eq!(shape[4]["numericCategoryStructure"], 3);
    assert!(!shape.to_string().contains("cursor-secret"));
    assert!(!shape.to_string().contains("cookie-secret"));
    assert!(!category_value(&json!({"password":1234})));
    let nested = query_shape(
        "/v1/avatar-inventory?itemCategories[0].itemType=2&itemCategories[0].itemSubType=1&pageLimit=50&sortOption=0",
    );
    assert_eq!(nested[0]["key"], "itemCategories[0].itemType");
    assert_eq!(nested[0]["numericCategoryStructure"], 2);
    assert_eq!(nested[1]["numericCategoryStructure"], 1);
    assert_eq!(nested[2]["numericCategoryStructure"], 50);
    let colors =
        color_values(&json!({"outfitModel":{"bodyColors":{"headColor":"12aB34","torsoColor":"private-value"}}}));
    assert_eq!(colors[0]["colors"]["headColor"], "12aB34");
    assert!(colors[0]["colors"]["torsoColor"].is_null());
    assert!(!colors.to_string().contains("private-value"));

}

#[tokio::test]
async fn capture_bounds_response_and_discards_a_revoked_owner() {

    let alive = Arc::new(AtomicBool::new(true));
    let guard = alive.clone();
    let proxy = AssetProxy::start_capture(
        2584360064,
        vec![63690008],
        Arc::new(move || {
            if guard.load(Ordering::Acquire) {
                Ok(())
            } else {
                Err("revoked".into())
            }
        }),
    )
    .await
    .unwrap();
    proxy.shared.inventory.enable();
    let request = Request {
        method: "GET".into(),
        path: "/inventory".into(),
        headers: Vec::new(),
        body: Vec::new(),
    };
    let mut probe = Probe::start(&proxy.shared, "inventory.roblox.com", &request).unwrap().unwrap();
    probe.push(&vec![b'x';max_bytes+1]);
    assert!(probe.overflow && probe.bytes.is_empty());
    probe.complete = true;
    drop(probe);
    assert_eq!(proxy.shared.inventory.snapshot().unwrap()["records"][0]["wireOverflow"], true);
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    std::io::Write::write_all(&mut encoder, &vec![b' '; max_bytes + 1]).unwrap();
    let compressed = encoder.finish().unwrap();
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert("content-encoding", "gzip".parse().unwrap());
    let mut compressed_probe = Probe::start(&proxy.shared, "inventory.roblox.com", &request).unwrap().unwrap();
    compressed_probe.response(200, &headers);
    compressed_probe.push(&compressed);
    compressed_probe.complete = true;
    drop(compressed_probe);
    assert!(proxy.shared.inventory.snapshot().unwrap()["records"][1]["response"].is_null());
    let probe = Probe::start(&proxy.shared, "inventory.roblox.com", &request).unwrap().unwrap();
    alive.store(false, Ordering::Release);
    drop(probe);
    assert_eq!(proxy.shared.inventory.snapshot().unwrap()["records"].as_array().unwrap().len(),2);
    proxy.stop().await.unwrap();

}
