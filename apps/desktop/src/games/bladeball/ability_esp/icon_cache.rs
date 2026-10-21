#![allow(non_upper_case_globals)]

use std::collections::HashMap;

use crate::shared::frame::AvatarImage;

const image_size: u32 = 96;

#[cfg(not(test))]
mod runtime;

#[cfg(test)]
use std::sync::{LazyLock, RwLock};

#[cfg(test)]
static test_images: LazyLock<RwLock<HashMap<u64, AvatarImage>>> = LazyLock::new(|| RwLock::new(HashMap::new()));

pub(super) fn ability_image(name: &str) -> Option<AvatarImage> {

    #[cfg(not(test))]
    {
        runtime::cache.ability(name)
    }
    #[cfg(test)]
    {

        let key = image_key("ability", &ability_key(name)?);
        test_images.read().ok()?.get(&key).cloned()

    }

}

pub(super) fn replace_ability_sources(sources: HashMap<String, String>) {

    #[cfg(not(test))]
    runtime::cache.replace_ability_sources(sources);
    #[cfg(test)]
    let _ = sources;

}

pub(super) fn needs_ability_sources() -> bool {

    #[cfg(not(test))]
    {
        runtime::cache.needs_ability_sources()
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
        runtime::cache.avatar(user_id)
    }
    #[cfg(test)]
    {

        let key = image_key("avatar", &user_id.to_string());
        test_images.read().ok()?.get(&key).cloned()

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
    test_images.write().unwrap().insert(image.key, image);

}

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/ability_esp/icon_cache/inline_tests.rs"]
mod tests;
