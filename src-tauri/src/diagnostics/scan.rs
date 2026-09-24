use std::collections::{HashSet, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::offsets;
use crate::process::ProcessIo;
use crate::sdk::Instance;
use crate::shared::math::Vec3;

const __MAX_NODES: usize = 50_000;
const __MAX_DEPTH: u16 = 32;
const __MAX_ERRORS: usize = 100;

#[derive(Clone, Debug, Default, Serialize)]
pub struct WorkspaceNodeDto {
    pub id: String,
    pub parent_id: Option<String>,
    pub name: String,
    pub class_name: String,
    pub path: String,
    pub depth: u16,
    pub child_count: usize,
    pub attributes: Vec<String>,
    pub real_ball: bool,
    pub position: Option<Vec3>,
    pub velocity: Option<Vec3>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct WorkspaceScanDto {
    pub generation: u64,
    pub scanned_at_ms: u64,
    pub total_nodes: usize,
    pub direct_children: usize,
    pub real_balls: usize,
    pub truncated: bool,
    pub errors: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct WorkspacePageDto {
    pub generation: u64,
    pub total: usize,
    pub offset: usize,
    pub nodes: Vec<WorkspaceNodeDto>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct WorkspaceSnapshot {
    pub summary: WorkspaceScanDto,
    pub nodes: Vec<WorkspaceNodeDto>,
}

struct Pending<'a> {
    instance: Instance<'a>,
    parent_id: Option<String>,
    path: String,
    depth: u16,
}

pub fn scan(process: &dyn ProcessIo, workspace: usize) -> Result<WorkspaceSnapshot, String> {
    if workspace == 0 {
        return Err("workspace is unavailable".to_string());
    }

    let started = unix_ms();
    let root = Instance::new(process, workspace);
    let mut queue = VecDeque::from([Pending {
        instance: root,
        parent_id: None,
        path: "Workspace".to_string(),
        depth: 0,
    }]);
    let mut seen = HashSet::new();
    let mut nodes = Vec::new();
    let mut errors = Vec::new();

    while let Some(pending) = queue.pop_front() {
        if nodes.len() >= __MAX_NODES {
            break;
        }
        if !seen.insert(pending.instance.address) {
            continue;
        }

        let id = node_id(pending.instance.address);
        let name = pending
            .instance
            .name()
            .unwrap_or_else(|_| "<unreadable>".to_string());
        let class_name = pending
            .instance
            .class()
            .unwrap_or_else(|_| "<unreadable>".to_string());
        let children = match pending.instance.children() {
            Ok(children) => children,
            Err(error) => {
                push_error(&mut errors, format!("{}: children: {error}", pending.path));
                Vec::new()
            }
        };
        let inspect_attributes = matches!(
            class_name.as_str(),
            "Part" | "MeshPart" | "UnionOperation" | "Model" | "Folder"
        );
        let mut attributes = if inspect_attributes {
            pending.instance.attribute_names().unwrap_or_default()
        } else {
            Vec::new()
        };
        let real_ball = pending.path.starts_with("Workspace/Balls/")
            && pending
                .instance
                .attribute_bool("realBall")
                .ok()
                .flatten()
                .unwrap_or(false);
        if real_ball {
            attributes.retain(|name| name != "realBall");
            attributes.push("realBall=true".to_string());
        }
        if inspect_attributes {
            for name in ["target", "from"] {
                if let Some(value) = pending
                    .instance
                    .attribute_string(name)
                    .ok()
                    .flatten()
                    .filter(|value| !value.is_empty())
                {
                    attributes.retain(|attribute| attribute != name);
                    attributes.push(format!("{name}={value}"));
                }
            }
        }
        let base_part = matches!(
            class_name.as_str(),
            "Part" | "MeshPart" | "UnionOperation" | "WedgePart"
        );
        let position = base_part
            .then(|| pending.instance.position().ok().flatten())
            .flatten()
            .filter(valid_vec);
        let velocity = base_part
            .then(|| pending.instance.velocity().ok().flatten())
            .flatten()
            .filter(valid_vec);

        nodes.push(WorkspaceNodeDto {
            id: id.clone(),
            parent_id: pending.parent_id,
            name,
            class_name,
            path: pending.path.clone(),
            depth: pending.depth,
            child_count: children.len(),
            attributes,
            real_ball,
            position,
            velocity,
        });

        if pending.depth >= __MAX_DEPTH {
            continue;
        }
        for child in children {
            let child_name = child.name().unwrap_or_else(|_| "<unreadable>".to_string());
            queue.push_back(Pending {
                instance: child,
                parent_id: Some(id.clone()),
                path: format!("{}/{}", pending.path, child_name),
                depth: pending.depth + 1,
            });
        }
    }

    let direct_children = nodes.iter().filter(|node| node.depth == 1).count();
    let real_balls = nodes.iter().filter(|node| node.real_ball).count();
    let truncated = !queue.is_empty();
    Ok(WorkspaceSnapshot {
        summary: WorkspaceScanDto {
            generation: started,
            scanned_at_ms: started,
            total_nodes: nodes.len(),
            direct_children,
            real_balls,
            truncated,
            errors,
        },
        nodes,
    })
}

impl WorkspaceSnapshot {
    pub fn page(
        &self,
        parent_id: Option<&str>,
        query: Option<&str>,
        offset: usize,
        limit: usize,
    ) -> Result<WorkspacePageDto, String> {
        if self.summary.generation == 0 {
            return Err("workspace has not been scanned".to_string());
        }
        let query = query.map(str::trim).filter(|value| !value.is_empty());
        let mut matches = self
            .nodes
            .iter()
            .filter(|node| {
                if let Some(query) = query {
                    let query = query.to_ascii_lowercase();
                    return node.path.to_ascii_lowercase().contains(&query)
                        || node.class_name.to_ascii_lowercase().contains(&query)
                        || node
                            .attributes
                            .iter()
                            .any(|name| name.to_ascii_lowercase().contains(&query));
                }
                match parent_id {
                    Some(parent) => node.parent_id.as_deref() == Some(parent),
                    None => node.depth == 1,
                }
            })
            .cloned()
            .collect::<Vec<_>>();
        matches.sort_by(|left, right| {
            left.path
                .to_ascii_lowercase()
                .cmp(&right.path.to_ascii_lowercase())
        });
        let total = matches.len();
        let offset = offset.min(total);
        let limit = limit.clamp(1, 250);
        let nodes = matches.into_iter().skip(offset).take(limit).collect();
        Ok(WorkspacePageDto {
            generation: self.summary.generation,
            total,
            offset,
            nodes,
        })
    }

    pub fn export(&self) -> Result<String, String> {
        let local = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .ok_or_else(|| "LOCALAPPDATA is unavailable".to_string())?;
        let directory = local.join("Fatomic").join("diagnostics");
        fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
        let path = directory.join(format!("workspace-{}.json", self.summary.generation));
        let document = WorkspaceExport {
            client_version: offsets::active_version(),
            summary: &self.summary,
            nodes: &self.nodes,
        };
        let bytes = serde_json::to_vec_pretty(&document).map_err(|error| error.to_string())?;
        fs::write(&path, bytes).map_err(|error| error.to_string())?;
        Ok(path.to_string_lossy().into_owned())
    }
}

#[derive(Serialize)]
struct WorkspaceExport<'a> {
    client_version: &'static str,
    summary: &'a WorkspaceScanDto,
    nodes: &'a [WorkspaceNodeDto],
}

fn node_id(address: usize) -> String {
    format!("{address:016x}")
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn valid_vec(value: &Vec3) -> bool {
    value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
}

fn push_error(errors: &mut Vec<String>, error: String) {
    if errors.len() < __MAX_ERRORS {
        errors.push(error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_root_children_and_search_results() {
        let snapshot = WorkspaceSnapshot {
            summary: WorkspaceScanDto {
                generation: 42,
                total_nodes: 3,
                ..Default::default()
            },
            nodes: vec![
                WorkspaceNodeDto {
                    id: "root".to_string(),
                    path: "Workspace".to_string(),
                    ..Default::default()
                },
                WorkspaceNodeDto {
                    id: "balls".to_string(),
                    parent_id: Some("root".to_string()),
                    name: "Balls".to_string(),
                    class_name: "Folder".to_string(),
                    path: "Workspace/Balls".to_string(),
                    depth: 1,
                    ..Default::default()
                },
                WorkspaceNodeDto {
                    id: "ball".to_string(),
                    parent_id: Some("balls".to_string()),
                    name: "27".to_string(),
                    class_name: "Part".to_string(),
                    path: "Workspace/Balls/27".to_string(),
                    depth: 2,
                    real_ball: true,
                    ..Default::default()
                },
            ],
        };

        let root = snapshot.page(None, None, 0, 25).unwrap();
        assert_eq!(root.nodes.len(), 1);
        assert_eq!(root.nodes[0].name, "Balls");

        let search = snapshot.page(None, Some("realBall"), 0, 25).unwrap();
        assert!(search.nodes.is_empty());

        let children = snapshot.page(Some("balls"), None, 0, 25).unwrap();
        assert_eq!(children.nodes[0].id, "ball");
    }
}
