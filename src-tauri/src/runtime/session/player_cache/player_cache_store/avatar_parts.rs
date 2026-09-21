use std::collections::{HashMap, HashSet};

use crate::sdk::Instance;
use crate::shared::shared_math::{Mat3, Vec3};

use super::string_error;

const __part_names: &[&str] = &[
    "Head",
    "HumanoidRootPart",
    "UpperTorso",
    "LowerTorso",
    "Torso",
    "LeftUpperArm",
    "LeftLowerArm",
    "LeftHand",
    "RightUpperArm",
    "RightLowerArm",
    "RightHand",
    "LeftUpperLeg",
    "LeftLowerLeg",
    "LeftFoot",
    "RightUpperLeg",
    "RightLowerLeg",
    "RightFoot",
    "Left Arm",
    "Right Arm",
    "Left Leg",
    "Right Leg",
];

pub(crate) fn read_avatar_parts(
    character: Instance<'_>,
    parts: &mut HashMap<String, Vec3>,
    addresses: &mut HashMap<String, usize>,
    rotations: &mut HashMap<String, Mat3>,
    sizes: &mut HashMap<String, Vec3>,
) -> Result<(), String> {
    visit_body_parts(character, |part, name| {
        add_avatar_part(part, name.to_string(), parts, addresses, rotations, sizes)
    })?;
    let body_parts = addresses.values().copied().collect::<HashSet<_>>();
    let mut seen = body_parts.clone();
    for (part, _) in character
        .descendants(usize::MAX, u16::MAX)
        .map_err(string_error)?
    {
        if !seen.insert(part.address) {
            continue;
        }
        let class = part.class().map_err(string_error)?;
        let rendered = matches!(
            class.as_str(),
            "Part" | "MeshPart" | "WedgePart" | "CornerWedgePart"
        );
        if !rendered {
            continue;
        }
        if part
            .transparency()
            .ok()
            .is_some_and(|value| value.is_finite() && value >= 0.95)
        {
            continue;
        }
        if !is_avatar_mesh(character, part, &body_parts)? {
            continue;
        }
        let name = part.name().map_err(string_error)?;
        if is_helper_part(&name) {
            continue;
        }
        add_avatar_part(
            part,
            format!("@mesh_{:x}_{name}", part.address),
            parts,
            addresses,
            rotations,
            sizes,
        )?;
    }
    Ok(())
}

fn visit_body_parts(
    character: Instance<'_>,
    mut visit: impl FnMut(Instance<'_>, &str) -> Result<(), String>,
) -> Result<(), String> {
    let children = character.children().map_err(string_error)?;
    let mut names = vec![None; children.len()];
    for name in __part_names {
        for (index, child) in children.iter().enumerate() {
            // lazy reads preserve the first match and fail at the same unreadable name.
            if names[index].is_none() {
                names[index] = Some(child.name().map_err(string_error)?);
            }
            if names[index].as_deref() == Some(*name) {
                visit(*child, name)?;
                break;
            }
        }
    }
    Ok(())
}

fn is_avatar_mesh(
    character: Instance<'_>,
    part: Instance<'_>,
    body_parts: &HashSet<usize>,
) -> Result<bool, String> {
    let mut current = part.parent().map_err(string_error)?;
    let mut seen = HashSet::new();
    while let Some(parent) = current {
        if !seen.insert(parent.address) {
            return Ok(false);
        }
        if parent.address == character.address {
            return Ok(true);
        }
        if body_parts.contains(&parent.address) {
            return Ok(true);
        }
        match parent.class().map_err(string_error)?.as_str() {
            "Tool" => return Ok(false),
            _ => {}
        }
        current = parent.parent().map_err(string_error)?;
    }
    Ok(false)
}

fn is_helper_part(name: &str) -> bool {
    let name = name.to_ascii_lowercase();

    name == "humanoidrootpart"
        || name.contains("hitbox")
        || name.contains("collision")
        || name.contains("trigger")
        || name.contains("prompt")
}

fn add_avatar_part(
    part: Instance<'_>,
    name: String,
    parts: &mut HashMap<String, Vec3>,
    addresses: &mut HashMap<String, usize>,
    rotations: &mut HashMap<String, Mat3>,
    sizes: &mut HashMap<String, Vec3>,
) -> Result<(), String> {
    addresses.insert(name.clone(), part.address);
    if let Some(size) = part.size().map_err(string_error)? {
        sizes.insert(name.clone(), size);
    }
    if let Some(rotation) = part.rotation().map_err(string_error)? {
        rotations.insert(name.clone(), rotation);
    }
    if let Some(position) = part.position().map_err(string_error)? {
        parts.insert(name, position);
    }
    Ok(())
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::offsets;
    use crate::process::{ProcessError, ProcessIo};
    use bytemuck::{Pod, bytes_of};
    use std::sync::Mutex;

    const __root: usize = 0x10000;
    const __list: usize = 0x20000;
    const __entries: usize = 0x30000;

    #[derive(Default)]
    struct Memory {
        bytes: HashMap<usize, u8>,
        reads: Mutex<Vec<usize>>,
        fail_at: Option<usize>,
    }

    impl Memory {
        fn set<T: Pod>(&mut self, address: usize, value: T) {
            self.bytes.extend(
                bytes_of(&value)
                    .iter()
                    .enumerate()
                    .map(|(index, byte)| (address + index, *byte)),
            );
        }

        fn fixture(names: &[&str]) -> Self {
            let mut memory = Self::default();
            memory.set(__root + offsets::instance::__children_start, __list);
            memory.set(__list, __entries);
            memory.set(
                __list + offsets::instance::__children_end,
                __entries + names.len() * 0x10,
            );
            for (index, name) in names.iter().enumerate() {
                let child = 0x40000 + index * 0x1000;
                let container = 0x100000 + index * 0x1000;
                let string = container + offsets::instance::__name;
                memory.set(__entries + index * 0x10, child);
                memory.set(child + offsets::instance::__name_container, container);
                memory.set(string + offsets::misc::__string_length, name.len() as u64);
                let data = if name.len() >= 16 {
                    let data = container + 0x800;
                    memory.set(string, data);
                    data
                } else {
                    string
                };
                memory.bytes.extend(
                    name.bytes()
                        .enumerate()
                        .map(|(index, byte)| (data + index, byte)),
                );
            }
            memory
        }
    }

    impl ProcessIo for Memory {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
            self.reads.lock().unwrap().push(address);
            if self.fail_at == Some(address) {
                return Err(ProcessError::InvalidString);
            }
            for (index, byte) in buffer.iter_mut().enumerate() {
                *byte = self.bytes.get(&(address + index)).copied().unwrap_or(0);
            }
            Ok(())
        }
    }

    fn collect(memory: &Memory, cached: bool) -> (Vec<(String, usize)>, Result<(), String>) {
        let character = Instance::new(memory, __root);
        let mut output = Vec::new();
        let mut visit = |part: Instance<'_>, name: &str| {
            output.push((name.to_owned(), part.address));
            Ok(())
        };
        let result = if cached {
            visit_body_parts(character, &mut visit)
        } else {
            (|| {
                for name in __part_names {
                    if let Some(part) = character.find_child(name).map_err(string_error)? {
                        visit(part, name)?;
                    }
                }
                Ok(())
            })()
        };
        (output, result)
    }

    #[test]
    fn body_lookup_reuses_reads_without_changing_canonical_output() {
        let mut names = __part_names.iter().rev().copied().collect::<Vec<_>>();
        names.insert(0, "Accessory");
        names.push("Head");
        let before = Memory::fixture(&names);
        let after = Memory::fixture(&names);
        let expected = collect(&before, false);
        assert_eq!(collect(&after, true), expected);
        assert!(expected.1.is_ok());
        assert_eq!(expected.0.len(), __part_names.len());
        assert_eq!(expected.0[0], ("Head".to_owned(), 0x40000 + 21 * 0x1000));

        let old_reads = before.reads.lock().unwrap();
        let new_reads = after.reads.lock().unwrap();
        let header = __root + offsets::instance::__children_start;
        assert_eq!(
            old_reads
                .iter()
                .filter(|address| **address == header)
                .count(),
            21
        );
        assert_eq!(
            new_reads
                .iter()
                .filter(|address| **address == header)
                .count(),
            1
        );
        assert_eq!(old_reads.len(), 1304);
        assert_eq!(new_reads.len(), 93);
    }

    #[test]
    fn body_lookup_keeps_partial_output_and_name_failures() {
        let names = ["Head", "Head", "HumanoidRootPart", "Accessory"];
        for index in 0..names.len() {
            let mut before = Memory::fixture(&names);
            before.fail_at = Some(0x40000 + index * 0x1000 + offsets::instance::__name_container);
            let mut after = Memory::fixture(&names);
            after.fail_at = before.fail_at;
            let expected = collect(&before, false);
            assert_eq!(collect(&after, true), expected);
            assert!(expected.1.is_err());
            assert_eq!(
                expected.0.len(),
                if index == 0 {
                    0
                } else if index < 3 {
                    1
                } else {
                    2
                }
            );
        }
    }

    #[test]
    fn body_lookup_keeps_empty_lists_and_child_read_failures() {
        let mut before = Memory::fixture(&[]);
        let mut after = Memory::fixture(&[]);
        assert_eq!(collect(&before, false), collect(&after, true));
        before.fail_at = Some(__root + offsets::instance::__children_start);
        after.fail_at = before.fail_at;
        let expected = collect(&before, false);
        assert!(expected.1.is_err());
        assert_eq!(collect(&after, true), expected);
    }
}
