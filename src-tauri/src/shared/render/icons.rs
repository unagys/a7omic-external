use std::sync::LazyLock;

use crate::shared::shared_math::Vec2;

use self::icon_path::IconData;

mod icon_path;

pub(crate) struct IconMesh {
    pub(crate) points: Vec<Vec2>,
    pub(crate) indices: std::sync::Arc<[u32]>,
}

static __HEART: LazyLock<IconData> = LazyLock::new(|| {
    icon_path::load(include_str!(
        "../../../../v2_ui_beta/src/assets/icons/central-icons-fill/heart.svg"
    ))
});
static __COMPASS_POINTER: LazyLock<IconData> = LazyLock::new(|| {
    icon_path::load(include_str!(
        "../../../../v2_ui_beta/src/assets/icons/central-icons-fill/compass-pointer.svg"
    ))
});
static __HOOK: LazyLock<IconData> = LazyLock::new(|| {
    icon_path::load(include_str!(
        "../../../../v2_ui_beta/src/assets/icons/central-icons-fill/hook.svg"
    ))
});

pub(crate) fn heart(center: Vec2, size: f32) -> IconMesh {
    place(&__HEART, center, size)
}

pub(crate) fn compass_pointer(center: Vec2, size: f32) -> IconMesh {
    place(&__COMPASS_POINTER, center, size)
}

pub(crate) fn hook(center: Vec2, size: f32) -> IconMesh {
    place(&__HOOK, center, size)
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
mod tests {
    use super::*;

    #[test]
    fn central_icons_keep_their_filled_svg_paths() {
        let heart = heart(Vec2::default(), 12.0);
        let compass = compass_pointer(Vec2::default(), 12.0);
        let hook = hook(Vec2::default(), 12.0);

        assert!(heart.points.len() > 40);
        assert!(compass.points.len() > 15);
        assert!(hook.points.len() > 30);
        assert_eq!(heart.indices.len(), (heart.points.len() - 2) * 3);
        assert_eq!(compass.indices.len(), (compass.points.len() - 2) * 3);
        assert!(!hook.indices.is_empty());
    }
}
