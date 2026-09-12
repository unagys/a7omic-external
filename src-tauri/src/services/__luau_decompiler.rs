use std::collections::{HashSet, VecDeque};
use std::io::Read;
use std::sync::OnceLock;
use std::sync::mpsc::{self, SyncSender};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use xxhash_rust::xxh32::xxh32;

use crate::offsets;
use crate::process::{ProcessIo, read_value};
use crate::sdk::Instance;

pub(crate) const __compressed_limit: usize = 8 * 1_024 * 1_024;
pub(crate) const __bytecode_limit: usize = 32 * 1_024 * 1_024;
pub(crate) const __source_limit: usize = 20 * 1_024 * 1_024;
pub(crate) const __script_node_limit: usize = 100_000;
pub(crate) const __script_limit: usize = 20_000;
const __script_depth_limit: u16 = 96;
const __path_limit: usize = 2_048;
const __name_limit: usize = 256;
const __decompile_queue: usize = 1;
const __hash_seed: u32 = 42;
const __hash_multiplier: u8 = 41;
const __signature: [u8; 4] = *b"RSB1";

fn checked_add(address: usize, offset: usize, field: &str) -> Result<usize, String> {
    address
        .checked_add(offset)
        .ok_or_else(|| format!("{field} address overflow"))
}

#[path = "luau_decompiler/__codec.rs"]
mod __codec;
#[path = "luau_decompiler/__scripts.rs"]
mod __scripts;
#[path = "luau_decompiler/__types.rs"]
mod __types;
#[path = "luau_decompiler/__worker.rs"]
mod __worker;

#[cfg(test)]
use __codec::decode_rsb1;
pub(crate) use __codec::{fnv1a64_decimal, parse_address, read_script_bytecode};
pub(crate) use __scripts::{require_script, scan_scripts};
pub(crate) use __types::*;
pub(crate) use __worker::decompile;

#[cfg(test)]
#[path = "luau_decompiler/__tests.rs"]
mod tests;
