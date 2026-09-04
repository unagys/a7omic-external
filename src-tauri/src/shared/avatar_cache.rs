use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock, RwLock};

use image::imageops::FilterType;

use super::frame::AvatarImage;

#[path = "__avatar_prefetch.rs"]
mod __avatar_prefetch;
pub(crate) use __avatar_prefetch::request;

const __AVATAR_SIZE: u32 = 64;

static __IMAGES: LazyLock<RwLock<HashMap<u64, AvatarImage>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));
static __MISSES: LazyLock<RwLock<HashSet<u64>>> = LazyLock::new(|| RwLock::new(HashSet::new()));

pub(crate) fn cached_image(user_id: Option<u64>) -> Option<AvatarImage> {

    __IMAGES.try_read().ok()?.get(&user_id?).cloned()

}

pub(crate) fn image(user_id: Option<u64>) -> Option<AvatarImage> {
    let user_id = user_id?;
    if let Some(image) = __IMAGES.read().ok()?.get(&user_id).cloned() {
        return Some(image);
    }
    if __MISSES.read().ok()?.contains(&user_id) {
        return None;
    }
    let bytes = path(user_id).and_then(|path| fs::read(path).ok());
    let image = bytes.as_deref().and_then(|bytes| decode(user_id, bytes));
    if let Some(image) = image.clone() {
        __IMAGES.write().ok()?.insert(user_id, image);
    } else {
        __MISSES.write().ok()?.insert(user_id);
    }
    image
}

pub(crate) async fn cache_remote(client: reqwest::Client, user_id: u64, url: String) {
    if image(Some(user_id)).is_some() {
        return;
    }
    let Ok(response) = client.get(url).send().await else {
        return;
    };
    let Ok(bytes) = response.bytes().await else {
        return;
    };
    let Some(image) = decode(user_id, &bytes) else {
        return;
    };
    __IMAGES.write().unwrap().insert(user_id, image);
    __MISSES.write().unwrap().remove(&user_id);
    if let Some(path) = path(user_id)
        && let Some(parent) = path.parent()
        && fs::create_dir_all(parent).is_ok()
    {
        let _ = fs::write(path, bytes);
    }
}

fn decode(user_id: u64, bytes: &[u8]) -> Option<AvatarImage> {
    let image = image::load_from_memory(bytes).ok()?.resize_to_fill(
        __AVATAR_SIZE,
        __AVATAR_SIZE,
        FilterType::Lanczos3,
    );
    let pixels = image.to_rgba8().into_raw();
    Some(AvatarImage {
        key: user_id,
        width: __AVATAR_SIZE,
        height: __AVATAR_SIZE,
        pixels: Arc::from(pixels),
    })
}

fn path(user_id: u64) -> Option<PathBuf> {
    cache_root().map(|root| root.join(format!("{user_id}.image")))
}

fn cache_root() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|root| PathBuf::from(root).join("A7OMIC").join("avatar_cache"))
}

#[cfg(test)]
pub(crate) fn insert_test(image: AvatarImage) {
    __MISSES.write().unwrap().remove(&image.key);
    __IMAGES.write().unwrap().insert(image.key, image);
}
