use crate::offsets;
use crate::process::TargetProcess;
use crate::sdk::read_string;

use super::local_character;

pub(crate) fn read(process: &TargetProcess, local_player: usize) -> Option<String> {
    let character = local_character(process, local_player)?;
    for (instance, _) in character.descendants(512, 10).ok()? {
        if instance.class().ok().as_deref() != Some("AnimationTrack") {
            continue;
        }
        let playing = process
            .read::<u8>(instance.address + offsets::animation_track::is_playing())
            .ok()
            .is_some_and(|value| value != 0);
        if !playing {
            continue;
        }
        let animation: usize = process
            .read(instance.address + offsets::animation_track::animation())
            .ok()?;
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
