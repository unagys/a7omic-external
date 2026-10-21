use super::*;

pub(super) fn mesh_cache_path(id: u64) -> Option<PathBuf> {

    std::env::var_os("LOCALAPPDATA")
        .map(|root| {
            PathBuf::from(root)
                .join("Fatomic")
                .join("mesh_assets")
                .join(format!("{id}.mesh"))
        })

}

pub(super) fn asset_id(value: &str) -> Option<u64> {

    let digits = value
        .strip_prefix("rbxassetid://")
        .or_else(|| value.split("id=").nth(1))?
        .split(|character: char| !character.is_ascii_digit())
        .next()?;

    digits.parse().ok().filter(|id| *id != 0)

}

pub(in super::super) fn part_asset_id(
    process: &TargetProcess,
    character: usize,
    name: &str,
    address: usize,
) -> (Option<PartAsset>, &'static str) {

    let class = Instance::new(process, address).class().unwrap_or_default();
    if class == "MeshPart"
        && let Some(id) = read_asset_id(process, address + offsets::mesh_part::mesh_id())
    {
        return (Some(PartAsset::Mesh { id, fit: MeshFit::Bounds }), "mesh_part");
    }

    if let Some(mesh) = Instance::new(process, address).find_class("SpecialMesh").ok().flatten() {
        return match read_asset_id(process, mesh.address + offsets::special_mesh::mesh_id()) {

            Some(id) => (
                Some(PartAsset::Mesh {
                    id,
                    fit: MeshFit::Authored(
                        process
                            .read::<Vec3>(mesh.address + offsets::special_mesh::scale())
                            .ok()
                            .filter(valid_scale)
                            .unwrap_or(Vec3 { x: 1.0, y: 1.0, z: 1.0 }),
                    ),
                }),
                "special_mesh",
            ),
            None => (None, "special_mesh_empty"),

        };
    }

    let (asset, status) = character_asset_id(process, character, name);
    if asset.is_some() || class != "Part" || !body_part(name) {
        return (asset, status);
    }
    (None, "body_part_mesh_missing")

}

pub(super) fn character_asset_id(
    process: &TargetProcess,
    character: usize,
    name: &str,
) -> (Option<PartAsset>, &'static str) {

    let body_part = match name {

        "Head" => 0,
        "Torso" | "UpperTorso" | "LowerTorso" => 1,
        "Left Arm" | "LeftUpperArm" | "LeftLowerArm" | "LeftHand" => 2,
        "Right Arm" | "RightUpperArm" | "RightLowerArm" | "RightHand" => 3,
        "Left Leg" | "LeftUpperLeg" | "LeftLowerLeg" | "LeftFoot" => 4,
        "Right Leg" | "RightUpperLeg" | "RightLowerLeg" | "RightFoot" => 5,
        _ => return (None, "body_part_unsupported"),

    };

    let Ok(children) = Instance::new(process, character).children() else {
        return (None, "character_children_error");
    };

    let mesh =
        children
            .into_iter()
            .filter(|child| child.class().ok().as_deref() == Some("CharacterMesh"))
            .find(|child| {
                process.read::<u32>(child.address + offsets::character_mesh::body_part()).ok() == Some(body_part)
            });
    let Some(mesh) = mesh else {
        return (None, "character_mesh_missing");
    };

    match read_asset_id(process, mesh.address + offsets::character_mesh::mesh_id()) {

        Some(id) => (Some(PartAsset::Mesh { id, fit: MeshFit::Bounds }), "character_mesh"),
        None => (None, "character_mesh_empty"),

    }

}

pub(in super::super) fn body_part(name: &str) -> bool {

    matches!(
        name,
        "Head"
            | "Torso"
            | "UpperTorso"
            | "LowerTorso"
            | "Left Arm"
            | "LeftUpperArm"
            | "LeftLowerArm"
            | "LeftHand"
            | "Right Arm"
            | "RightUpperArm"
            | "RightLowerArm"
            | "RightHand"
            | "Left Leg"
            | "LeftUpperLeg"
            | "LeftLowerLeg"
            | "LeftFoot"
            | "Right Leg"
            | "RightUpperLeg"
            | "RightLowerLeg"
            | "RightFoot"
    )

}

pub(super) fn valid_scale(scale: &Vec3) -> bool {

    scale.x.is_finite()
        && scale.y.is_finite()
        && scale.z.is_finite()
        && scale.x.abs() > 0.0001
        && scale.y.abs() > 0.0001
        && scale.z.abs() > 0.0001

}

pub(super) fn read_asset_id(process: &TargetProcess, address: usize) -> Option<u64> {

    read_string(process, address).ok().and_then(|value| asset_id(&value))

}

#[cfg(test)]
#[path = "../../../../../tests/unit/games/universal/engine/exact_scene_assets/cache/inline_tests.rs"]
mod tests;
