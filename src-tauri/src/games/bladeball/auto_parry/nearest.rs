use crate::process::ProcessIo;
use crate::sdk::Instance;
use crate::shared::shared_math::Vec3;

use super::reader_types::NearestPlayer;

pub(super) fn read_nearest(
    process: &dyn ProcessIo,
    workspace: usize,
    local_name: &str,
    local_position: Vec3,
) -> Result<Option<NearestPlayer>, String> {
    let unavailable = || "nearest_alive_signal_unavailable".to_string();
    let alive = Instance::new(process, workspace)
        .find_child("Alive")
        .map_err(|_| unavailable())?
        .ok_or_else(unavailable)?;
    let mut nearest = None;
    let mut distance = f32::MAX;
    for character in alive.children().map_err(|_| unavailable())? {
        if character.name().map_err(|_| unavailable())? == local_name {
            continue;
        }
        let Some(root) = character
            .find_child("HumanoidRootPart")
            .map_err(|_| unavailable())?
        else {
            continue;
        };
        let Some(position) = root.position().map_err(|_| unavailable())? else {
            continue;
        };
        let current = local_position.distance(position);
        if !current.is_finite() {
            continue;
        }
        if current < distance {
            distance = current;
            nearest = Some(NearestPlayer {
                character: character.address,
                root: root.address,
                position,
                pulsed: false,
            });
        }
    }
    if let Some(nearest) = nearest.as_mut() {
        nearest.pulsed = Instance::new(process, nearest.character)
            .attribute_bool("Pulsed")
            .map_err(|_| unavailable())?
            .unwrap_or(false);
    }
    Ok(nearest)
}

#[cfg(test)]
mod tests {
    use bytemuck::{Pod, bytes_of};

    use super::*;
    use crate::offsets;
    use crate::process::ProcessError;

    struct FakeProcess(Vec<u8>);

    impl ProcessIo for FakeProcess {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
            buffer.copy_from_slice(&self.0[address..address + buffer.len()]);
            Ok(())
        }
    }

    impl FakeProcess {
        fn set<T: Pod>(&mut self, address: usize, value: T) {
            self.0[address..address + size_of::<T>()].copy_from_slice(bytes_of(&value));
        }

        fn node(&mut self, address: usize, name: &str, children: &[usize]) {
            let container = address + 0x400;
            let string = container + offsets::instance::NAME;
            self.set(address + offsets::instance::NAME_CONTAINER, container);
            self.set(string + offsets::misc::STRING_LENGTH, name.len() as u64);
            let data = if name.len() < 16 {
                string
            } else {
                self.set(string, address + 0x440);
                address + 0x440
            };
            self.0[data..data + name.len()].copy_from_slice(name.as_bytes());
            self.set(address + offsets::instance::CHILDREN_START, address + 0x500);
            self.set(address + 0x500, address + 0x520);
            self.set(
                address + 0x500 + offsets::instance::CHILDREN_END,
                address + 0x520 + children.len() * 0x10,
            );
            for (index, child) in children.iter().enumerate() {
                self.set(address + 0x520 + index * 0x10, *child);
            }
        }
    }

    #[test]
    fn skips_a_bad_peer_and_keeps_the_valid_nearest() {
        let mut process = FakeProcess(vec![0; 0x7000]);
        process.node(0x1000, "Workspace", &[0x2000]);
        process.node(0x2000, "Alive", &[0x3000, 0x4000]);
        process.node(0x3000, "first", &[0x5000]);
        process.node(0x4000, "peer", &[0x6000]);
        process.node(0x5000, "HumanoidRootPart", &[]);
        process.node(0x6000, "HumanoidRootPart", &[]);
        process.set(0x5000 + offsets::base_part::PRIMITIVE, 0x5600_usize);
        process.set(0x6000 + offsets::base_part::PRIMITIVE, 0x6600_usize);
        process.set(0x5600 + offsets::primitive::POSITION, 5.0_f32);
        let peer_position = 0x6600 + offsets::primitive::POSITION;
        process.set(peer_position, 10.0_f32);
        let read = |process: &FakeProcess| read_nearest(process, 0x1000, "local", Vec3::default());

        assert_eq!(read(&process).unwrap().unwrap().character, 0x3000);
        process.set(peer_position, f32::NAN);
        assert_eq!(read(&process).unwrap().unwrap().character, 0x3000);
        process.set(peer_position, f32::MAX);
        assert_eq!(read(&process).unwrap().unwrap().character, 0x3000);
    }
}
