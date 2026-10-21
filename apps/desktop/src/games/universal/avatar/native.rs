use crate::process::ProcessIo;

const max_uri_capacity: usize = 47;
const max_patches: usize = 48;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Patch {
    pub(super) address: usize,
    pub(super) original: Vec<u8>,
    pub(super) changed: Vec<u8>,
}

impl Patch {
    pub(super) fn new(address: usize, original: Vec<u8>, changed: Vec<u8>) -> Result<Self, String> {

        if !data_range(address, original.len()) || original.len() != changed.len() {
            return Err("Avatar input span exceeds its fixed allocation".into());
        }
        Ok(Self { address, original, changed })

    }

    fn owns(&self, current: &[u8]) -> bool {

        current.len() == self.original.len()
            && (0..=current.len())
                .any(|count| {
                    current[..count] == self.changed[..count] && current[count..] == self.original[count..]
                })

    }
}

pub(super) fn uri_patches(
    address: usize,
    header: &[u8],
    heap: &[u8],
    filename: &str,
    content: bool,
) -> Result<Vec<Patch>, String> {

    let prefix = if content { 16 } else { 0 };
    if header.len() != prefix + 32
        || !data_range(address, header.len())
        || (content
            && (header[..4] != 1u32.to_le_bytes() || !matches!(u16::from_le_bytes([header[8], header[9]]), 5 | 7)))
        || filename.is_empty()
        || filename.len() > 14
        || !filename.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.'))
        || filename.starts_with('.')
        || !(filename.ends_with(".mesh") || filename.ends_with(".png"))
    {
        return Err("Avatar URI input or local asset name is invalid".into());
    }
    let pointer = word(header, prefix)?;
    let length = word(header, prefix + 16)?;
    let capacity = word(header, prefix + 24)?;
    let target = format!("rbxasset://avatar/{filename}").into_bytes();
    if !matches!(capacity, 31 | max_uri_capacity)
        || !(16..=capacity).contains(&length)
        || heap.len() != capacity + 1
        || heap[length] != 0
        || !heap[..length].is_ascii()
        || heap[..length].contains(&0)
        || target.len() > capacity
        || !data_range(pointer, heap.len())
    {
        return Err("Avatar URI replacement exceeds its existing allocation".into());
    }
    let mut changed = heap.to_vec();
    changed[..target.len()].copy_from_slice(&target);
    changed[target.len()] = 0;
    let mut patches = vec![
        Patch::new(pointer, heap.to_vec(), changed)?,
        Patch::new(address + prefix + 16, header[prefix + 16..prefix + 24].to_vec(), target.len().to_le_bytes().to_vec())?,
    ];
    if content {
        patches.push(Patch::new(address + 8, header[8..10].to_vec(), 3u16.to_le_bytes().to_vec())?);
    }
    Ok(patches)

}

fn word(bytes: &[u8], offset: usize) -> Result<usize, String> {

    let value = bytes.get(offset..offset + 8).ok_or("Avatar input word is unavailable")?;
    Ok(u64::from_le_bytes(value.try_into().map_err(|_| "Avatar input word size changed")?) as usize)

}

pub(super) fn data_range(address: usize, count: usize) -> bool {

    (1..=48).contains(&count)
        && address >= 0x10000
        && address.checked_add(count).is_some_and(|end| end < 0x8000_0000_0000)

}

pub(super) fn read(process: &dyn ProcessIo, address: usize, count: usize) -> Result<Vec<u8>, String> {

    if !data_range(address, count) {
        return Err("Avatar input read exceeds its fixed span".into());
    }
    let mut value = vec![0; count];
    process.read_bytes(address, &mut value).map_err(|error| error.to_string())?;
    Ok(value)

}

pub(super) fn content_patches(process: &dyn ProcessIo, address: usize, filename: &str) -> Result<Vec<Patch>, String> {

    let header = read(process, address, 48)?;
    let pointer = word(&header, 16)?;
    let capacity = word(&header, 40)?;
    if !matches!(capacity, 31 | max_uri_capacity) {
        return Err("Avatar content allocation differs from its verified native layout".into());
    }
    let heap = read(process, pointer, capacity + 1)?;
    uri_patches(address, &header, &heap, filename, true)

}

#[derive(Default)]
pub(super) struct Transaction {
    patches: Vec<Patch>,
    attempted: usize,
}

impl Transaction {
    pub(super) fn new(patches: Vec<Patch>) -> Result<Self, String> {

        if patches.is_empty() || patches.len() > max_patches {
            return Err("Avatar transaction exceeds its mutation bound".into());
        }
        for (index, patch) in patches.iter().enumerate() {

            if !data_range(patch.address, patch.original.len()) || patch.original.len() != patch.changed.len() {
                return Err("Avatar transaction contains an invalid mutation".into());
            }
            let end = patch.address + patch.original.len();
            if patches[..index]
                .iter()
                .any(|other| {
                    patch.address < other.address + other.original.len() && other.address < end
                })
            {
                return Err("Avatar transaction contains overlapping inputs".into());
            }

        }
        Ok(Self { patches, attempted: 0 })

    }

    pub(super) fn apply(
        &mut self,
        process: &dyn ProcessIo,
        guard: impl Fn() -> Result<(), String>,
        mut write: impl FnMut(usize, &[u8], &[u8]) -> Result<(), String>,
    ) -> Result<(), String> {

        if self.attempted != 0 {
            return Err("Avatar transaction already owns mutations".into());
        }
        guard()?;
        for patch in &self.patches {
            if read(process, patch.address, patch.original.len())? != patch.original {
                return Err("Avatar input changed before preparation".into());
            }
        }
        for (index, patch) in self.patches.iter().enumerate() {

            guard()?;
            if read(process, patch.address, patch.original.len())? != patch.original {
                return Err("An independent avatar input is preserved".into());
            }
            // journal before the write, including a transfer that fails after a prefix.
            self.attempted = index + 1;
            write(patch.address, &patch.original, &patch.changed)?;
            guard()?;
            if read(process, patch.address, patch.changed.len())? != patch.changed {
                return Err("Avatar mutation readback changed".into());
            }

        }
        Ok(())

    }

    pub(super) fn restore(
        &mut self,
        process: &dyn ProcessIo,
        guard: impl Fn() -> Result<(), String>,
        mut write: impl FnMut(usize, &[u8], &[u8]) -> Result<(), String>,
    ) -> Result<(), String> {

        guard()?;
        for patch in &self.patches[..self.attempted] {
            if !patch.owns(&read(process, patch.address, patch.original.len())?) {
                return Err("An independent avatar replacement is preserved".into());
            }
        }
        while self.attempted != 0 {

            guard()?;
            let patch = &self.patches[self.attempted - 1];
            let current = read(process, patch.address, patch.original.len())?;
            if current != patch.original {

                if !patch.owns(&current) {
                    return Err("An independent avatar replacement is preserved".into());
                }
                write(patch.address, &current, &patch.original)?;
                guard()?;
                if read(process, patch.address, patch.original.len())? != patch.original {
                    return Err("Avatar restore readback changed".into());
                }

            }
            self.attempted -= 1;

        }
        Ok(())

    }

    pub(super) fn pending(&self) -> bool {

        self.attempted != 0

    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/games/universal/avatar/native.rs"]
mod tests;
