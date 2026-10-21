use super::*;

use cache::{cached_candidates, create_cache, fill_cache, require_cache};
use state::scan_gc;
use writes::apply_patches;

#[cfg(test)]
use scan::parse_table;
#[cfg(test)]
use state::decode_state_pointer;
#[cfg(test)]
use writes::encode_value;

#[path = "gc/cache.rs"]
mod cache;
#[path = "gc/scan.rs"]
mod scan;
#[path = "gc/state.rs"]
mod state;
#[path = "gc/writes.rs"]
mod writes;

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
                return Err(lua_error("setgc scan exceeded its result limit; narrow the requested keys"));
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
                return Err(lua_error("applygc cache is truncated; refresh with narrower keys"));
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
    if process.client_version() != offsets::universal_runtime::client_version {
        return Err(lua_error(format!(
            "Lua GC layout targets {}, attached target is {}",
            offsets::universal_runtime::client_version,
            process.client_version()
        )));
    }
    if process.executable_sha256() != offsets::universal_runtime::executable_sha256 {
        return Err(lua_error("Lua GC layout does not match the attached Roblox executable"));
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
        _ => Err(lua_error("GC writes accept only number, integer, or boolean values")),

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
        patches.push(GcPatch { keys: vec![key], value: parse_input(&value)? });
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
        return Err(lua_error("setgc expects (key, value), ({keys}, value), or a key/value mapping"));
    }

    Ok(vec![GcPatch {
        keys: parse_names(arguments[0].clone())?,
        value: parse_input(&arguments[1])?,
    }])

}

fn parse_apply_arguments(arguments: &[Value]) -> mlua::Result<(mlua::Table, Vec<GcPatch>)> {

    let Some(Value::Table(cache)) = arguments.first() else {
        return Err(lua_error("applygc expects a getgc cache as its first argument"));
    };
    let patches = if arguments.len() == 2 {

        let Value::Table(mapping) = &arguments[1] else {
            return Err(lua_error("applygc expects (cache, key, value) or (cache, mapping)"));
        };
        parse_mapping(mapping)?

    } else if arguments.len() == 3 {
        vec![GcPatch {
            keys: parse_names(arguments[1].clone())?,
            value: parse_input(&arguments[2])?,
        }]
    } else {
        return Err(lua_error("applygc expects (cache, key, value) or (cache, mapping)"));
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

#[cfg(test)]
#[path = "../../../tests/unit/services/external_luavm/gc/inline_tests.rs"]
mod tests;
