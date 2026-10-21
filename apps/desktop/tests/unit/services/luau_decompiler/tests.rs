use std::collections::HashMap;

use bytemuck::{Pod, bytes_of};

use super::*;
use crate::process::ProcessError;

#[derive(Default)]
struct FakeProcess {
    bytes: HashMap<usize, u8>,
}

impl FakeProcess {
    fn set<T: Pod>(&mut self, address: usize, value: T) {

        self.set_bytes(address, bytes_of(&value));

    }

    fn set_bytes(&mut self, address: usize, bytes: &[u8]) {

        for (offset, byte) in bytes.iter().enumerate() {
            self.bytes.insert(address + offset, *byte);
        }

    }
}

impl ProcessIo for FakeProcess {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        let expected = buffer.len();
        for (offset, byte) in buffer.iter_mut().enumerate() {
            *byte = *self.bytes.get(&(address + offset)).ok_or(ProcessError::PartialTransfer {
                address,
                actual: offset,
                expected,
            })?;
        }

        Ok(())

    }
}

fn encode_rsb1(bytecode: &[u8]) -> Vec<u8> {

    let compressed = zstd::stream::encode_all(bytecode, 3).expect("compress fixture");
    let mut decoded = Vec::with_capacity(compressed.len() + 8);
    decoded.extend_from_slice(&__signature);
    decoded.extend_from_slice(&(bytecode.len() as u32).to_le_bytes());
    decoded.extend_from_slice(&compressed);
    let key = xxh32(&decoded, __hash_seed).to_le_bytes();
    for (index, byte) in decoded.iter_mut().enumerate() {
        *byte ^= key[index % key.len()].wrapping_add((index as u8).wrapping_mul(__hash_multiplier));
    }

    decoded

}

#[test]
fn rsb1_round_trip_checks_the_hash_and_exact_size() {

    let bytecode = b"fabricated luau bytecode fixture\0\x01\x02";
    let encoded = encode_rsb1(bytecode);

    assert_eq!(decode_rsb1(&encoded).expect("decode fixture"), bytecode);

    let mut corrupted = encoded;
    let last = corrupted.len() - 1;
    corrupted[last] ^= 0x5a;
    assert!(
        decode_rsb1(&corrupted)
            .expect_err("corrupt fixture must fail")
            .contains("checksum")
    );

}

#[test]
fn bytecode_reader_accepts_the_adjacent_current_pointer_lane() {

    let byte_code_offset = 0x150;
    let pointer_offset = 0x10;
    let size_offset = 0x28;
    let mut process = FakeProcess::default();
    let script_address = 0x10_000_usize;
    let embedded = 0x20_000_usize;
    let buffer = 0x30_000_usize;
    let bytecode = b"fabricated shuffled bytecode";
    let encoded = encode_rsb1(bytecode);
    process.set(script_address + byte_code_offset, embedded);
    process.set(embedded + pointer_offset, 0xfeed_face_dead_beef_usize);
    process.set(embedded + pointer_offset + std::mem::size_of::<usize>(), buffer);
    process.set(embedded + size_offset, encoded.len() as u64);
    process.set_bytes(buffer, &encoded);
    let script = LuauScript {
        address: script_address,
        name: "Fixture".to_string(),
        class_name: "LocalScript".to_string(),
        path: "game/Fixture".to_string(),
    };

    let result =
        codec::read_bytecode(&process, &script, byte_code_offset, pointer_offset, size_offset).expect("read bytecode");

    assert_eq!(result.bytes, bytecode);
    assert_eq!(result.compressed_bytes, encoded.len());

}

#[test]
fn bytecode_reader_rejects_unavailable_active_offsets() {

    if offsets::local_script::byte_code() != 0 && offsets::byte_code::pointer() != 0 {
        return;
    }
    let script = LuauScript {
        address: 0x10_000,
        name: "Fixture".to_string(),
        class_name: "LocalScript".to_string(),
        path: "game/Fixture".to_string(),
    };
    let error = read_script_bytecode(&FakeProcess::default(), &script).expect_err("missing offsets must fail");

    assert_eq!(error, format!("script bytecode offsets are unavailable for {}", offsets::active_version()));

}

#[test]
fn fnv_hash_and_address_parser_are_stable() {

    assert_eq!(fnv1a64_decimal(b"hello"), "11831194018420276491");
    assert_eq!(parse_address("0x1234").expect("hex address"), 0x1234);
    assert_eq!(parse_address("4660").expect("decimal address"), 0x1234);
    assert!(parse_address("0x10oops").is_err());

}

#[test]
#[ignore = "requires an explicit live RSB1 sample path"]
fn live_rsb1_sample_decodes_and_decompiles() {

    let path = std::env::var_os("A7OMIC_LUAU_RSB1_SAMPLE")
        .expect("set A7OMIC_LUAU_RSB1_SAMPLE to a current captured RSB1 file");
    let compressed = std::fs::read(path).expect("read live RSB1 sample");
    let bytecode = decode_rsb1(&compressed).expect("decode live RSB1 sample");
    let source = decompile(bytecode, Duration::from_secs(20)).expect("decompile live bytecode");

    assert!(!source.trim().is_empty());
    assert!(source.len() <= __source_limit);

}
