use super::*;
use crate::process::ProcessError;

struct Memory {
    base: usize,
    data: Vec<u8>,
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        let offset = address.saturating_sub(self.base);
        let end = offset.saturating_add(buffer.len());
        let source = self.data.get(offset..end).ok_or(ProcessError::PartialTransfer {
            address,
            actual: 0,
            expected: buffer.len(),
        })?;
        buffer.copy_from_slice(source);
        Ok(())

    }
}

fn put(memory: &mut [u8], offset: usize, value: &[u8]) {

    memory[offset..offset + value.len()].copy_from_slice(value);

}

#[test]
fn parses_asset_content_ids() {

    assert_eq!(asset_id("rbxassetid://6768917255"), Some(6768917255));
    assert_eq!(asset_id("https://www.roblox.com/asset/?id=42"), Some(42));
    assert_eq!(asset_id("https://www.roblox.com/asset/?otherid=42"), None);
    assert_eq!(asset_id("https://www.roblox.com/asset/?id=42&id=43"), None);
    assert_eq!(asset_id("rbxassetid://42junk"), None);
    assert_eq!(asset_id(""), None);

}

#[test]
fn reads_decoded_file_mesh_data() {

    let base = 0x1000;
    let vertices = base + 0x100;
    let faces = base + 0x200;
    let mut data = vec![0_u8; 0x300];
    for (offset, value) in [
        (0x00, vertices),
        (0x08, vertices + 120),
        (0x10, vertices + 120),
        (0x30, faces),
        (0x38, faces + 12),
        (0x40, faces + 12),
    ] as [(usize, usize); 6]
    {
        put(&mut data, offset, &value.to_le_bytes());
    }
    for (index, position) in [[0.0_f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]].into_iter().enumerate() {
        for (axis, value) in position.into_iter().enumerate() {
            put(&mut data, 0x100 + index * 40 + axis * 4, &value.to_le_bytes());
        }
    }
    put(&mut data, 0x200, &0_u32.to_le_bytes());
    put(&mut data, 0x204, &1_u32.to_le_bytes());
    put(&mut data, 0x208, &2_u32.to_le_bytes());
    let mesh = read_file_mesh(&Memory { base, data }, base).unwrap();
    assert_eq!(mesh.vertices.len(), 3);
    assert_eq!(&*mesh.indices, &[0, 1, 2]);
    assert_eq!(mesh.bones.len(), 0);

}

#[test]
fn rejects_invalid_file_mesh_spans() {

    let mut data = vec![0_u8; 0x100];
    put(&mut data, 0x00, &0x1100_usize.to_le_bytes());
    put(&mut data, 0x08, &0x1101_usize.to_le_bytes());
    put(&mut data, 0x10, &0x1101_usize.to_le_bytes());
    assert!(read_file_mesh(&Memory { base: 0x1000, data }, 0x1000).is_err());

}
