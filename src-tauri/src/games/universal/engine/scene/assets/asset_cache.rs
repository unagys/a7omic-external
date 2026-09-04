use super::*;

pub(super) fn mesh_cache_path(id: u64) -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|root| {
        PathBuf::from(root)
            .join("A7OMIC")
            .join("mesh_assets")
            .join(format!("{id}.mesh"))
    })
}

pub(super) fn asset_id(value: &str) -> Option<u64> {
    let digits = if let Some(digits) = value.strip_prefix("rbxassetid://") {
        digits
    } else {
        let (base, query) = value.split_once('?')?;
        if !base.starts_with("http://") && !base.starts_with("https://") { return None; }
        let query = query.split('#').next()?;
        let mut ids = query.split('&').filter_map(|field| field.split_once('='))
            .filter_map(|(key, value)| (key == "id").then_some(value));
        let id = ids.next()?;
        if ids.next().is_some() { return None; }
        id
    };
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) { return None; }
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
        && let Some(id) = read_asset_id(process, address + offsets::mesh_part::MESH_ID)
    {
        return (
            Some(PartAsset::Mesh {
                id,
                fit: MeshFit::Bounds,
            }),
            "mesh_part",
        );
    }
    if let Some(mesh) = Instance::new(process, address)
        .find_class("SpecialMesh")
        .ok()
        .flatten()
    {
        return match read_asset_id(process, mesh.address + offsets::special_mesh::MESH_ID) {
            Some(id) => (
                Some(PartAsset::Mesh {
                    id,
                    fit: MeshFit::Authored(
                        process
                            .read::<Vec3>(mesh.address + offsets::special_mesh::SCALE)
                            .ok()
                            .filter(valid_scale)
                            .unwrap_or(Vec3 {
                                x: 1.0,
                                y: 1.0,
                                z: 1.0,
                            }),
                    ),
                }),
                "special_mesh",
            ),
            None => (None, "special_mesh_empty"),
        };
    }
    if matches!(class.as_str(), "WedgePart" | "CornerWedgePart") {
        return (read_native_shape(process, address, &class).ok().flatten().map(PartAsset::Native), "native_wedge");
    }
    let (asset, status) = character_asset_id(process, character, name);
    if asset.is_some() || class != "Part" {
        return (asset, status);
    }
    (read_native_shape(process, address, &class).ok().flatten().map(PartAsset::Native), "native_part")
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
    let mesh = children
        .into_iter()
        .filter(|child| child.class().ok().as_deref() == Some("CharacterMesh"))
        .find(|child| {
            process
                .read::<u32>(child.address + offsets::character_mesh::BODY_PART)
                .ok()
                == Some(body_part)
        });
    let Some(mesh) = mesh else {
        return (None, "character_mesh_missing");
    };
    match read_asset_id(process, mesh.address + offsets::character_mesh::MESH_ID) {
        Some(id) => (
            Some(PartAsset::Mesh {
                id,
                fit: MeshFit::Bounds,
            }),
            "character_mesh",
        ),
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

pub(crate) fn read_asset_id(process: &dyn ProcessIo, address: usize) -> Option<u64> {
    read_string(process, address)
        .ok()
        .and_then(|value| asset_id(&value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::ProcessError;

    struct Memory {
        base: usize,
        data: Vec<u8>,
    }

    impl ProcessIo for Memory {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
            let offset = address.saturating_sub(self.base);
            let end = offset.saturating_add(buffer.len());
            let source = self
                .data
                .get(offset..end)
                .ok_or(ProcessError::PartialTransfer {
                    address,
                    actual: 0,
                    expected: buffer.len(),
                })?;
            buffer.copy_from_slice(source);
            Ok(())
        }
    }

    fn put(memory: &mut [u8], offset: usize, value: &[u8]) {
        memory[offset..offset + value.len()].copy_from_slice(value);
    }

    #[test]
    fn parses_asset_content_ids() {
        assert_eq!(asset_id("rbxassetid://6768917255"), Some(6768917255));
        assert_eq!(asset_id("https://www.roblox.com/asset/?id=42"), Some(42));
        assert_eq!(asset_id("https://www.roblox.com/asset/?otherid=42"), None);
        assert_eq!(asset_id("https://www.roblox.com/asset/?id=42&id=43"), None);
        assert_eq!(asset_id("rbxassetid://42junk"), None);
        assert_eq!(asset_id(""), None);
    }

    #[test]
    fn reads_decoded_file_mesh_data() {
        let base = 0x1000;
        let vertices = base + 0x100;
        let faces = base + 0x200;
        let mut data = vec![0_u8; 0x300];
        for (offset, value) in [
            (0x00, vertices),
            (0x08, vertices + 120),
            (0x10, vertices + 120),
            (0x30, faces),
            (0x38, faces + 12),
            (0x40, faces + 12),
        ] as [(usize, usize); 6]
        {
            put(&mut data, offset, &value.to_le_bytes());
        }
        for (index, position) in [[0.0_f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
            .into_iter()
            .enumerate()
        {
            for (axis, value) in position.into_iter().enumerate() {
                put(
                    &mut data,
                    0x100 + index * 40 + axis * 4,
                    &value.to_le_bytes(),
                );
            }
        }
        put(&mut data, 0x200, &0_u32.to_le_bytes());
        put(&mut data, 0x204, &1_u32.to_le_bytes());
        put(&mut data, 0x208, &2_u32.to_le_bytes());
        let mesh = read_file_mesh(&Memory { base, data }, base).unwrap();
        assert_eq!(mesh.vertices.len(), 3);
        assert_eq!(&*mesh.indices, &[0, 1, 2]);
        assert_eq!(mesh.bones.len(), 0);
    }

    #[test]
    fn rejects_invalid_file_mesh_spans() {
        let mut data = vec![0_u8; 0x100];
        put(&mut data, 0x00, &0x1100_usize.to_le_bytes());
        put(&mut data, 0x08, &0x1101_usize.to_le_bytes());
        put(&mut data, 0x10, &0x1101_usize.to_le_bytes());
        assert!(read_file_mesh(&Memory { base: 0x1000, data }, 0x1000).is_err());
    }

}
