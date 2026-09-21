use super::*;

static __fastflag_lock: std::sync::OnceLock<Mutex<()>> = std::sync::OnceLock::new();

#[derive(Clone, Copy)]
enum FastFlagKind {
    Bool,
    Int,
}

pub(super) fn install_fastflags(
    lua: &Lua,
    globals: &mlua::Table,
    host: LuaVmHost,
) -> mlua::Result<()> {
    let get = host.clone();
    globals.set(
        "getfflag",
        lua.create_function(move |_, name: String| get_fastflag(&get, &name))?,
    )?;
    globals.set(
        "setfflag",
        lua.create_function(move |_, (name, value): (String, Value)| {
            set_fastflag(&host, &name, value)
        })?,
    )?;

    Ok(())
}

fn get_fastflag(host: &LuaVmHost, name: &str) -> mlua::Result<i64> {
    let _lock = __fastflag_lock.get_or_init(|| Mutex::new(())).lock();
    let (_, address, kind) = resolve(host, name)?;
    let bytes = read(host, address)?;
    let value = i32::from_le_bytes(bytes);

    Ok(match kind {
        FastFlagKind::Bool => i64::from(value != 0),
        FastFlagKind::Int => i64::from(value),
    })
}

fn set_fastflag(host: &LuaVmHost, name: &str, value: Value) -> mlua::Result<()> {
    host.require_unsafe("setfflag")?;
    let _lock = __fastflag_lock.get_or_init(|| Mutex::new(())).lock();
    let (offset, address, kind) = resolve(host, name)?;
    let value = parse_value(value, kind)?;
    let before = read(host, address)?;
    let changed = value.to_le_bytes();
    host.target
        .process
        .write_fastflag(offset, &changed)
        .map_err(lua_error)?;
    host.check()?;
    if read(host, address)? != changed {
        let _ = host.target.process.write_fastflag(offset, &before);
        return Err(lua_error("FastFlag write did not persist"));
    }

    Ok(())
}

fn resolve(host: &LuaVmHost, raw_name: &str) -> mlua::Result<(usize, usize, FastFlagKind)> {
    host.check()?;
    if host.target.process.client_version() != offsets::fastflags::__client_version {
        return Err(lua_error(format!(
            "FastFlag offsets target {}, attached target is {}",
            offsets::fastflags::__client_version,
            host.target.process.client_version()
        )));
    }
    let (name, kind) = flag_name(raw_name)?;
    let offset = offsets::fastflags::__flags
        .binary_search_by_key(&name, |(flag, _)| *flag)
        .ok()
        .map(|index| offsets::fastflags::__flags[index].1)
        .ok_or_else(|| lua_error(format!("FastFlag offset is unavailable for {raw_name}")))?;
    if offset.saturating_add(4) > host.target.process.module_size() {
        return Err(lua_error("FastFlag offset exceeds the target module"));
    }
    let list_address = host
        .target
        .process
        .module_base()
        .checked_add(offsets::fastflags::__list_pointer)
        .ok_or_else(|| lua_error("FastFlag list address overflow"))?;
    let list = crate::process::read_value::<usize>(host.target.process.as_ref(), list_address)
        .map_err(lua_error)?;
    if list == 0 {
        return Err(lua_error("FastFlag list probe returned a null pointer"));
    }
    let address = host
        .target
        .process
        .module_base()
        .checked_add(offset)
        .ok_or_else(|| lua_error("FastFlag address overflow"))?;

    Ok((offset, address, kind))
}

fn flag_name(value: &str) -> mlua::Result<(&str, FastFlagKind)> {
    let value = value.trim();
    if value.is_empty()
        || value.len() > 128
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return Err(lua_error("FastFlag name is invalid"));
    }
    for (prefix, kind) in [
        ("DFFlag", FastFlagKind::Bool),
        ("FFlag", FastFlagKind::Bool),
        ("DFInt", FastFlagKind::Int),
        ("FInt", FastFlagKind::Int),
        ("DFLog", FastFlagKind::Int),
        ("FLog", FastFlagKind::Int),
    ] {
        if let Some(name) = value.strip_prefix(prefix).filter(|name| !name.is_empty()) {
            return Ok((name, kind));
        }
    }

    Err(lua_error(
        "FastFlag name must include an FFlag, DFFlag, FInt, DFInt, FLog, or DFLog prefix",
    ))
}

fn parse_value(value: Value, kind: FastFlagKind) -> mlua::Result<i32> {
    match kind {
        FastFlagKind::Bool => match value {
            Value::Boolean(value) => Ok(i32::from(value)),
            Value::Integer(0) => Ok(0),
            Value::Integer(1) => Ok(1),
            Value::Number(value) if value == 0.0 || value == 1.0 => Ok(value as i32),
            Value::String(value) => match value.to_str()?.trim().to_ascii_lowercase().as_str() {
                "true" | "1" => Ok(1),
                "false" | "0" => Ok(0),
                _ => Err(lua_error("boolean FastFlags require true or false")),
            },
            _ => Err(lua_error("boolean FastFlags require true or false")),
        },
        FastFlagKind::Int => match value {
            Value::Integer(value) => i32::try_from(value).map_err(lua_error),
            Value::Number(value)
                if value.is_finite()
                    && value.fract() == 0.0
                    && value >= i32::MIN as f64
                    && value <= i32::MAX as f64 =>
            {
                Ok(value as i32)
            }
            Value::String(value) => value
                .to_str()?
                .trim()
                .parse::<i32>()
                .map_err(|_| lua_error("integer FastFlag value must fit signed 32-bit")),
            _ => Err(lua_error(
                "integer FastFlag value must be a signed 32-bit integer",
            )),
        },
    }
}

fn read(host: &LuaVmHost, address: usize) -> mlua::Result<[u8; 4]> {
    host.check()?;
    let mut value = [0_u8; 4];
    host.target
        .process
        .read_bytes(address, &mut value)
        .map_err(lua_error)?;
    host.check()?;

    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_names_strip_only_supported_scalar_prefixes() {
        assert!(matches!(
            flag_name("FFlagDebugDisplayFPS"),
            Ok(("DebugDisplayFPS", FastFlagKind::Bool))
        ));
        assert!(matches!(
            flag_name("DFIntClientPacketMaxFrameMicroseconds"),
            Ok(("ClientPacketMaxFrameMicroseconds", FastFlagKind::Int))
        ));
        assert!(flag_name("FStringCrashUploadToBacktraceBaseUrl").is_err());
        assert!(flag_name("DebugDisplayFPS").is_err());
    }

    #[test]
    fn values_follow_the_declared_flag_type() {
        let lua = Lua::new();
        assert_eq!(
            parse_value(
                Value::String(lua.create_string("true").unwrap()),
                FastFlagKind::Bool
            )
            .unwrap(),
            1
        );
        assert!(parse_value(Value::Integer(2), FastFlagKind::Bool).is_err());
        assert_eq!(
            parse_value(
                Value::String(lua.create_string("-42").unwrap()),
                FastFlagKind::Int
            )
            .unwrap(),
            -42
        );
    }
}
