use std::collections::VecDeque;

use super::*;

const __MAX_WORLD_REFERENCES: usize = 32_768;

pub(super) fn world_nodes<'a>(
    map: Instance<'a>,
    observation: &mut WorldObservation,
) -> Result<Vec<(Instance<'a>, String)>, String> {
    let mut found = Vec::new();
    let mut queue = VecDeque::from([(map, 0_u16, None)]);
    let mut seen = HashSet::from([map.address]);
    let mut containers = 1;
    while let Some((parent, depth, owner)) = queue.pop_front() {
        let remaining = __MAX_WORLD_REFERENCES.saturating_sub(seen.len());
        let children = parent
            .children_complete(remaining)
            .map_err(|error| error.to_string())?;
        for child in children {
            if child
                .parent()
                .map_err(|error| error.to_string())?
                .is_none_or(|current| current.address != parent.address)
            {
                record_issue(
                    observation,
                    child.address,
                    "hierarchy",
                    "detached child omitted",
                );
                continue;
            }
            if !seen.insert(child.address) {
                record_issue(
                    observation,
                    child.address,
                    "hierarchy",
                    "cycle or duplicate child omitted",
                );
                continue;
            }
            let class = match child.class() {
                Ok(class) => class,
                Err(error) => {
                    record_issue(observation, child.address, "class", error);
                    continue;
                }
            };
            let candidate = if matches!(class.as_str(), "Model" | "MeshPart") {
                match child.name() {
                    Ok(name) => classify_world_entity(&name)
                        .filter(|kind| is_world_entity_class(*kind, &class)),
                    Err(error) => {
                        record_issue(observation, child.address, "name", error);
                        None
                    }
                }
            } else {
                None
            };
            let next_owner = owner.or_else(|| candidate.map(|_| child.address));

            if candidate.is_some() && owner.is_none() {
                found.push((child, class.clone()));
            }
            if matches!(class.as_str(), "Model" | "Folder") {
                if depth >= __MAX_WORLD_DEPTH || containers >= __MAX_WORLD_NODES {
                    return Err(
                        "world entity hierarchy exceeds its bounded container traversal".into(),
                    );
                }
                containers += 1;
                queue.push_back((child, depth + 1, next_owner));
            }
        }
    }
    Ok(found)
}
