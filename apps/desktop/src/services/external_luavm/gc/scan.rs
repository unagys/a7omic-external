use super::*;
use std::collections::HashMap;

pub(super) fn scan_state(
    host: &LuaVmHost,
    state: GcState,
    pages: &[GcPage],
    names: &[String],
    seen_values: &mut HashSet<usize>,
    scan: &mut GcScan,
) -> mlua::Result<()> {

    let process = host.target.process.as_ref();
    let mut names_by_length: HashMap<usize, Vec<usize>> = HashMap::new();
    for (index, name) in names.iter().enumerate() {
        names_by_length.entry(name.len()).or_default().push(index);
    }
    let mut key_strings = HashMap::new();
    let mut tables = Vec::new();
    for (page_index, page) in pages.iter().enumerate() {

        if page_index % 64 == 0 {

            host.guard.check()?;
            host.target.require_current().map_err(lua_error)?;

        }
        let page_bytes = match read_bytes(process, page.address, page.size) {

            Ok(bytes) => bytes,
            Err(_) => continue,

        };
        let block_count = (page.size - __gc_page_header_size) / page.block_size;
        for index in 0..block_count {

            let offset = __gc_page_header_size + index * page.block_size;
            let block = &page_bytes[offset..offset + page.block_size];
            let object_address = page.address + offset;
            if valid_object_mark(block[0]) && block[offsets::universal_runtime::lua_gc::object_type] == __lua_string {
                collect_key_string(block, object_address, names, &names_by_length, &mut key_strings);
            }
            if page.block_size == 48 {
                if let Some(table) = parse_table(object_address, block) {
                    tables.push(table);
                }
            }

        }

    }
    if key_strings.is_empty() {
        return Ok(());
    }

    let mut node_bytes = 0_usize;
    for (table_index, cached_table) in tables.into_iter().enumerate() {

        if table_index % 64 == 0 {

            host.guard.check()?;
            host.target.require_current().map_err(lua_error)?;

        }
        let header = match read_array::<48>(process, cached_table.address) {

            Ok(header) => header,
            Err(_) => continue,

        };
        let Some(table) = parse_table(cached_table.address, &header) else {
            continue;
        };
        let byte_count = table
            .node_count
            .checked_mul(offsets::universal_runtime::lua_gc::node_size)
            .ok_or_else(|| lua_error("Lua GC node byte count overflow"))?;
        node_bytes = node_bytes.checked_add(byte_count).ok_or_else(|| lua_error("Lua GC node scan overflow"))?;
        if node_bytes > __gc_node_bytes_limit {
            return Err(lua_error(format!(
                "Lua GC node bytes exceed {} MiB",
                __gc_node_bytes_limit / 1_024 / 1_024
            )));
        }
        if process.check_private_data(table.node, byte_count, false).is_err() {
            continue;
        }
        let mut offset = 0_usize;
        while offset < table.node_count {

            host.guard.check()?;
            let count = (table.node_count - offset).min(__gc_node_chunk);
            let address = checked_add(
                table.node,
                offset
                    .checked_mul(offsets::universal_runtime::lua_gc::node_size)
                    .ok_or_else(|| lua_error("Lua GC node address overflow"))?,
            )?;
            let bytes = match read_bytes(process, address, count * offsets::universal_runtime::lua_gc::node_size) {

                Ok(bytes) => bytes,
                Err(_) => break,

            };
            for node_index in 0..count {

                let node_offset = node_index * offsets::universal_runtime::lua_gc::node_size;
                let node = &bytes[node_offset..node_offset + offsets::universal_runtime::lua_gc::node_size];
                if node[offsets::universal_runtime::lua_gc::node_key_tag_next] & 0x0f != __lua_string {
                    continue;
                }
                let key_address = read_usize_from(node, offsets::universal_runtime::lua_gc::node_key);
                let Some(name_index) = key_strings.get(&key_address).copied() else {
                    continue;
                };
                let value_address = address + node_offset;
                if !seen_values.insert(value_address) {
                    continue;
                }
                let tag = (read_i32_from(node, offsets::universal_runtime::lua_gc::tvalue_tag) & 0x0f) as u8;
                scan.entries.push(GcEntry {
                    key: names[name_index].clone(),
                    value: decode_value(process, node, tag),
                    tag,
                    value_address,
                    key_address,
                    state: state.address,
                    global: state.global,
                });
                if scan.entries.len() >= __gc_result_limit {

                    scan.truncated = true;
                    return Ok(());

                }

            }
            offset += count;

        }

    }

    Ok(())

}

fn collect_key_string(
    block: &[u8],
    address: usize,
    names: &[String],
    names_by_length: &HashMap<usize, Vec<usize>>,
    output: &mut HashMap<usize, usize>,
) {

    let length = read_u32_from(block, offsets::universal_runtime::lua_gc::tstring_length) as usize;
    let Some(candidates) = names_by_length.get(&length) else {
        return;
    };
    let start = offsets::universal_runtime::lua_gc::tstring_data;
    let Some(end) = start.checked_add(length) else {
        return;
    };
    if end > block.len() {
        return;
    }
    for index in candidates {
        if block[start..end] == *names[*index].as_bytes() {

            output.insert(address, *index);
            break;

        }
    }

}

pub(super) fn parse_table(address: usize, block: &[u8]) -> Option<GcTable> {

    if block.len() < 48
        || !valid_object_mark(block[0])
        || block[offsets::universal_runtime::lua_gc::object_type] != __lua_table
        || block[offsets::universal_runtime::lua_gc::table_readonly] > 1
        || block[offsets::universal_runtime::lua_gc::table_safeenv] > 1
    {
        return None;
    }
    let lsize = block[offsets::universal_runtime::lua_gc::table_lsize_node];
    if lsize > 18 {
        return None;
    }
    let node_count = 1_usize.checked_shl(u32::from(lsize))?;
    let expected_mask = node_count.saturating_sub(1).min(u8::MAX as usize) as u8;
    if block[offsets::universal_runtime::lua_gc::table_node_mask] != expected_mask {
        return None;
    }
    let size_array = read_i32_from(block, offsets::universal_runtime::lua_gc::table_size_array);
    if !(0..=1_000_000).contains(&size_array) {
        return None;
    }
    let node = read_usize_from(block, offsets::universal_runtime::lua_gc::table_node);
    if !canonical(node) {
        return None;
    }

    Some(GcTable { address, node, node_count })

}

fn decode_value(process: &dyn LuaVmProcess, bytes: &[u8], tag: u8) -> GcValue {

    match tag {

        __lua_nil => GcValue::Nil,
        __lua_boolean => GcValue::Boolean(read_i32_from(bytes, 0) != 0),
        __lua_number => GcValue::Number(f64::from_le_bytes(bytes[0..8].try_into().unwrap())),
        __lua_integer => GcValue::Integer(i64::from_le_bytes(bytes[0..8].try_into().unwrap())),
        __lua_vector => GcValue::Vector([
            f32::from_le_bytes(bytes[0..4].try_into().unwrap()),
            f32::from_le_bytes(bytes[4..8].try_into().unwrap()),
            f32::from_le_bytes(bytes[8..12].try_into().unwrap()),
        ]),
        __lua_string => {

            let address = read_usize_from(bytes, 0);
            read_tstring(process, address).map(GcValue::Text).unwrap_or(GcValue::Address(address))

        }
        _ => GcValue::Address(read_usize_from(bytes, 0)),

    }

}

pub(super) fn read_tstring(process: &dyn LuaVmProcess, address: usize) -> Result<String, String> {

    if !canonical(address) {
        return Err("Lua string address is invalid".to_string());
    }
    let header = read_array::<24>(process, address).map_err(|error| error.to_string())?;
    if !valid_object_mark(header[0]) || header[offsets::universal_runtime::lua_gc::object_type] != __lua_string {
        return Err("Lua string header is invalid".to_string());
    }
    let length = read_u32_from(&header, offsets::universal_runtime::lua_gc::tstring_length) as usize;
    if length > __gc_string_value_limit {
        return Err("Lua string exceeds the external read limit".to_string());
    }
    let bytes = read_bytes(
        process,
        address
            .checked_add(offsets::universal_runtime::lua_gc::tstring_data)
            .ok_or_else(|| "Lua string address overflow".to_string())?,
        length,
    )
    .map_err(|error| error.to_string())?;

    Ok(String::from_utf8_lossy(&bytes).into_owned())

}

pub(super) fn valid_object_mark(mark: u8) -> bool {

    mark != 0 && mark & 0xf0 == 0

}

pub(super) fn canonical(address: usize) -> bool {

    (0x1_0000..=0x0000_7fff_ffff_ffff).contains(&address) && address & 0x7 == 0

}

pub(super) fn checked_add(address: usize, offset: usize) -> mlua::Result<usize> {

    address.checked_add(offset).ok_or_else(|| lua_error("Lua GC address overflow"))

}

fn read_bytes(process: &dyn LuaVmProcess, address: usize, length: usize) -> Result<Vec<u8>, ProcessError> {

    let mut bytes = vec![0_u8; length];
    process.read_bytes(address, &mut bytes)?;

    Ok(bytes)

}

pub(super) fn read_array<const N: usize>(process: &dyn LuaVmProcess, address: usize) -> Result<[u8; N], ProcessError> {

    let mut bytes = [0_u8; N];
    process.read_bytes(address, &mut bytes)?;

    Ok(bytes)

}

pub(super) fn read_usize(process: &dyn LuaVmProcess, address: usize) -> mlua::Result<usize> {

    read_array::<8>(process, address).map(|bytes| usize::from_le_bytes(bytes)).map_err(lua_error)

}

pub(super) fn read_u64(process: &dyn LuaVmProcess, address: usize) -> mlua::Result<u64> {

    read_array::<8>(process, address).map(u64::from_le_bytes).map_err(lua_error)

}

pub(super) fn read_usize_from(bytes: &[u8], offset: usize) -> usize {

    usize::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap())

}

fn read_u32_from(bytes: &[u8], offset: usize) -> u32 {

    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())

}

pub(super) fn read_i32_from(bytes: &[u8], offset: usize) -> i32 {

    i32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())

}
