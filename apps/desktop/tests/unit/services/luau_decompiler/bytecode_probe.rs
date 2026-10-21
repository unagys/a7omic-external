use super::*;

/// diagnostics only; the caller must establish the field from retained native evidence.
pub(crate) fn read_candidate(
    process: &dyn ProcessIo,
    script: &LuauScript,
    offset: usize,
) -> Result<LuauBytecode, String> {

    let embedded = read_value::<usize>(process, checked_add(script.address, offset, "candidate field")?)
        .map_err(|error| error.to_string())?;
    if !(0x10000..0x8000_0000_0000usize - 64).contains(&embedded) || embedded % 8 != 0 {
        return Err("candidate object pointer is outside the diagnostic bound".into());
    }
    let size = read_value::<u64>(process, checked_add(embedded, offsets::byte_code::size(), "candidate size")?)
        .map_err(|error| error.to_string())?;
    if !(8..=256 * 1024).contains(&size) {
        return Err("candidate payload size is outside the diagnostic bound".into());
    }
    let bytecode = read_bytecode(process, script, offset, offsets::byte_code::pointer(), offsets::byte_code::size())?;
    if bytecode.bytes.len() > 512 * 1024 {
        return Err("decoded candidate exceeds the diagnostic bound".into());
    }
    Ok(bytecode)

}

/// diagnostics only; candidates never activate production offsets.
pub(crate) fn probe(process: &dyn ProcessIo, script: &LuauScript, marker: Option<&str>) -> Vec<(usize, LuauBytecode)> {

    let mut found = Vec::new();
    let pointer_offset = offsets::byte_code::pointer();
    let size_offset = offsets::byte_code::size();
    if pointer_offset == 0 || size_offset == 0 {
        return found;
    }
    for offset in (0xc0..=0x178).step_by(8) {

        let Ok(embedded) = read_value::<usize>(process, script.address + offset) else {
            continue;
        };
        if !(0x10000..0x8000_0000_0000usize - 64).contains(&embedded) || embedded % 8 != 0 {
            continue;
        }
        let Ok(size) = read_value::<u64>(process, embedded + size_offset) else {
            continue;
        };
        if !(8..=256 * 1024).contains(&size) {
            continue;
        }
        let Ok(bytecode) = read_bytecode(process, script, offset, pointer_offset, size_offset) else {
            continue;
        };
        if bytecode.bytes.len() > 512 * 1024 {
            continue;
        }
        if marker.is_some_and(|marker| !bytecode.bytes.windows(marker.len()).any(|window| window == marker.as_bytes()))
        {
            continue;
        }
        found.push((offset, bytecode));

    }
    found

}
