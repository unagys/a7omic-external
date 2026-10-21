use std::collections::BTreeMap;
use std::sync::OnceLock;
use std::time::Duration;

use reqwest::{Client, redirect::Policy};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::Value;

use super::appearance::{check_asset, check_description, check_id, check_source, max_body_bytes, type_name};
use super::types::{AvatarAsset, AvatarAssetType, AvatarDescription, AvatarError, AvatarSource};

#[derive(Default)]
pub(super) struct AvatarApi {
    client: OnceLock<Result<Client, AvatarError>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CatalogItem {
    id: u64,
    item_type: String,
    asset_type: u32,
    name: String,
}

#[derive(Deserialize)]
struct Bundle {
    id: u64,
    items: Vec<BundleItem>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BundleItem {
    id: u64,
    name: String,
    #[serde(rename = "type")]
    kind: String,
    asset_type: Option<u32>,
}

impl AvatarApi {
    fn client(&self) -> Result<&Client, AvatarError> {

        self.client
            .get_or_init(|| {
                Client::builder()
                    .https_only(true)
                    .no_proxy()
                    .redirect(Policy::none())
                    .connect_timeout(Duration::from_secs(3))
                    .timeout(Duration::from_secs(10))
                    .user_agent("A7OMIC/Avatar")
                    .build()
                    .map_err(|_| AvatarError::Network)
            })
            .as_ref()
            .map_err(Clone::clone)

    }

    async fn get<T: DeserializeOwned>(&self, url: &str) -> Result<T, AvatarError> {

        let mut response = self.client()?.get(url).send().await.map_err(|_| AvatarError::Network)?;
        let status = response.status();
        if !status.is_success() {
            return Err(AvatarError::Http {
                status: status.as_u16(),
                retry_after: response
                    .headers()
                    .get("retry-after")
                    .and_then(|value| value.to_str().ok())
                    .and_then(|value| value.parse().ok()),
            });
        }
        if response.content_length().is_some_and(|size| size > max_body_bytes as u64) {
            return Err(AvatarError::TooLarge);
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| AvatarError::Network)? {

            if chunk.len() > max_body_bytes.saturating_sub(bytes.len()) {
                return Err(AvatarError::TooLarge);
            }
            bytes.extend_from_slice(&chunk);

        }
        serde_json::from_slice(&bytes)
            .map_err(|_| AvatarError::InvalidResponse("Malformed JSON or missing avatar fields".to_string()))

    }

    pub(super) async fn load(&self, source: &AvatarSource) -> Result<AvatarDescription, AvatarError> {

        check_source(source)?;
        let (legacy, current, model_key) = match source {

            AvatarSource::User(id) => (
                format!("https://avatar.roblox.com/v2/avatar/users/{id}/avatar"),
                format!("https://avatar.roblox.com/v4/avatar/users/{id}"),
                "avatarModel",
            ),
            AvatarSource::Outfit(id) => (
                format!("https://avatar.roblox.com/v3/outfits/{id}/details"),
                format!("https://avatar.roblox.com/v4/outfits/{id}/details"),
                "outfitModel",
            ),

        };
        let description = self.get::<AvatarDescription>(&legacy).await?;
        let envelope = self.get::<Value>(&current).await?;
        merge_current(description, envelope, model_key, source)

    }

    pub(super) async fn asset(&self, id: u64) -> Result<AvatarAsset, AvatarError> {

        check_id(id)?;
        let value = self
            .get::<Value>(&format!("https://catalog.roblox.com/v1/catalog/items/{id}/details?itemType=Asset"))
            .await?;
        let item: CatalogItem = serde_json::from_value(value.clone())
            .map_err(|_| AvatarError::InvalidResponse("Catalog asset identity is missing".to_string()))?;
        if item.id != id || item.item_type != "Asset" {
            return Err(AvatarError::InvalidResponse("Catalog returned a different item".to_string()));
        }
        let asset = AvatarAsset {
            id,
            name: item.name,
            asset_type: AvatarAssetType {
                id: item.asset_type,
                name: type_name(item.asset_type).to_string(),
                extra: BTreeMap::new(),
            },
            extra: BTreeMap::from([("catalogItem".to_string(), value)]),
        };
        check_asset(&asset)?;
        Ok(asset)

    }

    pub(super) async fn bundle(&self, id: u64) -> Result<Vec<AvatarAsset>, AvatarError> {

        check_id(id)?;
        let bundle = self.get::<Bundle>(&format!("https://catalog.roblox.com/v1/bundles/{id}/details")).await?;
        if bundle.id != id || bundle.items.len() > 128 {
            return Err(AvatarError::InvalidResponse("Bundle identity or size is invalid".to_string()));
        }
        let mut assets = Vec::new();
        for item in bundle.items {

            check_id(item.id)?;
            if item.kind == "UserOutfit" {
                continue;
            }
            if item.kind != "Asset" {
                return Err(AvatarError::InvalidResponse("Bundle contains an unknown item kind".to_string()));
            }
            let kind = item
                .asset_type
                .ok_or_else(|| AvatarError::InvalidResponse("Bundle asset type is missing".to_string()))?;
            let asset = AvatarAsset {
                id: item.id,
                name: item.name,
                asset_type: AvatarAssetType {
                    id: kind,
                    name: type_name(kind).to_string(),
                    extra: BTreeMap::new(),
                },
                extra: BTreeMap::from([("bundleId".to_string(), Value::from(id))]),
            };
            check_asset(&asset)?;
            assets.push(asset);

        }
        if assets.is_empty() {
            return Err(AvatarError::InvalidResponse("Bundle has no avatar assets".to_string()));
        }
        Ok(assets)

    }
}

fn merge_current(
    mut description: AvatarDescription,
    envelope: Value,
    model_key: &str,
    source: &AvatarSource,
) -> Result<AvatarDescription, AvatarError> {

    let mut envelope = envelope
        .as_object()
        .cloned()
        .ok_or_else(|| AvatarError::InvalidResponse("Avatar v4 envelope is missing".to_string()))?;
    let mut model = envelope
        .remove(model_key)
        .and_then(|value| value.as_object().cloned())
        .ok_or_else(|| AvatarError::InvalidResponse("Avatar v4 model is missing".to_string()))?;
    if let AvatarSource::Outfit(id) = source {

        let actual = model.get("id").and_then(|value| value.as_u64().or_else(|| value.as_str()?.parse().ok()));
        if actual != Some(*id) {
            return Err(AvatarError::InvalidResponse("Outfit response identity changed".to_string()));
        }

    }
    let colors = model
        .remove("bodyColors")
        .and_then(|value| value.as_object().cloned())
        .ok_or_else(|| AvatarError::InvalidResponse("Avatar v4 colors are missing".to_string()))?;
    model.insert(
        "bodyColor3s".to_string(),
        Value::Object(
            colors
                .into_iter()
                .map(|(key, value)| {
                    (
                        if matches!(key.as_str(), "headColor" | "torsoColor" | "rightArmColor" | "leftArmColor" | "rightLegColor" | "leftLegColor") {
                            format!("{key}3")
                        } else {
                            key
                        },
                        value,
                    )
                })
                .collect(),
        ),
    );
    let mut current: AvatarDescription = serde_json::from_value(Value::Object(model))
        .map_err(|_| AvatarError::InvalidResponse("Avatar v4 model is invalid".to_string()))?;
    check_description(&description)?;
    check_description(&current)?;
    let identities = |value: &AvatarDescription| value.assets.iter().map(|asset| {
        (asset.id, asset.asset_type.id, asset.extra.get("currentVersionId").cloned())
    }).collect::<Vec<_>>();
    let old_scales = &description.scales;
    let new_scales = &current.scales;
    let old_colors = &description.body_color3s;
    let new_colors = &current.body_color3s;
    let same_scales = [
        old_scales.height,
        old_scales.width,
        old_scales.head,
        old_scales.depth,
        old_scales.proportion,
        old_scales.body_type,
    ] == [
        new_scales.height,
        new_scales.width,
        new_scales.head,
        new_scales.depth,
        new_scales.proportion,
        new_scales.body_type,
    ];
    let same_colors = [
        &old_colors.head_color3,
        &old_colors.torso_color3,
        &old_colors.right_arm_color3,
        &old_colors.left_arm_color3,
        &old_colors.right_leg_color3,
        &old_colors.left_leg_color3,
    ] == [
        &new_colors.head_color3,
        &new_colors.torso_color3,
        &new_colors.right_arm_color3,
        &new_colors.left_arm_color3,
        &new_colors.right_leg_color3,
        &new_colors.left_leg_color3,
    ];
    if description.player_avatar_type != current.player_avatar_type
        || !same_scales
        || !same_colors
        || identities(&description) != identities(&current)
    {
        return Err(AvatarError::InvalidResponse("Avatar changed while loading; retry the import".to_string()));
    }
    if !current.emotes.is_empty() && current.emotes != description.emotes {
        return Err(AvatarError::InvalidResponse("Avatar emotes changed while loading".to_string()));
    }
    current.emotes = description.emotes;
    let mut extra = description.scales.extra;
    extra.append(&mut current.scales.extra);
    current.scales.extra = extra;
    let mut extra = description.body_color3s.extra;
    extra.append(&mut current.body_color3s.extra);
    current.body_color3s.extra = extra;
    for (old, current) in description.assets.into_iter().zip(current.assets.iter_mut()) {

        let mut extra = old.extra;
        extra.append(&mut current.extra);
        current.extra = extra;
        let mut extra = old.asset_type.extra;
        extra.append(&mut current.asset_type.extra);
        current.asset_type.extra = extra;

    }
    description.extra.append(&mut current.extra);
    current.extra = description.extra;
    current.extra.insert("sourceV4".to_string(), Value::Object(envelope));
    check_description(&current)?;
    Ok(current)

}

#[cfg(test)]
#[path = "../../../../tests/unit/games/universal/avatar/http.rs"]
mod tests;
