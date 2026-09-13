use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, RwLock};
use std::{path::PathBuf, thread};

use base64::Engine;
use serde::{Deserialize, Serialize};

use super::frame::SkinnedMesh;

#[path = "esp_preview_scene/../esp_preview_bake.rs"]
mod esp_preview_bake;
use esp_preview_bake::bake_scene;

static __ready: AtomicBool = AtomicBool::new(false);
static __requested_at_ms: AtomicU64 = AtomicU64::new(0);
static __scene: LazyLock<RwLock<Option<Arc<[EspPreviewAvatarCapture]>>>> =
    LazyLock::new(|| RwLock::new(None));

#[derive(Clone, Debug)]
pub(crate) struct EspPreviewAvatarCapture {
    pub(crate) user_id: Option<u64>,
    pub(crate) model_key: String,
    pub(crate) username: String,
    pub(crate) display_name: String,
    pub(crate) health: f32,
    pub(crate) max_health: f32,
    pub(crate) distance: f32,
    pub(crate) weapon: Option<String>,
    pub(crate) forward: [f32; 2],
    pub(crate) meshes: Arc<[SkinnedMesh]>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct EspPreviewSceneDto {
    #[serde(default)]
    pub(crate) format: u32,
    #[serde(default)]
    pub(crate) source: String,
    #[serde(default)]
    pub(crate) textures: Vec<EspPreviewTextureDto>,
    pub(crate) avatars: Vec<EspPreviewAvatarDto>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct EspPreviewAvatarDto {
    pub(crate) user_id: Option<u64>,
    #[serde(default)]
    pub(crate) model_key: String,
    pub(crate) username: String,
    pub(crate) display_name: String,
    pub(crate) is_local: bool,
    pub(crate) health: f32,
    pub(crate) max_health: f32,
    pub(crate) distance: f32,
    pub(crate) weapon: Option<String>,
    pub(crate) meshes: Vec<EspPreviewMeshDto>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct EspPreviewMeshDto {
    pub(crate) vertex_count: usize,
    pub(crate) index_count: usize,
    pub(crate) positions: String,
    pub(crate) normals: String,
    pub(crate) indices: String,
    #[serde(default)]
    pub(crate) uvs: String,
    #[serde(default = "white")]
    pub(crate) color: [u8; 4],
    #[serde(default)]
    pub(crate) texture: Option<String>,
    #[serde(default)]
    pub(crate) transparent: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct EspPreviewTextureDto {
    pub(crate) key: String,
    pub(crate) mime: String,
    pub(crate) data: String,
}

fn white() -> [u8; 4] {
    [255; 4]
}

pub(crate) fn model_key(ids: impl IntoIterator<Item = u64>) -> String {
    let mut ids = ids.into_iter().collect::<Vec<_>>();

    ids.sort_unstable();
    ids.dedup();
    ids.into_iter()
        .map(|id| id.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

pub(crate) fn capture(avatars: Vec<EspPreviewAvatarCapture>) {
    if avatars.is_empty() || __ready.load(Ordering::Acquire) {
        return;
    }
    let Ok(mut scene) = __scene.write() else {
        return;
    };
    if scene.is_some() {
        return;
    }
    let avatars: Arc<[EspPreviewAvatarCapture]> = Arc::from(avatars);

    *scene = Some(avatars.clone());
    __ready.store(true, Ordering::Release);
    let _ = thread::Builder::new()
        .name("a7omic-esp-preview-cache".to_string())
        .spawn(move || cache(avatars));
}

pub(crate) fn ready() -> bool {
    __ready.load(Ordering::Acquire)
}

pub(crate) fn requested() -> bool {
    crate::shared::time::unix_ms().saturating_sub(__requested_at_ms.load(Ordering::Acquire))
        <= 2_000
}

pub(crate) fn preview() -> Option<EspPreviewSceneDto> {
    let now = crate::shared::time::unix_ms();
    let previous = __requested_at_ms.swap(now, Ordering::AcqRel);

    if now.saturating_sub(previous) > 2_000 {
        if let Ok(mut scene) = __scene.write() {
            *scene = None;
            __ready.store(false, Ordering::Release);
        }
        return None;
    }
    let scene = __scene.read().ok()?.clone()?;
    let live = bake_scene(scene.as_ref())?;

    exact_scene(&live).or(Some(live))
}

fn cache(scene: Arc<[EspPreviewAvatarCapture]>) {
    let Some(live) = bake_scene(scene.as_ref()) else {
        return;
    };
    let preview = exact_scene(&live).unwrap_or(live);
    let Ok(bytes) = serde_json::to_vec(&preview) else {
        return;
    };
    let Some(root) = std::env::var_os("LOCALAPPDATA") else {
        return;
    };
    let path = PathBuf::from(root)
        .join("A7OMIC")
        .join("esp_preview_scene.json");

    let _ = super::atomic_file::write_atomic(&path, &bytes);
}

fn exact_scene(live: &EspPreviewSceneDto) -> Option<EspPreviewSceneDto> {
    let user_id = live
        .avatars
        .iter()
        .find(|avatar| avatar.is_local)?
        .user_id?;
    let root = std::env::var_os("LOCALAPPDATA")?;
    let path = PathBuf::from(root)
        .join("A7OMIC")
        .join("avatar_models")
        .join(user_id.to_string())
        .join("esp_preview_scene.json");
    let metadata = std::fs::metadata(&path).ok()?;

    if metadata.len() == 0 || metadata.len() > 32 * 1024 * 1024 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;

    exact_scene_from_bytes(&bytes, live)
}

fn exact_scene_from_bytes(bytes: &[u8], live: &EspPreviewSceneDto) -> Option<EspPreviewSceneDto> {
    let live = live.avatars.iter().find(|avatar| avatar.is_local)?;
    let user_id = live.user_id?;
    let mut exact = serde_json::from_slice::<EspPreviewSceneDto>(bytes).ok()?;

    if exact.format != 2
        || exact.source != "exact_local_cache"
        || exact.avatars.len() != 1
        || exact.textures.len() > 64
    {
        return None;
    }
    let texture_keys = exact
        .textures
        .iter()
        .map(|texture| texture.key.as_str())
        .collect::<std::collections::HashSet<_>>();
    let avatar = exact.avatars.first_mut()?;
    if !avatar.is_local
        || avatar.user_id != Some(user_id)
        || avatar.model_key.is_empty()
        || avatar.model_key != live.model_key
        || avatar.meshes.is_empty()
        || avatar.meshes.len() > 128
        || avatar.meshes.iter().any(|mesh| {
            !valid_mesh(mesh)
                || mesh
                    .texture
                    .as_ref()
                    .is_some_and(|key| !texture_keys.contains(key.as_str()))
        })
        || exact.textures.iter().any(|texture| {
            texture.key.is_empty()
                || texture.key.len() > 128
                || !matches!(
                    texture.mime.as_str(),
                    "image/png" | "image/jpeg" | "image/webp"
                )
                || texture.data.is_empty()
                || texture.data.len() > 16 * 1024 * 1024
                || base64::engine::general_purpose::STANDARD
                    .decode(&texture.data)
                    .ok()
                    .is_none_or(|bytes| bytes.is_empty() || bytes.len() > 12 * 1024 * 1024)
        })
    {
        return None;
    }
    avatar.username = live.username.clone();
    avatar.display_name = live.display_name.clone();
    avatar.health = live.health;
    avatar.max_health = live.max_health;
    avatar.distance = live.distance;
    avatar.weapon = live.weapon.clone();

    Some(exact)
}

fn valid_mesh(mesh: &EspPreviewMeshDto) -> bool {
    if mesh.vertex_count == 0
        || mesh.vertex_count > 2_000_000
        || mesh.index_count == 0
        || mesh.index_count > 12_000_000
        || mesh.index_count % 3 != 0
    {
        return false;
    }
    let Some(position_bytes) = mesh.vertex_count.checked_mul(12) else {
        return false;
    };
    let Some(uv_bytes) = mesh.vertex_count.checked_mul(8) else {
        return false;
    };
    let Some(index_bytes) = mesh.index_count.checked_mul(4) else {
        return false;
    };
    let decode = |value: &str, expected| {
        base64::engine::general_purpose::STANDARD
            .decode(value)
            .ok()
            .is_some_and(|bytes| bytes.len() == expected)
    };

    decode(&mesh.positions, position_bytes)
        && decode(&mesh.normals, position_bytes)
        && decode(&mesh.uvs, uv_bytes)
        && base64::engine::general_purpose::STANDARD
            .decode(&mesh.indices)
            .ok()
            .filter(|bytes| bytes.len() == index_bytes)
            .and_then(|bytes| {
                bytemuck::try_cast_slice::<u8, u32>(&bytes)
                    .ok()
                    .map(|indices| {
                        indices
                            .iter()
                            .all(|index| (*index as usize) < mesh.vertex_count)
                    })
            })
            .unwrap_or(false)
}

#[cfg(test)]
mod exact_preview_cache_tests {
    use super::*;

    fn exact_bytes(user_id: u64) -> (Vec<u8>, String) {
        let positions =
            base64::engine::general_purpose::STANDARD.encode(bytemuck::cast_slice(&[0.0_f32; 9]));
        let normals =
            base64::engine::general_purpose::STANDARD.encode(bytemuck::cast_slice(&[0.0_f32; 9]));
        let indices =
            base64::engine::general_purpose::STANDARD.encode(bytemuck::cast_slice(&[0_u32, 1, 2]));
        let uvs =
            base64::engine::general_purpose::STANDARD.encode(bytemuck::cast_slice(&[0.0_f32; 6]));
        let value = serde_json::json!({
            "format": 2,
            "source": "exact_local_cache",
            "textures": [{"key":"face","mime":"image/png","data":"iVBORw0KGgo="}],
            "avatars": [{
                "user_id": user_id,
                "model_key": "1,2",
                "username": "cached_name",
                "display_name": "Cached Name",
                "is_local": true,
                "health": 100.0,
                "max_health": 100.0,
                "distance": 0.0,
                "weapon": null,
                "meshes": [{
                    "vertex_count": 3,
                    "index_count": 3,
                    "positions": positions.clone(),
                    "normals": normals,
                    "indices": indices,
                    "uvs": uvs,
                    "color": [234,184,146,255],
                    "texture": "face",
                    "transparent": false
                }]
            }]
        });

        (serde_json::to_vec(&value).unwrap(), positions)
    }

    fn live_scene() -> EspPreviewSceneDto {
        EspPreviewSceneDto {
            format: 1,
            source: "live".into(),
            textures: Vec::new(),
            avatars: vec![EspPreviewAvatarDto {
                user_id: Some(42),
                model_key: "1,2".into(),
                username: "live_name".into(),
                display_name: "Live Name".into(),
                is_local: true,
                health: 73.0,
                max_health: 100.0,
                distance: 11.0,
                weapon: Some("Sword".into()),
                meshes: vec![EspPreviewMeshDto {
                    vertex_count: 3,
                    index_count: 3,
                    positions: "live_positions".into(),
                    normals: "live_normals".into(),
                    indices: "live_indices".into(),
                    uvs: String::new(),
                    color: [255; 4],
                    texture: None,
                    transparent: false,
                }],
            }],
        }
    }

    #[test]
    fn exact_preview_cache_keeps_geometry_but_refreshes_live_identity() {
        let (bytes, positions) = exact_bytes(42);

        let exact = exact_scene_from_bytes(&bytes, &live_scene()).unwrap();
        let avatar = &exact.avatars[0];

        assert_eq!(exact.source, "exact_local_cache");
        assert_eq!(exact.textures.len(), 1);
        assert_eq!(avatar.username, "live_name");
        assert_eq!(avatar.display_name, "Live Name");
        assert_eq!(avatar.health, 73.0);
        assert_eq!(avatar.weapon.as_deref(), Some("Sword"));
        assert_eq!(avatar.meshes[0].positions, positions);
        assert!(!avatar.meshes[0].uvs.is_empty());
        assert_eq!(avatar.meshes[0].texture.as_deref(), Some("face"));
    }

    #[test]
    fn exact_preview_cache_rejects_another_account() {
        let (bytes, _) = exact_bytes(99);

        assert!(exact_scene_from_bytes(&bytes, &live_scene()).is_none());
    }

    #[test]
    fn exact_preview_cache_rejects_a_stale_model() {
        let (bytes, _) = exact_bytes(42);
        let mut live = live_scene();

        live.avatars[0].model_key = "1,3".into();

        assert!(exact_scene_from_bytes(&bytes, &live).is_none());
    }

    #[test]
    fn model_key_is_stable_for_reordered_duplicate_assets() {
        assert_eq!(model_key([19, 7, 19, 12]), "7,12,19");
    }
}
