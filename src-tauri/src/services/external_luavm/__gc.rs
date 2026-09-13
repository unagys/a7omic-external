use super::*;
use std::collections::{BTreeMap, HashMap};

const __gc_name_limit: usize = 128;
const __gc_names_limit: usize = 64;
const __gc_result_limit: usize = 4_096;
const __gc_page_limit: usize = 8_192;
const __gc_page_bytes_limit: usize = 512 * 1_024 * 1_024;
const __gc_node_bytes_limit: usize = 512 * 1_024 * 1_024;
const __gc_page_passes: usize = 3;
const __gc_page_header_size: usize = 64;
const __gc_page_size_limit: usize = 65_536;
const __gc_node_chunk: usize = 64;
const __gc_string_value_limit: usize = 64 * 1_024;
const __gc_state_stack_limit: usize = 4 * 1_024 * 1_024;
const __gc_total_bytes_limit: u64 = 4 * 1_024 * 1_024 * 1_024;

const __lua_nil: u8 = 0;
const __lua_boolean: u8 = 1;
const __lua_light_userdata: u8 = 2;
const __lua_number: u8 = 3;
const __lua_integer: u8 = 4;
const __lua_vector: u8 = 5;
const __lua_string: u8 = 6;
const __lua_table: u8 = 7;
const __lua_function: u8 = 8;
const __lua_userdata: u8 = 9;
const __lua_thread: u8 = 10;
const __lua_buffer: u8 = 11;
const __lua_class: u8 = 12;
const __lua_object: u8 = 13;

const __cache_generation: &str = "__a7omic_target_generation";
const __cache_names: &str = "__a7omic_gc_names";
const __entry_key_address: &str = "__a7omic_key_address";
const __entry_value_tag: &str = "__a7omic_value_tag";
const __entry_state: &str = "__a7omic_state";
const __entry_global: &str = "__a7omic_global";

#[derive(Clone, Copy, Debug)]
struct GcPage {
    address: usize,
    size: usize,
    block_size: usize,
}

#[derive(Clone, Copy, Debug)]
struct GcState {
    address: usize,
    global: usize,
    total_bytes: u64,
}

#[derive(Clone, Copy, Debug)]
struct GcTable {
    address: usize,
    node: usize,
    node_count: usize,
}

#[derive(Clone, Debug)]
enum GcValue {
    Nil,
    Boolean(bool),
    Number(f64),
    Integer(i64),
    Vector([f32; 3]),
    Text(String),
    Address(usize),
}

#[derive(Clone, Debug)]
struct GcEntry {
    key: String,
    value: GcValue,
    tag: u8,
    value_address: usize,
    key_address: usize,
    state: usize,
    global: usize,
}

#[derive(Default)]
struct GcScan {
    entries: Vec<GcEntry>,
    vm_count: usize,
    page_count: usize,
    truncated: bool,
}

#[derive(Clone, Debug)]
enum GcInput {
    Boolean(bool),
    Number(f64),
    Integer(i64),
}

#[derive(Clone, Debug)]
struct GcPatch {
    keys: Vec<String>,
    value: GcInput,
}

#[derive(Clone, Debug)]
struct GcCandidate {
    key: String,
    value_address: usize,
    key_address: usize,
    tag: u8,
}

#[derive(Clone, Debug)]
struct GcWrite {
    candidate: GcCandidate,
    original: [u8; 8],
    changed: [u8; 8],
}

pub(super) fn install_gc(lua: &Lua, globals: &mlua::Table, host: LuaVmHost) -> mlua::Result<()> {
    let get = host.clone();
    globals.set(
        "getgc",
        lua.create_function(move |lua, names: Value| {
            let names = parse_names(names)?;
            let scan = scan_gc(&get, &names)?;
            create_cache(lua, &get, &names, scan)
        })?,
    )?;

    let set = host.clone();
    globals.set(
        "setgc",
        lua.create_function(move |_, arguments: Variadic<Value>| {
            let patches = parse_set_arguments(arguments.as_slice())?;
            let names = patch_names(&patches);
            let scan = scan_gc(&set, &names)?;
            if scan.truncated {
                return Err(lua_error(
                    "setgc scan exceeded its result limit; narrow the requested keys",
                ));
            }
            let candidates = scan
                .entries
                .into_iter()
                .map(|entry| GcCandidate {
                    key: entry.key,
                    value_address: entry.value_address,
                    key_address: entry.key_address,
                    tag: entry.tag,
                })
                .collect::<Vec<_>>();
            apply_patches(&set, &candidates, &patches)
        })?,
    )?;

    let apply = host.clone();
    globals.set(
        "applygc",
        lua.create_function(move |_, arguments: Variadic<Value>| {
            let (cache, patches) = parse_apply_arguments(arguments.as_slice())?;
            require_cache(&apply, &cache)?;
            if cache.get::<Option<bool>>("truncated")?.unwrap_or(false) {
                return Err(lua_error(
                    "applygc cache is truncated; refresh with narrower keys",
                ));
            }
            let candidates = cached_candidates(&cache, &patches)?;
            apply_patches(&apply, &candidates, &patches)
        })?,
    )?;

    globals.set(
        "refreshgc",
        lua.create_function(move |lua, cache: mlua::Table| {
            require_cache(&host, &cache)?;
            let names_value: Value = cache.get(__cache_names)?;
            let names = parse_names(names_value)?;
            let scan = scan_gc(&host, &names)?;
            fill_cache(lua, &host, &cache, &names, scan)?;
            Ok(cache)
        })?,
    )?;

    Ok(())
}

fn ensure_layout(host: &LuaVmHost) -> mlua::Result<()> {
    host.require_unsafe("Lua GC access")?;
    let process = host.target.process.as_ref();
    if process.client_version() != offsets::universal_runtime::__client_version {
        return Err(lua_error(format!(
            "Lua GC layout targets {}, attached target is {}",
            offsets::universal_runtime::__client_version,
            process.client_version()
        )));
    }
    if process.executable_sha256() != offsets::universal_runtime::__executable_sha256 {
        return Err(lua_error(
            "Lua GC layout does not match the attached Roblox executable",
        ));
    }

    Ok(())
}

fn parse_name(value: LuaString) -> mlua::Result<String> {
    let value = value.to_str()?.trim().to_string();
    if value.is_empty() || value.len() > __gc_name_limit || value.as_bytes().contains(&0) {
        return Err(lua_error(format!(
            "GC keys must contain 1 to {__gc_name_limit} UTF-8 bytes and no null bytes"
        )));
    }

    Ok(value)
}

fn parse_names(value: Value) -> mlua::Result<Vec<String>> {
    let mut names = match value {
        Value::String(value) => vec![parse_name(value)?],
        Value::Table(values) => {
            let length = values.raw_len();
            if length == 0 || length > __gc_names_limit {
                return Err(lua_error(format!(
                    "getgc expects 1 to {__gc_names_limit} keys"
                )));
            }
            let mut names = Vec::with_capacity(length);
            for index in 1..=length {
                names.push(parse_name(values.raw_get::<LuaString>(index)?)?);
            }
            names
        }
        _ => {
            return Err(lua_error("getgc expects a key string or an array of keys"));
        }
    };
    let mut seen = HashSet::new();
    names.retain(|name| seen.insert(name.clone()));

    Ok(names)
}

fn parse_input(value: &Value) -> mlua::Result<GcInput> {
    match value {
        Value::Boolean(value) => Ok(GcInput::Boolean(*value)),
        Value::Number(value) if value.is_finite() => Ok(GcInput::Number(*value)),
        Value::Integer(value) => Ok(GcInput::Integer(*value)),
        Value::Number(_) => Err(lua_error("GC numeric writes must be finite")),
        _ => Err(lua_error(
            "GC writes accept only number, integer, or boolean values",
        )),
    }
}

fn parse_mapping(table: &mlua::Table) -> mlua::Result<Vec<GcPatch>> {
    let mut patches = Vec::new();
    let mut seen = HashSet::new();
    for pair in table.clone().pairs::<LuaString, Value>() {
        let (key, value) = pair?;
        let key = parse_name(key)?;
        if !seen.insert(key.clone()) {
            continue;
        }
        patches.push(GcPatch {
            keys: vec![key],
            value: parse_input(&value)?,
        });
        if patches.len() > __gc_names_limit {
            return Err(lua_error(format!(
                "GC writes accept at most {__gc_names_limit} keys"
            )));
        }
    }
    if patches.is_empty() {
        return Err(lua_error("GC write mapping is empty"));
    }

    Ok(patches)
}

fn parse_set_arguments(arguments: &[Value]) -> mlua::Result<Vec<GcPatch>> {
    if arguments.len() == 1 {
        if let Value::Table(mapping) = &arguments[0] {
            return parse_mapping(mapping);
        }
    }
    if arguments.len() != 2 {
        return Err(lua_error(
            "setgc expects (key, value), ({keys}, value), or a key/value mapping",
        ));
    }

    Ok(vec![GcPatch {
        keys: parse_names(arguments[0].clone())?,
        value: parse_input(&arguments[1])?,
    }])
}

fn parse_apply_arguments(arguments: &[Value]) -> mlua::Result<(mlua::Table, Vec<GcPatch>)> {
    let Some(Value::Table(cache)) = arguments.first() else {
        return Err(lua_error(
            "applygc expects a getgc cache as its first argument",
        ));
    };
    let patches = if arguments.len() == 2 {
        let Value::Table(mapping) = &arguments[1] else {
            return Err(lua_error(
                "applygc expects (cache, key, value) or (cache, mapping)",
            ));
        };
        parse_mapping(mapping)?
    } else if arguments.len() == 3 {
        vec![GcPatch {
            keys: parse_names(arguments[1].clone())?,
            value: parse_input(&arguments[2])?,
        }]
    } else {
        return Err(lua_error(
            "applygc expects (cache, key, value) or (cache, mapping)",
        ));
    };

    Ok((cache.clone(), patches))
}

fn patch_names(patches: &[GcPatch]) -> Vec<String> {
    let mut names = Vec::new();
    let mut seen = HashSet::new();
    for patch in patches {
        for key in &patch.keys {
            if seen.insert(key.clone()) {
                names.push(key.clone());
            }
        }
    }

    names
}

fn scan_gc(host: &LuaVmHost, names: &[String]) -> mlua::Result<GcScan> {
    ensure_layout(host)?;
    let script_context = find_script_context(host)?;
    let states = collect_states(host, script_context)?;
    if states.is_empty() {
        return Err(lua_error("Roblox game Lua states are unavailable"));
    }
    let mut scan = GcScan {
        vm_count: states.len(),
        ..Default::default()
    };
    let mut seen_values = HashSet::new();
    for state in states {
        host.guard.check()?;
        let pages = collect_pages(host, state)?;
        scan.page_count = scan.page_count.saturating_add(pages.len());
        scan_state(host, state, &pages, names, &mut seen_values, &mut scan)?;
        if scan.truncated {
            break;
        }
    }
    host.target.require_current().map_err(lua_error)?;

    Ok(scan)
}

fn find_script_context(host: &LuaVmHost) -> mlua::Result<usize> {
    if host.target.addresses.data_model == 0 {
        return Err(lua_error("Roblox DataModel is unavailable"));
    }
    let data_model = Instance::new(
        host.target.process.as_ref(),
        host.target.addresses.data_model,
    );
    for child in data_model.children().map_err(lua_error)? {
        host.guard.check()?;
        if child.class().ok().as_deref() == Some("ScriptContext") {
            return Ok(child.address);
        }
    }

    Err(lua_error("Roblox ScriptContext is unavailable"))
}

fn collect_states(host: &LuaVmHost, script_context: usize) -> mlua::Result<Vec<GcState>> {
    let mut states = Vec::new();
    let mut seen = HashSet::new();
    for offset in [
        offsets::universal_runtime::lua_gc::__state_primary,
        offsets::universal_runtime::lua_gc::__state_alternate,
    ] {
        let slot = checked_add(script_context, offset)?;
        let encoded = read_array::<8>(host.target.process.as_ref(), slot).map_err(lua_error)?;
        let address = decode_state_pointer(slot, encoded);
        let Some(state) = validate_state(host, address)? else {
            continue;
        };
        if seen.insert(state.global) {
            states.push(state);
        }
    }
    states.sort_unstable_by_key(|state| state.total_bytes);

    Ok(states)
}

fn decode_state_pointer(slot: usize, encoded: [u8; 8]) -> usize {
    let stored_low = u32::from_le_bytes(encoded[0..4].try_into().unwrap());
    let stored_high = u32::from_le_bytes(encoded[4..8].try_into().unwrap());
    let base = slot as u32;
    let low = base.wrapping_sub(stored_low);
    let high = base.wrapping_sub(stored_high);

    ((u64::from(high) << 32) | u64::from(low)) as usize
}

fn validate_state(host: &LuaVmHost, address: usize) -> mlua::Result<Option<GcState>> {
    if !canonical(address) {
        return Ok(None);
    }
    let process = host.target.process.as_ref();
    if process.check_private_data(address, 48, false).is_err() {
        return Ok(None);
    }
    let header = match read_array::<48>(process, address) {
        Ok(header) => header,
        Err(_) => return Ok(None),
    };
    if header[offsets::universal_runtime::lua_gc::__object_type] != __lua_thread {
        return Ok(None);
    }
    let global = read_usize_from(&header, offsets::universal_runtime::lua_gc::__state_global);
    let base = read_usize_from(&header, offsets::universal_runtime::lua_gc::__state_base);
    let top = read_usize_from(&header, offsets::universal_runtime::lua_gc::__state_top);
    if !canonical(global)
        || !canonical(base)
        || !canonical(top)
        || top < base
        || top.saturating_sub(base) > __gc_state_stack_limit
    {
        return Ok(None);
    }
    let global_span = offsets::universal_runtime::lua_gc::__global_all_gc_pages
        .checked_add(std::mem::size_of::<usize>())
        .ok_or_else(|| lua_error("Lua GC global-state span overflow"))?;
    if process
        .check_private_data(global, global_span, false)
        .is_err()
    {
        return Ok(None);
    }
    let gc_state = read_array::<1>(
        process,
        checked_add(
            global,
            offsets::universal_runtime::lua_gc::__global_gc_state,
        )?,
    )
    .map_err(lua_error)?[0];
    let total_bytes = read_u64(
        process,
        checked_add(
            global,
            offsets::universal_runtime::lua_gc::__global_total_bytes,
        )?,
    )?;
    if gc_state > 8 || !(1_024..=__gc_total_bytes_limit).contains(&total_bytes) {
        return Ok(None);
    }

    Ok(Some(GcState {
        address,
        global,
        total_bytes,
    }))
}

fn collect_pages(host: &LuaVmHost, state: GcState) -> mlua::Result<Vec<GcPage>> {
    let process = host.target.process.as_ref();
    let head_address = checked_add(
        state.global,
        offsets::universal_runtime::lua_gc::__global_all_gc_pages,
    )?;
    let mut pages = BTreeMap::new();
    for _ in 0..__gc_page_passes {
        host.guard.check()?;
        let mut current = read_usize(process, head_address)?;
        let mut visited = HashSet::new();
        while canonical(current) && visited.insert(current) {
            if pages.len() >= __gc_page_limit {
                return Err(lua_error(format!(
                    "Lua GC page count exceeds {__gc_page_limit}"
                )));
            }
            if visited.len() % 64 == 0 {
                host.target.require_current().map_err(lua_error)?;
                host.guard.check()?;
            }
            let header = match read_array::<__gc_page_header_size>(process, current) {
                Ok(header) => header,
                Err(_) => break,
            };
            let next =
                read_usize_from(&header, offsets::universal_runtime::lua_gc::__page_next_all);
            if let Some(page) = page_header(current, &header) {
                if process
                    .check_private_data(page.address, page.size, false)
                    .is_ok()
                {
                    pages.insert(page.address, page);
                }
            }
            current = next;
        }
    }
    let total = pages
        .values()
        .try_fold(0_usize, |total, page| total.checked_add(page.size))
        .ok_or_else(|| lua_error("Lua GC page byte count overflow"))?;
    if total > __gc_page_bytes_limit {
        return Err(lua_error(format!(
            "Lua GC page bytes exceed {} MiB",
            __gc_page_bytes_limit / 1_024 / 1_024
        )));
    }

    Ok(pages.into_values().collect())
}

fn page_header(address: usize, header: &[u8; __gc_page_header_size]) -> Option<GcPage> {
    let size = read_i32_from(header, offsets::universal_runtime::lua_gc::__page_size);
    let block_size = read_i32_from(
        header,
        offsets::universal_runtime::lua_gc::__page_block_size,
    );
    if size < 128 || block_size < 24 {
        return None;
    }
    let size = usize::try_from(size).ok()?;
    let block_size = usize::try_from(block_size).ok()?;
    if size > __gc_page_size_limit
        || block_size > size.saturating_sub(__gc_page_header_size)
        || address.checked_add(size).is_none()
    {
        return None;
    }
    let blocks = (size - __gc_page_header_size) / block_size;
    if blocks == 0 || blocks > 20_000 {
        return None;
    }

    Some(GcPage {
        address,
        size,
        block_size,
    })
}

fn scan_state(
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
            if valid_object_mark(block[0])
                && block[offsets::universal_runtime::lua_gc::__object_type] == __lua_string
            {
                collect_key_string(
                    block,
                    object_address,
                    names,
                    &names_by_length,
                    &mut key_strings,
                );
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
            .checked_mul(offsets::universal_runtime::lua_gc::__node_size)
            .ok_or_else(|| lua_error("Lua GC node byte count overflow"))?;
        node_bytes = node_bytes
            .checked_add(byte_count)
            .ok_or_else(|| lua_error("Lua GC node scan overflow"))?;
        if node_bytes > __gc_node_bytes_limit {
            return Err(lua_error(format!(
                "Lua GC node bytes exceed {} MiB",
                __gc_node_bytes_limit / 1_024 / 1_024
            )));
        }
        if process
            .check_private_data(table.node, byte_count, false)
            .is_err()
        {
            continue;
        }
        let mut offset = 0_usize;
        while offset < table.node_count {
            host.guard.check()?;
            let count = (table.node_count - offset).min(__gc_node_chunk);
            let address = checked_add(
                table.node,
                offset
                    .checked_mul(offsets::universal_runtime::lua_gc::__node_size)
                    .ok_or_else(|| lua_error("Lua GC node address overflow"))?,
            )?;
            let bytes = match read_bytes(
                process,
                address,
                count * offsets::universal_runtime::lua_gc::__node_size,
            ) {
                Ok(bytes) => bytes,
                Err(_) => break,
            };
            for node_index in 0..count {
                let node_offset = node_index * offsets::universal_runtime::lua_gc::__node_size;
                let node = &bytes
                    [node_offset..node_offset + offsets::universal_runtime::lua_gc::__node_size];
                if node[offsets::universal_runtime::lua_gc::__node_key_tag_next] & 0x0f
                    != __lua_string
                {
                    continue;
                }
                let key_address =
                    read_usize_from(node, offsets::universal_runtime::lua_gc::__node_key);
                let Some(name_index) = key_strings.get(&key_address).copied() else {
                    continue;
                };
                let value_address = address + node_offset;
                if !seen_values.insert(value_address) {
                    continue;
                }
                let tag = (read_i32_from(node, offsets::universal_runtime::lua_gc::__tvalue_tag)
                    & 0x0f) as u8;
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
    let length =
        read_u32_from(block, offsets::universal_runtime::lua_gc::__tstring_length) as usize;
    let Some(candidates) = names_by_length.get(&length) else {
        return;
    };
    let start = offsets::universal_runtime::lua_gc::__tstring_data;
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

fn parse_table(address: usize, block: &[u8]) -> Option<GcTable> {
    if block.len() < 48
        || !valid_object_mark(block[0])
        || block[offsets::universal_runtime::lua_gc::__object_type] != __lua_table
        || block[offsets::universal_runtime::lua_gc::__table_readonly] > 1
        || block[offsets::universal_runtime::lua_gc::__table_safeenv] > 1
    {
        return None;
    }
    let lsize = block[offsets::universal_runtime::lua_gc::__table_lsize_node];
    if lsize > 18 {
        return None;
    }
    let node_count = 1_usize.checked_shl(u32::from(lsize))?;
    let expected_mask = node_count.saturating_sub(1).min(u8::MAX as usize) as u8;
    if block[offsets::universal_runtime::lua_gc::__table_node_mask] != expected_mask {
        return None;
    }
    let size_array = read_i32_from(
        block,
        offsets::universal_runtime::lua_gc::__table_size_array,
    );
    if !(0..=1_000_000).contains(&size_array) {
        return None;
    }
    let node = read_usize_from(block, offsets::universal_runtime::lua_gc::__table_node);
    if !canonical(node) {
        return None;
    }

    Some(GcTable {
        address,
        node,
        node_count,
    })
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
            read_tstring(process, address)
                .map(GcValue::Text)
                .unwrap_or(GcValue::Address(address))
        }
        _ => GcValue::Address(read_usize_from(bytes, 0)),
    }
}

fn read_tstring(process: &dyn LuaVmProcess, address: usize) -> Result<String, String> {
    if !canonical(address) {
        return Err("Lua string address is invalid".to_string());
    }
    let header = read_array::<24>(process, address).map_err(|error| error.to_string())?;
    if !valid_object_mark(header[0])
        || header[offsets::universal_runtime::lua_gc::__object_type] != __lua_string
    {
        return Err("Lua string header is invalid".to_string());
    }
    let length = read_u32_from(
        &header,
        offsets::universal_runtime::lua_gc::__tstring_length,
    ) as usize;
    if length > __gc_string_value_limit {
        return Err("Lua string exceeds the external read limit".to_string());
    }
    let bytes = read_bytes(
        process,
        address
            .checked_add(offsets::universal_runtime::lua_gc::__tstring_data)
            .ok_or_else(|| "Lua string address overflow".to_string())?,
        length,
    )
    .map_err(|error| error.to_string())?;

    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn create_cache(
    lua: &Lua,
    host: &LuaVmHost,
    names: &[String],
    scan: GcScan,
) -> mlua::Result<mlua::Table> {
    let cache = lua.create_table()?;
    fill_cache(lua, host, &cache, names, scan)?;

    Ok(cache)
}

fn fill_cache(
    lua: &Lua,
    host: &LuaVmHost,
    cache: &mlua::Table,
    names: &[String],
    scan: GcScan,
) -> mlua::Result<()> {
    let old_length = cache.raw_len();
    for index in 1..=old_length {
        cache.raw_set(index, Value::Nil)?;
    }
    let name_table = lua.create_table()?;
    for (index, name) in names.iter().enumerate() {
        name_table.raw_set(index + 1, name.as_str())?;
    }
    cache.set(__cache_generation, host.target.generation.as_str())?;
    cache.set(__cache_names, name_table)?;
    cache.set("truncated", scan.truncated)?;
    cache.set("vmCount", scan.vm_count)?;
    cache.set("pageCount", scan.page_count)?;
    for (index, entry) in scan.entries.into_iter().enumerate() {
        let row = lua.create_table()?;
        row.set("key", entry.key)?;
        row.set("type", tag_name(entry.tag))?;
        row.set("addr", address_integer(entry.value_address)?)?;
        row.set(__entry_key_address, address_integer(entry.key_address)?)?;
        row.set(__entry_value_tag, i64::from(entry.tag))?;
        row.set(__entry_state, address_integer(entry.state)?)?;
        row.set(__entry_global, address_integer(entry.global)?)?;
        set_row_value(&row, entry.value)?;
        cache.raw_set(index + 1, row)?;
    }

    Ok(())
}

fn set_row_value(row: &mlua::Table, value: GcValue) -> mlua::Result<()> {
    match value {
        GcValue::Nil => row.set("value", Value::Nil),
        GcValue::Boolean(value) => row.set("value", value),
        GcValue::Number(value) => row.set("value", value),
        GcValue::Integer(value) => row.set("value", value),
        GcValue::Vector(value) => row.set(
            "value",
            LuaVector3 {
                x: value[0],
                y: value[1],
                z: value[2],
            },
        ),
        GcValue::Text(value) => row.set("value", value),
        GcValue::Address(value) => row.set("value", address_integer(value)?),
    }
}

fn require_cache(host: &LuaVmHost, cache: &mlua::Table) -> mlua::Result<()> {
    ensure_layout(host)?;
    let generation = cache
        .get::<Option<String>>(__cache_generation)?
        .ok_or_else(|| lua_error("GC cache metadata is missing"))?;
    if generation != host.target.generation {
        return Err(lua_error("GC cache belongs to a different Roblox target"));
    }

    Ok(())
}

fn cached_candidates(cache: &mlua::Table, patches: &[GcPatch]) -> mlua::Result<Vec<GcCandidate>> {
    let requested = patch_names(patches).into_iter().collect::<HashSet<_>>();
    let mut candidates = Vec::new();
    for index in 1..=cache.raw_len() {
        let row = cache.raw_get::<mlua::Table>(index)?;
        let key = row.get::<String>("key")?;
        if !requested.contains(&key) {
            continue;
        }
        candidates.push(GcCandidate {
            key,
            value_address: parse_address_integer(row.get::<i64>("addr")?)?,
            key_address: parse_address_integer(row.get::<i64>(__entry_key_address)?)?,
            tag: u8::try_from(row.get::<i64>(__entry_value_tag)?)
                .map_err(|_| lua_error("GC cache value tag is invalid"))?,
        });
    }

    Ok(candidates)
}

fn apply_patches(
    host: &LuaVmHost,
    candidates: &[GcCandidate],
    patches: &[GcPatch],
) -> mlua::Result<usize> {
    ensure_layout(host)?;
    if !host.target.process.can_write() {
        return Err(lua_error("Lua GC write access is unavailable"));
    }
    let mut values = HashMap::new();
    for patch in patches {
        for key in &patch.keys {
            values.insert(key.as_str(), &patch.value);
        }
    }
    let mut writes = BTreeMap::new();
    for candidate in candidates {
        let Some(value) = values.get(candidate.key.as_str()).copied() else {
            continue;
        };
        let Some(write) = prepare_write(host, candidate, value)? else {
            continue;
        };
        writes.insert(candidate.value_address, write);
    }
    let writes = writes.into_values().collect::<Vec<_>>();
    if writes.is_empty() {
        return Ok(0);
    }
    commit_writes(host, &writes)?;

    Ok(writes.len())
}

fn prepare_write(
    host: &LuaVmHost,
    candidate: &GcCandidate,
    value: &GcInput,
) -> mlua::Result<Option<GcWrite>> {
    let node = read_current_node(host, candidate)?;
    let tag = (read_i32_from(&node, offsets::universal_runtime::lua_gc::__tvalue_tag) & 0x0f) as u8;
    if tag != candidate.tag {
        return Err(lua_error(
            "GC cache value type changed; call refreshgc(cache) before applygc",
        ));
    }
    let mut original = [0_u8; 8];
    original.copy_from_slice(&node[..8]);
    let Some(changed) = encode_value(value, tag, original)? else {
        return Ok(None);
    };

    Ok(Some(GcWrite {
        candidate: candidate.clone(),
        original,
        changed,
    }))
}

fn encode_value(value: &GcInput, tag: u8, original: [u8; 8]) -> mlua::Result<Option<[u8; 8]>> {
    let changed = match tag {
        __lua_boolean => {
            let GcInput::Boolean(value) = value else {
                return Ok(None);
            };
            let mut changed = original;
            changed[..4].copy_from_slice(&i32::from(*value).to_le_bytes());
            changed
        }
        __lua_number => {
            let value = match value {
                GcInput::Number(value) => *value,
                GcInput::Integer(value) => *value as f64,
                GcInput::Boolean(_) => return Ok(None),
            };
            if !value.is_finite() {
                return Err(lua_error("GC numeric writes must be finite"));
            }
            value.to_le_bytes()
        }
        __lua_integer => {
            let value = match value {
                GcInput::Integer(value) => *value,
                GcInput::Number(value)
                    if value.is_finite()
                        && value.fract() == 0.0
                        && *value >= i64::MIN as f64
                        && *value <= i64::MAX as f64 =>
                {
                    *value as i64
                }
                _ => return Ok(None),
            };
            value.to_le_bytes()
        }
        _ => return Ok(None),
    };

    Ok(Some(changed))
}

fn commit_writes(host: &LuaVmHost, writes: &[GcWrite]) -> mlua::Result<()> {
    let mut committed = Vec::new();
    for write in writes {
        if let Err(error) = host.guard.check() {
            return rollback_error(host, &committed, &error.to_string());
        }
        if let Err(error) = host.target.require_current() {
            return rollback_error(host, &committed, &error);
        }
        let node = match read_current_node(host, &write.candidate) {
            Ok(node) => node,
            Err(error) => return rollback_error(host, &committed, &error.to_string()),
        };
        let mut current = [0_u8; 8];
        current.copy_from_slice(&node[..8]);
        if current != write.original {
            return rollback_error(
                host,
                &committed,
                "GC value changed before the transaction committed",
            );
        }
        if let Err(error) =
            host.target
                .process
                .check_private_data(write.candidate.value_address, 8, true)
        {
            return rollback_error(host, &committed, &error);
        }
        if let Err(error) = host
            .target
            .process
            .write_private_data(write.candidate.value_address, &write.changed)
        {
            return rollback_error(host, &committed, &format!("Lua GC write failed: {error}"));
        }
        committed.push(write.clone());
        let observed =
            match read_array::<8>(host.target.process.as_ref(), write.candidate.value_address) {
                Ok(observed) => observed,
                Err(error) => return rollback_error(host, &committed, &error.to_string()),
            };
        if observed != write.changed {
            return rollback_error(host, &committed, "Lua GC write did not persist");
        }
    }

    Ok(())
}

fn rollback_error<T>(host: &LuaVmHost, committed: &[GcWrite], reason: &str) -> mlua::Result<T> {
    let mut rollback_failures = Vec::new();
    for write in committed.iter().rev() {
        let result = (|| -> Result<(), String> {
            host.target.require_current()?;
            let node =
                read_current_node(host, &write.candidate).map_err(|error| error.to_string())?;
            let mut current = [0_u8; 8];
            current.copy_from_slice(&node[..8]);
            if current != write.changed {
                return Err("value changed after the write".to_string());
            }
            host.target
                .process
                .write_private_data(write.candidate.value_address, &write.original)?;
            let observed =
                read_array::<8>(host.target.process.as_ref(), write.candidate.value_address)
                    .map_err(|error| error.to_string())?;
            if observed != write.original {
                return Err("restored value did not persist".to_string());
            }
            Ok(())
        })();
        if let Err(error) = result {
            rollback_failures.push(format!("{}: {error}", write.candidate.key));
        }
    }
    if rollback_failures.is_empty() {
        Err(lua_error(format!(
            "{reason}; completed writes were rolled back"
        )))
    } else {
        Err(lua_error(format!(
            "{reason}; rollback failed for {}",
            rollback_failures.join(", ")
        )))
    }
}

fn read_current_node(host: &LuaVmHost, candidate: &GcCandidate) -> mlua::Result<[u8; 32]> {
    if candidate.value_address & 0x7 != 0 || !canonical(candidate.key_address) {
        return Err(lua_error("GC cache address is invalid"));
    }
    let node = read_array::<32>(host.target.process.as_ref(), candidate.value_address)
        .map_err(lua_error)?;
    if node[offsets::universal_runtime::lua_gc::__node_key_tag_next] & 0x0f != __lua_string
        || read_usize_from(&node, offsets::universal_runtime::lua_gc::__node_key)
            != candidate.key_address
        || read_tstring(host.target.process.as_ref(), candidate.key_address)
            .ok()
            .as_deref()
            != Some(candidate.key.as_str())
    {
        return Err(lua_error(
            "GC cache key moved or was released; call refreshgc(cache)",
        ));
    }

    Ok(node)
}

fn tag_name(tag: u8) -> &'static str {
    match tag {
        __lua_nil => "nil",
        __lua_boolean => "boolean",
        __lua_light_userdata => "userdata",
        __lua_number => "number",
        __lua_integer => "integer",
        __lua_vector => "vector",
        __lua_string => "string",
        __lua_table => "table",
        __lua_function => "function",
        __lua_userdata => "userdata",
        __lua_thread => "thread",
        __lua_buffer => "buffer",
        __lua_class => "class",
        __lua_object => "object",
        _ => "unknown",
    }
}

fn valid_object_mark(mark: u8) -> bool {
    mark != 0 && mark & 0xf0 == 0
}

fn canonical(address: usize) -> bool {
    (0x1_0000..=0x0000_7fff_ffff_ffff).contains(&address) && address & 0x7 == 0
}

fn checked_add(address: usize, offset: usize) -> mlua::Result<usize> {
    address
        .checked_add(offset)
        .ok_or_else(|| lua_error("Lua GC address overflow"))
}

fn address_integer(address: usize) -> mlua::Result<i64> {
    i64::try_from(address).map_err(lua_error)
}

fn parse_address_integer(address: i64) -> mlua::Result<usize> {
    usize::try_from(address)
        .ok()
        .filter(|address| canonical(*address))
        .ok_or_else(|| lua_error("GC cache address is invalid"))
}

fn read_bytes(
    process: &dyn LuaVmProcess,
    address: usize,
    length: usize,
) -> Result<Vec<u8>, ProcessError> {
    let mut bytes = vec![0_u8; length];
    process.read_bytes(address, &mut bytes)?;

    Ok(bytes)
}

fn read_array<const N: usize>(
    process: &dyn LuaVmProcess,
    address: usize,
) -> Result<[u8; N], ProcessError> {
    let mut bytes = [0_u8; N];
    process.read_bytes(address, &mut bytes)?;

    Ok(bytes)
}

fn read_usize(process: &dyn LuaVmProcess, address: usize) -> mlua::Result<usize> {
    read_array::<8>(process, address)
        .map(|bytes| usize::from_le_bytes(bytes))
        .map_err(lua_error)
}

fn read_u64(process: &dyn LuaVmProcess, address: usize) -> mlua::Result<u64> {
    read_array::<8>(process, address)
        .map(u64::from_le_bytes)
        .map_err(lua_error)
}

fn read_usize_from(bytes: &[u8], offset: usize) -> usize {
    usize::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap())
}

fn read_u32_from(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

fn read_i32_from(bytes: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_pointer_decode_uses_both_address_relative_halves() {
        let slot = 0x0000_01ef_1234_5678_usize;
        let state = 0x0000_0260_89ab_cdf0_usize;
        let low = slot as u32;
        let mut encoded = [0_u8; 8];
        encoded[..4].copy_from_slice(&low.wrapping_sub(state as u32).to_le_bytes());
        encoded[4..].copy_from_slice(&low.wrapping_sub((state as u64 >> 32) as u32).to_le_bytes());

        assert_eq!(decode_state_pointer(slot, encoded), state);
    }

    #[test]
    fn table_parser_accepts_the_verified_shuffled_layout() {
        let mut table = [0_u8; 48];
        table[0] = 1;
        table[offsets::universal_runtime::lua_gc::__object_type] = __lua_table;
        table[offsets::universal_runtime::lua_gc::__table_node_mask] = 7;
        table[offsets::universal_runtime::lua_gc::__table_lsize_node] = 3;
        table[offsets::universal_runtime::lua_gc::__table_node
            ..offsets::universal_runtime::lua_gc::__table_node + 8]
            .copy_from_slice(&0x0000_0260_1234_5000_usize.to_le_bytes());

        let parsed = parse_table(0x0000_0260_1234_0000, &table).unwrap();
        assert_eq!(parsed.node_count, 8);
        assert_eq!(parsed.node, 0x0000_0260_1234_5000);

        table[offsets::universal_runtime::lua_gc::__table_node_mask] = 3;
        assert!(parse_table(0x0000_0260_1234_0000, &table).is_none());
    }

    #[test]
    fn scalar_encoder_preserves_boolean_payload_padding() {
        let original = [9, 8, 7, 6, 5, 4, 3, 2];
        let changed = encode_value(&GcInput::Boolean(true), __lua_boolean, original)
            .unwrap()
            .unwrap();

        assert_eq!(&changed[..4], &1_i32.to_le_bytes());
        assert_eq!(&changed[4..], &original[4..]);
        assert!(
            encode_value(&GcInput::Boolean(true), __lua_number, original)
                .unwrap()
                .is_none()
        );
    }
}
