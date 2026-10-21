use std::collections::BTreeMap;
use std::sync::Mutex;

use super::*;
use crate::process::ProcessError;

#[derive(Default)]
struct Memory {
    bytes: Mutex<BTreeMap<usize, u8>>,
}

impl Memory {
    fn put(&self, address: usize, bytes: &[u8]) {

        self.bytes
            .lock()
            .unwrap()
            .extend(bytes.iter().enumerate().map(|(offset, byte)| (address + offset, *byte)));

    }

    fn write(&self, address: usize, expected: &[u8], changed: &[u8]) -> Result<(), String> {

        assert_eq!(read(self, address, expected.len())?, expected);
        self.put(address, changed);
        Ok(())

    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        let bytes = self.bytes.lock().unwrap();
        for (offset, byte) in buffer.iter_mut().enumerate() {
            *byte = *bytes.get(&(address + offset)).ok_or(ProcessError::InvalidString)?;
        }
        Ok(())

    }
}

fn source_uri(content: bool) -> (Vec<u8>, Vec<u8>) {

    let source = b"rbxassetid://15295911948";
    let prefix = if content { 16 } else { 0 };
    let mut header = vec![0; prefix + 32];
    if content {

        header[..4].copy_from_slice(&1u32.to_le_bytes());
        header[8..10].copy_from_slice(&5u16.to_le_bytes());

    }
    header[prefix..prefix + 8].copy_from_slice(&0x20000u64.to_le_bytes());
    header[prefix + 16..prefix + 24].copy_from_slice(&(source.len() as u64).to_le_bytes());
    header[prefix + 24..prefix + 32].copy_from_slice(&31u64.to_le_bytes());
    let mut heap = vec![0x6b; 32];
    heap[..source.len()].copy_from_slice(source);
    heap[source.len()] = 0;
    (header, heap)

}

#[test]
fn uri_keeps_allocation_and_changes_only_heap_length_and_content_kind() {

    for content in [false, true] {

        let (header, heap) = source_uri(content);
        let patches = uri_patches(0x10000, &header, &heap, "a7n_a.mesh", content).unwrap();
        assert_eq!(patches.len(), if content { 3 } else { 2 });
        assert_eq!(patches[0].address, 0x20000);
        assert_eq!(&patches[0].changed[..29], b"rbxasset://avatar/a7n_a.mesh\0");
        assert_eq!(&patches[0].changed[29..], &heap[29..]);
        assert_eq!(patches[1].address, 0x10000 + if content { 32 } else { 16 });
        assert_eq!(patches[1].changed, 28usize.to_le_bytes());
        if content {

            assert_eq!(patches[2].address, 0x10008);
            assert_eq!(patches[2].changed, 3u16.to_le_bytes());

        }

    }

}

#[test]
fn clothing_content_uses_the_nested_heap_and_preserves_its_allocation() {

    let memory = Memory::default();
    let source = b"http://www.roblox.com/asset/?id=144076357";
    let (mut header, _) = source_uri(true);
    header[8..10].copy_from_slice(&7u16.to_le_bytes());
    header[32..40].copy_from_slice(&(source.len() as u64).to_le_bytes());
    header[40..48].copy_from_slice(&47u64.to_le_bytes());
    let mut heap = vec![0x6b; 48];
    heap[..source.len()].copy_from_slice(source);
    heap[source.len()] = 0;
    memory.put(0x10000, &header);
    memory.put(0x20000, &heap);
    let patches = content_patches(&memory, 0x10000, "a700.png").unwrap();
    assert_eq!(patches.len(), 3);
    assert_eq!(patches[0].address, 0x20000);
    assert_eq!(patches[0].original, heap);
    assert_eq!(patches[1].address, 0x10020);
    assert_eq!(patches[2].address, 0x10008);
    assert_eq!(patches[2].changed, 3u16.to_le_bytes());
    assert_eq!(read(&memory, 0x10000, 48).unwrap(), header);
    assert!(content_patches(&memory, 0x10010, "a700.png").is_err());

}

#[test]
fn uri_rejects_path_escape_and_overflow_without_any_write() {

    let (header, heap) = source_uri(true);
    for filename in ["../a.png", "a/b.png", "a\\b.png", "a7n_a.lua", "aaaaaaaaaaaaaa.mesh"] {
        assert!(uri_patches(0x10000, &header, &heap, filename, true).is_err());
    }
    assert!(Patch::new(usize::MAX, vec![0], vec![1]).is_err());
    assert!(Patch::new(0x10000, vec![0; 49], vec![1; 49]).is_err());

}

#[test]
fn failed_prefix_transfer_is_journaled_and_restored_exactly() {

    let memory = Memory::default();
    memory.put(0x10000, &[1, 2, 3, 4]);
    let mut transaction =
        Transaction::new(vec![Patch::new(0x10000, vec![1, 2, 3, 4], vec![5, 6, 7, 8]).unwrap()]).unwrap();
    let result = transaction.apply(
        &memory,
        || Ok(()),
        |address, _, changed| {

            memory.put(address, &changed[..2]);
            Err("partial transfer".into())

        },
    );
    assert!(result.is_err());
    assert!(transaction.pending());
    transaction
        .restore(&memory, || Ok(()), |address, expected, changed| memory.write(address, expected, changed))
        .unwrap();
    assert_eq!(read(&memory, 0x10000, 4).unwrap(), [1, 2, 3, 4]);
    assert!(!transaction.pending());

}

#[test]
fn stale_character_guard_prevents_restore_into_reused_addresses() {

    let memory = Memory::default();
    memory.put(0x10000, &[1]);
    let mut transaction = Transaction::new(vec![Patch::new(0x10000, vec![1], vec![2]).unwrap()]).unwrap();
    transaction
        .apply(&memory, || Ok(()), |address, expected, changed| memory.write(address, expected, changed))
        .unwrap();
    let result = transaction.restore(&memory, || Err("character replaced".into()), |_, _, _| panic!("stale write"));
    assert!(result.is_err());
    assert_eq!(read(&memory, 0x10000, 1).unwrap(), [2]);
    assert!(transaction.pending());

}

#[test]
fn independent_replacement_is_preserved_instead_of_being_restored() {

    let memory = Memory::default();
    memory.put(0x10000, &[1, 2, 3, 4]);
    let mut transaction =
        Transaction::new(vec![Patch::new(0x10000, vec![1, 2, 3, 4], vec![5, 6, 7, 8]).unwrap()]).unwrap();
    transaction
        .apply(&memory, || Ok(()), |address, expected, changed| memory.write(address, expected, changed))
        .unwrap();
    memory.put(0x10000, &[9, 6, 7, 8]);
    let result = transaction.restore(&memory, || Ok(()), |_, _, _| panic!("independent write"));
    assert!(result.is_err());
    assert_eq!(read(&memory, 0x10000, 4).unwrap(), [9, 6, 7, 8]);

}

#[test]
fn replaced_heap_prevents_restoring_the_old_uri_length_and_kind() {

    let memory = Memory::default();
    let (header, heap) = source_uri(true);
    memory.put(0x10000, &header);
    memory.put(0x20000, &heap);
    let mut transaction = Transaction::new(uri_patches(0x10000, &header, &heap, "a7n_a.mesh", true).unwrap()).unwrap();
    transaction
        .apply(&memory, || Ok(()), |address, expected, changed| memory.write(address, expected, changed))
        .unwrap();
    let committed_header = read(&memory, 0x10000, 48).unwrap();
    memory.put(0x20000, b"independent replacement");
    assert!(transaction.restore(&memory, || Ok(()), |_, _, _| panic!("independent URI write")).is_err());
    assert_eq!(read(&memory, 0x10000, 48).unwrap(), committed_header);
    assert!(transaction.pending());

}
