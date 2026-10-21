use super::*;
use std::time::{Duration, Instant};

const discovery_interval: Duration = Duration::from_millis(500);
const __child_cache_interval: Duration = Duration::from_millis(100);
const __mesh_node_limit: usize = 1024;
const __mesh_depth_limit: u16 = 12;

#[derive(Default)]
pub(in super::super) struct AvatarCache {
    scope: Option<(usize, usize, usize)>,
    entries: HashMap<usize, CachedAvatar>,
    direct: HashMap<usize, CachedChildren>,
}

struct CachedChildren {
    header: (usize, usize, usize),
    addresses: Vec<usize>,
    read_at: Instant,
}

struct CachedAvatar {
    children: Vec<usize>,
    meshes: Vec<CachedMesh>,
    discovered_at: Instant,
}

struct CachedMesh {
    address: usize,
    name: String,
    special_mesh: Option<usize>,
}

impl AvatarCache {
    pub(super) fn set_scope(&mut self, data_model: usize, workspace: usize, players: usize) {

        let scope = (data_model, workspace, players);
        if self.scope != Some(scope) {

            self.entries.clear();
            self.direct.clear();
            self.scope = Some(scope);

        }

    }

    pub(super) fn retain(&mut self, seen: &HashSet<usize>) {

        self.entries.retain(|address, _| seen.contains(address));
        self.direct.retain(|address, _| seen.contains(address));

    }

    pub(super) fn direct_children<'a>(
        &mut self,
        process: &'a dyn crate::process::ProcessIo,
        character: Instance<'a>,
        now: Instant,
    ) -> Result<Vec<Instance<'a>>, String> {

        let header = || -> Option<(usize, usize, usize)> {

            let list =
                crate::process::read_value::<usize>(process, character.address + offsets::instance::children_start())
                    .ok()?;
            if list == 0 {
                return Some((0, 0, 0));
            }
            let start = crate::process::read_value::<usize>(process, list).ok()?;
            let end = crate::process::read_value::<usize>(process, list + offsets::instance::children_end()).ok()?;
            Some((list, start, end))

        };
        let before = header();
        if let (Some(before), Some(cached)) = (before, self.direct.get(&character.address))
            && cached.header == before
            && now.saturating_duration_since(cached.read_at) < __child_cache_interval
        {
            return Ok(cached.addresses.iter().map(|address| Instance::new(process, *address)).collect());
        }
        let children = character.children().map_err(string_error)?;
        if let (Some(before), Some(after)) = (before, header())
            && before == after
        {
            self.direct.insert(
                character.address,
                CachedChildren {
                    header: after,
                    addresses: children.iter().map(|child| child.address).collect(),
                    read_at: now,
                },
            );
        } else {
            self.direct.remove(&character.address);
        }
        Ok(children)

    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn read_avatar_parts(
    process: &dyn crate::process::ProcessIo,
    character: Instance<'_>,
    children: &[Instance<'_>],
    names: &mut [Option<String>],
    root_position: Option<crate::shared::math::Vec3>,
    parts: &mut HashMap<String, crate::shared::math::Vec3>,
    addresses: &mut HashMap<String, usize>,
    rotations: &mut HashMap<String, crate::shared::math::Mat3>,
    sizes: &mut HashMap<String, crate::shared::math::Vec3>,
    cache: &mut AvatarCache,
    now: Instant,
) -> Result<(), String> {

    for name in part_names {
        for (index, part) in children.iter().enumerate() {

            if names[index].is_none() {
                names[index] = Some(part.name().map_err(string_error)?);
            }
            if names[index].as_deref() == Some(*name) {

                let cached_position = if *name == "HumanoidRootPart" {
                    root_position
                } else {
                    None
                };
                add_avatar_part(*part, (*name).to_string(), cached_position, parts, addresses, rotations, sizes)?;
                break;

            }

        }
    }
    let body_parts = addresses.values().copied().collect::<HashSet<_>>();
    if let Some(cached) = cache.entries.get(&character.address)
        && cached.children.len() == children.len()
        && cached.children.iter().zip(children).all(|(address, child)| *address == child.address)
        && now.saturating_duration_since(cached.discovered_at) < discovery_interval
    {

        let valid = cached.meshes.iter().all(|mesh| {

            let part = Instance::new(process, mesh.address);
            let rendered = match (part.class().ok().as_deref(), mesh.special_mesh) {

                (Some("MeshPart"), None) => true,
                (Some("Part"), Some(address)) => {

                    let special = Instance::new(process, address);
                    special.parent().ok().flatten().is_some_and(|parent| parent.address == part.address)
                        && special.class().ok().as_deref() == Some("SpecialMesh")

                }
                _ => false,

            };
            rendered
                && part.name().ok().as_deref() == Some(mesh.name.as_str())
                && is_avatar_mesh(character, part, &body_parts).ok() == Some(true)

        });
        if valid {

            for mesh in &cached.meshes {

                let part = Instance::new(process, mesh.address);
                add_avatar_part(
                    part,
                    format!("@mesh_{:x}_{}", mesh.address, mesh.name),
                    None,
                    parts,
                    addresses,
                    rotations,
                    sizes,
                )?;

            }
            return Ok(());

        }

    }
    cache.entries.remove(&character.address);
    let mut meshes = Vec::new();
    for (part, _) in character
        .descendants_from_children(children, __mesh_node_limit, __mesh_depth_limit)
        .map_err(string_error)?
    {

        if body_parts.contains(&part.address) {
            continue;
        }
        let class = part.class().map_err(string_error)?;
        let special_mesh = if class == "Part" {

            let Some(special) = part.find_class("SpecialMesh").map_err(string_error)? else {
                continue;
            };
            if special.parent().map_err(string_error)?.map(|parent| parent.address) != Some(part.address) {
                continue;
            }
            Some(special.address)

        } else if class == "MeshPart" {
            None
        } else {
            continue;
        };
        if !is_avatar_mesh(character, part, &body_parts)? {
            continue;
        }
        let name = part.name().map_err(string_error)?;
        if name == "HumanoidRootPart" {
            continue;
        }
        add_avatar_part(part, format!("@mesh_{:x}_{name}", part.address), None, parts, addresses, rotations, sizes)?;
        meshes.push(CachedMesh { address: part.address, name, special_mesh });

    }
    cache.entries.insert(
        character.address,
        CachedAvatar {
            children: children.iter().map(|child| child.address).collect(),
            meshes,
            discovered_at: now,
        },
    );
    Ok(())

}

fn is_avatar_mesh(character: Instance<'_>, part: Instance<'_>, body_parts: &HashSet<usize>) -> Result<bool, String> {

    let mut current = part;
    let mut accessory = false;
    let mut nested_model = false;
    let mut seen = [0; __mesh_depth_limit as usize];
    for depth in 0..seen.len() {

        let Some(parent) = current.parent().map_err(string_error)? else {
            return Ok(false);
        };
        if seen[..depth].contains(&parent.address) {
            return Ok(false);
        }
        seen[depth] = parent.address;
        if parent.address == character.address {
            return Ok(accessory || !nested_model);
        }
        if body_parts.contains(&parent.address) {
            return Ok(true);
        }
        match parent.class().map_err(string_error)?.as_str() {

            "Tool" => return Ok(false),
            "Accessory" | "Accoutrement" => accessory = true,
            "Model" => nested_model = true,
            _ => {}

        }
        current = parent;

    }
    Ok(false)

}

#[cfg(test)]
#[path = "../../../../../../tests/unit/runtime/session/player_cache/avatar_ancestry.rs"]
mod ancestry_tests;

pub(super) fn add_avatar_part(
    part: Instance<'_>,
    name: String,
    cached_position: Option<crate::shared::math::Vec3>,
    parts: &mut HashMap<String, crate::shared::math::Vec3>,
    addresses: &mut HashMap<String, usize>,
    rotations: &mut HashMap<String, crate::shared::math::Mat3>,
    sizes: &mut HashMap<String, crate::shared::math::Vec3>,
) -> Result<(), String> {

    addresses.insert(name.clone(), part.address);
    if let Some(size) = part.size().map_err(string_error)? {
        sizes.insert(name.clone(), size);
    }
    if let Some(rotation) = part.rotation().map_err(string_error)? {
        rotations.insert(name.clone(), rotation);
    }
    let position = match cached_position {

        Some(position) => Some(position),
        None => part.position().map_err(string_error)?,

    };
    if let Some(position) = position {
        parts.insert(name, position);
    }
    Ok(())

}
