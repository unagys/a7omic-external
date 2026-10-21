use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use reqwest::blocking::{Client, Response};
use reqwest::header::HeaderValue;
use reqwest::{Url, redirect::Policy};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

const max_id: u64 = 9_007_199_254_740_991;
const max_asset_bytes: usize = 8 * 1024 * 1024;
const max_total_bytes: usize = 128 * 1024 * 1024;
const api_root: &str = "https://apis.roblox.com/asset-delivery-api/v1/assetId/";

#[derive(Deserialize)]
struct Input {
    user_id: u64,
    profile_sha256: String,
    missing: Vec<Missing>,
}

#[derive(Deserialize)]
struct Missing {
    id: u64,
}

#[derive(Serialize)]
struct Asset {
    id: u64,
    filename: String,
    bytes: usize,
    sha256: String,
    source_host: String,
}

#[derive(Serialize)]
struct Receipt {
    user_id: u64,
    profile_sha256: String,
    input_sha256: String,
    requested: Vec<u64>,
    assets: Vec<Asset>,
    error: Option<String>,
    requested_assets_downloaded: bool,
    local_character_installed: bool,
    full_avatar_verified: bool,
}

struct Delivery {
    api: Client,
    cdn: Client,
    key: HeaderValue,
}

impl Delivery {
    fn new(key: HeaderValue) -> Result<Self, String> {

        Ok(Self { api: client(true)?, cdn: client(true)?, key })

    }

    fn download(&self, id: u64) -> Result<(Vec<u8>, String), String> {

        let url = Url::parse(&format!("{api_root}{id}")).map_err(|_| "Asset API URL is invalid")?;
        let location = self.location(url)?;
        self.content(location, max_asset_bytes)

    }

    fn location(&self, url: Url) -> Result<Url, String> {

        // never put the key in client defaults or attach it to the CDN request.
        if url.scheme() != "https"
            || url.host_str() != Some("apis.roblox.com")
            || url.port().is_some()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
        {
            return Err("Asset API origin is unsupported".into());
        }
        let response = self
            .api
            .get(url)
            .header("x-api-key", self.key.clone())
            .send()
            .map_err(|_| "Asset API request failed")?;
        parse_location(&response_body(response, 64 * 1024)?)

    }

    fn content(&self, location: Url, limit: usize) -> Result<(Vec<u8>, String), String> {

        let host = location.host_str().ok_or("Asset CDN host is missing")?.to_owned();
        let response = self.cdn.get(location).send().map_err(|_| "Asset CDN request failed")?;
        let bytes = response_body(response, limit)?;
        if bytes.is_empty() {
            return Err("Asset CDN payload is empty".into());
        }
        Ok((bytes, host))

    }
}

fn client(https_only: bool) -> Result<Client, String> {

    Client::builder()
        .https_only(https_only)
        .no_proxy()
        .redirect(Policy::none())
        .retry(reqwest::retry::never())
        .gzip(true)
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|_| "Asset HTTP client is unavailable".into())

}

fn response_body(response: Response, limit: usize) -> Result<Vec<u8>, String> {

    if response.status() != reqwest::StatusCode::OK {
        return Err(format!("Asset request returned HTTP {}", response.status().as_u16()));
    }
    if response.headers().contains_key(reqwest::header::CONTENT_RANGE) {
        return Err("Asset response is partial".into());
    }
    if response.content_length().is_some_and(|size| size > limit as u64) {
        return Err("Asset response exceeds its byte bound".into());
    }
    bounded(response, limit)

}

fn bounded(reader: impl Read, limit: usize) -> Result<Vec<u8>, String> {

    let mut bytes = Vec::new();
    reader.take(limit as u64 + 1).read_to_end(&mut bytes).map_err(|_| "Asset input could not be read")?;
    if bytes.len() > limit {
        return Err("Asset response exceeds its byte bound".into());
    }
    Ok(bytes)

}

fn parse_location(bytes: &[u8]) -> Result<Url, String> {

    let value: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| "Asset API response is invalid JSON")?;
    if value.get("errors").is_some_and(|errors| errors.as_array().is_none_or(|items| !items.is_empty())) {
        return Err("Asset API returned a service error".into());
    }
    let location = value.get("location").and_then(|value| value.as_str()).ok_or("Asset API location is missing")?;
    let url = Url::parse(location).map_err(|_| "Asset API location is invalid")?;
    let host = url.host_str().ok_or("Asset CDN host is missing")?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || url.fragment().is_some()
        || !(host == "rbxcdn.com" || host.ends_with(".rbxcdn.com"))
    {
        return Err("Asset CDN origin is unsupported".into());
    }
    Ok(url)

}

fn read_input(path: &Path) -> Result<(Input, String), String> {

    let bytes = bounded(File::open(path).map_err(|_| "Asset manifest could not be opened")?, 256 * 1024)?;
    let input: Input = serde_json::from_slice(&bytes).map_err(|_| "Asset manifest is invalid")?;
    let mut ids = BTreeSet::new();
    if !(1..=max_id).contains(&input.user_id)
        || input.profile_sha256.len() != 64
        || !input.profile_sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
        || input.missing.is_empty()
        || input.missing.len() > 128
        || input.missing.iter().any(|item| !(1..=max_id).contains(&item.id) || !ids.insert(item.id))
    {
        return Err("Asset manifest identity or missing-ID coverage is invalid".into());
    }
    Ok((input, format!("{:x}", Sha256::digest(&bytes))))

}

fn read_key(path: &Path) -> Result<HeaderValue, String> {

    let bytes = Zeroizing::new(bounded(File::open(path).map_err(|_| "API key file could not be opened")?, 8192)?);
    let value = std::str::from_utf8(&bytes).map_err(|_| "API key file is not UTF-8")?.trim_end_matches(['\r', '\n']);
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err("API key file must contain one nonempty key".into());
    }
    let mut header = HeaderValue::from_str(value).map_err(|_| "API key format is invalid")?;
    header.set_sensitive(true);
    Ok(header)

}

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {

    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|_| "Asset output already exists or could not be created")?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|_| "Asset output could not be saved".into())

}

fn collect(input_path: &Path, key_path: &Path, output: &Path) -> Result<(), String> {

    if !input_path.is_absolute() || !key_path.is_absolute() || !output.is_absolute() {
        return Err("Manifest, key file and output paths must be absolute".into());
    }
    let (input, input_sha256) = read_input(input_path)?;
    let delivery = Delivery::new(read_key(key_path)?)?;
    fs::create_dir(output).map_err(|_| "Asset output directory must be absent with an existing parent")?;
    let mut receipt = Receipt {
        user_id: input.user_id,
        profile_sha256: input.profile_sha256,
        input_sha256,
        requested: input.missing.iter().map(|item| item.id).collect(),
        assets: Vec::new(),
        error: None,
        requested_assets_downloaded: false,
        local_character_installed: false,
        full_avatar_verified: false,
    };
    let mut total = 0usize;
    for item in input.missing {

        let result = (|| {

            let (bytes, source_host) = delivery.download(item.id)?;
            total = total
                .checked_add(bytes.len())
                .filter(|total| *total <= max_total_bytes)
                .ok_or("Asset collection exceeds its byte bound")?;
            let filename = format!("{}.bin", item.id);
            write_new(&output.join(&filename), &bytes)?;
            receipt.assets.push(Asset {
                id: item.id,
                filename,
                bytes: bytes.len(),
                sha256: format!("{:x}", Sha256::digest(&bytes)),
                source_host,
            });
            Ok::<(), String>(())

        })();
        if let Err(error) = result {

            receipt.error = Some(format!("Asset {}: {error}", item.id));
            break;

        }

    }
    receipt.requested_assets_downloaded = receipt.assets.len() == receipt.requested.len();
    let bytes = serde_json::to_vec_pretty(&receipt).map_err(|_| "Asset receipt could not be encoded")?;
    write_new(&output.join("receipt.json"), &bytes)?;
    if let Some(error) = receipt.error {
        return Err(error);
    }
    println!("Downloaded {} original assets; native installation remains unverified", receipt.assets.len());
    Ok(())

}

fn main() -> ExitCode {

    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let result = if args.len() == 3 {
        collect(&args[0], &args[1], &args[2])
    } else {
        Err("Usage: avatar_assets ABS_MANIFEST_JSON ABS_API_KEY_FILE ABS_NEW_OUTPUT_DIRECTORY".into())
    };
    match result {

        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {

            eprintln!("{error}");
            ExitCode::FAILURE

        }

    }

}

#[cfg(test)]
#[path = "../tests/unit/avatar_assets.rs"]
mod tests;
