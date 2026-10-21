use std::sync::LazyLock;

use crate::shared::shared_math::Vec2;

use self::icon_path::IconData;

mod icon_path;

pub(crate) struct IconMesh {
    pub(crate) points: Vec<Vec2>,
    pub(crate) indices: std::sync::Arc<[u32]>,
}

static __heart: LazyLock<IconData> = LazyLock::new(|| {
    icon_path::load(include_str!(
        "../../../../frontend/src/assets/icons/central-icons-fill/heart.svg"
    ))
});
static __compass_pointer: LazyLock<IconData> = LazyLock::new(|| {
    icon_path::load(include_str!(
        "../../../../frontend/src/assets/icons/central-icons-fill/compass-pointer.svg"
    ))
});
static __hook: LazyLock<IconData> = LazyLock::new(|| {
    icon_path::load(include_str!(
        "../../../../frontend/src/assets/icons/central-icons-fill/hook.svg"
    ))
});
static __bolt: LazyLock<IconData> = LazyLock::new(|| {
    icon_path::load(include_str!(
        "../../../../frontend/src/assets/icons/central-icons-fill/bolt.svg"
    ))
});
static __pallet: LazyLock<IconData> = LazyLock::new(|| {
    icon_path::load(include_str!(
        "../../../../frontend/src/assets/icons/central-icons-fill/layout-window.svg"
    ))
});
static __door: LazyLock<IconData> = LazyLock::new(|| {
    icon_path::load(include_str!(
        "../../../../frontend/src/assets/icons/central-icons-fill/door.svg"
    ))
});
static __window: LazyLock<IconData> = LazyLock::new(|| {
    icon_path::load(include_str!(
        "../../../../frontend/src/assets/icons/central-icons-fill/window.svg"
    ))
});
static __user: LazyLock<IconData> = LazyLock::new(|| {
    icon_path::load(include_str!(
        "../../../../frontend/src/assets/icons/central-icons-fill/user.svg"
    ))
});
static __broken_heart: LazyLock<IconData> = LazyLock::new(|| {
    icon_path::load(include_str!(
        "../../../../frontend/src/assets/icons/central-icons-fill/broken-heart.svg"
    ))
});

pub(crate) fn user(center: Vec2, size: f32) -> IconMesh {

    place(&__user, center, size)

}

pub(crate) fn broken_heart(center: Vec2, size: f32) -> IconMesh {

    place(&__broken_heart, center, size)

}

pub(crate) fn heart(center: Vec2, size: f32) -> IconMesh {

    place(&__heart, center, size)

}

pub(crate) fn compass_pointer(center: Vec2, size: f32) -> IconMesh {

    place(&__compass_pointer, center, size)

}

pub(crate) fn hook(center: Vec2, size: f32) -> IconMesh {

    place(&__hook, center, size)

}

pub(crate) fn bolt(center: Vec2, size: f32) -> IconMesh {

    place(&__bolt, center, size)

}

pub(crate) fn pallet(center: Vec2, size: f32) -> IconMesh {

    place(&__pallet, center, size)

}

pub(crate) fn door(center: Vec2, size: f32) -> IconMesh {

    place(&__door, center, size)

}

pub(crate) fn window(center: Vec2, size: f32) -> IconMesh {

    place(&__window, center, size)

}

fn place(icon: &IconData, center: Vec2, size: f32) -> IconMesh {

    let scale = size / 24.0;
    IconMesh {
        points: icon
            .points
            .iter()
            .map(|point| Vec2 {
                x: center.x + (point.x - 12.0) * scale,
                y: center.y + (point.y - 12.0) * scale,
            })
            .collect(),
        indices: icon.indices.clone(),
    }

}

#[cfg(test)]
#[path = "../../../tests/unit/shared/render/icons/inline_tests.rs"]
mod tests;
