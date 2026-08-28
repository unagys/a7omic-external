#![allow(non_upper_case_globals)]

use std::collections::HashMap;

use crate::shared::frame::AvatarImage;

const __IMAGE_SIZE: u32 = 96;

#[cfg(not(test))]
mod runtime {
    use std::collections::{HashMap, HashSet};
    use std::fs;
    use std::path::PathBuf;
    use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
    use std::sync::{Arc, LazyLock};
    use std::thread;
    use std::time::Duration;

    use image::imageops::FilterType;
    use parking_lot::RwLock;
    use serde::Deserialize;

    use super::{__IMAGE_SIZE, ability_asset_url, ability_key, image_key};
    use crate::shared::frame::AvatarImage;

    pub(super) static __CACHE: LazyLock<ArtCache> = LazyLock::new(ArtCache::spawn);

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
            self.state.ability_sources.read().is_empty()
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
            let image = client
                .as_ref()
                .and_then(|client| load_image(client, request.key, &request.kind));
            if let Some(image) = image {
                state.images.write().insert(request.key, image);
            } else {
                state.misses.write().insert(request.key);
            }
            state.pending.write().remove(&request.key);
        }
    }

    fn load_image(
        client: &reqwest::blocking::Client,
        key: u64,
        kind: &ArtKind,
    ) -> Option<AvatarImage> {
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
        client
            .get(url)
            .send()
            .ok()?
            .error_for_status()
            .ok()?
            .bytes()
            .ok()
            .map(|bytes| bytes.to_vec())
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
            ArtKind::Avatar(_) => source
                .resize_to_fill(__IMAGE_SIZE, __IMAGE_SIZE, FilterType::Lanczos3)
                .to_rgba8(),
            ArtKind::Ability(_) => {
                let resized = source.resize(__IMAGE_SIZE, __IMAGE_SIZE, FilterType::Lanczos3);
                let mut canvas = image::RgbaImage::new(__IMAGE_SIZE, __IMAGE_SIZE);
                image::imageops::overlay(
                    &mut canvas,
                    &resized.to_rgba8(),
                    i64::from((__IMAGE_SIZE - resized.width()) / 2),
                    i64::from((__IMAGE_SIZE - resized.height()) / 2),
                );
                canvas
            }
        };
        Some(AvatarImage {
            key,
            width: __IMAGE_SIZE,
            height: __IMAGE_SIZE,
            pixels: Arc::from(pixels.into_raw()),
        })
    }

    fn cache_path(key: u64, kind: &ArtKind) -> Option<PathBuf> {
        let root = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Fatomic");
        Some(match kind {
            ArtKind::Ability(_) => root
                .join("ability_icon_cache")
                .join(format!("{key:016x}.image")),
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
}

#[cfg(test)]
use std::sync::{LazyLock, RwLock};

#[cfg(test)]
static __TEST_IMAGES: LazyLock<RwLock<HashMap<u64, AvatarImage>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

pub(super) fn ability_image(name: &str) -> Option<AvatarImage> {
    #[cfg(not(test))]
    {
        runtime::__CACHE.ability(name)
    }
    #[cfg(test)]
    {
        let key = image_key("ability", &ability_key(name)?);
        __TEST_IMAGES.read().ok()?.get(&key).cloned()
    }
}

pub(super) fn replace_ability_sources(sources: HashMap<String, String>) {
    #[cfg(not(test))]
    runtime::__CACHE.replace_ability_sources(sources);
    #[cfg(test)]
    let _ = sources;
}

pub(super) fn needs_ability_sources() -> bool {
    #[cfg(not(test))]
    {
        runtime::__CACHE.needs_ability_sources()
    }
    #[cfg(test)]
    {
        true
    }
}

pub(super) fn avatar_image(user_id: Option<u64>) -> Option<AvatarImage> {
    let user_id = user_id?;
    #[cfg(not(test))]
    {
        runtime::__CACHE.avatar(user_id)
    }
    #[cfg(test)]
    {
        let key = image_key("avatar", &user_id.to_string());
        __TEST_IMAGES.read().ok()?.get(&key).cloned()
    }
}

fn ability_key(name: &str) -> Option<String> {
    let mut key = String::with_capacity(name.len());
    let mut separator = false;
    for character in name.trim().chars() {
        if character.is_ascii_alphanumeric() {
            if separator && !key.is_empty() {
                key.push(' ');
            }
            key.push(character.to_ascii_lowercase());
            separator = false;
        } else {
            separator = true;
        }
    }
    (!key.is_empty()).then_some(key)
}

fn ability_asset_url(source: &str) -> Option<String> {
    let source = source.trim();
    let asset_id = source
        .strip_prefix("rbxassetid://")
        .or_else(|| {
            source
                .chars()
                .all(|value| value.is_ascii_digit())
                .then_some(source)
        })
        .or_else(|| {
            source
                .strip_prefix("rbxthumb://")?
                .split('&')
                .find_map(|part| part.strip_prefix("id="))
        });
    if let Some(asset_id) = asset_id
        && !asset_id.is_empty()
        && asset_id.chars().all(|value| value.is_ascii_digit())
    {
        return Some(format!(
            "https://assetdelivery.roblox.com/v1/asset/?id={asset_id}"
        ));
    }
    let source_lower = source.to_ascii_lowercase();
    (source_lower.starts_with("https://assetdelivery.roblox.com/")
        || source_lower.starts_with("https://thumbnails.roblox.com/")
        || source_lower.starts_with("https://tr.rbxcdn.com/")
        || source_lower
            .strip_prefix("https://")
            .and_then(|value| value.split('/').next())
            .is_some_and(|host| host.ends_with(".rbxcdn.com")))
    .then(|| source.to_string())
}

fn image_key(namespace: &str, value: &str) -> u64 {
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in namespace.bytes().chain([b':']).chain(value.bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash | (1_u64 << 63)
}

#[cfg(test)]
pub(super) fn insert_test_ability(name: &str, mut image: AvatarImage) {
    image.key = image_key("ability", &ability_key(name).unwrap());
    __TEST_IMAGES.write().unwrap().insert(image.key, image);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_catalogue_names() {
        assert_eq!(
            ability_key("Guardian Angel").as_deref(),
            Some("guardian angel")
        );
        assert_eq!(ability_key("Gale's Edge").as_deref(), Some("gale s edge"));
        assert_eq!(ability_key("  Qi-Charge  ").as_deref(), Some("qi charge"));
    }

    #[test]
    fn accepts_only_roblox_icon_sources() {
        assert_eq!(
            ability_asset_url("rbxassetid://123"),
            Some("https://assetdelivery.roblox.com/v1/asset/?id=123".to_string())
        );
        assert_eq!(
            ability_asset_url("rbxthumb://type=Asset&id=456&w=150&h=150"),
            Some("https://assetdelivery.roblox.com/v1/asset/?id=456".to_string())
        );
        assert_eq!(ability_asset_url("https://example.com/icon.png"), None);
    }

    #[test]
    fn image_keys_are_namespaced() {
        assert_ne!(image_key("ability", "123"), image_key("avatar", "123"));
    }
}
