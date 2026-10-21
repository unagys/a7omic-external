use std::collections::{HashMap, HashSet};

use crate::sdk::Instance;
use crate::shared::shared_math::{Mat3, Vec3};

use super::string_error;

const __part_names: &[&str] = &[
    "Head",
    "HumanoidRootPart",
    "UpperTorso",
    "LowerTorso",
    "Torso",
    "LeftUpperArm",
    "LeftLowerArm",
    "LeftHand",
    "RightUpperArm",
    "RightLowerArm",
    "RightHand",
    "LeftUpperLeg",
    "LeftLowerLeg",
    "LeftFoot",
    "RightUpperLeg",
    "RightLowerLeg",
    "RightFoot",
    "Left Arm",
    "Right Arm",
    "Left Leg",
    "Right Leg",
];

pub(crate) fn read_avatar_parts(
    character: Instance<'_>,
    parts: &mut HashMap<String, Vec3>,
    addresses: &mut HashMap<String, usize>,
    rotations: &mut HashMap<String, Mat3>,
    sizes: &mut HashMap<String, Vec3>,
) -> Result<(), String> {

    visit_body_parts(character, |part, name| {
        add_avatar_part(part, name.to_string(), parts, addresses, rotations, sizes)
    })?;

    let body_parts = addresses.values().copied().collect::<HashSet<_>>();
    let mut seen = body_parts.clone();
    for (part, _) in character.descendants(usize::MAX, u16::MAX).map_err(string_error)? {

        if !seen.insert(part.address) {
            continue;
        }
        let class = part.class().map_err(string_error)?;
        let rendered = matches!(
            class.as_str(),
            "Part" | "MeshPart" | "WedgePart" | "CornerWedgePart"
        );
        if !rendered {
            continue;
        }
        if part.transparency().ok().is_some_and(|value| value.is_finite() && value >= 0.95) {
            continue;
        }
        if !is_avatar_mesh(character, part, &body_parts)? {
            continue;
        }
        let name = part.name().map_err(string_error)?;
        if is_helper_part(&name) {
            continue;
        }
        add_avatar_part(part, format!("@mesh_{:x}_{name}", part.address), parts, addresses, rotations, sizes)?;

    }
    Ok(())

}

fn visit_body_parts(
    character: Instance<'_>,
    mut visit: impl FnMut(Instance<'_>, &str) -> Result<(), String>,
) -> Result<(), String> {

    let children = character.children().map_err(string_error)?;
    let mut names = vec![None; children.len()];
    for name in __part_names {
        for (index, child) in children.iter().enumerate() {

            // lazy reads preserve the first match and fail at the same unreadable name.
            if names[index].is_none() {
                names[index] = Some(child.name().map_err(string_error)?);
            }
            if names[index].as_deref() == Some(*name) {

                visit(*child, name)?;
                break;

            }

        }
    }
    Ok(())

}

fn is_avatar_mesh(character: Instance<'_>, part: Instance<'_>, body_parts: &HashSet<usize>) -> Result<bool, String> {

    let mut current = part.parent().map_err(string_error)?;
    let mut seen = HashSet::new();
    while let Some(parent) = current {

        if !seen.insert(parent.address) {
            return Ok(false);
        }
        if parent.address == character.address {
            return Ok(true);
        }
        if body_parts.contains(&parent.address) {
            return Ok(true);
        }
        match parent.class().map_err(string_error)?.as_str() {

            "Tool" => return Ok(false),
            _ => {}

        }
        current = parent.parent().map_err(string_error)?;

    }
    Ok(false)

}

fn is_helper_part(name: &str) -> bool {

    let name = name.to_ascii_lowercase();

    name == "humanoidrootpart"
        || name.contains("hitbox")
        || name.contains("collision")
        || name.contains("trigger")
        || name.contains("prompt")

}

fn add_avatar_part(
    part: Instance<'_>,
    name: String,
    parts: &mut HashMap<String, Vec3>,
    addresses: &mut HashMap<String, usize>,
    rotations: &mut HashMap<String, Mat3>,
    sizes: &mut HashMap<String, Vec3>,
) -> Result<(), String> {

    addresses.insert(name.clone(), part.address);
    if let Some(size) = part.size().map_err(string_error)? {
        sizes.insert(name.clone(), size);
    }
    if let Some(rotation) = part.rotation().map_err(string_error)? {
        rotations.insert(name.clone(), rotation);
    }
    if let Some(position) = part.position().map_err(string_error)? {
        parts.insert(name, position);
    }
    Ok(())

}

#[cfg(test)]
#[path = "../../../../../tests/unit/runtime/session/player_cache/player_cache_store/avatar_parts/inline_tests.rs"]
mod tests;
