use super::scan::{canonical, checked_add, read_array, read_i32_from, read_u64, read_usize, read_usize_from, scan_state};
use super::*;
use std::collections::BTreeMap;

pub(super) fn scan_gc(host: &LuaVmHost, names: &[String]) -> mlua::Result<GcScan> {

    ensure_layout(host)?;
    let script_context = find_script_context(host)?;
    let states = collect_states(host, script_context)?;
    if states.is_empty() {
        return Err(lua_error("Roblox game Lua states are unavailable"));
    }

    let mut scan = GcScan { vm_count: states.len(), ..Default::default() };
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
    let data_model = Instance::new(host.target.process.as_ref(), host.target.addresses.data_model);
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
        offsets::universal_runtime::lua_gc::state_primary,
        offsets::universal_runtime::lua_gc::state_alternate,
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

pub(super) fn decode_state_pointer(slot: usize, encoded: [u8; 8]) -> usize {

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
    if header[offsets::universal_runtime::lua_gc::object_type] != __lua_thread {
        return Ok(None);
    }
    let global = read_usize_from(&header, offsets::universal_runtime::lua_gc::state_global);
    let base = read_usize_from(&header, offsets::universal_runtime::lua_gc::state_base);
    let top = read_usize_from(&header, offsets::universal_runtime::lua_gc::state_top);
    if !canonical(global)
        || !canonical(base)
        || !canonical(top)
        || top < base
        || top.saturating_sub(base) > __gc_state_stack_limit
    {
        return Ok(None);
    }
    let global_span = offsets::universal_runtime::lua_gc::global_all_gc_pages
        .checked_add(std::mem::size_of::<usize>())
        .ok_or_else(|| lua_error("Lua GC global-state span overflow"))?;
    if process.check_private_data(global, global_span, false).is_err() {
        return Ok(None);
    }
    let gc_state = read_array::<1>(process, checked_add(global, offsets::universal_runtime::lua_gc::global_gc_state)?)
        .map_err(lua_error)?[0];
    let total_bytes = read_u64(process, checked_add(global, offsets::universal_runtime::lua_gc::global_total_bytes)?)?;
    if gc_state > 8 || !(1_024..=__gc_total_bytes_limit).contains(&total_bytes) {
        return Ok(None);
    }

    Ok(Some(GcState { address, global, total_bytes }))

}

fn collect_pages(host: &LuaVmHost, state: GcState) -> mlua::Result<Vec<GcPage>> {

    let process = host.target.process.as_ref();
    let head_address = checked_add(state.global, offsets::universal_runtime::lua_gc::global_all_gc_pages)?;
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
            let next = read_usize_from(&header, offsets::universal_runtime::lua_gc::page_next_all);
            if let Some(page) = page_header(current, &header) {
                if process.check_private_data(page.address, page.size, false).is_ok() {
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

    let size = read_i32_from(header, offsets::universal_runtime::lua_gc::page_size);
    let block_size = read_i32_from(header, offsets::universal_runtime::lua_gc::page_block_size);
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

    Some(GcPage { address, size, block_size })

}
