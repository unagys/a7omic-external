use crate::offsets;
use crate::process::{ProcessIo, read_value};
use crate::sdk::Instance;

use super::reader_types::ReaderRequest;

const __MAX_DIRECT_CHILDREN: usize = 4096;
const __CHILD_STRIDE: usize = 0x10;

#[derive(Debug)]
pub(super) struct DetectorNode {
    pub(super) address: usize,
    pub(super) name: String,
    pub(super) direct_children: Vec<String>,
}

pub(super) fn detect(
    process: &dyn ProcessIo,
    request: ReaderRequest,
) -> Result<Option<usize>, String> {
    if request.workspace == 0 || !blade_ball_loaded_io(process, request.data_model)? {
        return Err("Blade Ball Anti Phantom scope is unavailable".to_string());
    }
    let workspace_children = direct_children(process, request.workspace)?;
    let mut runtimes = Vec::new();
    for child in workspace_children {
        if child.name().map_err(|error| error.to_string())? == "Runtime" {
            runtimes.push(child);
        }
    }
    let [runtime] = runtimes.as_slice() else {
        return match runtimes.len() {
            0 => Ok(None),
            _ => Err("Blade Ball Anti Phantom Runtime is ambiguous".to_string()),
        };
    };

    let mut nodes = Vec::new();
    for child in direct_children(process, runtime.address)? {
        let name = child.name().map_err(|error| error.to_string())?;
        if !matches!(name.as_str(), "maxTransmission" | "transmissionpart") {
            continue;
        }
        let direct_children = direct_children(process, child.address)?
            .into_iter()
            .map(|nested| nested.name().map_err(|error| error.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        nodes.push(DetectorNode {
            address: child.address,
            name,
            direct_children,
        });
    }
    Ok(classify_nodes(&nodes))
}

pub(super) fn classify_nodes(nodes: &[DetectorNode]) -> Option<usize> {
    nodes
        .iter()
        .find(|node| {
            matches!(node.name.as_str(), "maxTransmission" | "transmissionpart")
                && node
                    .direct_children
                    .iter()
                    .any(|name| name == "WeldConstraint")
        })
        .map(|node| node.address)
}

pub(super) fn checked_child_count(start: usize, end: usize) -> Result<usize, &'static str> {
    if start == 0 && end == 0 {
        return Ok(0);
    }
    let span = end
        .checked_sub(start)
        .ok_or("direct child list end precedes start")?;
    if start == 0 || span % __CHILD_STRIDE != 0 {
        return Err("direct child list is malformed");
    }
    let count = span / __CHILD_STRIDE;
    if count > __MAX_DIRECT_CHILDREN {
        return Err("direct child list exceeds 4096 entries");
    }
    Ok(count)
}

fn direct_children<'a>(
    process: &'a dyn ProcessIo,
    parent: usize,
) -> Result<Vec<Instance<'a>>, String> {
    let list = read_value::<usize>(
        process,
        parent
            .checked_add(offsets::instance::CHILDREN_START)
            .ok_or("direct child list address overflow")?,
    )
    .map_err(|error| error.to_string())?;
    if list == 0 {
        return Ok(Vec::new());
    }
    let start = read_value::<usize>(process, list).map_err(|error| error.to_string())?;
    let end = read_value::<usize>(
        process,
        list.checked_add(offsets::instance::CHILDREN_END)
            .ok_or("direct child list end address overflow")?,
    )
    .map_err(|error| error.to_string())?;
    let count = checked_child_count(start, end).map_err(str::to_string)?;
    let mut children = Vec::with_capacity(count);
    for index in 0..count {
        let address = read_value::<usize>(
            process,
            start
                .checked_add(index * __CHILD_STRIDE)
                .ok_or("direct child entry address overflow")?,
        )
        .map_err(|error| error.to_string())?;
        if address == 0 {
            return Err("direct child list contains a null entry".to_string());
        }
        children.push(Instance::new(process, address));
    }
    Ok(children)
}

fn blade_ball_loaded_io(process: &dyn ProcessIo, data_model: usize) -> Result<bool, String> {
    if data_model == 0 {
        return Ok(false);
    }
    read_value::<u64>(
        process,
        data_model
            .checked_add(offsets::data_model::GAME_ID)
            .ok_or("Blade Ball game identity address overflow")?,
    )
    .map(|game_id| game_id == 4_777_817_887)
    .map_err(|error| error.to_string())
}
