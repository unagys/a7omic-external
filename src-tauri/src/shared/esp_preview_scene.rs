use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, RwLock};
use std::{path::PathBuf, thread};

use serde::Serialize;

use super::frame::SkinnedMesh;

#[path = "esp_preview_scene/../esp_preview_bake.rs"]
mod esp_preview_bake;
use esp_preview_bake::bake_scene;

static __READY: AtomicBool = AtomicBool::new(false);
static __REQUESTED_AT_MS: AtomicU64 = AtomicU64::new(0);
static __SCENE: LazyLock<RwLock<Option<Arc<[EspPreviewAvatarCapture]>>>> =
    LazyLock::new(|| RwLock::new(None));

#[derive(Clone, Debug)]
pub(crate) struct EspPreviewAvatarCapture {
    pub(crate) user_id: Option<u64>,
    pub(crate) username: String,
    pub(crate) display_name: String,
    pub(crate) health: f32,
    pub(crate) max_health: f32,
    pub(crate) distance: f32,
    pub(crate) weapon: Option<String>,
    pub(crate) forward: [f32; 2],
    pub(crate) meshes: Arc<[SkinnedMesh]>,
}

#[derive(Debug, Serialize)]
pub(crate) struct EspPreviewSceneDto {
    pub(crate) avatars: Vec<EspPreviewAvatarDto>,
}

#[derive(Debug, Serialize)]
pub(crate) struct EspPreviewAvatarDto {
    pub(crate) user_id: Option<u64>,
    pub(crate) username: String,
    pub(crate) display_name: String,
    pub(crate) is_local: bool,
    pub(crate) health: f32,
    pub(crate) max_health: f32,
    pub(crate) distance: f32,
    pub(crate) weapon: Option<String>,
    pub(crate) meshes: Vec<EspPreviewMeshDto>,
}

#[derive(Debug, Serialize)]
pub(crate) struct EspPreviewMeshDto {
    pub(crate) vertex_count: usize,
    pub(crate) index_count: usize,
    pub(crate) positions: String,
    pub(crate) normals: String,
    pub(crate) indices: String,
}

pub(crate) fn capture(avatars: Vec<EspPreviewAvatarCapture>) {
    if avatars.is_empty() || __READY.load(Ordering::Acquire) {
        return;
    }
    let Ok(mut scene) = __SCENE.write() else {
        return;
    };
    if scene.is_some() {
        return;
    }
    let avatars: Arc<[EspPreviewAvatarCapture]> = Arc::from(avatars);

    *scene = Some(avatars.clone());
    __READY.store(true, Ordering::Release);
    let _ = thread::Builder::new()
        .name("a7omic-esp-preview-cache".to_string())
        .spawn(move || cache(avatars));
}

pub(crate) fn ready() -> bool {
    __READY.load(Ordering::Acquire)
}

pub(crate) fn requested() -> bool {
    crate::shared::time::unix_ms().saturating_sub(__REQUESTED_AT_MS.load(Ordering::Acquire))
        <= 2_000
}

pub(crate) fn preview() -> Option<EspPreviewSceneDto> {
    let now = crate::shared::time::unix_ms();
    let previous = __REQUESTED_AT_MS.swap(now, Ordering::AcqRel);

    if now.saturating_sub(previous) > 2_000 {
        if let Ok(mut scene) = __SCENE.write() {
            *scene = None;
            __READY.store(false, Ordering::Release);
        }
        return None;
    }
    let scene = __SCENE.read().ok()?.clone()?;
    bake_scene(scene.as_ref())
}

fn cache(scene: Arc<[EspPreviewAvatarCapture]>) {
    let Some(preview) = bake_scene(scene.as_ref()) else {
        return;
    };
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
