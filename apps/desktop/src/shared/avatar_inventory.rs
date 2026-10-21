use std::io::Read;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};
use reqwest::Url;

use super::Request;

pub(super) const max_json: usize = 1024 * 1024;

#[derive(Clone)]
pub(super) enum Trace {
    Catalog,
    Inventory(Inventory),
    Outfit(u64),
}

#[derive(Clone)]
pub(super) struct Inventory {
    first: bool,
    limit: usize,
    categories: Option<Vec<(String, u64)>>,
}

struct Asset {
    kind: u64,
    name: String,
}

struct Outfit {
    name: String,
    detail: Value,
    signature: Vec<u64>,
    bytes: usize,
}

#[derive(Default)]
struct Store {
    outfits: BTreeMap<u64, Outfit>,
    order: VecDeque<u64>,
    bytes: usize,
    assets: BTreeMap<u64, Asset>,
    asset_order: VecDeque<u64>,
    asset_bytes: usize,
    labels: BTreeMap<String, Option<u64>>,
    templates: BTreeMap<(u64, u64, Vec<u64>), Value>,
    template_bytes: usize,
}

#[derive(Default)]
pub(super) struct Catalog {
    enabled: bool,
    responses: AtomicU64,
    items: AtomicU64,
    rows: AtomicU64,
    store: Mutex<Store>,
}

impl Catalog {
    pub(super) fn new(enabled: bool) -> Self {

        Self { enabled, ..Self::default() }

    }

    pub(super) fn inspect(&self, host: &str) -> bool {

        self.enabled && matches!(host, "catalog.roblox.com" | "avatar.roblox.com")

    }

    pub(super) fn prepare(&self, host: &str, request: &mut Request) -> Result<Option<Trace>, String> {

        if !self.inspect(host) {
            return Ok(None);
        }
        let read = matches!(request.method.as_str(), "GET" | "HEAD");
        let batch = read_batch(host, request);
        if !read && !batch {
            return Err("Local catalog mode only forwards reads".into());
        }
        if request.method == "HEAD" {
            return Ok(None);
        }
        let path = request.path.split('?').next().unwrap_or_default();
        let details = path.strip_prefix("/v1/catalog/items/").and_then(|path| path.strip_suffix("/details"));
        let selected = if host == "catalog.roblox.com" {
            (batch
                || details.is_some_and(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()))
                || matches!(path, "/v2/search/items/details" | "/v2/recommendations/user-inventory" | "//v2/recommendations/user-inventory"))
            .then_some(Trace::Catalog)
        } else if path == "/v1/avatar-inventory" {
            Some(Trace::Inventory(inventory_query(&request.path)))
        } else {
            path.strip_prefix("/v4/outfits/")
                .and_then(|path| path.strip_suffix("/details"))
                .and_then(|id| id.parse::<u64>().ok())
                .filter(|id| (1..=9_007_199_254_740_991).contains(id))
                .map(Trace::Outfit)
        };
        if selected.is_some() {
            request.headers.retain(|(name, _)| !matches!(name.as_str(), "if-none-match" | "if-modified-since"
                | "if-match" | "if-unmodified-since" | "range" | "if-range"));
        }
        Ok(selected)

    }

    pub(super) fn rewrite(&self, bytes: &[u8], encoding: Option<&[u8]>) -> Result<(Vec<u8>, usize), String> {

        if !self.enabled {
            return Err("Local catalog mode is inactive".into());
        }
        let mut value = decode(bytes, encoding)?;
        let mut changed = 0;
        own_item(&mut value, &mut changed)?;
        if let Some(items) = value.get_mut("data").and_then(Value::as_array_mut) {
            for item in items {
                own_item(item, &mut changed)?;
            }
        }
        let output = serde_json::to_vec(&value).map_err(|_| "Catalog response encoding failed")?;
        if output.len() > max_json {
            return Err("Rewritten catalog response exceeds its bound".into());
        }
        Ok((output, changed))

    }

    pub(super) fn apply(
        &self,
        trace: Trace,
        bytes: &[u8],
        encoding: Option<&[u8]>,
        guard: &dyn Fn() -> Result<(), String>,
    ) -> Result<(Vec<u8>, usize), String> {

        guard()?;
        if !self.enabled {
            return Err("Local catalog mode is inactive".into());
        }
        let mut value = decode(bytes, encoding)?;
        let mut changed = 0;
        match trace {

            Trace::Outfit(id) => {

                let outfit = outfit(&value, id)?;
                let mut store = self.store.lock().map_err(|_| "Local outfit cache is unavailable")?;
                guard()?;
                for asset in outfit.detail["assets"].as_array().into_iter().flatten() {
                    store.asset(asset["id"].as_u64(), asset["assetType"]["id"].as_u64(), asset["name"].as_str());
                }
                if let Some(previous) = store.outfits.remove(&id) {

                    store.bytes -= previous.bytes;
                    store.order.retain(|previous| *previous != id);

                }
                while store.outfits.len() >= 128 || outfit.bytes > (4 * max_json).saturating_sub(store.bytes) {

                    let oldest = store.order.pop_front().ok_or("Local outfit cache accounting changed")?;
                    let previous = store.outfits.remove(&oldest).ok_or("Local outfit cache order changed")?;
                    store.bytes -= previous.bytes;

                }
                store.bytes += outfit.bytes;
                store.outfits.insert(id, outfit);
                store.order.push_back(id);

            }
            Trace::Inventory(query) => {

                let mut store = self.store.lock().map_err(|_| "Local outfit cache is unavailable")?;
                guard()?;
                let added = if query.first {
                    merge(&mut value, &mut store, &query)?
                } else {
                    0
                };
                guard()?;
                self.rows.fetch_add(added as u64, Ordering::Relaxed);

            }
            Trace::Catalog => {

                own_item(&mut value, &mut changed)?;
                if let Some(items) = value.get_mut("data").and_then(Value::as_array_mut) {
                    for item in items {
                        own_item(item, &mut changed)?;
                    }
                }
                let mut store = self.store.lock().map_err(|_| "Local asset cache is unavailable")?;
                guard()?;
                for item in
                    std::iter::once(&value).chain(value.get("data").and_then(Value::as_array).into_iter().flatten())
                {

                    store.asset(item["id"].as_u64(), item["assetType"].as_u64(), item["name"].as_str());
                    for child in item.get("bundledItems").and_then(Value::as_array).into_iter().flatten() {
                        store.asset(child["id"].as_u64(), child["assetType"].as_u64(), child["name"].as_str());
                    }

                }

            }

        }
        let output = serde_json::to_vec(&value).map_err(|_| "Local inventory response encoding failed")?;
        if output.len() > max_json {
            return Err("Local inventory response exceeds its bound".into());
        }
        guard()?;
        Ok((output, changed))

    }

    pub(super) fn record(&self, changed: usize) {

        self.responses.fetch_add(1, Ordering::Relaxed);
        self.items.fetch_add(changed as u64, Ordering::Relaxed);

    }

    pub(super) fn state(&self) -> Value {

        let store = self.store.lock().ok();
        json!({"active":self.enabled,"rewrittenResponses":self.responses.load(Ordering::Relaxed),
            "ownedFlagsSet":self.items.load(Ordering::Relaxed),"serverOwnershipChanged":false,
            "mergedInventoryRows":self.rows.load(Ordering::Relaxed),
            "cachedOutfits":store.as_ref().map(|store| store.outfits.len()).unwrap_or_default(),
            "cachedAssets":store.as_ref().map(|store| store.assets.len()).unwrap_or_default(),
            "knownInventoryLabels":store.as_ref().map(|store| store.labels.len()).unwrap_or_default(),
            "nativeInventoryVerified":false,"joinVerified":false,"fullAvatarVerified":false})

    }
}

impl Store {
    fn asset(&mut self, id: Option<u64>, kind: Option<u64>, name: Option<&str>) {

        let (Some(id), Some(kind), Some(name)) = (id, kind, name) else {
            return;
        };
        if !(1..=9_007_199_254_740_991).contains(&id) || !(1..=10000).contains(&kind) || name.len() > 1024 {
            return;
        }
        if let Some(previous) = self.assets.remove(&id) {

            self.asset_bytes -= previous.name.len() + 16;
            self.asset_order.retain(|previous| *previous != id);

        }
        let bytes = name.len() + 16;
        while self.assets.len() >= 4096 || bytes > (4 * max_json).saturating_sub(self.asset_bytes) {

            let Some(oldest) = self.asset_order.pop_front() else {
                return;
            };
            let Some(previous) = self.assets.remove(&oldest) else {
                return;
            };
            self.asset_bytes -= previous.name.len() + 16;

        }
        self.asset_bytes += bytes;
        self.assets.insert(id, Asset { kind, name: name.into() });
        self.asset_order.push_back(id);

    }

    fn template(&mut self, row: &Value) {

        let Some(kind) = row["itemCategory"]["itemType"].as_u64() else {
            return;
        };
        let Some(subtype) = row["itemCategory"]["itemSubType"].as_u64() else {
            return;
        };
        let key = if kind == 1 && row.as_object().is_some_and(|row| row.len() == 5) && row.get("outfitDetail").is_none()
        {
            (1, 0, Vec::new())
        } else if kind == 2
            && let Some(assets) = row["outfitDetail"]["assets"].as_array()
        {

            let Ok(signature) = signature(assets) else { return };
            (2, subtype, signature)

        } else {
            return;
        };
        if !["acquisitionTime", "availabilityStatus", "itemName"]
            .iter()
            .all(|key| row[*key].as_str().is_some_and(|value| value.len() <= 1024))
        {
            return;
        }
        let Ok(bytes) = serde_json::to_vec(row) else { return };
        if bytes.len() > 16 * 1024 || (!self.templates.contains_key(&key) && self.templates.len() >= 128) {
            return;
        }
        let previous = self.templates.get(&key).and_then(|row| serde_json::to_vec(row).ok()).map_or(0, |row| row.len());
        if bytes.len() <= max_json.saturating_sub(self.template_bytes - previous) {

            self.template_bytes = self.template_bytes - previous + bytes.len();
            self.templates.insert(key, row.clone());

        }

    }
}

fn decode(bytes: &[u8], encoding: Option<&[u8]>) -> Result<Value, String> {

    if bytes.len() > max_json {
        return Err("Local catalog response exceeds its bound".into());
    }
    let encoding = encoding.unwrap_or(b"identity").trim_ascii();
    let reader: Box<dyn Read + '_> = if encoding.eq_ignore_ascii_case(b"gzip") {
        Box::new(flate2::read::MultiGzDecoder::new(bytes))
    } else if encoding.eq_ignore_ascii_case(b"zstd") {
        Box::new(zstd::stream::read::Decoder::new(bytes).map_err(|_| "Invalid catalog zstd response")?)
    } else if encoding.is_empty() || encoding.eq_ignore_ascii_case(b"identity") {
        Box::new(std::io::Cursor::new(bytes))
    } else {
        return Err("Unsupported catalog response encoding".into());
    };
    let mut decoded = Vec::new();
    reader
        .take((max_json + 1) as u64)
        .read_to_end(&mut decoded)
        .map_err(|_| "Catalog response decompression failed")?;
    if decoded.len() > max_json {
        return Err("Decoded catalog response exceeds its bound".into());
    }
    serde_json::from_slice(&decoded).map_err(|_| "Invalid catalog response JSON".into())

}

fn signature(assets: &[Value]) -> Result<Vec<u64>, String> {

    let types: BTreeSet<_> = assets
        .iter()
        .map(|asset| asset["assetType"]["id"].as_u64().ok_or("Outfit asset type is invalid"))
        .collect::<Result<_, _>>()?;
    Ok(if [27, 28, 29, 30, 31].iter().all(|kind| types.contains(kind)) {
        vec![27,28,29,30,31]
    } else {
        types.into_iter().collect()
    })

}

fn first_page(target: &str) -> bool {

    let Ok(url) = Url::parse(&format!("https://avatar.roblox.com{target}")) else {
        return false;
    };
    url.query_pairs().all(|(key, value)| {
        category_key(&key)
            || match key.to_ascii_lowercase().as_str() {

                "limit" | "pagesize" | "pagelimit" | "sorttype" | "sortorder" | "sortoption" => true,
                "pagetoken" | "cursor" => value.is_empty(),
                _ => false,

            }
    })

}

fn inventory_query(target: &str) -> Inventory {

    let mut query = Inventory { first: first_page(target), limit: 100, categories: None };
    let Ok(url) = Url::parse(&format!("https://avatar.roblox.com{target}")) else {
        return query;
    };
    let mut fields = BTreeMap::<u32, (Option<String>, Option<u64>)>::new();
    let mut limit_seen = false;
    for (key, value) in url.query_pairs() {

        let lower = key.to_ascii_lowercase();
        if matches!(lower.as_str(), "limit"|"pagesize"|"pagelimit") {

            let limit = value.parse::<usize>().ok().filter(|limit| (1..=1000).contains(limit));
            query.first &= !limit_seen && limit.is_some();
            query.limit = limit.unwrap_or(100);
            limit_seen = true;

        } else if let Some((index, field)) = lower.strip_prefix("itemcategories[").and_then(|key| key.split_once("]."))
        {

            let Some(index) = index.parse::<u32>().ok().filter(|index| *index < 100) else {

                query.first = false;
                continue;

            };
            let pair = fields.entry(index).or_default();
            match field {

                "itemtype" => {

                    query.first &= pair.0.is_none()
                        && !value.is_empty()
                        && value.len() <= 48
                        && value.bytes().all(|byte| byte.is_ascii_alphanumeric());
                    pair.0 = Some(value.into_owned());

                }
                "itemsubtype" => {

                    let subtype = value.parse::<u64>().ok().filter(|subtype| *subtype <= 10000);
                    query.first &= pair.1.is_none() && subtype.is_some();
                    pair.1 = subtype;

                }
                _ => query.first = false,

            }

        } else if category_key(&key) {
            query.first = false;
        }

    }
    if !fields.is_empty() {

        let mut categories = Vec::new();
        for (index, (kind, subtype)) in fields {

            query.first &= index as usize == categories.len();
            if let (Some(kind), Some(subtype)) = (kind, subtype) {
                categories.push((kind, subtype));
            } else {
                query.first = false;
            }

        }
        query.categories = Some(categories);

    }
    query

}

pub(super) fn category_key(key: &str) -> bool {

    let key = key.to_ascii_lowercase();
    if matches!(key.as_str(), "itemtype"|"itemsubtype"|"itemtypes"|"itemsubtypes"|"itemcategories"|"categories") {
        return true;
    }
    let Some((index, field)) = key.strip_prefix("itemcategories[").and_then(|key| key.split_once("].")) else {
        return false;
    };
    index.parse::<u32>().is_ok_and(|index| index < 100) && matches!(field,"itemtype"|"itemsubtype")

}

fn outfit(value: &Value, id: u64) -> Result<Outfit, String> {

    let model = value.get("outfitModel").ok_or("Native outfit model is missing")?;
    if super::number(&model["id"]) != Some(id) {
        return Err("Native outfit identity changed".into());
    }
    let assets = model["assets"]
        .as_array()
        .filter(|assets| !assets.is_empty() && assets.len() <= 256)
        .ok_or("Native outfit assets are invalid")?;
    let mut ids = BTreeSet::new();
    for asset in assets {

        let id = asset["id"]
            .as_u64()
            .filter(|id| (1..=9_007_199_254_740_991).contains(id))
            .ok_or("Native outfit asset identity is invalid")?;
        if !ids.insert(id) {
            return Err("Native outfit asset identity is duplicated".into());
        }

    }
    if !matches!(model["playerAvatarType"].as_str(), Some("R6" | "R15")) {
        return Err("Native outfit rig is invalid".into());
    }
    let mut colors = serde_json::Map::new();
    for key in [
        "headColor",
        "torsoColor",
        "leftArmColor",
        "rightArmColor",
        "leftLegColor",
        "rightLegColor",
    ] {

        let color = model["bodyColors"][key].as_str().ok_or("Native outfit color is missing")?;
        if color.len() != 6 || !color.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("Native outfit color encoding is unsupported".into());
        }
        colors.insert(format!("{key}3"), json!(color));

    }
    for key in ["height", "width", "depth", "head", "proportion", "bodyType"] {
        if !model["scale"][key].as_f64().is_some_and(f64::is_finite) {
            return Err("Native outfit scale is invalid".into());
        }
    }
    let name = model["name"]
        .as_str()
        .filter(|name| name.len() <= 1024)
        .ok_or("Native outfit name is invalid")?
        .to_string();
    let detail = json!({"assets":assets,"bodyColor3s":colors,"scales":model["scale"],"playerAvatarType":model["playerAvatarType"]});
    let bytes = serde_json::to_vec(&detail).map_err(|_| "Native outfit cache encoding failed")?.len() + name.len();
    Ok(Outfit { name, detail, signature: signature(assets)?, bytes })

}

fn merge(value: &mut Value, store: &mut Store, query: &Inventory) -> Result<usize, String> {

    if value.get("nextPageToken") != Some(&Value::Null) {
        return Ok(0);
    }
    let size = serde_json::to_vec(value).map_err(|_| "Native inventory size is unavailable")?.len();
    let mut remaining = max_json.saturating_sub(size);
    let rows = value
        .get_mut("avatarInventoryItems")
        .and_then(Value::as_array_mut)
        .ok_or("Native inventory rows are missing")?;
    let mut ids = BTreeSet::new();
    for row in rows.iter() {

        let Some(id) = row["itemId"].as_u64() else {
            continue;
        };
        let Some(kind) = row["itemCategory"]["itemType"].as_u64() else {
            continue;
        };
        let Some(subtype) = row["itemCategory"]["itemSubType"].as_u64() else {
            continue;
        };
        ids.insert((kind, subtype, id));
        store.template(row);

    }
    if let Some(categories) = &query.categories
        && categories.len() == 1
        && !rows.is_empty()
    {

        let (label, subtype) = &categories[0];
        let kind = rows[0]["itemCategory"]["itemType"].as_u64();
        if kind.is_some()
            && rows.iter().all(|row| row["itemCategory"]["itemType"].as_u64() == kind
                && row["itemCategory"]["itemSubType"].as_u64() == Some(*subtype))
        {
            if let Some(known) = store.labels.get_mut(label) {
                if *known != kind {
                    *known = None;
                }
            } else if store.labels.len() < 16 {
                store.labels.insert(label.clone(), kind);
            }
        }

    }
    let categories = if let Some(requested) = &query.categories {

        let mut categories = BTreeSet::new();
        for (label, subtype) in requested {

            let Some(Some(kind)) = store.labels.get(label) else {
                return Ok(0);
            };
            categories.insert((*kind, *subtype));

        }
        Some(categories)

    } else {
        None
    };
    let allowed = |kind, subtype| categories.as_ref().is_none_or(|categories| categories.contains(&(kind, subtype)));
    let mut added = 0;
    let mut append = |row: Value| -> Result<(), String> {

        let key = (
            row["itemCategory"]["itemType"].as_u64().ok_or("Local inventory kind is missing")?,
            row["itemCategory"]["itemSubType"].as_u64().ok_or("Local inventory subtype is missing")?,
            row["itemId"].as_u64().ok_or("Local inventory identity is missing")?,
        );
        if rows.len() >= query.limit || ids.contains(&key) {
            return Ok(());
        }
        let needed = serde_json::to_vec(&row).map_err(|_| "Local inventory item size is unavailable")?.len() + 1;
        if needed > remaining {
            return Ok(());
        }
        remaining -= needed;
        ids.insert(key);
        rows.push(row);
        added += 1;
        Ok(())

    };
    for (&id, outfit) in &store.outfits {

        let matching: Vec<_> = store
            .templates
            .iter()
            .filter(|((kind, subtype, signature), _)| *kind == 2
                && allowed(*kind, *subtype) && *signature == outfit.signature)
            .collect();
        let subtypes: BTreeSet<_> = matching.iter().map(|((_, subtype, _), _)| *subtype).collect();
        if subtypes.len() != 1 {
            continue;
        }
        let (_, template) = matching[0];
        let mut row = template.clone();
        row["itemId"] = json!(id);
        row["itemName"] = json!(outfit.name);
        row["outfitDetail"] = outfit.detail.clone();
        append(row)?;

    }
    if let Some(template) = store.templates.get(&(1, 0, Vec::new())) {
        for (&id, asset) in &store.assets {

            if !allowed(1, asset.kind) {
                continue;
            }
            let mut row = template.clone();
            row["itemId"] = json!(id);
            row["itemName"] = json!(asset.name);
            row["itemCategory"] = json!({"itemType":1,"itemSubType":asset.kind});
            append(row)?;

        }
    }
    Ok(added)

}

pub(super) fn read_batch(host: &str, request: &Request) -> bool {

    if host != "catalog.roblox.com"
        || request.method != "POST"
        || request.path != "/v1/catalog/items/details"
        || request.body.len() > 256 * 1024
        || request
            .headers
            .iter()
            .any(|(name, value)| name == "content-encoding" && value.as_slice() != b"identity")
    {
        return false;
    }
    let Ok(value) = serde_json::from_slice::<Value>(&request.body) else {
        return false;
    };
    let Some(object) = value.as_object() else { return false };
    let Some(items) = object.get("items").and_then(Value::as_array) else {
        return false;
    };
    object.len() == 1
        && !items.is_empty()
        && items.len() <= 100
        && items.iter().all(|item| {
            item.as_object().is_some_and(|item| item.len() == 2)
                && item.get("id").and_then(Value::as_u64).is_some_and(|id| (1..=9_007_199_254_740_991).contains(&id))
                && item.get("itemType").and_then(Value::as_str).is_some_and(|kind| !kind.is_empty() && kind.len() <= 32 && kind.bytes().all(|byte| byte.is_ascii_alphanumeric()))
        })

}

fn own_item(value: &mut Value, changed: &mut usize) -> Result<(), String> {

    let Some(item) = value.as_object_mut() else {
        return Ok(());
    };
    if !item.get("id").and_then(Value::as_u64).is_some_and(|id| (1..=9_007_199_254_740_991).contains(&id))
        || !item.contains_key("itemType")
    {
        return Ok(());
    }
    item.insert("owned".into(), Value::Bool(true));
    *changed += 1;
    if let Some(children) = item.get_mut("bundledItems").and_then(Value::as_array_mut) {
        for child in children {

            let child = child.as_object_mut().ok_or("Invalid bundled catalog item")?;
            if !child.get("id").and_then(Value::as_u64).is_some_and(|id| (1..=9_007_199_254_740_991).contains(&id)) {
                return Err("Invalid bundled catalog item identity".into());
            }
            child.insert("owned".into(), Value::Bool(true));
            *changed += 1;

        }
    }
    Ok(())

}

#[cfg(test)]
#[path = "../../tests/unit/shared/avatar_inventory.rs"]
mod tests;
