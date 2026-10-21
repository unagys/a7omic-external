use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, LazyLock};
use std::thread;
use std::time::{Duration, Instant};

use image::imageops::FilterType;
use parking_lot::{Mutex, RwLock};
use serde::Deserialize;

use super::{ability_asset_url, ability_key, image_key, image_size};
use crate::shared::frame::AvatarImage;

pub(super) static cache: LazyLock<ArtCache> = LazyLock::new(ArtCache::spawn);

#[derive(Clone)]
enum ArtKind {
    Ability(String),
    Avatar(u64),
}

#[derive(Clone)]
struct ArtRequest {
    key: u64,
    kind: ArtKind,
}

#[derive(Default)]
struct ArtState {
    images: RwLock<HashMap<u64, AvatarImage>>,
    misses: RwLock<HashSet<u64>>,
    pending: RwLock<HashSet<u64>>,
    ability_sources: RwLock<HashMap<String, String>>,
    sources_checked_at: Mutex<Option<Instant>>,
}

pub(super) struct ArtCache {
    state: Arc<ArtState>,
    sender: SyncSender<ArtRequest>,
}

impl ArtCache {
    fn spawn() -> Self {

        let state = Arc::new(ArtState::default());
        let (sender, receiver) = sync_channel(32);
        let worker_state = Arc::clone(&state);
        let _ = thread::Builder::new()
            .name("fatomic-esp-art".to_string())
            .spawn(move || run_worker(worker_state, receiver));
        Self { state, sender }

    }

    pub(super) fn ability(&self, name: &str) -> Option<AvatarImage> {

        let name = ability_key(name)?;
        let source = self.state.ability_sources.read().get(&name).cloned()?;
        let key = image_key("ability", &source);
        self.get_or_request(key, ArtKind::Ability(source))

    }

    pub(super) fn avatar(&self, user_id: u64) -> Option<AvatarImage> {

        let key = image_key("avatar", &user_id.to_string());
        self.get_or_request(key, ArtKind::Avatar(user_id))

    }

    fn get_or_request(&self, key: u64, kind: ArtKind) -> Option<AvatarImage> {

        if let Some(image) = self.state.images.read().get(&key).cloned() {
            return Some(image);
        }
        if self.state.misses.read().contains(&key) {
            return None;
        }
        if !self.state.pending.write().insert(key) {
            return None;
        }
        if self.sender.try_send(ArtRequest { key, kind }).is_err() {
            self.state.pending.write().remove(&key);
        }
        None

    }

    pub(super) fn replace_ability_sources(&self, sources: HashMap<String, String>) {

        let sources = sources
            .into_iter()
            .filter_map(|(name, source)| {

                if ability_asset_url(&source).is_none() {
                    return None;
                }
                ability_key(&name).map(|name| (name, source))

            })
            .collect();
        *self.state.ability_sources.write() = sources;

    }

    pub(super) fn needs_ability_sources(&self) -> bool {

        if !self.state.ability_sources.read().is_empty() {
            return false;
        }
        let now = Instant::now();
        let mut checked_at = self.state.sources_checked_at.lock();
        if checked_at.is_some_and(|checked| {
            now.saturating_duration_since(checked) < Duration::from_secs(1)
        }) {
            return false;
        }
        *checked_at = Some(now);
        true

    }
}

fn run_worker(state: Arc<ArtState>, receiver: Receiver<ArtRequest>) {

    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(8))
        .user_agent("Fatomic/1.0")
        .build()
        .ok();
    while let Ok(request) = receiver.recv() {

        let image = client.as_ref().and_then(|client| load_image(client, request.key, &request.kind));
        if let Some(image) = image {
            state.images.write().insert(request.key, image);
        } else {
            state.misses.write().insert(request.key);
        }
        state.pending.write().remove(&request.key);

    }

}

fn load_image(client: &reqwest::blocking::Client, key: u64, kind: &ArtKind) -> Option<AvatarImage> {

    let path = cache_path(key, kind)?;
    if let Ok(bytes) = fs::read(&path)
        && let Some(image) = decode(key, kind, &bytes)
    {
        return Some(image);
    }
    let bytes = match kind {

        ArtKind::Ability(source) => download(client, &ability_asset_url(source)?)?,
        ArtKind::Avatar(user_id) => download_avatar(client, *user_id)?,

    };
    let image = decode(key, kind, &bytes)?;
    if let Some(parent) = path.parent()
        && fs::create_dir_all(parent).is_ok()
    {
        let _ = fs::write(path, bytes);
    }
    Some(image)

}

fn download(client: &reqwest::blocking::Client, url: &str) -> Option<Vec<u8>> {

    client.get(url).send().ok()?.error_for_status().ok()?.bytes().ok().map(|bytes| bytes.to_vec())

}

fn download_avatar(client: &reqwest::blocking::Client, user_id: u64) -> Option<Vec<u8>> {

    let response = client
        .get(format!(
            "https://thumbnails.roblox.com/v1/users/avatar-headshot?userIds={user_id}&size=150x150&format=Png&isCircular=false"
        ))
        .send()
        .ok()?
        .error_for_status()
        .ok()?
        .json::<ThumbnailResponse>()
        .ok()?;
    let image_url = response
        .data
        .into_iter()
        .find(|entry| entry.target_id == user_id && entry.state == "Completed")?
        .image_url;
    download(client, &image_url)

}

fn decode(key: u64, kind: &ArtKind, bytes: &[u8]) -> Option<AvatarImage> {

    let source = image::load_from_memory(bytes).ok()?;
    let pixels = match kind {

        ArtKind::Avatar(_) => source.resize_to_fill(image_size, image_size, FilterType::Lanczos3).to_rgba8(),
        ArtKind::Ability(_) => {

            let resized = source.resize(image_size, image_size, FilterType::Lanczos3);
            let mut canvas = image::RgbaImage::new(image_size, image_size);
            image::imageops::overlay(
                &mut canvas,
                &resized.to_rgba8(),
                i64::from((image_size - resized.width()) / 2),
                i64::from((image_size - resized.height()) / 2),
            );
            canvas

        }

    };
    Some(AvatarImage {
        key,
        width: image_size,
        height: image_size,
        pixels: Arc::from(pixels.into_raw()),
    })

}

fn cache_path(key: u64, kind: &ArtKind) -> Option<PathBuf> {

    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Fatomic");
    Some(match kind {

        ArtKind::Ability(_) => root.join("ability_icon_cache").join(format!("{key:016x}.image")),
        ArtKind::Avatar(user_id) => root.join("avatar_cache").join(format!("{user_id}.image")),

    })

}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ThumbnailResponse {
    data: Vec<ThumbnailEntry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ThumbnailEntry {
    target_id: u64,
    state: String,
    image_url: String,
}
