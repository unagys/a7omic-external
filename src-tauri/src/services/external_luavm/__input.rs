use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

use super::*;

const __mouse_move_limit: f64 = 32_768.0;
const __scroll_limit: f64 = 32_767.0;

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
        lua.create_function(move |_, key: i64| key_event(&press, key, true))?,
    )?;
    let release = host.clone();
    globals.set(
        "keyrelease",
        lua.create_function(move |_, key: i64| key_event(&release, key, false))?,
    )?;
    let key_state = host.clone();
    globals.set(
        "iskeypressed",
        lua.create_function(move |_, key: i64| {
            key_state.check()?;
            let key = virtual_key(key)?;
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
    host.check()?;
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
    host.check()?;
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
    host.check()?;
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
    host.check()?;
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
    host.check()?;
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
