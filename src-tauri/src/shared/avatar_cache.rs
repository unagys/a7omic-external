use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock, RwLock};

use image::imageops::FilterType;

use super::frame::AvatarImage;

#[path = "__avatar_prefetch.rs"]
mod __avatar_prefetch;
pub(crate) use __avatar_prefetch::request;

const __avatar_size: u32 = 64;

static __images: LazyLock<RwLock<Arc<HashMap<u64, AvatarImage>>>> =
    LazyLock::new(|| RwLock::new(Arc::new(HashMap::new())));
static __misses: LazyLock<RwLock<HashSet<u64>>> = LazyLock::new(|| RwLock::new(HashSet::new()));

thread_local! {
    static __frame_images: RefCell<Arc<HashMap<u64, AvatarImage>>> =
        RefCell::new(Arc::new(HashMap::new()));
}

pub(crate) fn cached_image(user_id: Option<u64>) -> Option<AvatarImage> {
    let user_id = user_id?;
    // a busy thumbnail writer must not shrink an already visible identity card.
    let latest = __images.try_read().ok().map(|images| Arc::clone(&images));
    __frame_images.with(|images| {
        let mut images = images.borrow_mut();
        if let Some(latest) = latest {
            *images = latest;
        }
        images.get(&user_id).cloned()
    })
}

pub(crate) fn image(user_id: Option<u64>) -> Option<AvatarImage> {
    let user_id = user_id?;
    if let Some(image) = __images.read().ok()?.get(&user_id).cloned() {
        return Some(image);
    }
    if __misses.read().ok()?.contains(&user_id) {
        return None;
    }
    let bytes = path(user_id).and_then(|path| fs::read(path).ok());
    let image = bytes.as_deref().and_then(|bytes| decode(user_id, bytes));
    if let Some(image) = image.clone() {
        Arc::make_mut(&mut *__images.write().ok()?).insert(user_id, image);
    } else {
        __misses.write().ok()?.insert(user_id);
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
    Arc::make_mut(&mut *__images.write().unwrap()).insert(user_id, image);
    __misses.write().unwrap().remove(&user_id);
    if let Some(path) = path(user_id)
        && let Some(parent) = path.parent()
        && fs::create_dir_all(parent).is_ok()
    {
        let _ = fs::write(path, bytes);
    }
}

fn decode(user_id: u64, bytes: &[u8]) -> Option<AvatarImage> {
    let image = image::load_from_memory(bytes).ok()?.resize_to_fill(
        __avatar_size,
        __avatar_size,
        FilterType::Lanczos3,
    );
    let pixels = image.to_rgba8().into_raw();
    Some(AvatarImage {
        key: user_id,
        width: __avatar_size,
        height: __avatar_size,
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
    __misses.write().unwrap().remove(&image.key);
    Arc::make_mut(&mut *__images.write().unwrap()).insert(image.key, image);
}

#[test]
fn visible_avatar_survives_a_busy_cache_writer() {
    let image = AvatarImage {
        key: 910_731,
        width: 1,
        height: 1,
        pixels: Arc::from([10, 20, 30, 255]),
    };
    insert_test(image.clone());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
    while cached_image(Some(image.key)).is_none() {
        assert!(
            std::time::Instant::now() < deadline,
            "avatar cache did not become readable"
        );
        std::thread::yield_now();
    }
    let writer = __images.write().unwrap();
    let shown = cached_image(Some(image.key));
    drop(writer);
    assert!(
        shown.is_some(),
        "a previously visible avatar vanished during a cache write"
    );
    assert_eq!(shown.unwrap().pixels, image.pixels);

    let mut replacement = image.clone();
    replacement.pixels = Arc::from([50, 60, 70, 255]);
    insert_test(replacement.clone());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
    while cached_image(Some(image.key)).is_none_or(|current| current.pixels != replacement.pixels) {
        assert!(
            std::time::Instant::now() < deadline,
            "replacement avatar stayed stale"
        );
        std::thread::yield_now();
    }
}
