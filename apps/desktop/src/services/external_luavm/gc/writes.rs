use super::scan::{canonical, read_array, read_i32_from, read_tstring, read_usize_from};
use super::*;
use std::collections::{BTreeMap, HashMap};

pub(super) fn apply_patches(host: &LuaVmHost, candidates: &[GcCandidate], patches: &[GcPatch]) -> mlua::Result<usize> {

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

fn prepare_write(host: &LuaVmHost, candidate: &GcCandidate, value: &GcInput) -> mlua::Result<Option<GcWrite>> {

    let node = read_current_node(host, candidate)?;
    let tag = (read_i32_from(&node, offsets::universal_runtime::lua_gc::tvalue_tag) & 0x0f) as u8;
    if tag != candidate.tag {
        return Err(lua_error("GC cache value type changed; call refreshgc(cache) before applygc"));
    }
    let mut original = [0_u8; 8];
    original.copy_from_slice(&node[..8]);
    let Some(changed) = encode_value(value, tag, original)? else {
        return Ok(None);
    };

    Ok(Some(GcWrite { candidate: candidate.clone(), original, changed }))

}

pub(super) fn encode_value(value: &GcInput, tag: u8, original: [u8; 8]) -> mlua::Result<Option<[u8; 8]>> {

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
            return rollback_error(host, &committed, "GC value changed before the transaction committed");
        }
        if let Err(error) = host.target.process.check_private_data(write.candidate.value_address, 8, true) {
            return rollback_error(host, &committed, &error);
        }
        if let Err(error) = host.target.process.write_private_data(write.candidate.value_address, &write.changed) {
            return rollback_error(host, &committed, &format!("Lua GC write failed: {error}"));
        }
        committed.push(write.clone());
        let observed = match read_array::<8>(host.target.process.as_ref(), write.candidate.value_address) {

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
            let node = read_current_node(host, &write.candidate).map_err(|error| error.to_string())?;
            let mut current = [0_u8; 8];
            current.copy_from_slice(&node[..8]);
            if current != write.changed {
                return Err("value changed after the write".to_string());
            }
            host.target.process.write_private_data(write.candidate.value_address, &write.original)?;
            let observed = read_array::<8>(host.target.process.as_ref(), write.candidate.value_address)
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
    let node = read_array::<32>(host.target.process.as_ref(), candidate.value_address).map_err(lua_error)?;
    if node[offsets::universal_runtime::lua_gc::node_key_tag_next] & 0x0f != __lua_string
        || read_usize_from(&node, offsets::universal_runtime::lua_gc::node_key) != candidate.key_address
        || read_tstring(host.target.process.as_ref(), candidate.key_address).ok().as_deref()
            != Some(candidate.key.as_str())
    {
        return Err(lua_error("GC cache key moved or was released; call refreshgc(cache)"));
    }

    Ok(node)

}
