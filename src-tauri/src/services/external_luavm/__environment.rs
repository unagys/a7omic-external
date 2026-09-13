use super::*;

pub(super) fn install_environment(
    lua: &Lua,
    host: LuaVmHost,
    output: OutputSink,
) -> mlua::Result<()> {
    let globals = lua.globals();
    // the sandbox keeps the base globals readonly, but each run owns this table.
    globals.set("_G", globals.clone())?;
    for (name, functions) in [
        ("os", &["clock", "date", "difftime", "time"][..]),
        ("debug", &["info", "traceback"][..]),
    ] {
        let source: mlua::Table = globals.get(name)?;
        let library = lua.create_table()?;
        for function in functions {
            library.set(*function, source.get::<mlua::Function>(*function)?)?;
        }
        library.set_readonly(true);
        globals.set(name, library)?;
    }
    for name in ["dofile", "loadfile", "require", "io", "package"] {
        globals.set(name, Value::Nil)?;
    }

    install_data_types(lua, &globals)?;
    install_raycast(lua, &globals)?;
    install_drawing(lua, &globals, host.clone())?;
    install_console(lua, &globals, output.clone())?;
    install_clipboard(lua, &globals, host.clone())?;
    install_notification(lua, &globals, host.clone())?;
    install_globals(lua, &globals, host.clone())?;
    install_gc(lua, &globals, host.clone())?;
    install_scheduler(lua, &globals, host.clone(), output)?;
    install_input(lua, &globals, host.clone())?;
    install_fastflags(lua, &globals, host.clone())?;
    install_filesystem(lua, &globals, host.clone())?;
    install_http(lua, &globals, host.clone())?;
    install_json(lua, &globals)?;
    install_memory(lua, &globals, host.clone())?;
    install_ui(lua, &globals, &host.ui)?;

    let game = host.instance(host.target.addresses.data_model);
    let workspace = host.instance(host.target.addresses.workspace);
    globals.set("game", game.clone())?;
    globals.set("Game", game)?;
    globals.set("workspace", workspace.clone())?;
    globals.set("Workspace", workspace)?;

    Ok(())
}
