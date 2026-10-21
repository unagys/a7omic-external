use std::io::Read;
use std::time::Duration;

use reqwest::blocking::{Client, Response};
use reqwest::redirect::Policy;
use reqwest::Url;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::{max_asset_id, max_payload_bytes};

#[derive(Debug, PartialEq)]
pub(crate) enum FetchError {
    InvalidId,
    Network,
    Http(u16),
    Delivery(u16),
    TooLarge,
    InvalidResponse,
    InvalidLocation,
}

pub(crate) struct Fetched {
    pub(crate) bytes: Vec<u8>,
    pub(crate) sha256: String,
}

#[derive(Deserialize)]
struct Delivery {
    locations: Option<Vec<Location>>,
    errors: Option<Vec<DeliveryError>>,
}

#[derive(Deserialize)]
struct DeliveryError {
    code: u16,
}

#[derive(Deserialize)]
struct Location {
    location: String,
}

/// worker-only asset acquisition; no Player, proxy, credentials, or game calls.
pub(crate) fn fetch(id: u64) -> Result<Fetched, FetchError> {

    if !(1..=max_asset_id).contains(&id) {
        return Err(FetchError::InvalidId);
    }
    let client = Client::builder()
        .https_only(true)
        .no_proxy()
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(15))
        .user_agent("A7OMIC/SwordAssets")
        .build()
        .map_err(|_| FetchError::Network)?;
    let response = client
        .get(format!("https://assetdelivery.roblox.com/v2/assetId/{id}"))
        .send()
        .map_err(|_| FetchError::Network)?;
    let metadata = read(response, 64 * 1024)?;
    let location = delivery(&metadata)?;
    let response = client.get(location).send().map_err(|_| FetchError::Network)?;
    let bytes = read(response, max_payload_bytes)?;
    if bytes.is_empty() {
        return Err(FetchError::InvalidResponse);
    }
    let sha256 = format!("{:x}", Sha256::digest(&bytes));
    Ok(Fetched { bytes, sha256 })

}

fn delivery(bytes: &[u8]) -> Result<Url, FetchError> {

    let delivery: Delivery = serde_json::from_slice(bytes).map_err(|_| FetchError::InvalidResponse)?;
    if let Some(error) = delivery.errors.as_ref().and_then(|errors| errors.first()) {
        return Err(FetchError::Delivery(error.code));
    }
    let locations = delivery.locations.ok_or(FetchError::InvalidResponse)?;
    if locations.len() != 1 {
        return Err(FetchError::InvalidResponse);
    }
    location(&locations[0].location)

}

fn read(response: Response, limit: usize) -> Result<Vec<u8>, FetchError> {

    if !response.status().is_success() {
        return Err(FetchError::Http(response.status().as_u16()));
    }
    if response.content_length().is_some_and(|count| count > limit as u64) {
        return Err(FetchError::TooLarge);
    }
    let mut bytes = Vec::new();
    response.take(limit as u64 + 1).read_to_end(&mut bytes).map_err(|_| FetchError::Network)?;
    if bytes.len() > limit {
        return Err(FetchError::TooLarge);
    }
    Ok(bytes)

}

fn location(value: &str) -> Result<Url, FetchError> {

    if value.len() > 4096 {
        return Err(FetchError::InvalidLocation);
    }
    let url = Url::parse(value).map_err(|_| FetchError::InvalidLocation)?;
    let host = url.host_str().ok_or(FetchError::InvalidLocation)?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.port_or_known_default() != Some(443)
        || !host.ends_with(".rbxcdn.com")
    {
        return Err(FetchError::InvalidLocation);
    }
    Ok(url)

}

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/skin_changer/assets.rs"]
mod tests;
