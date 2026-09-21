use super::*;

pub(super) fn install_console(
    lua: &Lua,
    globals: &mlua::Table,
    output: OutputSink,
) -> mlua::Result<()> {
    let info = Arc::clone(&output);
    let print = lua.create_function(move |lua, values: Variadic<Value>| {
        info(ExternalLuaVmOutputLevel::Info, values_to_text(lua, values)?);
        Ok(())
    })?;
    globals.set("print", print.clone())?;
    globals.set("printl", print)?;

    let warning = Arc::clone(&output);
    globals.set(
        "warn",
        lua.create_function(move |lua, values: Variadic<Value>| {
            warning(
                ExternalLuaVmOutputLevel::Warning,
                values_to_text(lua, values)?,
            );
            Ok(())
        })?,
    )?;

    let error_line = Arc::clone(&output);
    globals.set(
        "errorl",
        lua.create_function(move |lua, values: Variadic<Value>| {
            error_line(
                ExternalLuaVmOutputLevel::Error,
                values_to_text(lua, values)?,
            );
            Ok(())
        })?,
    )?;

    globals.set(
        "error",
        lua.create_function(move |lua, values: Variadic<Value>| {
            let message = values_to_text(lua, values)?;
            output(ExternalLuaVmOutputLevel::Error, message.clone());
            Err::<(), _>(LuaError::RuntimeError(message))
        })?,
    )?;

    Ok(())
}

fn values_to_text(lua: &Lua, values: Variadic<Value>) -> mlua::Result<String> {
    let tostring = lua.globals().get::<mlua::Function>("tostring")?;
    let mut output = Vec::with_capacity(values.len());
    for value in values {
        output.push(tostring.call::<String>(value)?);
    }

    Ok(output.join("\t"))
}
