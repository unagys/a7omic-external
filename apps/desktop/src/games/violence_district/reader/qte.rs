#![allow(non_upper_case_globals)]

use std::time::{Duration, Instant};

use crate::offsets;
use crate::process::TargetProcess;
use crate::sdk::Instance;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct QteSnapshot {
    pub(crate) active: bool,
    pub(crate) mapped: bool,
    pub(crate) delta_degrees: Option<f32>,
}

const discovery_interval: Duration = Duration::from_millis(250);
const missing_interval: Duration = Duration::from_millis(20);

#[derive(Default)]
pub(super) struct QteCache {
    player: usize,
    gui: usize,
    prompt: usize,
    candidates: Vec<(usize, u8)>,
    looked_up_at: Option<Instant>,
    discovered_at: Option<Instant>,
}

impl QteCache {
    pub(super) fn read(&mut self, process: &TargetProcess, local_player: usize, now: Instant) -> QteSnapshot {

        if self.player != local_player {
            *self = Self { player: local_player, ..Self::default() };
        }

        if self.prompt != 0 {

            let gui = Instance::new(process, self.gui);
            let prompt = Instance::new(process, self.prompt);
            let gui_valid = gui.parent().ok().flatten().is_some_and(|parent| parent.address == local_player)
                && gui.name().ok().as_deref() == Some("PlayerGui");
            let prompt_valid = gui_valid
                && prompt.parent().ok().flatten().is_some_and(|parent| parent.address == self.gui)
                && matches!(prompt.name().ok().as_deref(), Some("SkillCheckPromptGui" | "SkillCheckPromptGui-con"));
            if !prompt_valid {

                if !gui_valid {
                    self.gui = 0;
                }
                self.prompt = 0;
                self.candidates.clear();
                self.discovered_at = None;

            }

        }

        if self.prompt == 0 {

            if self.looked_up_at.is_some_and(|at| now.saturating_duration_since(at) < missing_interval) {
                return QteSnapshot::default();
            }
            self.looked_up_at = Some(now);
            let gui = if self.gui != 0 {
                Instance::new(process, self.gui)
            } else {

                let local = Instance::new(process, local_player);
                let Some(gui) = local.find_child("PlayerGui").ok().flatten() else {
                    return QteSnapshot::default();
                };
                self.gui = gui.address;
                gui

            };
            if gui.parent().ok().flatten().is_none_or(|parent| parent.address != local_player)
                || gui.name().ok().as_deref() != Some("PlayerGui")
            {

                self.gui = 0;
                return QteSnapshot::default();

            }
            let Some(prompt) = gui.children().ok().and_then(|children| {
                children.into_iter().find(|child| {
                    matches!(child.name().ok().as_deref(), Some("SkillCheckPromptGui" | "SkillCheckPromptGui-con"))
                })
            }) else {
                return QteSnapshot::default();
            };
            self.gui = gui.address;
            self.prompt = prompt.address;
            self.discovered_at = None;

        }

        let prompt = Instance::new(process, self.prompt);
        let active = process
            .read::<u8>(prompt.address + offsets::gui_object::enabled())
            .ok()
            .is_some_and(|value| value != 0);
        if !active {

            self.discovered_at = None;
            return QteSnapshot { active: false, mapped: true, delta_degrees: None };

        }

        let retry = if self.candidates.is_empty() {
            missing_interval
        } else {
            discovery_interval
        };
        if self.discovered_at.is_none_or(|at| now.saturating_duration_since(at) >= retry) {

            self.candidates = prompt
                .descendants(256, 8)
                .unwrap_or_default()
                .into_iter()
                .filter_map(|(instance, _)| {

                    let kind = candidate_kind(&instance.name().ok()?);
                    (kind != 0).then_some((instance.address, kind))

                })
                .collect();
            self.discovered_at = Some(now);

        }

        let mut needle = None;
        let mut zone = None;
        for (address, kind) in &self.candidates {

            let instance = Instance::new(process, *address);
            if !belongs_to(instance, self.prompt)
                || instance.name().ok().is_none_or(|name| candidate_kind(&name) != *kind)
            {
                continue;
            }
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
            if *kind & 1 != 0 {
                needle = needle.or(rotation);
            }
            if *kind & 2 != 0 {
                zone = zone.or(rotation);
            }

        }

        let delta_degrees = needle.zip(zone).map(|(needle, zone)| angle_delta(needle, zone));
        QteSnapshot { active, mapped: delta_degrees.is_some(), delta_degrees }

    }
}

fn candidate_kind(name: &str) -> u8 {

    let name = name.to_ascii_lowercase();
    let needle = name.contains("needle") || name.contains("arrow") || name.contains("indicator");
    let zone = name.contains("success") || name.contains("good") || name.contains("zone");

    u8::from(needle) | (u8::from(zone) << 1)

}

fn belongs_to(instance: Instance<'_>, prompt: usize) -> bool {

    let mut current = Some(instance);
    for _ in 0..=8 {

        let Some(node) = current else {
            return false;
        };
        if node.address == prompt {
            return true;
        }
        current = node.parent().ok().flatten();

    }
    false

}

pub(crate) fn angle_delta(left: f32, right: f32) -> f32 {

    let delta = (left - right).rem_euclid(360.0);
    delta.min(360.0 - delta)

}
