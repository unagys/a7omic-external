use super::*;

#[cfg(test)]
#[path = "../../../tests/unit/services/luau_decompiler/bytecode_probe.rs"]
pub(super) mod bytecode_probe;

pub(crate) fn read_script_bytecode(process: &dyn ProcessIo, script: &LuauScript) -> Result<LuauBytecode, String> {

    let byte_code_offset = match script.class_name.as_str() {

        "ModuleScript" => offsets::module_script::byte_code(),
        "LocalScript" => offsets::local_script::byte_code(),
        "Script" => offsets::script::byte_code(),
        _ => return Err("instance is not a Lua script".to_string()),

    };
    if byte_code_offset == 0 || offsets::byte_code::pointer() == 0 {
        return Err(format!(
            "script bytecode offsets are unavailable for {}",
            offsets::active_version()
        ));
    }

    read_bytecode(process, script, byte_code_offset, offsets::byte_code::pointer(), offsets::byte_code::size())

}

pub(super) fn read_bytecode(
    process: &dyn ProcessIo,
    script: &LuauScript,
    byte_code_offset: usize,
    pointer_offset: usize,
    size_offset: usize,
) -> Result<LuauBytecode, String> {

    let embedded: usize = read_value(process, checked_add(script.address, byte_code_offset, "script bytecode")?)
        .map_err(|error| error.to_string())?;
    if embedded == 0 {
        return Err("script bytecode is not loaded".to_string());
    }
    let compressed_size: u64 = read_value(process, checked_add(embedded, size_offset, "script bytecode size")?)
        .map_err(|error| error.to_string())?;
    let compressed_size =
        usize::try_from(compressed_size).map_err(|_| "script bytecode size does not fit this process".to_string())?;
    if !(8..=__compressed_limit).contains(&compressed_size) {
        return Err(format!(
            "compressed script bytecode size {compressed_size} is outside the supported range"
        ));
    }

    let pointer_offsets = [pointer_offset, pointer_offset.saturating_add(std::mem::size_of::<usize>())];
    let mut last_error = None;
    for pointer_offset in pointer_offsets {

        let pointer: usize =
            match read_value(process, checked_add(embedded, pointer_offset, "script bytecode pointer")?) {

                Ok(pointer) if pointer != 0 => pointer,
                Ok(_) => {

                    last_error = Some("script bytecode pointer is null".to_string());
                    continue;

                }
                Err(error) => {

                    last_error = Some(error.to_string());
                    continue;

                }

            };
        let mut compressed = vec![0_u8; compressed_size];
        if let Err(error) = process.read_bytes(pointer, &mut compressed) {

            last_error = Some(error.to_string());
            continue;

        }
        match decode_rsb1(&compressed) {

            Ok(bytes) => {
                return Ok(LuauBytecode { bytes, compressed_bytes: compressed_size });
            }
            Err(error) => last_error = Some(error),

        }

    }

    Err(format!(
        "script bytecode could not be decoded: {}",
        last_error.as_deref().unwrap_or("no readable pointer")
    ))

}

pub(crate) fn decode_rsb1(compressed: &[u8]) -> Result<Vec<u8>, String> {

    if compressed.len() < 8 {
        return Err("compressed script bytecode is too short".to_string());
    }
    if compressed.len() > __compressed_limit {
        return Err(format!(
            "compressed script bytecode exceeds {__compressed_limit} bytes"
        ));
    }

    let mut key = [0_u8; 4];
    for index in 0..key.len() {
        key[index] =
            (compressed[index] ^ __signature[index]).wrapping_sub((index as u8).wrapping_mul(__hash_multiplier));
    }

    let mut decoded = compressed.to_vec();
    for (index, byte) in decoded.iter_mut().enumerate() {
        *byte ^= key[index % key.len()].wrapping_add((index as u8).wrapping_mul(__hash_multiplier));
    }
    let expected_hash = u32::from_le_bytes(key);
    let actual_hash = xxh32(&decoded, __hash_seed);
    if actual_hash != expected_hash {
        return Err("script bytecode checksum mismatch".to_string());
    }
    if decoded[..4] != __signature {
        return Err("script bytecode signature is invalid".to_string());
    }
    let declared_size =
        u32::from_le_bytes(decoded[4..8].try_into().map_err(|_| "script bytecode size header is invalid".to_string())?)
            as usize;
    if declared_size == 0 || declared_size > __bytecode_limit {
        return Err(format!(
            "decompressed script bytecode size {declared_size} is outside the supported range"
        ));
    }
    let decoder = zstd::stream::read::Decoder::new(&decoded[8..])
        .map_err(|error| format!("script bytecode zstd header is invalid: {error}"))?;
    let mut bytes = Vec::with_capacity(declared_size.min(1_024 * 1_024));
    decoder
        .take((__bytecode_limit + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("script bytecode zstd decode failed: {error}"))?;
    if bytes.len() != declared_size {
        return Err(format!(
            "script bytecode size mismatch: decoded {}, expected {declared_size}",
            bytes.len()
        ));
    }

    Ok(bytes)

}

pub(crate) fn fnv1a64_decimal(bytes: &[u8]) -> String {

    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in bytes {

        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);

    }

    hash.to_string()

}

pub(crate) fn parse_address(value: &str) -> Result<usize, String> {

    let value = value.trim();
    let parsed = if let Some(hex) = value.strip_prefix("0x").or_else(|| value.strip_prefix("0X")) {
        usize::from_str_radix(hex, 16)
    } else {
        value.parse::<usize>()
    };
    let address = parsed.map_err(|_| "Roblox script address is invalid".to_string())?;
    if address < 0x1000 {
        return Err("Roblox script address is invalid".to_string());
    }

    Ok(address)

}
