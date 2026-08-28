use crate::games::violence_district::types::{ObjectKind, ObjectSnapshot};
use crate::process::TargetProcess;
use crate::sdk::Instance;

pub(crate) fn scan(
    process: &TargetProcess,
    workspace: usize,
) -> Result<(Option<String>, Vec<ObjectSnapshot>), String> {
    let workspace = Instance::new(process, workspace);
    let map = workspace
        .find_child("Map")
        .map_err(|error| error.to_string())?
        .or_else(|| workspace.find_child("CurrentMap").ok().flatten());
    let Some(map) = map else {
        return Ok((None, Vec::new()));
    };
    let map_name = map.name().ok().filter(|name| !name.is_empty());
    let mut objects = Vec::new();
    for (instance, _) in map
        .descendants(4_096, 12)
        .map_err(|error| error.to_string())?
    {
        let name = instance.name().unwrap_or_default();
        let normalized = name.to_ascii_lowercase();
        let kind = if normalized.contains("generator") {
            Some(ObjectKind::Generator)
        } else if normalized.contains("gate") || normalized.contains("finishline") {
            Some(ObjectKind::Gate)
        } else if normalized.contains("hook") {
            Some(ObjectKind::Hook)
        } else if normalized.contains("pallet") {
            Some(ObjectKind::Pallet)
        } else if normalized.contains("window") {
            Some(ObjectKind::Window)
        } else {
            None
        };
        let Some(kind) = kind else {
            continue;
        };
        let motion = instance
            .position()
            .ok()
            .flatten()
            .map(|position| (instance.address, position))
            .or_else(|| {
                instance.children().ok()?.into_iter().find_map(|child| {
                    child
                        .position()
                        .ok()
                        .flatten()
                        .map(|position| (child.address, position))
                })
            });
        if let Some((motion_address, position)) = motion
            && !objects
                .iter()
                .any(|object: &ObjectSnapshot| object.address == instance.address)
        {
            objects.push(ObjectSnapshot {
                address: instance.address,
                motion_address,
                name,
                kind,
                position,
                velocity: Default::default(),
                motion_generation: 1,
                updated_at_ms: 0,
            });
        }
    }
    Ok((map_name, objects))
}
