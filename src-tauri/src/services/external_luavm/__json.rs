use std::collections::HashSet;

use super::*;

const __json_bytes_limit: usize = 1 * 1_024 * 1_024;
const __json_node_limit: usize = 8_192;
const __json_depth_limit: usize = 64;

pub(super) fn install_json(lua: &Lua, globals: &mlua::Table) -> mlua::Result<()> {
    globals.set(
        "JSONEncode",
        lua.create_function(|_, value: Value| json_encode(value))?,
    )?;
    globals.set(
        "JSONDecode",
        lua.create_function(|lua, value: LuaString| json_decode(lua, value))?,
    )?;

    Ok(())
}

pub(super) fn json_encode(value: Value) -> mlua::Result<String> {
    let mut state = JsonState::default();
    let value = lua_to_json(value, 0, &mut state)?;
    let encoded = serde_json::to_string(&value).map_err(lua_error)?;
    if encoded.len() > __json_bytes_limit {
        return Err(lua_error(format!(
            "external LuaVM JSON exceeds {__json_bytes_limit} bytes"
        )));
    }

    Ok(encoded)
}

pub(super) fn json_decode(lua: &Lua, value: LuaString) -> mlua::Result<Value> {
    if value.as_bytes().len() > __json_bytes_limit {
        return Err(lua_error(format!(
            "external LuaVM JSON exceeds {__json_bytes_limit} bytes"
        )));
    }
    let parsed: serde_json::Value = serde_json::from_slice(value.as_bytes().as_ref())
        .map_err(|error| lua_error(format!("invalid JSON: {error}")))?;
    let mut nodes = 0;
    json_to_lua(lua, parsed, 0, &mut nodes)
}

#[derive(Default)]
struct JsonState {
    nodes: usize,
    active: HashSet<usize>,
}

fn lua_to_json(
    value: Value,
    depth: usize,
    state: &mut JsonState,
) -> mlua::Result<serde_json::Value> {
    count_node(depth, &mut state.nodes)?;
    match value {
        Value::Nil => Ok(serde_json::Value::Null),
        Value::Boolean(value) => Ok(serde_json::Value::Bool(value)),
        Value::Integer(value) => Ok(serde_json::Value::Number(value.into())),
        Value::Number(value) => serde_json::Number::from_f64(value)
            .map(serde_json::Value::Number)
            .ok_or_else(|| lua_error("external LuaVM JSON cannot encode NaN or infinity")),
        Value::String(value) => value
            .to_str()
            .map(|value| serde_json::Value::String(value.to_string()))
            .map_err(lua_error),
        Value::Table(table) => table_to_json(table, depth, state),
        value => Err(lua_error(format!(
            "external LuaVM JSON cannot encode {}",
            value.type_name()
        ))),
    }
}

fn table_to_json(
    table: mlua::Table,
    depth: usize,
    state: &mut JsonState,
) -> mlua::Result<serde_json::Value> {
    let pointer = table.to_pointer() as usize;
    if !state.active.insert(pointer) {
        return Err(lua_error("external LuaVM JSON cannot encode cyclic tables"));
    }
    let mut pairs = Vec::new();
    for pair in table.pairs::<Value, Value>() {
        let (key, value) = pair?;
        pairs.push((key, value));
        if pairs.len() > __json_node_limit {
            state.active.remove(&pointer);
            return Err(lua_error(format!(
                "external LuaVM JSON exceeds {__json_node_limit} nodes"
            )));
        }
    }
    let array_len = table.raw_len();
    let is_array = !pairs.is_empty()
        && pairs.len() == array_len
        && pairs.iter().all(|(key, _)| {
            matches!(key, Value::Integer(index) if *index > 0 && *index as usize <= array_len)
        });
    let result = if is_array {
        let mut entries = pairs
            .into_iter()
            .map(|(key, value)| {
                let Value::Integer(index) = key else {
                    unreachable!();
                };
                Ok((index as usize, lua_to_json(value, depth + 1, state)?))
            })
            .collect::<mlua::Result<Vec<_>>>()?;
        entries.sort_unstable_by_key(|(index, _)| *index);
        serde_json::Value::Array(entries.into_iter().map(|(_, value)| value).collect())
    } else {
        let mut object = serde_json::Map::new();
        for (key, value) in pairs {
            let Value::String(key) = key else {
                state.active.remove(&pointer);
                return Err(lua_error("external LuaVM JSON object keys must be strings"));
            };
            let key = key.to_str().map_err(lua_error)?.to_string();
            object.insert(key, lua_to_json(value, depth + 1, state)?);
        }
        serde_json::Value::Object(object)
    };
    state.active.remove(&pointer);

    Ok(result)
}

fn json_to_lua(
    lua: &Lua,
    value: serde_json::Value,
    depth: usize,
    nodes: &mut usize,
) -> mlua::Result<Value> {
    count_node(depth, nodes)?;
    Ok(match value {
        serde_json::Value::Null => Value::Nil,
        serde_json::Value::Bool(value) => Value::Boolean(value),
        serde_json::Value::Number(value) => {
            if let Some(value) = value.as_i64() {
                Value::Integer(value)
            } else {
                Value::Number(
                    value
                        .as_f64()
                        .ok_or_else(|| lua_error("external LuaVM JSON number is invalid"))?,
                )
            }
        }
        serde_json::Value::String(value) => Value::String(lua.create_string(value)?),
        serde_json::Value::Array(values) => {
            let table = lua.create_table_with_capacity(values.len(), 0)?;
            for (index, value) in values.into_iter().enumerate() {
                table.raw_set(index + 1, json_to_lua(lua, value, depth + 1, nodes)?)?;
            }
            Value::Table(table)
        }
        serde_json::Value::Object(values) => {
            let table = lua.create_table_with_capacity(0, values.len())?;
            for (key, value) in values {
                table.raw_set(key, json_to_lua(lua, value, depth + 1, nodes)?)?;
            }
            Value::Table(table)
        }
    })
}

fn count_node(depth: usize, nodes: &mut usize) -> mlua::Result<()> {
    if depth > __json_depth_limit {
        return Err(lua_error(format!(
            "external LuaVM JSON exceeds {__json_depth_limit} levels"
        )));
    }
    *nodes = nodes.saturating_add(1);
    if *nodes > __json_node_limit {
        return Err(lua_error(format!(
            "external LuaVM JSON exceeds {__json_node_limit} nodes"
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_round_trip_preserves_nested_luau_values() {
        let lua = Lua::new();
        let value: Value = lua
            .load("return {name = 'a7omic', enabled = true, values = {1, 2, 3}}")
            .eval()
            .unwrap();
        let encoded = json_encode(value).unwrap();
        let decoded = json_decode(&lua, lua.create_string(&encoded).unwrap()).unwrap();
        let Value::Table(decoded) = decoded else {
            panic!("decoded JSON must be a table");
        };

        assert_eq!(decoded.get::<String>("name").unwrap(), "a7omic");
        assert!(decoded.get::<bool>("enabled").unwrap());
        assert_eq!(decoded.get::<mlua::Table>("values").unwrap().raw_len(), 3);
    }

    #[test]
    fn json_rejects_cycles_and_non_finite_numbers() {
        let lua = Lua::new();
        let cyclic = lua.create_table().unwrap();
        cyclic.set("self", cyclic.clone()).unwrap();
        assert!(json_encode(Value::Table(cyclic)).is_err());
        assert!(json_encode(Value::Number(f64::NAN)).is_err());
    }
}
