use super::scan::canonical;
use super::*;

pub(super) fn create_cache(lua: &Lua, host: &LuaVmHost, names: &[String], scan: GcScan) -> mlua::Result<mlua::Table> {

    let cache = lua.create_table()?;
    fill_cache(lua, host, &cache, names, scan)?;

    Ok(cache)

}

pub(super) fn fill_cache(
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
        GcValue::Vector(value) => row.set("value", LuaVector3 { x: value[0], y: value[1], z: value[2] }),
        GcValue::Text(value) => row.set("value", value),
        GcValue::Address(value) => row.set("value", address_integer(value)?),

    }

}

pub(super) fn require_cache(host: &LuaVmHost, cache: &mlua::Table) -> mlua::Result<()> {

    ensure_layout(host)?;
    let generation = cache
        .get::<Option<String>>(__cache_generation)?
        .ok_or_else(|| lua_error("GC cache metadata is missing"))?;
    if generation != host.target.generation {
        return Err(lua_error("GC cache belongs to a different Roblox target"));
    }

    Ok(())

}

pub(super) fn cached_candidates(cache: &mlua::Table, patches: &[GcPatch]) -> mlua::Result<Vec<GcCandidate>> {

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

fn address_integer(address: usize) -> mlua::Result<i64> {

    i64::try_from(address).map_err(lua_error)

}

fn parse_address_integer(address: i64) -> mlua::Result<usize> {

    usize::try_from(address)
        .ok()
        .filter(|address| canonical(*address))
        .ok_or_else(|| lua_error("GC cache address is invalid"))

}
