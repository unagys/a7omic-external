use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

use super::*;

const __mouse_move_limit: f64 = 32_768.0;
const __scroll_limit: f64 = 32_767.0;

pub(super) fn install_input_enums(lua: &Lua, globals: &mlua::Table) -> mlua::Result<()> {
    let enums = match globals.get::<Value>("Enum")? {
        Value::Table(table) => table,
        Value::Nil => lua.create_table()?,
        _ => return Err(lua_error("Enum global is not a table")),
    };
    let keys = lua.create_table()?;
    for key in b'A'..=b'Z' {
        keys.set(char::from(key).to_string(), key)?;
    }
    for (index, name) in [
        "Zero", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine",
    ]
    .into_iter()
    .enumerate()
    {
        keys.set(name, 0x30 + index)?;
        keys.set(format!("Keypad{index}"), 0x60 + index)?;
    }
    for index in 1..=24 {
        keys.set(format!("F{index}"), 0x6f + index)?;
    }
    for (name, key) in [
        ("Unknown", 0),
        ("MouseButton1", 1),
        ("MouseButton2", 2),
        ("MouseButton3", 4),
        ("MouseButton4", 5),
        ("MouseButton5", 6),
        ("Backspace", 0x08),
        ("Tab", 0x09),
        ("Return", 0x0d),
        ("Enter", 0x0d),
        ("Shift", 0x10),
        ("Control", 0x11),
        ("Alt", 0x12),
        ("Pause", 0x13),
        ("CapsLock", 0x14),
        ("Escape", 0x1b),
        ("Space", 0x20),
        ("PageUp", 0x21),
        ("PageDown", 0x22),
        ("End", 0x23),
        ("Home", 0x24),
        ("Left", 0x25),
        ("Up", 0x26),
        ("Right", 0x27),
        ("Down", 0x28),
        ("Print", 0x2c),
        ("Insert", 0x2d),
        ("Delete", 0x2e),
        ("LeftSuper", 0x5b),
        ("RightSuper", 0x5c),
        ("KeypadMultiply", 0x6a),
        ("KeypadPlus", 0x6b),
        ("KeypadMinus", 0x6d),
        ("KeypadPeriod", 0x6e),
        ("KeypadDivide", 0x6f),
        ("NumLock", 0x90),
        ("ScrollLock", 0x91),
        ("LeftShift", 0xa0),
        ("RightShift", 0xa1),
        ("LeftControl", 0xa2),
        ("RightControl", 0xa3),
        ("LeftAlt", 0xa4),
        ("RightAlt", 0xa5),
    ] {
        keys.set(name, key)?;
    }
    keys.set_readonly(true);
    enums.set("KeyCode", keys)?;
    let types = lua.create_table()?;
    for name in [
        "Keyboard",
        "MouseButton1",
        "MouseButton2",
        "MouseButton3",
        "MouseButton4",
        "MouseButton5",
    ] {
        types.set(name, name)?;
    }
    types.set_readonly(true);
    enums.set("UserInputType", types)?;
    let states = lua.create_table()?;
    for name in ["Begin", "End"] {
        states.set(name, name)?;
    }
    states.set_readonly(true);
    enums.set("UserInputState", states)?;
    globals.set("Enum", enums)?;
    Ok(())
}

pub(super) fn install_input(lua: &Lua, globals: &mlua::Table, host: LuaVmHost) -> mlua::Result<()> {
    let toggle = host.clone();
    globals.set(
        "setrobloxinput",
        lua.create_function(move |_, enabled: bool| {
            toggle.check()?;
            toggle.input_enabled.store(enabled, Ordering::Release);
            if !enabled {
                toggle.release_input().map_err(lua_error)?;
            }
            Ok(())
        })?,
    )?;

    let press = host.clone();
    globals.set(
        "keypress",
        lua.create_function(move |_, key: i64| key_event(&press, key, true).map(|()| true))?,
    )?;
    let release = host.clone();
    globals.set(
        "keyrelease",
        lua.create_function(move |_, key: i64| key_event(&release, key, false).map(|()| true))?,
    )?;
    let key_state = host.clone();
    globals.set(
        "iskeypressed",
        lua.create_function(move |_, key: i64| {
            key_state.check()?;
            let key = virtual_key(key)?;
            if !key_state.target.process.foreground() {
                return Ok(false);
            }
            Ok(unsafe { GetAsyncKeyState(i32::from(key)) } < 0)
        })?,
    )?;

    install_mouse_buttons(lua, globals, host.clone())?;

    let absolute = host.clone();
    globals.set(
        "mousemoveabs",
        lua.create_function(move |_, (x, y): (f64, f64)| move_absolute(&absolute, x, y))?,
    )?;
    let relative = host.clone();
    globals.set(
        "mousemoverel",
        lua.create_function(move |_, (x, y): (f64, f64)| move_relative(&relative, x, y))?,
    )?;
    globals.set(
        "mousescroll",
        lua.create_function(move |_, amount: f64| scroll(&host, amount))?,
    )?;

    Ok(())
}

fn install_mouse_buttons(lua: &Lua, globals: &mlua::Table, host: LuaVmHost) -> mlua::Result<()> {
    for (name, button, pressed) in [
        ("mouse1press", 0, true),
        ("mouse1release", 0, false),
        ("mouse2press", 1, true),
        ("mouse2release", 1, false),
    ] {
        let event = host.clone();
        globals.set(
            name,
            lua.create_function(move |_, ()| mouse_event(&event, button, pressed))?,
        )?;
    }
    for (name, button) in [("mouse1click", 0), ("mouse2click", 1)] {
        let click = host.clone();
        globals.set(
            name,
            lua.create_function(move |_, ()| mouse_click(&click, button))?,
        )?;
    }
    for (name, key) in [("ismouse1pressed", 0x01), ("ismouse2pressed", 0x02)] {
        let state = host.clone();
        globals.set(
            name,
            lua.create_function(move |_, ()| {
                state.check()?;
                if !state.target.process.foreground() {
                    return Ok(false);
                }
                Ok(unsafe { GetAsyncKeyState(key) } < 0)
            })?,
        )?;
    }

    Ok(())
}

fn virtual_key(value: i64) -> mlua::Result<u16> {
    u16::try_from(value)
        .ok()
        .filter(|value| (1..=255).contains(value))
        .ok_or_else(|| lua_error("input keycode must be an integer from 1 through 255"))
}

fn require_enabled(host: &LuaVmHost) -> mlua::Result<()> {
    if !host.input_enabled.load(Ordering::Acquire) {
        return Err(lua_error("Roblox input is disabled for this LuaVM run"));
    }
    Ok(())
}

fn key_event(host: &LuaVmHost, key: i64, pressed: bool) -> mlua::Result<()> {
    host.require_unsafe("input injection")?;
    if pressed {
        require_enabled(host)?;
    }
    let key = physical_key(virtual_key(key)?).map_err(lua_error)?;
    let target = host.target_hwnd()?;
    host.input()?
        .lock()
        .replay(RecordedInput::Key { key, pressed }, target)
        .map_err(lua_error)
}

fn mouse_event(host: &LuaVmHost, button: u8, pressed: bool) -> mlua::Result<()> {
    host.require_unsafe("input injection")?;
    if pressed {
        require_enabled(host)?;
    }
    let target = host.target_hwnd()?;
    host.input()?
        .lock()
        .replay(RecordedInput::Button { button, pressed }, target)
        .map_err(lua_error)
}

fn mouse_click(host: &LuaVmHost, button: u8) -> mlua::Result<()> {
    mouse_event(host, button, true)?;
    if let Err(error) = mouse_event(host, button, false) {
        let _ = host.release_input();
        return Err(error);
    }
    Ok(())
}

fn coordinate(value: f64, limit: f64, name: &str) -> mlua::Result<i32> {
    if !value.is_finite() || value.abs() > limit {
        return Err(lua_error(format!(
            "{name} must be a finite coordinate within {limit}"
        )));
    }
    Ok(value.round() as i32)
}

fn absolute_coordinate(bounds: WindowBounds, x: f64, y: f64) -> mlua::Result<(i32, i32)> {
    let x = coordinate(x, i32::MAX as f64, "mouse x")?;
    let y = coordinate(y, i32::MAX as f64, "mouse y")?;
    if x < 0 || y < 0 || x as u32 >= bounds.width || y as u32 >= bounds.height {
        return Err(lua_error(
            "absolute mouse coordinates must stay inside the Roblox client",
        ));
    }

    let screen_x = bounds
        .x
        .checked_add(x)
        .ok_or_else(|| lua_error("absolute mouse x overflow"))?;
    let screen_y = bounds
        .y
        .checked_add(y)
        .ok_or_else(|| lua_error("absolute mouse y overflow"))?;

    Ok((screen_x, screen_y))
}

fn move_relative(host: &LuaVmHost, x: f64, y: f64) -> mlua::Result<()> {
    host.require_unsafe("input injection")?;
    require_enabled(host)?;
    let target = host.target_hwnd()?;
    let x = coordinate(x, __mouse_move_limit, "mouse x")?;
    let y = coordinate(y, __mouse_move_limit, "mouse y")?;
    host.input()?
        .lock()
        .replay(RecordedInput::Move { x, y }, target)
        .map_err(lua_error)
}

fn move_absolute(host: &LuaVmHost, x: f64, y: f64) -> mlua::Result<()> {
    host.require_unsafe("input injection")?;
    require_enabled(host)?;
    let target = host.target_hwnd()?;
    let bounds = host
        .target
        .process
        .client_bounds()
        .ok_or_else(|| lua_error("Roblox viewport is unavailable"))?;
    let (x, y) = absolute_coordinate(bounds, x, y)?;
    host.input()?
        .lock()
        .move_cursor_absolute(x, y, target)
        .map_err(lua_error)
}

fn scroll(host: &LuaVmHost, amount: f64) -> mlua::Result<()> {
    host.require_unsafe("input injection")?;
    require_enabled(host)?;
    let target = host.target_hwnd()?;
    let amount = coordinate(amount, __scroll_limit, "scroll amount")? as i16;
    host.input()?
        .lock()
        .replay(
            RecordedInput::Wheel {
                delta: amount,
                horizontal: false,
            },
            target,
        )
        .map_err(lua_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_numbers_are_bounded_before_dispatch() {
        assert_eq!(virtual_key(0x41).unwrap(), 0x41);
        assert!(virtual_key(0).is_err());
        assert!(virtual_key(256).is_err());
        assert_eq!(coordinate(12.6, 100.0, "x").unwrap(), 13);
        assert!(coordinate(f64::NAN, 100.0, "x").is_err());
        assert!(coordinate(101.0, 100.0, "x").is_err());

        let bounds = WindowBounds {
            x: -50,
            y: 25,
            width: 100,
            height: 75,
        };
        assert_eq!(absolute_coordinate(bounds, 0.0, 0.0).unwrap(), (-50, 25));
        assert_eq!(absolute_coordinate(bounds, 99.0, 74.0).unwrap(), (49, 99));
        assert!(absolute_coordinate(bounds, -1.0, 0.0).is_err());
        assert!(absolute_coordinate(bounds, 100.0, 0.0).is_err());
        assert!(absolute_coordinate(bounds, 0.0, 75.0).is_err());
    }
}
