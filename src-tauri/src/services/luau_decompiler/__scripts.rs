use super::*;

pub(crate) fn scan_scripts(
    process: &dyn ProcessIo,
    data_model: usize,
    mut check: impl FnMut() -> Result<(), String>,
) -> Result<LuauScriptScan, String> {
    if data_model == 0 {
        return Err("Roblox DataModel is unavailable".to_string());
    }
    if Instance::new(process, data_model)
        .class()
        .map_err(|error| error.to_string())?
        != "DataModel"
    {
        return Err("Roblox DataModel identity is invalid".to_string());
    }

    let mut scripts = Vec::new();
    let mut queue = VecDeque::from([(data_model, String::from("game"), 0_u16)]);
    let mut seen = HashSet::new();
    let mut scanned_nodes = 0_usize;
    let mut skipped_nodes = 0_usize;
    let mut truncated = false;

    while let Some((address, path, depth)) = queue.pop_front() {
        if scanned_nodes >= __script_node_limit || scripts.len() >= __script_limit {
            truncated = true;
            break;
        }
        if !seen.insert(address) {
            continue;
        }
        if scanned_nodes % 128 == 0 {
            check()?;
        }
        scanned_nodes = scanned_nodes.saturating_add(1);
        let instance = Instance::new(process, address);
        let class_name = match instance.class() {
            Ok(class_name) => class_name,
            Err(_) => {
                skipped_nodes = skipped_nodes.saturating_add(1);
                continue;
            }
        };
        let name = instance
            .name()
            .unwrap_or_default()
            .chars()
            .take(__name_limit)
            .collect::<String>();

        if script_class(&class_name) {
            scripts.push(LuauScript {
                address,
                name: name.clone(),
                class_name: class_name.clone(),
                path: path.clone(),
            });
        }
        if depth >= __script_depth_limit {
            if instance
                .children()
                .is_ok_and(|children| !children.is_empty())
            {
                truncated = true;
            }
            continue;
        }
        let children = match instance.children() {
            Ok(children) => children,
            Err(_) => {
                skipped_nodes = skipped_nodes.saturating_add(1);
                continue;
            }
        };
        for child in children {
            let child_name = child
                .name()
                .unwrap_or_default()
                .chars()
                .take(__name_limit)
                .collect::<String>();
            let child_path = joined_path(&path, &child_name);
            queue.push_back((child.address, child_path, depth + 1));
        }
    }
    check()?;

    Ok(LuauScriptScan {
        scripts,
        scanned_nodes,
        skipped_nodes,
        truncated,
    })
}

pub(crate) fn require_script(
    process: &dyn ProcessIo,
    data_model: usize,
    address: usize,
) -> Result<LuauScript, String> {
    if data_model == 0 || address == 0 {
        return Err("Roblox script address is invalid".to_string());
    }
    let instance = Instance::new(process, address);
    let class_name = instance.class().map_err(|error| error.to_string())?;
    if !script_class(&class_name) {
        return Err(format!("instance at 0x{address:x} is not a Lua script"));
    }
    let mut names = Vec::new();
    let mut seen = HashSet::new();
    let mut current = Some(instance);
    let mut rooted = false;
    for _ in 0..=__script_depth_limit {
        let Some(node) = current else {
            break;
        };
        if !seen.insert(node.address) {
            return Err("Roblox script ancestry contains a cycle".to_string());
        }
        if node.address == data_model {
            names.push("game".to_string());
            rooted = true;
            break;
        }
        names.push(
            node.name()
                .unwrap_or_default()
                .chars()
                .take(__name_limit)
                .collect(),
        );
        current = node.parent().map_err(|error| error.to_string())?;
    }
    if !rooted {
        return Err("Roblox script is not a current DataModel descendant".to_string());
    }
    names.reverse();
    let path = names
        .into_iter()
        .fold(String::new(), |path, name| joined_path(&path, &name));
    let name = instance
        .name()
        .unwrap_or_default()
        .chars()
        .take(__name_limit)
        .collect();

    Ok(LuauScript {
        address,
        name,
        class_name,
        path,
    })
}
fn script_class(class_name: &str) -> bool {
    matches!(class_name, "Script" | "LocalScript" | "ModuleScript")
}

fn joined_path(parent: &str, name: &str) -> String {
    let name = if name.is_empty() { "?" } else { name };
    let mut path = if parent.is_empty() {
        name.to_string()
    } else {
        format!("{parent}/{name}")
    };
    if path.len() > __path_limit {
        path.truncate(__path_limit);
    }

    path
}
