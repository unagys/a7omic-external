#![allow(non_upper_case_globals)]

use std::collections::BTreeSet;

use super::types::{AvatarAsset, AvatarDescription, AvatarError, AvatarSource};

pub(super) const max_body_bytes: usize = 256 * 1024;
const max_assets: usize = 128;
const max_exact_id: u64 = (1_u64 << 53) - 1;

pub(super) fn check_id(id: u64) -> Result<(), AvatarError> {

    if id == 0 || id > max_exact_id {
        return Err(AvatarError::InvalidInput("IDs must be positive, exact JSON integers".to_string()));
    }
    Ok(())

}

pub(super) fn check_source(source: &AvatarSource) -> Result<(), AvatarError> {

    match source {
        AvatarSource::User(id) | AvatarSource::Outfit(id) => check_id(*id),
    }

}

pub(super) fn slot(asset_type: u32) -> Option<u32> {

    match asset_type {

        17 | 79 => Some(17),
        2 | 11 | 12 | 18 | 27..=31 | 48..=56 | 78 => Some(asset_type),
        _ => None,

    }

}

pub(super) fn is_accessory(asset_type: u32) -> bool {

    matches!(asset_type, 8 | 41..=47 | 57 | 58 | 64..=72 | 76 | 77)

}

pub(super) fn is_wearable(asset_type: u32) -> bool {

    slot(asset_type).is_some() || is_accessory(asset_type) || matches!(asset_type, 61 | 88..=90)

}

pub(super) fn type_name(asset_type: u32) -> &'static str {

    match asset_type {

        2 => "TShirt",
        8 => "Hat",
        11 => "Shirt",
        12 => "Pants",
        17 => "Head",
        18 => "Face",
        27 => "Torso",
        28 => "RightArm",
        29 => "LeftArm",
        30 => "LeftLeg",
        31 => "RightLeg",
        41 => "HairAccessory",
        42 => "FaceAccessory",
        43 => "NeckAccessory",
        44 => "ShoulderAccessory",
        45 => "FrontAccessory",
        46 => "BackAccessory",
        47 => "WaistAccessory",
        48 => "ClimbAnimation",
        49 => "DeathAnimation",
        50 => "FallAnimation",
        51 => "IdleAnimation",
        52 => "JumpAnimation",
        53 => "RunAnimation",
        54 => "SwimAnimation",
        55 => "WalkAnimation",
        56 => "PoseAnimation",
        57 => "EarAccessory",
        58 => "EyeAccessory",
        61 => "EmoteAnimation",
        64 => "TShirtAccessory",
        65 => "ShirtAccessory",
        66 => "PantsAccessory",
        67 => "JacketAccessory",
        68 => "SweaterAccessory",
        69 => "ShortsAccessory",
        70 => "LeftShoeAccessory",
        71 => "RightShoeAccessory",
        72 => "DressSkirtAccessory",
        76 => "EyebrowAccessory",
        77 => "EyelashAccessory",
        78 => "MoodAnimation",
        79 => "DynamicHead",
        88 => "FaceMakeup",
        89 => "LipMakeup",
        90 => "EyeMakeup",
        _ => "Unknown",

    }

}

pub(super) fn unsupported_types(description: &AvatarDescription) -> Vec<u32> {

    description
        .assets
        .iter()
        .map(|asset| asset.asset_type.id)
        .filter(|kind| !is_wearable(*kind))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()

}

pub(super) fn check_asset(asset: &AvatarAsset) -> Result<(), AvatarError> {

    check_id(asset.id)?;
    if asset.asset_type.id == 0 || asset.name.len() > 512 || asset.asset_type.name.len() > 128 {
        return Err(AvatarError::InvalidInput("Asset identity or name is invalid".to_string()));
    }
    if let Some(version) = asset.extra.get("currentVersionId") {
        check_id(version.as_u64().ok_or_else(|| AvatarError::InvalidResponse("Invalid asset version".to_string()))?)?;
    }
    if let Some(meta) = asset.extra.get("meta") {
        if !meta.is_object() && !meta.is_null() {
            return Err(AvatarError::InvalidInput("Accessory metadata must be an object".to_string()));
        }
    }
    Ok(())

}

pub(super) fn check_description(description: &AvatarDescription) -> Result<(), AvatarError> {

    if description.assets.len() > max_assets || description.emotes.len() > 64 {
        return Err(AvatarError::TooLarge);
    }
    let mut ids = BTreeSet::new();
    for asset in &description.assets {

        check_asset(asset)?;
        if !ids.insert(asset.id) {
            return Err(AvatarError::InvalidResponse("Duplicate avatar asset ID".to_string()));
        }

    }
    let scales = &description.scales;
    if [scales.height, scales.width, scales.head, scales.depth]
        .iter()
        .any(|value| !value.is_finite() || *value <= 0.0)
        || [scales.proportion, scales.body_type]
            .iter()
            .any(|value| !value.is_finite() || !(0.0..=1.0).contains(value))
    {
        return Err(AvatarError::InvalidInput("Avatar scales must be finite and in their value domain".to_string()));
    }
    let colors = &description.body_color3s;
    for color in [
        &colors.head_color3,
        &colors.torso_color3,
        &colors.right_arm_color3,
        &colors.left_arm_color3,
        &colors.right_leg_color3,
        &colors.left_leg_color3,
    ] {
        if color.len() != 6 || !color.bytes().all(|value| value.is_ascii_hexdigit()) {
            return Err(AvatarError::InvalidInput("Body colors must contain six hexadecimal digits".to_string()));
        }
    }
    let bytes =
        serde_json::to_vec(description).map_err(|_| AvatarError::InvalidInput("Invalid avatar data".to_string()))?;
    if bytes.len() > max_body_bytes {
        return Err(AvatarError::TooLarge);
    }
    Ok(())

}
