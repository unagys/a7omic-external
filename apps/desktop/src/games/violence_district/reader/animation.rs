#![allow(non_upper_case_globals)]

use std::time::{Duration, Instant};

use crate::offsets;
use crate::process::TargetProcess;
use crate::sdk::{Instance, read_string};

use super::local_character;

const discovery_interval: Duration = Duration::from_millis(250);

#[derive(Default)]
pub(super) struct AnimationCache {
    character: usize,
    tracks: Vec<usize>,
    discovered_at: Option<Instant>,
}

impl AnimationCache {
    pub(super) fn read(&mut self, process: &TargetProcess, local_player: usize, now: Instant) -> Option<String> {

        let character = local_character(process, local_player)?;
        if self.character != character.address {

            self.character = character.address;
            self.tracks.clear();
            self.discovered_at = None;

        }

        if self.discovered_at.is_none_or(|at| now.saturating_duration_since(at) >= discovery_interval) {

            self.tracks = character
                .descendants(512, 10)
                .ok()?
                .into_iter()
                .filter_map(|(instance, _)| {
                    (instance.class().ok().as_deref() == Some("AnimationTrack")).then_some(instance.address)
                })
                .collect();
            self.discovered_at = Some(now);

        }

        for address in &self.tracks {

            let instance = Instance::new(process, *address);
            if instance.class().ok().as_deref() != Some("AnimationTrack") {

                self.discovered_at = None;
                continue;

            }

            let playing = process
                .read::<u8>(*address + offsets::animation_track::is_playing())
                .ok()
                .is_some_and(|value| value != 0);
            if !playing || !belongs_to(instance, character.address) {
                continue;
            }

            let animation: usize = process.read(*address + offsets::animation_track::animation()).ok()?;
            if animation == 0 {
                continue;
            }
            if let Ok(id) = read_string(process, animation + offsets::misc::animation_id())
                && !id.trim().is_empty()
            {
                return Some(id);
            }

        }
        None

    }
}

fn belongs_to(instance: Instance<'_>, character: usize) -> bool {

    let mut current = Some(instance);

    for _ in 0..=10 {

        let Some(node) = current else { return false };
        if node.address == character {
            return true;
        }
        current = node.parent().ok().flatten();

    }

    false

}
