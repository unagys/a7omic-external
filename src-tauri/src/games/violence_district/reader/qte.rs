use crate::offsets;
use crate::process::TargetProcess;
use crate::sdk::Instance;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct QteSnapshot {
    pub(crate) active: bool,
    pub(crate) mapped: bool,
    pub(crate) delta_degrees: Option<f32>,
}

pub(crate) fn read(process: &TargetProcess, local_player: usize) -> QteSnapshot {
    let local = Instance::new(process, local_player);
    let Some(gui) = local.find_child("PlayerGui").ok().flatten() else {
        return QteSnapshot::default();
    };
    let prompt = gui
        .find_child("SkillCheckPromptGui")
        .ok()
        .flatten()
        .or_else(|| gui.find_child("SkillCheckPromptGui-con").ok().flatten());
    let Some(prompt) = prompt else {
        return QteSnapshot::default();
    };
    let active = process
        .read::<u8>(prompt.address + offsets::gui_object::enabled())
        .ok()
        .is_some_and(|value| value != 0);
    if !active {
        return QteSnapshot {
            active: false,
            mapped: true,
            delta_degrees: None,
        };
    }
    let descendants = prompt.descendants(256, 8).unwrap_or_default();
    let mut needle = None;
    let mut zone = None;
    for (instance, _) in descendants {
        let name = instance.name().unwrap_or_default().to_ascii_lowercase();
        let visible = process
            .read::<u8>(instance.address + offsets::gui_object::visible())
            .ok()
            .is_none_or(|value| value != 0);
        if !visible {
            continue;
        }
        let rotation = process
            .read::<f32>(instance.address + offsets::gui_object::rotation())
            .ok()
            .filter(|value| value.is_finite())
            .or_else(|| {
                process
                    .read::<f32>(instance.address + offsets::gui_base_2d::absolute_rotation())
                    .ok()
                    .filter(|value| value.is_finite())
            });
        if name.contains("needle") || name.contains("arrow") || name.contains("indicator") {
            needle = needle.or(rotation);
        }
        if name.contains("success") || name.contains("good") || name.contains("zone") {
            zone = zone.or(rotation);
        }
    }
    let delta_degrees = needle
        .zip(zone)
        .map(|(needle, zone)| angle_delta(needle, zone));
    QteSnapshot {
        active,
        mapped: delta_degrees.is_some(),
        delta_degrees,
    }
}

pub(crate) fn angle_delta(left: f32, right: f32) -> f32 {
    let delta = (left - right).rem_euclid(360.0);
    delta.min(360.0 - delta)
}
