use std::collections::HashMap;

use crate::offsets;
use crate::process::{ProcessIo, read_value};
use crate::sdk::{Instance, read_string};

// this ring layout was verified on this client, not promised by the offset publisher.
const __RING_VERSION: &str = "version-e7d81637d42c4b23";
const __MAX_TRACKS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AnimationSample {
    pub(crate) address: usize,
    pub(crate) node: usize,
    pub(crate) animation: usize,
    pub(crate) id: u64,
    pub(crate) playing: bool,
    pub(crate) looped: bool,
    pub(crate) time_position: f32,
    pub(crate) speed: f32,
    pub(crate) named_attack: bool,
}

#[derive(Default)]
pub(crate) struct AnimationReader {
    owner: Option<(usize, usize, usize)>,
    names: HashMap<(usize, usize, usize, u64), bool>,
}

impl AnimationReader {
    pub(crate) fn read(
        &mut self,
        process: &dyn ProcessIo,
        character: usize,
    ) -> Option<Vec<AnimationSample>> {
        if offsets::CLIENT_VERSION != __RING_VERSION || !pointer(character) {
            self.owner = None;
            self.names.clear();
            return None;
        }
        if self
            .owner
            .is_none_or(|owner| owner.0 != character || !owns_animator(process, owner))
        {
            self.owner = None;
            self.names.clear();
            let humanoid = Instance::new(process, character)
                .find_class("Humanoid")
                .ok()
                .flatten()?;
            let animator = humanoid.find_class("Animator").ok().flatten()?;
            let owner = (character, humanoid.address, animator.address);
            if !owns_animator(process, owner) {
                return None;
            }
            self.owner = Some(owner);
        }
        let owner = self.owner?;
        let mut tracks = read_registry(process, owner.2)?;
        self.names.retain(|key, _| {
            tracks
                .iter()
                .any(|track| *key == (track.address, track.node, track.animation, track.id))
        });
        for track in &mut tracks {
            if track.looped {
                continue;
            }
            let key = (track.address, track.node, track.animation, track.id);
            if let Some(named) = self.names.get(&key) {
                track.named_attack = *named;
                continue;
            }
            let track_name = Instance::new(process, track.address).name().ok();
            let asset_name = Instance::new(process, track.animation).name().ok();
            track.named_attack = track_name.as_deref().is_some_and(attack_name)
                || asset_name.as_deref().is_some_and(attack_name);
            if track.named_attack || (track_name.is_some() && asset_name.is_some()) {
                self.names.insert(key, track.named_attack);
            }
        }
        if !owns_animator(process, owner) {
            self.owner = None;
            self.names.clear();
            return None;
        }
        Some(tracks)
    }
}

fn read_registry(process: &dyn ProcessIo, animator: usize) -> Option<Vec<AnimationSample>> {
    let sentinel = read_pointer(process, animator + offsets::animator::ACTIVE_ANIMATIONS)?;
    let ends = read_value::<[usize; 2]>(process, sentinel).ok()?;
    if !ends.into_iter().all(pointer) {
        return None;
    }
    let mut nodes = Vec::with_capacity(8);
    let mut tracks = Vec::with_capacity(8);
    let mut current = ends[0];
    let mut previous = sentinel;
    while current != sentinel {
        if nodes.len() == __MAX_TRACKS || nodes.iter().any(|(address, _)| *address == current) {
            return None;
        }
        let links = read_value::<[usize; 3]>(process, current).ok()?;
        if !links.into_iter().all(pointer)
            || links[1] != previous
            || read_pointer(process, links[0] + 8)? != current
        {
            return None;
        }
        let value = links[2];
        match Instance::new(process, value).class().ok()?.as_str() {
            "AnimationTrack" => {
                if tracks
                    .iter()
                    .any(|track: &AnimationSample| track.address == value)
                {
                    return None;
                }
                tracks.push(read_track(process, animator, current, value)?);
            }
            "AnimationStreamTrack" => {}
            _ => return None,
        }
        nodes.push((current, links));
        previous = current;
        current = links[0];
    }
    if previous != ends[1] {
        return None;
    }
    // a successful read can still span a removal or allocator reuse.
    for (address, links) in nodes {
        if read_value::<[usize; 3]>(process, address).ok()? != links {
            return None;
        }
    }
    if read_value::<[usize; 2]>(process, sentinel).ok()? != ends
        || read_pointer(process, animator + offsets::animator::ACTIVE_ANIMATIONS)? != sentinel
    {
        return None;
    }
    Some(tracks)
}

fn read_track(
    process: &dyn ProcessIo,
    animator: usize,
    node: usize,
    address: usize,
) -> Option<AnimationSample> {
    if read_pointer(process, address + offsets::animation_track::ANIMATOR)? != animator {
        return None;
    }
    let animation = read_pointer(process, address + offsets::animation_track::ANIMATION)?;
    if Instance::new(process, animation).class().ok()? != "Animation" {
        return None;
    }
    let content = read_string(process, animation + offsets::misc::ANIMATION_ID).ok()?;
    let id = animation_id(&content)?;
    let playing = read_bool(process, address + offsets::animation_track::IS_PLAYING)?;
    let looped = read_bool(process, address + offsets::animation_track::LOOPED)?;
    let time_position =
        read_value::<f32>(process, address + offsets::animation_track::TIME_POSITION).ok()?;
    let speed = read_value::<f32>(process, address + offsets::animation_track::SPEED).ok()?;
    if !time_position.is_finite()
        || time_position < 0.0
        || !speed.is_finite()
        || read_pointer(process, address + offsets::animation_track::ANIMATOR)? != animator
        || read_pointer(process, address + offsets::animation_track::ANIMATION)? != animation
        || read_bool(process, address + offsets::animation_track::IS_PLAYING)? != playing
        || read_bool(process, address + offsets::animation_track::LOOPED)? != looped
        || Instance::new(process, address).class().ok()? != "AnimationTrack"
    {
        return None;
    }
    Some(AnimationSample {
        address,
        node,
        animation,
        id,
        playing,
        looped,
        time_position,
        speed,
        named_attack: false,
    })
}

fn attack_name(name: &str) -> bool {
    name.trim().eq_ignore_ascii_case("attack")
}

fn animation_id(content: &str) -> Option<u64> {
    let digits = content
        .strip_prefix("rbxassetid://")
        .or_else(|| content.strip_prefix("http://www.roblox.com/asset/?id="))
        .or_else(|| content.strip_prefix("https://www.roblox.com/asset/?id="))?;
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|id| *id != 0)
}

fn owns_animator(process: &dyn ProcessIo, owner: (usize, usize, usize)) -> bool {
    let (character, humanoid, animator) = owner;
    [character, humanoid, animator].into_iter().all(pointer)
        && Instance::new(process, character)
            .class()
            .is_ok_and(|class| class == "Model")
        && Instance::new(process, humanoid)
            .class()
            .is_ok_and(|class| class == "Humanoid")
        && Instance::new(process, animator)
            .class()
            .is_ok_and(|class| class == "Animator")
        && read_pointer(process, humanoid + offsets::instance::PARENT) == Some(character)
        && read_pointer(process, animator + offsets::instance::PARENT) == Some(humanoid)
}

fn read_bool(process: &dyn ProcessIo, address: usize) -> Option<bool> {
    match read_value::<u8>(process, address).ok()? {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

fn read_pointer(process: &dyn ProcessIo, address: usize) -> Option<usize> {
    read_value(process, address)
        .ok()
        .filter(|value| pointer(*value))
}

fn pointer(value: usize) -> bool {
    (0x1000..0x0000_8000_0000_0000).contains(&value) && value % 8 == 0
}

#[cfg(test)]
#[path = "__animations_tests.rs"]
mod tests;
