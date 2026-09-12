use super::*;

pub(super) fn install_globals(
    lua: &Lua,
    globals: &mlua::Table,
    host: LuaVmHost,
) -> mlua::Result<()> {
    let loadstring =
        lua.create_function(|lua, (source, chunk_name): (LuaString, Option<String>)| {
            let source = source.as_bytes();
            if source.len() > __source_limit {
                return Ok(MultiValue::from_vec(vec![
                    Value::Nil,
                    Value::String(lua.create_string(format!(
                        "loadstring source exceeds {__source_limit} bytes"
                    ))?),
                ]));
            }
            match lua
                .load(source.as_ref())
                .set_name(chunk_name.as_deref().unwrap_or("loadstring"))
                .set_mode(ChunkMode::Text)
                .into_function()
            {
                Ok(function) => Ok(MultiValue::from_vec(vec![Value::Function(function)])),
                Err(error) => Ok(MultiValue::from_vec(vec![
                    Value::Nil,
                    Value::String(lua.create_string(error.to_string())?),
                ])),
            }
        })?;
    globals.set("loadstring", loadstring.clone())?;
    globals.set("load", loadstring)?;

    let identify = lua.create_function(|_, ()| Ok(("A7OMIC", "External LuaVM 0.1")))?;
    globals.set("identifyexecutor", identify.clone())?;
    globals.set("getexecutorname", identify)?;
    globals.set(
        "getexecutorcapabilities",
        lua.create_function(|lua, ()| capabilities_table(lua))?,
    )?;

    globals.set(
        "base64encode",
        lua.create_function(|_, value: LuaString| {
            Ok(base64::engine::general_purpose::STANDARD.encode(value.as_bytes()))
        })?,
    )?;
    globals.set(
        "base64decode",
        lua.create_function(|lua, value: LuaString| {
            let decoded = base64::engine::general_purpose::STANDARD
                .decode(value.as_bytes())
                .map_err(lua_error)?;
            lua.create_string(decoded)
        })?,
    )?;

    let projection = host.clone();
    globals.set(
        "WorldToScreen",
        lua.create_function(move |_, position: UserDataRef<LuaVector3>| {
            projection.world_to_screen(*position)
        })?,
    )?;
    let foreground = host.clone();
    globals.set(
        "isrbxactive",
        lua.create_function(move |_, ()| {
            foreground.check()?;
            Ok(foreground.target.process.foreground())
        })?,
    )?;
    let base = host.clone();
    globals.set(
        "getbase",
        lua.create_function(move |_, ()| {
            base.check()?;
            i64::try_from(base.target.process.module_base()).map_err(lua_error)
        })?,
    )?;
    let version = host.clone();
    globals.set(
        "getrbxversion",
        lua.create_function(move |_, ()| {
            version.check()?;
            Ok(version.target.process.client_version().to_string())
        })?,
    )?;
    let hardware = host.clone();
    globals.set(
        "gethwid",
        lua.create_function(move |_, ()| {
            hardware.check()?;
            hardware
                .target
                .process
                .device_id()
                .ok_or_else(|| lua_error("authenticated device identity is unavailable"))
        })?,
    )?;
    let game_name = host.clone();
    let name = lua.create_function(move |_, ()| {
        game_name
            .instance(game_name.target.addresses.data_model)
            .name()
    })?;
    globals.set("getgamename", name.clone())?;
    globals.set("getgetname", name)?;

    globals.set(
        "tick",
        lua.create_function(|_, ()| Ok(crate::shared::time::started().elapsed().as_secs_f64()))?,
    )?;
    globals.set(
        "typeof",
        lua.create_function(|_, value: Value| {
            let name = match &value {
                Value::UserData(value) if value.is::<LuaVector2>() => "Vector2",
                Value::UserData(value) if value.is::<LuaVector3>() => "Vector3",
                Value::UserData(value) if value.is::<LuaCFrame>() => "CFrame",
                Value::UserData(value) if value.is::<LuaRay>() => "Ray",
                Value::UserData(value) if value.is::<LuaUDim>() => "UDim",
                Value::UserData(value) if value.is::<LuaUDim2>() => "UDim2",
                Value::UserData(value) if value.is::<LuaColor3>() => "Color3",
                Value::UserData(value) if value.is::<LuaInstance>() => "Instance",
                Value::UserData(value) if value.is::<LuaDrawingObject>() => "DrawingObject",
                Value::UserData(value) if value.is::<LuaMouse>() => "Mouse",
                Value::UserData(value) if value.is::<LuaRaycastParams>() => "RaycastParams",
                Value::UserData(value) if value.is::<LuaRaycastResult>() => "RaycastResult",
                Value::UserData(value) if value.is::<LuaRaycastFilterType>() => "EnumItem",
                _ => value.type_name(),
            };

            Ok(name)
        })?,
    )?;
    globals.set("getgenv", lua.create_function(|lua, ()| Ok(lua.globals()))?)?;
    globals.set(
        "getfenv",
        lua.create_function(|lua, value: Value| match value {
            Value::Nil | Value::Integer(0) | Value::Integer(1) => Ok(lua.globals()),
            Value::Function(function) => {
                Ok(function.environment().unwrap_or_else(|| lua.globals()))
            }
            _ => Err(lua_error(
                "external LuaVM getfenv expects a function or stack level 0",
            )),
        })?,
    )?;
    globals.set(
        "setfenv",
        lua.create_function(
            |_, (function, environment): (mlua::Function, mlua::Table)| {
                function.set_environment(environment)?;
                Ok(function)
            },
        )?,
    )?;
    let ping = host.clone();
    globals.set(
        "GetPingValue",
        lua.create_function(move |_, ()| ping.ping_ms())?,
    )?;

    let scripts = host.clone();
    globals.set(
        "getscripts",
        lua.create_function(move |lua, ()| instance_table(lua, scripts.scripts()?))?,
    )?;
    let bytecode = host.clone();
    globals.set(
        "getscriptbytecode",
        lua.create_function(move |lua, script: UserDataRef<LuaInstance>| {
            let bytecode = bytecode.bytecode(script.address)?;
            lua.create_string(&bytecode.bytes)
        })?,
    )?;
    let hash = host.clone();
    globals.set(
        "getscripthash",
        lua.create_function(move |_, script: UserDataRef<LuaInstance>| {
            let bytecode = hash.bytecode(script.address)?;
            Ok(luau_decompiler::fnv1a64_decimal(&bytecode.bytes))
        })?,
    )?;
    globals.set(
        "decompile",
        lua.create_function(move |_, script: UserDataRef<LuaInstance>| {
            host.decompile(script.address)
        })?,
    )?;

    Ok(())
}

fn capabilities_table(lua: &Lua) -> mlua::Result<mlua::Table> {
    let table = lua.create_table()?;
    table.set("mode", "external_emulation")?;
    table.set("sandboxed", true)?;
    table.set("targetBound", true)?;
    table.set("readOnly", false)?;
    table.set("rawMemory", true)?;
    table.set("rawMemoryRead", true)?;
    table.set("rawMemoryWrite", true)?;
    table.set("instanceWrites", true)?;
    table.set("propertyWrites", true)?;
    table.set(
        "attributeWrites",
        "version_gated_existing_bool_number_string_in_place",
    )?;
    table.set("stringWrites", "existing_capacity_only")?;
    table.set("input", true)?;
    table.set("clipboard", true)?;
    table.set("notifications", true)?;
    table.set("http", true)?;
    table.set("drawing", true)?;
    table.set("drawingImages", true)?;
    table.set("drawingRoundedImages", true)?;
    table.set("drawingFontModel", "native_aliases")?;
    table.set("drawingObjectLimit", 256)?;
    table.set("signals", true)?;
    table.set("signalModel", "external_key_state_poll")?;
    table.set("scheduler", true)?;
    table.set("schedulerModel", "display_frame_cooperative")?;
    table.set("runService", true)?;
    table.set("runServiceModel", "external_display_frame")?;
    table.set("scriptBytecode", true)?;
    table.set("decompile", true)?;
    table.set("decompiler", luau_core::ATTRIBUTION)?;
    table.set("workspaceFiles", true)?;
    table.set("workspaceModules", true)?;
    table.set("fastFlags", "verified_version_scalar_live")?;
    table.set("workspaceRaycast", true)?;
    table.set("raycastGeometry", "bounded_basepart_obb_no_terrain")?;
    table.set("modelExtents", true)?;
    table.set("modelExtentsAlignment", "primary_part_or_world_axes")?;
    table.set("json", true)?;

    Ok(table)
}
