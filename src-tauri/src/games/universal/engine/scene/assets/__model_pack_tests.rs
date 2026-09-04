use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

use super::{MeshAsset, parse_mesh};

static __VD_MESH_INDEX: OnceLock<Result<HashMap<u64, PathBuf>, String>> = OnceLock::new();

// reference-pack matches are not proof of a live mesh asset's identity.
fn load_reference_mesh(id: u64) -> Result<MeshAsset, String> {
    let index = vd_mesh_index()?;
    let path = index
        .get(&id)
        .ok_or_else(|| format!("not present in the local mesh cache or VD model pack: {id}"))?;
    let data =
        fs::read(path).map_err(|error| format!("mesh {id} model pack read failed: {error}"))?;

    parse_mesh(&data).map_err(|error| format!("mesh {id} model pack payload failed: {error}"))
}

fn vd_mesh_index() -> Result<&'static HashMap<u64, PathBuf>, String> {
    __VD_MESH_INDEX
        .get_or_init(build_vd_mesh_index)
        .as_ref()
        .map_err(Clone::clone)
}

fn build_vd_mesh_index() -> Result<HashMap<u64, PathBuf>, String> {
    let roots = vd_model_roots();
    if roots.is_empty() {
        return Err(
            "not present in the local mesh cache; VD model pack is unavailable".to_string(),
        );
    }
    let mut index = HashMap::new();

    for root in roots {
        index_vd_model_root(&root, &mut index)?;
    }
    if index.is_empty() {
        return Err("VD model pack contains no mesh geometry".to_string());
    }
    Ok(index)
}

fn vd_model_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();

    if let Some(configured) = std::env::var_os("A7OMIC_VD_MODELS_DIR") {
        push_model_root(&mut roots, PathBuf::from(configured));
    }
    if let Ok(current) = std::env::current_dir() {
        collect_model_roots(&mut roots, &current);
    }
    if let Ok(executable) = std::env::current_exe()
        && let Some(parent) = executable.parent()
    {
        collect_model_roots(&mut roots, parent);
    }
    roots
}

fn collect_model_roots(roots: &mut Vec<PathBuf>, start: &Path) {
    for directory in start.ancestors().take(8) {
        push_model_root(roots, directory.join("outputs").join("vd_models"));
        let git = directory.join(".git");
        let Ok(metadata) = fs::metadata(&git) else {
            continue;
        };
        let common = if metadata.is_dir() {
            git
        } else {
            let Ok(pointer) = fs::read_to_string(&git) else {
                continue;
            };
            let Some(pointer) = pointer.trim().strip_prefix("gitdir:") else {
                continue;
            };
            let pointer = PathBuf::from(pointer.trim());
            let git_dir = if pointer.is_absolute() {
                pointer
            } else {
                directory.join(pointer)
            };
            let Ok(relative) = fs::read_to_string(git_dir.join("commondir")) else {
                continue;
            };

            git_dir.join(relative.trim())
        };
        if let Ok(common) = common.canonicalize()
            && let Some(repository) = common.parent()
        {
            push_model_root(roots, repository.join("outputs").join("vd_models"));
        }
    }
}

fn push_model_root(roots: &mut Vec<PathBuf>, root: PathBuf) {
    let Ok(root) = root.canonicalize() else {
        return;
    };

    if root.join("esp_pack.manifest.json").is_file() && !roots.contains(&root) {
        roots.push(root);
    }
}

fn index_vd_model_root(root: &Path, index: &mut HashMap<u64, PathBuf>) -> Result<(), String> {
    let pack = fs::read(root.join("esp_pack.manifest.json"))
        .map_err(|error| format!("VD model pack manifest failed: {error}"))?;
    let pack: serde_json::Value = serde_json::from_slice(&pack)
        .map_err(|error| format!("VD model pack manifest is invalid: {error}"))?;
    let mut manifests = Vec::new();

    if let Some(path) = pack
        .get("generator")
        .and_then(|entry| entry.get("manifest"))
        .and_then(serde_json::Value::as_str)
    {
        manifests.push(path);
    }
    if let Some(models) = pack.get("models").and_then(serde_json::Value::as_object) {
        manifests.extend(
            models
                .values()
                .filter_map(|entry| entry.get("manifest").and_then(serde_json::Value::as_str)),
        );
    }
    for relative in manifests {
        let manifest_path = safe_model_path(root, relative)
            .ok_or_else(|| format!("VD model manifest path is unsafe: {relative}"))?;
        let data = fs::read(&manifest_path)
            .map_err(|error| format!("VD model manifest read failed: {error}"))?;
        let manifest: serde_json::Value = serde_json::from_slice(&data)
            .map_err(|error| format!("VD model manifest is invalid: {error}"))?;
        let parts = manifest
            .get("parts")
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| "VD model manifest contains no parts".to_string())?;

        for part in parts {
            let Some(id) = model_part_id(part) else {
                continue;
            };
            let Some(hash) = part
                .get("geometry")
                .and_then(serde_json::Value::as_str)
                .filter(|hash| *hash != "native_part")
                .or_else(|| part.get("cache_id").and_then(serde_json::Value::as_str))
            else {
                continue;
            };
            if !hash.chars().all(|character| character.is_ascii_hexdigit()) {
                continue;
            }
            let Some(parent) = manifest_path.parent() else {
                continue;
            };
            let path = parent.join("geometry").join(format!("{hash}.mesh"));

            if path.is_file() {
                index.entry(id).or_insert(path);
            }
        }
    }
    Ok(())
}

fn model_part_id(part: &serde_json::Value) -> Option<u64> {
    ["asset_id", "mesh_id"].into_iter().find_map(|key| {
        let value = part.get(key)?;

        value
            .as_u64()
            .or_else(|| value.as_str().and_then(|value| value.parse().ok()))
    })
}

fn safe_model_path(root: &Path, relative: &str) -> Option<PathBuf> {
    let relative = Path::new(relative);

    if relative.is_absolute()
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return None;
    }
    Some(root.join(relative))
}

#[test]
#[ignore = "requires the local Violence District model pack"]
fn reference_pack_meshes_decode_without_establishing_live_asset_identity() {
    let index = vd_mesh_index().unwrap();

    assert!(!index.is_empty(), "the reference pack contains no mesh entries");
    for id in index.keys() {
        let mesh = load_reference_mesh(*id).unwrap_or_else(|error| panic!("mesh {id}: {error}"));

        assert!(mesh.vertices.len() >= 3, "mesh {id} has no vertices");
        assert!(mesh.indices.len() >= 3, "mesh {id} has no triangles");
        assert_eq!(mesh.indices.len() % 3, 0, "mesh {id} is not triangulated");
    }
}
