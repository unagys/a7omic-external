use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::process::ProcessIo;
use crate::sdk::Instance;

mod properties;

use properties::read_properties;

const __MAX_EXPANDED: usize = 512;
const __MAX_NODES: usize = 20_000;
pub(super) const __MAX_DEPTH: u16 = 48;
const __MAX_ERRORS: usize = 64;
const __MAX_QUERY: usize = 128;

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct ExplorerRequestDto {
    pub(crate) expanded_ids: Vec<String>,
    pub(crate) query: String,
    pub(crate) selected_id: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct ExplorerNodeDto {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) class_name: String,
    pub(crate) path: String,
    pub(crate) child_count: usize,
    pub(crate) children: Vec<ExplorerNodeDto>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct ExplorerPropertyDto {
    pub(crate) category: String,
    pub(crate) name: String,
    pub(crate) value: String,
    pub(crate) value_type: String,
    pub(crate) readable: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct ExplorerStateDto {
    pub(crate) generation: u64,
    pub(crate) nodes: Vec<ExplorerNodeDto>,
    pub(crate) properties: Vec<ExplorerPropertyDto>,
    pub(crate) selected_id: Option<String>,
    pub(crate) truncated: bool,
    pub(crate) errors: Vec<String>,
}

pub(crate) fn scan_explorer(
    process: &dyn ProcessIo,
    data_model: usize,
    request: &ExplorerRequestDto,
) -> Result<ExplorerStateDto, String> {
    if data_model == 0 {
        return Err("data model is unavailable".to_string());
    }
    if request.expanded_ids.len() > __MAX_EXPANDED {
        return Err(format!(
            "explorer expansion limit exceeded ({__MAX_EXPANDED})"
        ));
    }
    let query = request.query.trim();
    if query.len() > __MAX_QUERY {
        return Err(format!("explorer query exceeds {__MAX_QUERY} bytes"));
    }

    let mut scanner = ExplorerScanner {
        expanded: request.expanded_ids.iter().map(String::as_str).collect(),
        query: (!query.is_empty()).then(|| query.to_ascii_lowercase()),
        selected_id: request.selected_id.as_deref(),
        seen: HashSet::new(),
        scanned: 0,
        truncated: false,
        errors: Vec::new(),
        selected: None,
        first: None,
    };
    let data = Instance::new(process, data_model);
    let roots = data.children().map_err(|error| error.to_string())?;
    let mut nodes = Vec::new();
    for root in roots {
        if scanner.scanned >= __MAX_NODES {
            scanner.truncated = true;
            break;
        }
        if let Some(node) = scanner.scan_node(root, "DataModel", "game", 0) {
            nodes.push(node);
        }
    }

    let selected = scanner
        .selected
        .or_else(|| resolve_selected(process, data_model, request.selected_id.as_deref()))
        .or(scanner.first);
    let selected_id = selected.as_ref().map(|selected| node_id(selected.address));
    let properties = selected
        .as_ref()
        .map(|selected| read_properties(process, selected))
        .unwrap_or_default();

    Ok(ExplorerStateDto {
        generation: unix_ms(),
        nodes,
        properties,
        selected_id,
        truncated: scanner.truncated,
        errors: scanner.errors,
    })
}

#[derive(Clone)]
pub(super) struct SelectedNode {
    pub(super) address: usize,
    pub(super) name: String,
    pub(super) class_name: String,
    pub(super) parent_name: String,
    pub(super) child_count: usize,
}

fn resolve_selected(
    process: &dyn ProcessIo,
    data_model: usize,
    selected_id: Option<&str>,
) -> Option<SelectedNode> {
    let selected_id = selected_id?;
    if selected_id.len() != size_of::<usize>() * 2
        || !selected_id.bytes().all(|value| value.is_ascii_hexdigit())
    {
        return None;
    }

    let address = usize::from_str_radix(selected_id, 16).ok()?;
    if address == 0 || address == data_model {
        return None;
    }

    let selected = Instance::new(process, address);
    let mut current = selected;
    let mut seen = HashSet::new();
    let mut reachable = false;
    for _ in 0..=__MAX_DEPTH {
        if !seen.insert(current.address) {
            return None;
        }
        let parent = current.parent().ok().flatten()?;
        if parent.address == data_model {
            reachable = true;
            break;
        }
        current = parent;
    }
    if !reachable {
        return None;
    }

    let parent = selected.parent().ok().flatten()?;
    Some(SelectedNode {
        address,
        name: selected.name().ok()?,
        class_name: selected.class().ok()?,
        parent_name: if parent.address == data_model {
            "DataModel".to_string()
        } else {
            parent.name().unwrap_or_else(|_| "<unreadable>".to_string())
        },
        child_count: selected
            .children()
            .map(|children| children.len())
            .unwrap_or(0),
    })
}

struct ExplorerScanner<'a> {
    expanded: HashSet<&'a str>,
    query: Option<String>,
    selected_id: Option<&'a str>,
    seen: HashSet<usize>,
    scanned: usize,
    truncated: bool,
    errors: Vec<String>,
    selected: Option<SelectedNode>,
    first: Option<SelectedNode>,
}

impl ExplorerScanner<'_> {
    fn scan_node(
        &mut self,
        instance: Instance<'_>,
        parent_name: &str,
        parent_path: &str,
        depth: u16,
    ) -> Option<ExplorerNodeDto> {
        if self.scanned >= __MAX_NODES || depth > __MAX_DEPTH {
            self.truncated = true;
            return None;
        }
        if !self.seen.insert(instance.address) {
            return None;
        }
        self.scanned += 1;

        let id = node_id(instance.address);
        let name = instance.name().unwrap_or_else(|error| {
            self.push_error(format!("{id}: name: {error}"));
            "<unreadable>".to_string()
        });
        let class_name = instance.class().unwrap_or_else(|error| {
            self.push_error(format!("{id}: class: {error}"));
            "<unreadable>".to_string()
        });
        let path = format_path(parent_path, &name, &class_name);
        let raw_children = instance.children().unwrap_or_else(|error| {
            self.push_error(format!("{path}: children: {error}"));
            Vec::new()
        });
        let selected = SelectedNode {
            address: instance.address,
            name: name.clone(),
            class_name: class_name.clone(),
            parent_name: parent_name.to_string(),
            child_count: raw_children.len(),
        };
        if self.first.is_none() {
            self.first = Some(selected.clone());
        }
        if self.selected_id == Some(id.as_str()) {
            self.selected = Some(selected);
        }

        let scan_children = self.query.is_some() || self.expanded.contains(id.as_str());
        let mut children = Vec::new();
        if scan_children && depth < __MAX_DEPTH {
            for child in raw_children.iter().copied() {
                if self.scanned >= __MAX_NODES {
                    self.truncated = true;
                    break;
                }
                if let Some(child) = self.scan_node(child, &name, &path, depth + 1) {
                    children.push(child);
                }
            }
        } else if scan_children && !raw_children.is_empty() {
            self.truncated = true;
        }

        let matches = self.query.as_ref().is_none_or(|query| {
            name.to_ascii_lowercase().contains(query)
                || class_name.to_ascii_lowercase().contains(query)
                || path.to_ascii_lowercase().contains(query)
                || !children.is_empty()
        });
        matches.then_some(ExplorerNodeDto {
            id,
            name,
            class_name,
            path,
            child_count: raw_children.len(),
            children,
        })
    }

    fn push_error(&mut self, error: String) {
        if self.errors.len() < __MAX_ERRORS {
            self.errors.push(error);
        }
    }
}

fn format_path(parent: &str, name: &str, class_name: &str) -> String {
    if parent == "game" && name == class_name {
        return format!("game:GetService({class_name:?})");
    }
    if valid_identifier(name) {
        format!("{parent}.{name}")
    } else {
        format!("{parent}[{name:?}]")
    }
}

fn valid_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    chars
        .next()
        .is_some_and(|first| first == '_' || first.is_ascii_alphabetic())
        && chars.all(|value| value == '_' || value.is_ascii_alphanumeric())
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

#[cfg(test)]
mod tests;
