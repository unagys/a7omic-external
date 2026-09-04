use std::collections::VecDeque;

use super::*;

const __MAX_WORLD_REFERENCES: usize = 32_768;

pub(super) fn world_nodes<'a>(
    map: Instance<'a>,
    observation: &mut WorldObservation,
) -> Result<Vec<(Instance<'a>, String)>, String> {
    let mut found = Vec::new();
    let mut queue = VecDeque::from([(map, 0_u16)]);
    let mut seen = HashSet::from([map.address]);
    let mut containers = 1;
    while let Some((parent, depth)) = queue.pop_front() {
        let remaining = __MAX_WORLD_REFERENCES.saturating_sub(seen.len());
        let children = parent
            .children_complete(remaining)
            .map_err(|error| error.to_string())?;
        for child in children {
            if !seen.insert(child.address) {
                return Err(format!(
                    "world hierarchy at {:#x} contains a cycle or duplicate child",
                    child.address
                ));
            }
            let class = match child.class() {
                Ok(class) => class,
                Err(error) => {
                    record_issue(observation, child.address, "class", error);
                    continue;
                }
            };
            if matches!(class.as_str(), "Model" | "Folder") {
                if depth >= __MAX_WORLD_DEPTH || containers >= __MAX_WORLD_NODES {
                    return Err(
                        "world entity hierarchy exceeds its bounded container traversal".into(),
                    );
                }
                containers += 1;
                queue.push_back((child, depth + 1));
            }
            // geometry is read per entity, not during gameplay-model discovery.
            if matches!(class.as_str(), "Model" | "MeshPart") {
                found.push((child, class));
            }
        }
    }
    Ok(found)
}
