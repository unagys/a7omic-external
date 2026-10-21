use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rcgen::{BasicConstraints, CertificateParams, Issuer, IsCa, KeyPair, KeyUsagePurpose};
use reqwest::{Client, Method, Url, redirect::Policy};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::timeout;
use tokio_rustls::{TlsAcceptor, rustls};
use super::client_trust::ClientTrust;

#[path = "avatar_query.rs"]
mod avatar_query;
pub(crate) use avatar_query::AvatarQueryState;
#[path = "avatar_inventory.rs"]
mod avatar_inventory;

const max_body: usize = 12 * 1024 * 1024;
const max_headers: usize = 32 * 1024;
const max_routes: usize = 8192;
const max_connections: usize = 128;
const max_capture_body: usize = 4 * 1024 * 1024;

#[derive(Clone)]
pub(crate) struct CapturedAsset {
    pub(crate) asset_id: u64,
    pub(crate) variant: String,
    pub(crate) mime: String,
    pub(crate) encoding: String,
    pub(crate) bytes: Arc<[u8]>,
    pub(crate) sha256: String,
    pub(crate) requests: u64,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AssetKind {
    Mesh,
    Image,
}

pub(crate) struct AssetReplacement {
    asset_id: u64,
    payload: Arc<Payload>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AssetRedirect {
    source_id: u64,
    target_id: u64,
}

impl AssetRedirect {
    pub(crate) fn new(source_id: u64, target_id: u64) -> Result<Self, String> {

        if source_id == target_id || [source_id, target_id].iter().any(|id| !(1..=9_007_199_254_740_991).contains(id)) {
            return Err("Asset redirect identities are invalid or unchanged".into());
        }
        Ok(Self { source_id, target_id })

    }
}

impl AssetReplacement {
    pub(crate) fn new(asset_id: u64, kind: AssetKind, bytes: Arc<[u8]>, expected_sha256: &str) -> Result<Self, String> {

        if !(1..=9_007_199_254_740_991).contains(&asset_id)
            || bytes.is_empty()
            || bytes.len() > 4 * 1024 * 1024
            || expected_sha256.len() != 64
            || format!("{:x}", Sha256::digest(&bytes)) != expected_sha256
        {
            return Err("Asset replacement identity, hash or size is invalid".into());
        }
        let (mime, kind) = match kind {

            AssetKind::Image if bytes.len() >= 33 && bytes.starts_with(b"\x89PNG\r\n\x1a\n") => ("image/png", "Image"),
            AssetKind::Mesh if bytes.len() >= 25 && bytes.starts_with(b"version ") => ("application/octet-stream", "Mesh"),
            _ => return Err("Asset replacement format does not match its type".into()),

        };
        Ok(Self {
            asset_id,
            payload: Arc::new(Payload {
                asset_id,
                bytes,
                mime,
                kind,
                request_type: Some(kind),
                sha256: expected_sha256.to_string(),
            }),
        })

    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AssetProxyState {
    pub(crate) revision: String,
    pub(crate) endpoint: String,
    pub(crate) ca_pem: String,
    pub(crate) user_id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) appearance: Option<AvatarQueryState>,
    pub(crate) connections: u64,
    pub(crate) connect_hosts: BTreeMap<&'static str, u64>,
    #[cfg(test)]
    pub(crate) avatar_endpoints: BTreeMap<&'static str, avatar_transport::EndpointCount>,
    pub(crate) asset_requests: u64,
    pub(crate) connection_errors: u64,
    pub(crate) last_connection_error: Option<String>,
    pub(crate) served_requests: u64,
    pub(crate) served_bytes: u64,
    pub(crate) served_assets: BTreeMap<u64, AssetDelivery>,
    pub(crate) redirected_requests: u64,
    pub(crate) redirected_assets: BTreeMap<u64, RedirectDelivery>,
    pub(crate) active: bool,
    pub(crate) error: Option<String>,
    pub(crate) native_image_loaded: bool,
    pub(crate) full_avatar_verified: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RedirectDelivery {
    pub(crate) target_id: u64,
    pub(crate) requests: u64,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AssetDelivery {
    pub(crate) kind: String,
    pub(crate) sha256: String,
    pub(crate) requests: u64,
    pub(crate) bytes: u64,
}

struct Payload {
    asset_id: u64,
    bytes: Arc<[u8]>,
    mime: &'static str,
    kind: &'static str,
    request_type: Option<&'static str>,
    sha256: String,
}

#[derive(Default)]
struct Routes {
    assets: BTreeMap<u64, Arc<Payload>>,
    redirects: BTreeMap<u64, u64>,
    locations: BTreeMap<String, Arc<Payload>>,
    owners: BTreeMap<String, u64>,
    capture_ids: BTreeSet<u64>,
    capture_locations: BTreeMap<String, u64>,
    captured: BTreeMap<(u64, String), CapturedAsset>,
    captured_bytes: usize,
    blocked_capture_ids: BTreeSet<u64>,
}

impl Routes {
    fn new(replacements: Vec<AssetReplacement>) -> Result<Self, String> {

        if replacements.is_empty() || replacements.len() > 128 {
            return Err("Asset proxy coverage is invalid".into());
        }
        let mut assets = BTreeMap::new();
        let mut total = 0usize;
        for replacement in replacements {

            total = total.checked_add(replacement.payload.bytes.len()).ok_or("Asset proxy size overflow")?;
            if total > max_body || assets.contains_key(&replacement.asset_id) {
                return Err("Asset proxy IDs are duplicated or payloads exceed their bound".into());
            }
            assets.insert(replacement.asset_id, replacement.payload);

        }
        Ok(Self {
            assets,
            redirects: BTreeMap::new(),
            locations: BTreeMap::new(),
            owners: BTreeMap::new(),
            capture_ids: BTreeSet::new(),
            capture_locations: BTreeMap::new(),
            captured: BTreeMap::new(),
            captured_bytes: 0,
            blocked_capture_ids: BTreeSet::new(),
        })

    }

    fn capture(ids: Vec<u64>) -> Result<Self, String> {

        if ids.is_empty() || ids.len() > 128 || ids.iter().any(|id| !(1..=9_007_199_254_740_991).contains(id)) {
            return Err("Asset capture coverage is invalid".into());
        }
        let capture_ids: BTreeSet<_> = ids.iter().copied().collect();
        if capture_ids.len() != ids.len() {
            return Err("Asset capture IDs are duplicated".into());
        }
        Ok(Self {
            assets: BTreeMap::new(),
            redirects: BTreeMap::new(),
            locations: BTreeMap::new(),
            owners: BTreeMap::new(),
            capture_ids,
            capture_locations: BTreeMap::new(),
            captured: BTreeMap::new(),
            captured_bytes: 0,
            blocked_capture_ids: BTreeSet::new(),
        })

    }

    fn redirects(rules: Vec<AssetRedirect>, capture_ids: Vec<u64>) -> Result<Self, String> {

        if rules.is_empty() || rules.len() > 128 {
            return Err("Asset redirect coverage is invalid".into());
        }
        let mut redirects = BTreeMap::new();
        for rule in rules {

            let rule = AssetRedirect::new(rule.source_id, rule.target_id)?;
            if redirects.insert(rule.source_id, rule.target_id).is_some() {
                return Err("Asset redirect source IDs are duplicated".into());
            }

        }
        let mut targets: BTreeSet<_> = redirects.values().copied().collect();
        if !capture_ids.is_empty() {
            targets.extend(Self::capture(capture_ids)?.capture_ids);
        }
        let mut routes = Self::capture(targets.into_iter().collect())?;
        routes.redirects = redirects;
        Ok(routes)

    }

    fn rewrite(&self, host: &str, request: &mut Request) -> Result<Vec<(u64, u64)>, String> {

        if self.redirects.is_empty() || host != "assetdelivery.roblox.com" {
            return Ok(Vec::new());
        }
        if request.method == "POST" && request.path == "/v1/assets/batch" {

            let decoded = batch_bytes(request)?;
            let mut batch: serde_json::Value =
                serde_json::from_slice(&decoded).map_err(|_| "Invalid asset redirect batch")?;
            let entries = batch.as_array_mut().ok_or("Asset redirect batch is not an array")?;
            if entries.len() > max_routes {
                return Err("Asset redirect batch exceeds its bound".into());
            }
            let mut changed = Vec::new();
            for entry in entries {

                let Some(source_id) = entry.get("assetId").and_then(number) else {
                    continue;
                };
                let Some(&target_id) = self.redirects.get(&source_id) else {
                    continue;
                };
                if entry.get("assetVersionId").is_some_and(|value| !value.is_null() && number(value) != Some(0)) {
                    return Err("An asset-version-pinned request cannot be redirected by asset ID".into());
                }
                let asset_id = entry.get_mut("assetId").ok_or("Asset redirect ID disappeared")?;
                *asset_id = if asset_id.is_string() {
                    serde_json::Value::String(target_id.to_string())
                } else {
                    serde_json::Value::from(target_id)
                };
                changed.push((source_id, target_id));

            }
            if !changed.is_empty() {

                let body = serde_json::to_vec(&batch).map_err(|_| "Asset redirect batch encoding failed")?;
                if body.len() > max_body {
                    return Err("Asset redirect batch exceeds its body bound".into());
                }
                request.body = body;
                request.headers.retain(|(name, _)| !matches!(name.as_str(), "content-encoding" | "content-length" | "content-md5" | "digest"));

            }
            return Ok(changed);

        }
        if request.method == "GET" || request.method == "HEAD" {

            let Some((mut url, source_id)) = asset_request(&request.path) else {
                return Ok(Vec::new());
            };
            let Some(&target_id) = self.redirects.get(&source_id) else {
                return Ok(Vec::new());
            };
            let pairs: Vec<_> = url.query_pairs().map(|(key, value)| (key.into_owned(), value.into_owned())).collect();
            if pairs
                .iter()
                .any(|(key, value)| matches!(key.as_str(), "version" | "assetVersionId") && value != "0")
            {
                return Err("An asset-version-pinned URL cannot be redirected by asset ID".into());
            }
            url.query_pairs_mut().clear().extend_pairs(pairs.iter().map(|(key, value)| {
                (
                    key.as_str(),
                    if key == "id" {
                        target_id.to_string()
                    } else {
                        value.clone()
                    },
                )
            }));
            request.path = format!("{}?{}", url.path(), url.query().ok_or("Asset redirect query disappeared")?);
            request.headers.retain(|(name, _)| !matches!(name.as_str(), "if-none-match" | "if-modified-since" | "range" | "if-range"));
            return Ok(vec![(source_id, target_id)]);

        }
        Ok(Vec::new())

    }

    fn invalidate_capture(&mut self, id: u64) {

        if self.capture_ids.contains(&id) {

            self.blocked_capture_ids.insert(id);
            self.capture_locations.retain(|_, owner| *owner != id);
            let mut removed = 0;
            self.captured.retain(|(asset_id, _), asset| {

                if *asset_id != id {
                    return true;
                }
                removed += asset.bytes.len();
                false

            });
            self.captured_bytes -= removed;

        }

    }

    fn batch(&mut self, request: &[u8], response: &[u8]) -> Result<(), String> {

        if request.len() > max_body || response.len() > max_body {
            return Err("Asset batch exceeds its body bound".into());
        }
        let request: serde_json::Value = serde_json::from_slice(request).map_err(|_| "Invalid asset batch request")?;
        let response: serde_json::Value =
            serde_json::from_slice(response).map_err(|_| "Invalid asset batch response")?;
        let requests = request.as_array().ok_or("Asset batch request is not an array")?;
        let responses = response.as_array().ok_or("Asset batch response is not an array")?;
        if requests.len() > max_routes || responses.len() > max_routes {
            return Err("Asset batch exceeds its bound".into());
        }
        let mut pending = BTreeMap::new();
        for item in requests {

            let id = item.get("assetId").map(|value| number(value).ok_or("Asset batch ID is invalid")).transpose()?;
            if id.and_then(|id| self.assets.get(&id)).is_some_and(|payload| payload.request_type.is_some_and(|kind| item.get("assetType").and_then(|value| value.as_str()) != Some(kind))) {
                return Err("Asset batch type does not match its replacement".into());
            }
            let request_id = item.get("requestId").and_then(identifier).ok_or("Asset request identity is missing")?;
            if pending.insert(request_id, id).is_some() {
                return Err("Asset request identities are duplicated".into());
            }

        }
        let mut changed = self.locations.clone();
        let mut capture_locations = self.capture_locations.clone();
        let mut owners = self.owners.clone();
        let mut seen = BTreeMap::new();
        let response_ids = responses
            .iter()
            .map(|item| item.get("requestId").and_then(identifier).ok_or("Asset response identity is missing"))
            .collect::<Result<Vec<_>, _>>()?;
        let renumbered = requests.len() == responses.len() && response_ids.iter().all(|id| !pending.contains_key(id));
        let request_ids =
            requests.iter().map(|item| item.get("requestId").and_then(identifier).unwrap()).collect::<Vec<_>>();
        for (index, item) in responses.iter().enumerate() {

            let request_id = item.get("requestId").and_then(identifier).ok_or("Asset response identity is missing")?;
            if seen.insert(request_id.clone(), ()).is_some() {
                return Err("Asset response identities are duplicated".into());
            }
            let source_id = if renumbered {
                pending.get(&request_ids[index])
            } else {
                pending.get(&request_id)
            }
            .ok_or("Asset response correlation is ambiguous")?;
            let Some(source_id) = source_id else {
                continue;
            };
            let Some(location) = item.get("location").and_then(|value| value.as_str()) else {
                continue;
            };
            let location = match cdn_url(location) {

                Ok(location) => location,
                Err(_) if !self.assets.contains_key(source_id) && !self.capture_ids.contains(source_id) => continue,
                Err(error) => return Err(error),

            };
            if let Some(owner) = owners.get(&location).filter(|owner| *owner != source_id).copied() {

                if !self.assets.contains_key(&owner)
                    && !self.capture_ids.contains(&owner)
                    && !self.assets.contains_key(source_id)
                    && !self.capture_ids.contains(source_id)
                {
                    continue;
                }
                self.locations.remove(&location);
                self.invalidate_capture(owner);
                self.invalidate_capture(*source_id);
                return Err(format!("Asset response location is shared by source IDs {owner} and {source_id}"));

            }
            owners.insert(location.clone(), *source_id);
            if self.capture_ids.contains(source_id) && !self.blocked_capture_ids.contains(source_id) {
                capture_locations.insert(location.clone(), *source_id);
            }
            let Some(payload) = self.assets.get(source_id) else {
                continue;
            };
            if changed.get(&location).is_some_and(|old| old.sha256 != payload.sha256) {
                return Err("Asset response location has conflicting owners".into());
            }
            changed.insert(location, payload.clone());

        }
        if changed.len() > max_routes || owners.len() > max_routes || capture_locations.len() > max_routes {
            return Err("Avatar proxy CDN route bound is exhausted".into());
        }
        self.locations = changed;
        self.owners = owners;
        self.capture_locations = capture_locations;
        Ok(())

    }

    fn payload(&self, host: &str, path: &str) -> Option<Arc<Payload>> {

        if host == "assetdelivery.roblox.com" {

            let url = Url::parse(&format!("https://{host}{path}")).ok()?;
            if url.path() != "/v1/asset" && url.path() != "/v1/asset/" {
                return None;
            }
            let ids: Vec<_> = url.query_pairs().filter(|(key, _)| key == "id").collect();
            if ids.len() != 1 {
                return None;
            }
            return self.assets.get(&ids[0].1.parse::<u64>().ok()?).cloned();

        }
        self.locations.get(&cdn_url(&format!("https://{host}{path}")).ok()?).cloned()

    }

    fn capture_id(&self, host: &str, path: &str) -> Option<u64> {

        if host == "assetdelivery.roblox.com" {

            let (_, id) = asset_request(path)?;
            return (self.capture_ids.contains(&id) && !self.blocked_capture_ids.contains(&id)).then_some(id);

        }
        let location = cdn_url(&format!("https://{host}{path}")).ok()?;
        self.capture_locations.get(&location).copied()

    }

    fn record(&mut self, host: &str, path: &str, mut asset: CapturedAsset) -> Result<(), String> {

        if self.capture_id(host, path) != Some(asset.asset_id) || self.blocked_capture_ids.contains(&asset.asset_id) {
            return Err("Asset capture route changed before completion".into());
        }
        if asset.bytes.is_empty() || asset.bytes.len() > max_capture_body {
            return Err("Asset capture body exceeds its bound".into());
        }
        if asset.mime.len() > 256 || asset.encoding.len() > 32 || !asset.mime.is_ascii() || !asset.encoding.is_ascii() {
            return Err("Asset capture representation metadata exceeds its bound".into());
        }
        let location = if host == "assetdelivery.roblox.com" {
            asset_request(path).ok_or("Asset capture URL changed")?.0.to_string()
        } else {
            cdn_url(&format!("https://{host}{path}"))?
        };
        let mut variant = Sha256::new();
        variant.update(location.as_bytes());
        variant.update([0]);
        variant.update(asset.mime.as_bytes());
        variant.update([0]);
        variant.update(asset.encoding.as_bytes());
        asset.variant = format!("{:x}", variant.finalize());
        let key = (asset.asset_id, asset.variant.clone());
        if let Some(previous) = self.captured.get_mut(&key) {

            if previous.sha256 != asset.sha256 {

                self.invalidate_capture(asset.asset_id);
                return Err("Asset capture body changed for its resource variant".into());

            }
            previous.requests = previous.requests.saturating_add(1);
            return Ok(());

        }
        if self.captured.len() >= max_routes || asset.bytes.len() > max_body.saturating_sub(self.captured_bytes) {
            return Err("Asset capture total exceeds its bound".into());
        }
        self.captured_bytes += asset.bytes.len();
        self.captured.insert(key, asset);
        Ok(())

    }
}

struct Shared {
    routes: Mutex<Routes>,
    state: Mutex<AssetProxyState>,
    client: Client,
    tls: TlsAcceptor,
    guard: Mutex<Option<Arc<dyn Fn() -> Result<(), String> + Send + Sync>>>,
    appearance: Option<Arc<avatar_query::AvatarQuery>>,
    catalog: avatar_inventory::Catalog,
    #[cfg(test)]
    avatar_probe: std::sync::atomic::AtomicBool,
    #[cfg(test)]
    avatar_schema_slots: std::sync::atomic::AtomicUsize,
    #[cfg(test)]
    avatar_query: Mutex<avatar_transport::QueryProbe>,
    #[cfg(test)]
    inventory: inventory_capture::Capture,
}

pub(crate) struct AssetProxy {
    shared: Arc<Shared>,
    cancel: watch::Sender<bool>,
    task: Option<JoinHandle<()>>,
}

#[derive(Clone)]
pub(crate) struct AppearanceControl {
    shared: std::sync::Weak<Shared>,
}

impl AppearanceControl {
    pub(crate) fn state(&self) -> Result<AvatarQueryState, String> {

        let shared = self.shared.upgrade().ok_or("Avatar appearance session has closed")?;
        shared.appearance.as_ref().ok_or("Avatar appearance query is not configured")?.state()

    }

    pub(crate) fn source_seen(&self, source_user_id: u64) -> Result<bool, String> {

        let shared = self.shared.upgrade().ok_or("Avatar appearance session has closed")?;
        shared
            .appearance
            .as_ref()
            .ok_or("Avatar appearance query is not configured")?
            .source_seen(source_user_id)

    }

    pub(crate) fn set_target(&self, target: bool) -> Result<AvatarQueryState, String> {

        let shared = self.shared.upgrade().ok_or("Avatar appearance session has closed")?;
        if !shared.state.lock().map_err(|_| "Avatar appearance state is unavailable")?.active {
            return Err("Avatar appearance session has stopped".into());
        }
        check_owner(&shared)?;
        let query = shared.appearance.as_ref().ok_or("Avatar appearance query is not configured")?;
        if target { query.activate() } else { query.restore() }

    }
}

impl AssetProxy {
    pub(crate) async fn start(user_id: u64, replacements: Vec<AssetReplacement>) -> Result<Self, String> {

        Self::start_routes(user_id, Routes::new(replacements)?, None, None, false).await

    }

    pub(crate) async fn start_capture(
        user_id: u64,
        asset_ids: Vec<u64>,
        guard: Arc<dyn Fn() -> Result<(), String> + Send + Sync>,
    ) -> Result<Self, String> {

        guard()?;
        Self::start_routes(user_id, Routes::capture(asset_ids)?, Some(guard), None, false).await

    }

    pub(crate) async fn start_redirects(
        user_id: u64,
        rules: Vec<AssetRedirect>,
        capture_ids: Vec<u64>,
    ) -> Result<Self, String> {

        Self::start_routes(user_id, Routes::redirects(rules, capture_ids)?, None, None, false).await

    }

    pub(crate) async fn start_appearance(
        user_id: u64,
        guard: Arc<dyn Fn() -> Result<(), String> + Send + Sync>,
    ) -> Result<Self, String> {

        guard()?;
        let query = Arc::new(avatar_query::AvatarQuery::new(user_id)?);
        Self::start_routes(user_id, Routes::default(), Some(guard), Some(query), false).await

    }

    pub(crate) async fn start_inventory(
        user_id: u64,
        guard: Arc<dyn Fn() -> Result<(), String> + Send + Sync>,
    ) -> Result<Self, String> {

        guard()?;
        Self::start_routes(user_id, Routes::default(), Some(guard), None, true).await

    }

    pub(crate) fn arm_appearance(
        &self,
        source_user_id: u64,
        guard: Arc<dyn Fn() -> Result<(), String> + Send + Sync>,
    ) -> Result<AvatarQueryState, String> {

        check_owner(&self.shared)?;
        if !self.shared.state.lock().map_err(|_| "Avatar appearance state is unavailable")?.active {
            return Err("Avatar appearance session has stopped".into());
        }
        self.shared
            .appearance
            .as_ref()
            .ok_or("Avatar appearance query is not configured")?
            .arm(source_user_id, guard)

    }

    pub(crate) fn restore_appearance(&self) -> Result<AvatarQueryState, String> {

        check_owner(&self.shared)?;
        self.shared.appearance.as_ref().ok_or("Avatar appearance query is not configured")?.restore()

    }

    pub(crate) fn appearance_control(&self) -> Option<AppearanceControl> {

        self.shared.appearance.as_ref().map(|_| AppearanceControl { shared: Arc::downgrade(&self.shared) })

    }

    async fn start_routes(
        user_id: u64,
        routes: Routes,
        guard: Option<Arc<dyn Fn() -> Result<(), String> + Send + Sync>>,
        appearance: Option<Arc<avatar_query::AvatarQuery>>,
        catalog: bool,
    ) -> Result<Self, String> {

        if !(1..=9_007_199_254_740_991).contains(&user_id) {
            return Err("Asset proxy user identity is invalid".into());
        }
        let (tls, ca_pem) = certificate(appearance.is_some(), catalog)?;
        let client = Client::builder()
            .no_proxy()
            .redirect(Policy::none())
            .https_only(true)
            .gzip(false)
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|_| "Avatar proxy upstream client is unavailable")?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.map_err(|_| "Avatar proxy bind failed")?;
        let endpoint = format!("http://{}", listener.local_addr().map_err(|_| "Avatar proxy address is unavailable")?);
        let state = AssetProxyState {
            revision: uuid::Uuid::new_v4().to_string(),
            endpoint,
            ca_pem,
            user_id,
            appearance: None,
            connections: 0,
            connect_hosts: BTreeMap::new(),
            #[cfg(test)]
            avatar_endpoints: BTreeMap::new(),
            asset_requests: 0,
            connection_errors: 0,
            last_connection_error: None,
            served_requests: 0,
            served_bytes: 0,
            served_assets: BTreeMap::new(),
            redirected_requests: 0,
            redirected_assets: BTreeMap::new(),
            active: true,
            error: None,
            native_image_loaded: false,
            full_avatar_verified: false,
        };
        let shared = Arc::new(Shared {
            routes: Mutex::new(routes),
            state: Mutex::new(state),
            client,
            tls,
            guard: Mutex::new(guard),
            appearance,
            catalog: avatar_inventory::Catalog::new(catalog),
            #[cfg(test)]
            avatar_probe: std::sync::atomic::AtomicBool::new(false),
            #[cfg(test)]
            avatar_schema_slots: std::sync::atomic::AtomicUsize::new(0),
            #[cfg(test)]
            avatar_query: Mutex::new(avatar_transport::QueryProbe::default()),
            #[cfg(test)]
            inventory: inventory_capture::Capture::default(),
        });
        let (cancel, receiver) = watch::channel(false);
        let task = tokio::spawn(run(listener, shared.clone(), receiver));
        Ok(Self { shared, cancel, task: Some(task) })

    }

    pub(crate) fn state(&self) -> Result<AssetProxyState, String> {

        let mut state = self
            .shared
            .state
            .lock()
            .map(|state| state.clone())
            .map_err(|_| "Avatar proxy state is unavailable")?;
        state.appearance = self.shared.appearance.as_ref().map(|query| query.state()).transpose()?;
        Ok(state)

    }

    pub(crate) fn captured(&self) -> Result<Vec<CapturedAsset>, String> {

        check_owner(&self.shared)?;
        let routes = self.shared.routes.lock().map_err(|_| "Asset capture store is unavailable")?;
        Ok(routes.captured.values().cloned().collect())

    }

    pub(crate) fn prepare_client(
        &self,
        executable: &std::path::Path,
        expected_sha256: &str,
    ) -> Result<ClientTrust, String> {

        let state = self.state()?;
        if !state.active {
            return Err("Asset proxy is no longer active".into());
        }
        ClientTrust::prepare(executable, expected_sha256, &state.ca_pem)

    }

    pub(crate) fn launch_client(
        &self,
        trust: &ClientTrust,
        place_id: Option<u64>,
    ) -> Result<std::process::Child, String> {

        let state = self.state()?;
        if !state.active
            || trust.state().certificate_sha256 != format!("{:x}", Sha256::digest(state.ca_pem.trim().as_bytes()))
        {
            return Err("Player proxy trust belongs to another session".into());
        }
        trust.launch(&state.endpoint, place_id)

    }

    pub(crate) fn bind(&self, guard: Arc<dyn Fn() -> Result<(), String> + Send + Sync>) -> Result<(), String> {

        guard()?;
        *self.shared.guard.lock().map_err(|_| "Asset proxy lifecycle owner is unavailable")? = Some(guard);
        Ok(())

    }

    pub(crate) async fn stop(mut self) -> Result<(), String> {

        self.cancel.send_replace(true);
        if let Some(task) = self.task.take() {
            task.await.map_err(|_| "Avatar proxy shutdown failed")?;
        }
        Ok(())

    }
}

impl Drop for AssetProxy {
    fn drop(&mut self) {

        self.cancel.send_replace(true);

    }
}

async fn run(listener: TcpListener, shared: Arc<Shared>, mut cancel: watch::Receiver<bool>) {

    let mut tasks = JoinSet::new();
    let mut lifecycle = tokio::time::interval(Duration::from_millis(100));
    lifecycle.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            biased;
            _ = cancel.changed() => break,
            _ = lifecycle.tick() => {
                if let Err(error) = check_owner(&shared) {
                    if let Ok(mut state) = shared.state.lock() { state.error = Some(error); }
                    break;
                }
            },
            Some(_) = tasks.join_next(), if !tasks.is_empty() => {},
            accepted = listener.accept(), if tasks.len() < max_connections => {
                let Ok((stream, peer)) = accepted else { break; };
                if !peer.ip().is_loopback() { continue; }
                if let Ok(mut state) = shared.state.lock() {
                    state.connections = state.connections.saturating_add(1);
                }
                let shared = shared.clone();
                tasks.spawn(async move {
                    if let Err(error) = connection(stream, shared.clone()).await
                        && let Ok(mut state) = shared.state.lock()
                    {
                        state.connection_errors = state.connection_errors.saturating_add(1);
                        state.last_connection_error = Some(error);
                    }
                });
            }
        }
    }
    tasks.abort_all();
    while tasks.join_next().await.is_some() {}
    if let Ok(mut state) = shared.state.lock() {
        state.active = false;
    }

}

struct Request {
    method: String,
    path: String,
    headers: Vec<(String, Vec<u8>)>,
    body: Vec<u8>,
}

impl Request {
    fn normalize(&mut self, host: &str) {

        // home sends this account-avatar read with a duplicate slash.
        if host == "avatar.roblox.com"
            && self.method == "GET"
            && self.path.split('?').next() == Some("//v2/avatar/avatar")
        {
            self.path.remove(0);
        }

    }
}

fn upstream_url(host: &str, target: &str) -> Result<Url, String> {

    connect_host(&format!("{host}:443"))?;
    if !target.starts_with('/') || target.bytes().any(|byte| byte <= b' ' || matches!(byte, 0x7f | b'\\' | b'#')) {
        return Err("Proxy request target is unsupported".into());
    }
    // concatenate after the fixed authority; a leading double slash is still a path.
    let url = Url::parse(&format!("https://{host}{target}")).map_err(|_| "Invalid proxy upstream URL")?;
    let (path, query) = target.split_once('?').map_or((target, None), |(path, query)| (path, Some(query)));
    if url.scheme() != "https"
        || url.host_str() != Some(host)
        || url.port_or_known_default() != Some(443)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.path() != path
        || url.query() != query
    {
        return Err("Proxy request target changed during URL parsing".into());
    }
    Ok(url)

}

async fn request(stream: &mut (impl AsyncRead + Unpin), pending: &mut Vec<u8>) -> Result<Option<Request>, String> {

    loop {

        let mut headers = [httparse::EMPTY_HEADER; 64];
        let mut parsed = httparse::Request::new(&mut headers);
        if let httparse::Status::Complete(end) = parsed.parse(pending).map_err(|_| "Invalid proxy HTTP request")? {

            if end > max_headers || !matches!(parsed.version, Some(0 | 1)) {
                return Err("Proxy headers exceed their bound".into());
            }
            let method = parsed.method.ok_or("Proxy method is missing")?.to_string();
            let path = parsed.path.ok_or("Proxy path is missing")?.to_string();
            let headers: Vec<_> = parsed
                .headers
                .iter()
                .map(|header| (header.name.to_ascii_lowercase(), header.value.to_vec()))
                .collect();
            if headers.iter().any(|(name, _)| name == "transfer-encoding") {
                return Err("Chunked proxy requests are unsupported".into());
            }
            let lengths: Vec<_> = headers.iter().filter(|(name, _)| name == "content-length").collect();
            if lengths.len() > 1 {
                return Err("Duplicated proxy Content-Length".into());
            }
            let size = match lengths.first() {

                Some((_, value)) => std::str::from_utf8(value)
                    .ok()
                    .and_then(|value| value.parse::<usize>().ok())
                    .ok_or("Invalid proxy Content-Length")?,
                None => 0,

            };
            if size > max_body {
                return Err("Proxy request exceeds its body bound".into());
            }
            while pending.len() < end + size {
                if timeout(Duration::from_secs(30), stream.read_buf(pending))
                    .await
                    .map_err(|_| "Proxy body timed out")?
                    .map_err(|_| "Proxy body read failed")?
                    == 0
                {
                    return Err("Proxy body ended early".into());
                }
            }
            let body = pending[end..end + size].to_vec();
            pending.drain(..end + size);
            return Ok(Some(Request { method, path, headers, body }));

        }
        if pending.len() >= max_headers {
            return Err("Proxy headers exceed their bound".into());
        }
        if timeout(Duration::from_secs(30), stream.read_buf(pending))
            .await
            .map_err(|_| "Proxy headers timed out")?
            .map_err(|_| "Proxy header read failed")?
            == 0
        {

            if pending.is_empty() {
                return Ok(None);
            }
            return Err("Proxy headers ended early".into());

        }

    }

}

async fn connection(mut stream: TcpStream, shared: Arc<Shared>) -> Result<(), String> {

    let mut pending = Vec::new();
    let connect = request(&mut stream, &mut pending).await?.ok_or("Proxy CONNECT is missing")?;
    let host = connect_host(&connect.path)?;
    if connect.method != "CONNECT" || !connect.body.is_empty() || !pending.is_empty() {
        return Err("Only a bounded HTTPS CONNECT is supported".into());
    }
    check_owner(&shared)?;
    {

        let mut state = shared.state.lock().map_err(|_| "Asset proxy state is unavailable")?;
        let count = state.connect_hosts.entry(host_group(&host)).or_default();
        *count = count.saturating_add(1);

    }
    let inspect = inspect_host(&shared, &host);
    #[cfg(test)]
    let inspect = inspect || avatar_transport::enabled(&shared, &host) || inventory_capture::enabled(&shared, &host);
    if !inspect {

        let mut upstream = timeout(Duration::from_secs(5), TcpStream::connect((host.as_str(), 443)))
            .await
            .map_err(|_| "Proxy tunnel timed out")?
            .map_err(|_| "Proxy tunnel failed")?;
        stream
            .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            .await
            .map_err(|_| "Proxy CONNECT write failed")?;
        tokio::io::copy_bidirectional(&mut stream, &mut upstream).await.map_err(|_| "Proxy tunnel closed")?;
        return Ok(());

    }
    stream
        .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
        .await
        .map_err(|_| "Proxy CONNECT write failed")?;
    let mut stream = timeout(Duration::from_secs(10), shared.tls.accept(stream))
        .await
        .map_err(|_| "Proxy TLS timed out")?
        .map_err(|_| "Proxy TLS handshake failed")?;
    while let Some(request) = request(&mut stream, &mut pending).await? {
        forward(&mut stream, &shared, &host, request).await?;
    }
    Ok(())

}

async fn forward(
    stream: &mut (impl AsyncWrite + Unpin),
    shared: &Shared,
    host: &str,
    mut request: Request,
) -> Result<(), String> {

    check_owner(shared)?;
    #[cfg(test)]
    let mut inventory = inventory_capture::Probe::start(shared, host, &request)?;
    request.normalize(host);
    let catalog_response = shared.catalog.prepare(host, &mut request)?;
    let appearance_trace =
        shared.appearance.as_ref().map(|query| query.prepare(host, &mut request)).transpose()?.flatten();
    if let (Some(query), Some(trace)) = (&shared.appearance, appearance_trace) {
        query.check(trace)?;
    }
    if asset_host(host) {

        let mut state = shared.state.lock().map_err(|_| "Asset proxy state is unavailable")?;
        state.asset_requests = state.asset_requests.saturating_add(1);

    }
    #[cfg(test)]
    if avatar_transport::enabled(shared, host) {

        avatar_transport::observe_request(shared, &request.method, &request.path)?;
        if !matches!(request.method.as_str(), "GET" | "HEAD") {
            return Err("Scoped avatar observation only forwards read requests".into());
        }

    }
    #[cfg(test)]
    let avatar_trace = avatar_transport::prepare(shared, host, &mut request)?;
    if !matches!(request.method.as_str(), "GET" | "POST" | "HEAD") {
        return Err("Proxy asset method or path is unsupported".into());
    }
    let redirects = shared
        .routes
        .lock()
        .map_err(|_| "Asset redirect routes are unavailable")?
        .rewrite(host, &mut request)?;
    let url = upstream_url(host, &request.path)?;
    if !redirects.is_empty() {

        let mut state = shared.state.lock().map_err(|_| "Asset proxy state is unavailable")?;
        state.redirected_requests = state.redirected_requests.saturating_add(1);
        for (source_id, target_id) in redirects {

            let delivery =
                state.redirected_assets.entry(source_id).or_insert(RedirectDelivery { target_id, requests: 0 });
            delivery.requests = delivery.requests.saturating_add(1);

        }

    }
    let payload = if request.method == "GET" {
        shared
            .routes
            .lock()
            .map_err(|_| "Avatar proxy routes are unavailable")?
            .payload(host, &request.path)
    } else {
        None
    };
    let capture_id = if request.method == "GET" {
        shared
            .routes
            .lock()
            .map_err(|_| "Asset capture routes are unavailable")?
            .capture_id(host, &request.path)
    } else {
        None
    };
    if let Some(payload) = payload {

        response(stream, 200, payload.mime, &payload.bytes).await?;
        let mut state = shared.state.lock().map_err(|_| "Avatar proxy state is unavailable")?;
        state.served_requests = state.served_requests.saturating_add(1);
        state.served_bytes = state.served_bytes.saturating_add(payload.bytes.len() as u64);
        let delivered = state.served_assets.entry(payload.asset_id).or_insert_with(|| AssetDelivery {
            kind: payload.kind.to_string(),
            sha256: payload.sha256.clone(),
            requests: 0,
            bytes: 0,
        });
        delivered.requests = delivered.requests.saturating_add(1);
        delivered.bytes = delivered.bytes.saturating_add(payload.bytes.len() as u64);
        return Ok(());

    }
    let batch = host == "assetdelivery.roblox.com" && request.path == "/v1/assets/batch" && request.method == "POST";
    let batch_body = if batch { Some(batch_bytes(&request)?) } else { None };
    let head = request.method == "HEAD";
    let method = Method::from_bytes(request.method.as_bytes()).map_err(|_| "Invalid asset request method")?;
    let mut upstream = shared.client.request(method, url).body(request.body);
    for (name, value) in request.headers {
        if !matches!(name.as_str(), "host" | "connection" | "proxy-connection" | "proxy-authorization" | "content-length") {
            upstream = upstream.header(name, value);
        }
    }
    let mut upstream = upstream.send().await.map_err(|_| "Avatar proxy upstream request failed")?;
    let status = upstream.status().as_u16();
    #[cfg(test)]
    if let Some(probe) = inventory.as_mut() {
        probe.response(status, upstream.headers());
    }
    if let (Some(query), Some(trace)) = (&shared.appearance, appearance_trace) {
        query.check(trace)?;
    }
    #[cfg(test)]
    if avatar_transport::enabled(shared, host) {
        avatar_transport::observe_response(shared, &request.method, &request.path, status)?;
    }
    let mut headers = upstream.headers().clone();
    if let Some(trace) = appearance_trace {
        avatar_query::response_headers(&mut headers, trace);
    }
    #[cfg(test)]
    let mut headers = avatar_transport::response_headers(headers, avatar_trace);
    #[cfg(test)]
    let mut schema = avatar_transport::BodyProbe::start(
        shared,
        host,
        &request.method,
        &request.path,
        status,
        &headers,
        avatar_trace,
    );
    let appearance_body = status == 200 && appearance_trace.is_some_and(avatar_query::Trace::buffered);
    let buffer_limit = if appearance_body {
        avatar_query::max_body
    } else if catalog_response.is_some() {
        avatar_inventory::max_json
    } else {
        max_body
    };
    let catalog_body = catalog_response.is_some() && status == 200 && !head;
    let buffered = (batch_body.is_some() && status == 200) || appearance_body || catalog_body;
    if buffered && upstream.content_length().is_some_and(|size| size > buffer_limit as u64) {
        return Err("Asset response exceeds its bound".into());
    }
    if matches!(status, 301 | 302 | 303 | 307 | 308)
        && let Some(asset_id) = capture_id
    {
        if let Some(location) = headers.get("location").and_then(|value| value.to_str().ok()) {

            let location = cdn_url(location)?;
            let mut routes = shared.routes.lock().map_err(|_| "Asset capture routes are unavailable")?;
            if routes.owners.get(&location).is_some_and(|owner| *owner != asset_id) {
                return Err("Asset redirect location has conflicting owners".into());
            }
            if routes.capture_locations.len() >= max_routes || routes.owners.len() >= max_routes {
                return Err("Asset redirect route bound is exhausted".into());
            }
            routes.owners.insert(location.clone(), asset_id);
            routes.capture_locations.insert(location, asset_id);

        }
    }
    check_owner(shared)?;
    let chunked = if buffered {
        false
    } else {
        upstream_head(stream, status, &headers, None, head).await?
    };
    let mut capture_body = status == 200 && !head && !headers.contains_key("content-range") && capture_id.is_some();
    let mut bytes = Vec::new();
    while let Some(chunk) = upstream.chunk().await.map_err(|_| "Asset response read failed")? {

        check_owner(shared)?;
        #[cfg(test)]
        if let Some(probe) = inventory.as_mut() {
            probe.push(&chunk);
        }
        if let (Some(query), Some(trace)) = (&shared.appearance, appearance_trace) {
            query.check(trace)?;
        }
        #[cfg(test)]
        if let Some(schema) = schema.as_mut() {
            schema.push(&chunk);
        }
        if buffered {

            if chunk.len() > buffer_limit.saturating_sub(bytes.len()) {
                return Err("Asset response exceeds its bound".into());
            }
            bytes.extend_from_slice(&chunk);

        } else {

            if capture_body {
                if chunk.len() > max_capture_body.saturating_sub(bytes.len()) {

                    capture_body = false;
                    bytes = Vec::new();
                    shared.state.lock().map_err(|_| "Asset proxy state is unavailable")?.error =
                        Some("Asset capture body exceeds its bound".into());

                } else {
                    bytes.extend_from_slice(&chunk);
                }
            }
            if chunked && !chunk.is_empty() {
                stream
                    .write_all(format!("{:x}\r\n", chunk.len()).as_bytes())
                    .await
                    .map_err(|_| "Asset chunk write failed")?;
            }
            stream.write_all(&chunk).await.map_err(|_| "Asset response write failed")?;
            if chunked && !chunk.is_empty() {
                stream.write_all(b"\r\n").await.map_err(|_| "Asset chunk write failed")?;
            }

        }

    }
    if status == 200
        && !head
        && let Some(body) = batch_body
    {

        // publish routes before releasing the batch response to the native downloader.
        let decoded = decoded_body(&bytes, headers.get("content-encoding").map(|value| value.as_bytes()))?;
        if let Err(error) =
            shared.routes.lock().map_err(|_| "Avatar proxy routes are unavailable")?.batch(&body, &decoded)
        {
            shared.state.lock().map_err(|_| "Asset proxy state is unavailable")?.error = Some(error);
        }

    }
    check_owner(shared)?;
    if let (Some(query), Some(trace)) = (&shared.appearance, appearance_trace) {
        query.check(trace)?;
    }
    if capture_body && let Some(asset_id) = capture_id {

        let result = if bytes.is_empty() || bytes.len() > max_capture_body {
            Err("Asset capture body exceeds its bound".to_string())
        } else {

            let asset = CapturedAsset {
                asset_id,
                variant: String::new(),
                mime: headers
                    .get("content-type")
                    .and_then(|value| value.to_str().ok())
                    .unwrap_or("application/octet-stream")
                    .trim()
                    .to_ascii_lowercase(),
                encoding: headers
                    .get("content-encoding")
                    .and_then(|value| value.to_str().ok())
                    .unwrap_or("identity")
                    .trim()
                    .to_ascii_lowercase(),
                bytes: Arc::from(bytes.as_slice()),
                sha256: format!("{:x}", Sha256::digest(&bytes)),
                requests: 1,
            };
            shared
                .routes
                .lock()
                .map_err(|_| "Asset capture store is unavailable")?
                .record(host, &request.path, asset)

        };
        if let Err(error) = result {
            shared.state.lock().map_err(|_| "Asset proxy state is unavailable")?.error = Some(error);
        }

    }
    if catalog_body {

        let (rewritten, changed) = shared.catalog.apply(
            catalog_response.ok_or("Local catalog response context disappeared")?,
            &bytes,
            headers.get("content-encoding").map(|value| value.as_bytes()),
            &|| check_owner(shared),
        )?;
        check_owner(shared)?;
        bytes = rewritten;
        for name in [
            "content-encoding",
            "content-length",
            "content-md5",
            "digest",
            "etag",
            "last-modified",
        ] {
            headers.remove(name);
        }
        headers.insert("cache-control", reqwest::header::HeaderValue::from_static("no-store"));
        shared.catalog.record(changed);
        #[cfg(test)]
        if let Some(probe) = inventory.as_mut() {
            probe.rewritten(&bytes);
        }

    }
    if buffered {

        upstream_head(stream, status, &headers, Some(bytes.len()), head).await?;
        check_owner(shared)?;
        if let (Some(query), Some(trace)) = (&shared.appearance, appearance_trace) {
            query.check(trace)?;
        }
        stream.write_all(&bytes).await.map_err(|_| "Asset response write failed")?;

    } else if chunked {
        stream.write_all(b"0\r\n\r\n").await.map_err(|_| "Asset chunk write failed")?;
    }
    stream.flush().await.map_err(|_| "Asset response flush failed")?;
    #[cfg(test)]
    if let Some(probe) = inventory.as_mut() {
        probe.complete = true;
    }
    if let (Some(query), Some(trace)) = (&shared.appearance, appearance_trace) {
        query.finish(trace, status)?;
    }
    #[cfg(test)]
    if let Some(schema) = schema {
        schema.finish(shared)?;
    }
    Ok(())

}

fn inspect_host(shared: &Shared, host: &str) -> bool {

    if shared.catalog.inspect(host) {
        true
    } else if shared.appearance.is_some() {
        host == "avatar.roblox.com"
    } else {
        asset_host(host)
    }

}

async fn upstream_head(
    stream: &mut (impl AsyncWrite + Unpin),
    status: u16,
    headers: &reqwest::header::HeaderMap,
    length: Option<usize>,
    head: bool,
) -> Result<bool, String> {

    let no_body = head || matches!(status, 204 | 304);
    let length = length
        .map(|length| length as u64)
        .or_else(|| {
            headers.get("content-length")?.to_str().ok()?.parse::<u64>().ok()
        });
    let chunked = !no_body && length.is_none();
    stream
        .write_all(format!("HTTP/1.1 {status} Upstream\r\n").as_bytes())
        .await
        .map_err(|_| "Asset response header write failed")?;
    for (name, value) in headers {

        if matches!(name.as_str(), "connection" | "transfer-encoding" | "proxy-connection" | "trailer" | "content-length") || headers.get_all("connection").iter().any(|value| value.to_str().is_ok_and(|value| {
            value.split(',').any(|token| token.trim().eq_ignore_ascii_case(name.as_str()))
        })) {
            continue;
        }
        stream.write_all(name.as_str().as_bytes()).await.map_err(|_| "Asset response header write failed")?;
        stream.write_all(b": ").await.map_err(|_| "Asset response header write failed")?;
        stream.write_all(value.as_bytes()).await.map_err(|_| "Asset response header write failed")?;
        stream.write_all(b"\r\n").await.map_err(|_| "Asset response header write failed")?;

    }
    if status != 204
        && let Some(length) = length
    {
        stream
            .write_all(format!("content-length: {length}\r\n").as_bytes())
            .await
            .map_err(|_| "Asset response header write failed")?;
    } else if chunked {
        stream
            .write_all(b"transfer-encoding: chunked\r\n")
            .await
            .map_err(|_| "Asset response header write failed")?;
    }
    stream.write_all(b"\r\n").await.map_err(|_| "Asset response header write failed")?;
    Ok(chunked)

}

async fn response(stream: &mut (impl AsyncWrite + Unpin), status: u16, mime: &str, bytes: &[u8]) -> Result<(), String> {

    let header = format!("HTTP/1.1 {status} OK\r\ncontent-type: {mime}\r\ncontent-length: {}\r\ncache-control: no-store\r\n\r\n", bytes.len());
    stream.write_all(header.as_bytes()).await.map_err(|_| "Asset replacement header write failed")?;
    stream.write_all(bytes).await.map_err(|_| "Asset replacement write failed")?;
    stream.flush().await.map_err(|_| "Asset replacement flush failed")?;
    Ok(())

}

fn batch_bytes(request: &Request) -> Result<Vec<u8>, String> {

    let encoding: Vec<_> = request.headers.iter().filter(|(name, _)| name == "content-encoding").collect();
    if encoding.len() > 1 {
        return Err("Duplicated asset batch encoding".into());
    }
    decoded_body(&request.body, encoding.first().map(|(_, value)| value.as_slice()))

}

fn decoded_body(body: &[u8], encoding: Option<&[u8]>) -> Result<Vec<u8>, String> {

    if body.len() > max_body {
        return Err("Encoded asset batch exceeds its bound".into());
    }
    let encoding = encoding.map(|value| value.trim_ascii());
    if encoding.is_none() || encoding.is_some_and(|value| value.eq_ignore_ascii_case(b"identity")) {
        return Ok(body.to_vec());
    }
    let decoder: Box<dyn Read + '_> = match encoding {

        Some(value) if value.eq_ignore_ascii_case(b"gzip") => Box::new(flate2::read::GzDecoder::new(body)),
        Some(value) if value.eq_ignore_ascii_case(b"zstd") => Box::new(
            zstd::stream::read::Decoder::new(body).map_err(|_| "Asset batch zstd is invalid")?,
        ),
        _ => return Err("Unsupported asset batch encoding".into()),

    };
    let mut bytes = Vec::new();
    decoder
        .take((max_body + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "Asset batch compression is invalid")?;
    if bytes.len() > max_body {
        return Err("Decoded asset batch exceeds its bound".into());
    }
    Ok(bytes)

}

fn check_owner(shared: &Shared) -> Result<(), String> {

    let guard = shared.guard.lock().map_err(|_| "Asset proxy lifecycle owner is unavailable")?.clone();
    if let Some(guard) = guard {
        guard()?;
    }
    Ok(())

}

fn number(value: &serde_json::Value) -> Option<u64> {

    value.as_u64().or_else(|| value.as_str()?.parse().ok())

}

fn identifier(value: &serde_json::Value) -> Option<String> {

    let value = value.as_str().map(str::to_string).or_else(|| value.as_u64().map(|id| id.to_string()))?;
    (!value.is_empty() && value.len() <= 64 && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'))
        .then_some(value)

}

fn asset_host(host: &str) -> bool {

    host == "assetdelivery.roblox.com"
        || host == "contentdelivery.roblox.com"
        || host == "rbxcdn.com"
        || host.strip_suffix(".rbxcdn.com").is_some_and(|prefix| !prefix.is_empty() && !prefix.contains('.'))

}

fn host_group(host: &str) -> &'static str {

    // retain only these fixed labels, never caller-controlled host names.
    match host {

        "avatar.roblox.com" => "avatar",
        "apis.roblox.com" => "apis",
        "users.roblox.com" => "users",
        "thumbnails.roblox.com" => "thumbnails",
        _ if asset_host(host) => "assets",
        _ => "other",

    }

}

fn asset_request(path: &str) -> Option<(Url, u64)> {

    if !path.starts_with('/') || path.starts_with("//") {
        return None;
    }
    let url = Url::parse(&format!("https://assetdelivery.roblox.com{path}")).ok()?;
    if !matches!(url.path(), "/v1/asset" | "/v1/asset/") || url.fragment().is_some() {
        return None;
    }
    let ids: Vec<_> = url.query_pairs().filter(|(key, _)| key == "id").collect();
    if ids.len() != 1 {
        return None;
    }
    let id = ids[0].1.parse::<u64>().ok()?;
    (1..=9_007_199_254_740_991).contains(&id).then_some((url, id))

}

fn connect_host(authority: &str) -> Result<String, String> {

    let host = authority.strip_suffix(":443").ok_or("Only HTTPS port 443 is supported")?;
    if host.len() > 253
        || !host
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'-'))
        || !(asset_host(host) || host.ends_with(".roblox.com") || host == "roblox.com")
    {
        return Err("Proxy CONNECT host is outside Roblox".into());
    }
    Ok(host.to_string())

}

fn cdn_url(value: &str) -> Result<String, String> {

    if value.len() > 4096 {
        return Err("Asset CDN location exceeds its bound".into());
    }
    let mut url = Url::parse(value).map_err(|_| "Asset CDN location is invalid")?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || url.fragment().is_some()
        || !url.host_str().is_some_and(|host| asset_host(host) && host != "assetdelivery.roblox.com")
    {
        return Err(format!("Asset CDN location is outside its owner (scheme={}, host={})",
            url.scheme(), url.host_str().unwrap_or("missing")));
    }
    // contentdelivery may identify the resource in its query, unlike hash-addressed rbxcdn paths.
    if url.host_str() != Some("contentdelivery.roblox.com") {
        url.set_query(None);
    }
    Ok(url.to_string())

}

fn certificate(avatar: bool, catalog: bool) -> Result<(TlsAcceptor, String), String> {

    let mut params = CertificateParams::default();
    params
        .distinguished_name
        .push(rcgen::DnType::CommonName, format!("A7OMIC Asset Proxy {}", uuid::Uuid::new_v4()));
    params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    let key = KeyPair::generate().map_err(|_| "Proxy CA key generation failed")?;
    let ca = params.self_signed(&key).map_err(|_| "Proxy CA signing failed")?;
    let issuer = Issuer::new(params, key);
    let mut names: Vec<String> = if avatar {
        vec!["avatar.roblox.com".into()]
    } else {
        vec!["assetdelivery.roblox.com".into(), "contentdelivery.roblox.com".into(), "rbxcdn.com".into(), "*.rbxcdn.com".into()]
    };
    if catalog {
        names.extend(["avatar.roblox.com", "catalog.roblox.com"].map(String::from));
    }
    #[cfg(test)]
    let names = if avatar {
        names
    } else {
        names
            .into_iter()
            .chain(
                [
                    "avatar.roblox.com",
                    "inventory.roblox.com",
                    "catalog.roblox.com",
                    "apis.roblox.com",
                ]
                .map(String::from),
            )
            .collect::<Vec<_>>()
    };
    let mut leaf = CertificateParams::new(names).map_err(|_| "Proxy certificate names failed")?;
    leaf.extended_key_usages.push(rcgen::ExtendedKeyUsagePurpose::ServerAuth);
    leaf.use_authority_key_identifier_extension = true;
    let key = KeyPair::generate().map_err(|_| "Proxy TLS key generation failed")?;
    let certificate = leaf.signed_by(&key, &issuer).map_err(|_| "Proxy TLS signing failed")?;
    let key = rustls::pki_types::PrivatePkcs8KeyDer::from(key.serialize_der());
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let mut config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|_| "Proxy TLS protocols are unavailable")?
        .with_no_client_auth()
        .with_single_cert(vec![certificate.der().clone(), ca.der().clone()], key.into())
        .map_err(|_| "Proxy TLS configuration failed")?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok((TlsAcceptor::from(Arc::new(config)), ca.pem()))

}

#[cfg(test)]
#[path = "../../tests/unit/shared/asset_proxy.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/unit/shared/asset_proxy_native.rs"]
mod native_tests;

#[cfg(test)]
#[path = "../../tests/unit/shared/asset_capture.rs"]
mod capture_tests;

#[cfg(test)]
#[path = "../../tests/unit/shared/avatar_transport.rs"]
mod avatar_transport;

#[cfg(test)]
#[path = "../../tests/unit/shared/inventory_capture.rs"]
mod inventory_capture;
