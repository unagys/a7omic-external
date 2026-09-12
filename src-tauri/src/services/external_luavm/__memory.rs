use super::*;

const __memory_value_limit: usize = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum MemoryKind {
    U8,
    Bool,
    I16,
    U16,
    I32,
    U32,
    I64,
    Pointer,
    F32,
    F64,
}

impl MemoryKind {
    fn parse(value: &str) -> mlua::Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "byte" | "u8" => Ok(Self::U8),
            "bool" | "boolean" => Ok(Self::Bool),
            "short" | "int16" | "i16" => Ok(Self::I16),
            "ushort" | "uint16" | "u16" => Ok(Self::U16),
            "int" | "int32" | "i32" => Ok(Self::I32),
            "uint" | "uint32" | "u32" => Ok(Self::U32),
            "long" | "int64" | "i64" => Ok(Self::I64),
            "pointer" | "uintptr" | "usize" => Ok(Self::Pointer),
            "float" | "f32" => Ok(Self::F32),
            "double" | "f64" => Ok(Self::F64),
            _ => Err(lua_error(
                "unsupported memory type; use byte, bool, short, ushort, int, uint, long, pointer, float, or double",
            )),
        }
    }

    fn width(self) -> usize {
        match self {
            Self::U8 | Self::Bool => 1,
            Self::I16 | Self::U16 => 2,
            Self::I32 | Self::U32 | Self::F32 => 4,
            Self::I64 | Self::Pointer | Self::F64 => 8,
        }
    }

    fn decode(self, bytes: &[u8]) -> mlua::Result<Value> {
        if bytes.len() != self.width() || bytes.len() > __memory_value_limit {
            return Err(lua_error("memory value width is invalid"));
        }
        Ok(match self {
            Self::U8 => Value::Integer(i64::from(bytes[0])),
            Self::Bool => Value::Boolean(bytes[0] != 0),
            Self::I16 => Value::Integer(i64::from(i16::from_le_bytes(copy_bytes(bytes)))),
            Self::U16 => Value::Integer(i64::from(u16::from_le_bytes(copy_bytes(bytes)))),
            Self::I32 => Value::Integer(i64::from(i32::from_le_bytes(copy_bytes(bytes)))),
            Self::U32 => Value::Integer(i64::from(u32::from_le_bytes(copy_bytes(bytes)))),
            Self::I64 => Value::Integer(i64::from_le_bytes(copy_bytes(bytes))),
            Self::Pointer => {
                let value = u64::from_le_bytes(copy_bytes(bytes));
                Value::Integer(i64::try_from(value).map_err(|_| {
                    lua_error("memory pointer exceeds the Luau signed integer range")
                })?)
            }
            Self::F32 => Value::Number(f64::from(f32::from_le_bytes(copy_bytes(bytes)))),
            Self::F64 => Value::Number(f64::from_le_bytes(copy_bytes(bytes))),
        })
    }

    fn encode(self, value: Value) -> mlua::Result<Vec<u8>> {
        match self {
            Self::U8 => Ok(vec![unsigned(value, u8::MAX as u64)? as u8]),
            Self::Bool => match value {
                Value::Boolean(value) => Ok(vec![u8::from(value)]),
                _ => Err(lua_error("bool memory writes require a boolean value")),
            },
            Self::I16 => Ok((signed(value, i16::MIN as i64, i16::MAX as i64)? as i16)
                .to_le_bytes()
                .to_vec()),
            Self::U16 => Ok((unsigned(value, u16::MAX as u64)? as u16)
                .to_le_bytes()
                .to_vec()),
            Self::I32 => Ok((signed(value, i32::MIN as i64, i32::MAX as i64)? as i32)
                .to_le_bytes()
                .to_vec()),
            Self::U32 => Ok((unsigned(value, u32::MAX as u64)? as u32)
                .to_le_bytes()
                .to_vec()),
            Self::I64 => Ok(signed(value, i64::MIN, i64::MAX)?.to_le_bytes().to_vec()),
            Self::Pointer => Ok(unsigned(value, i64::MAX as u64)?.to_le_bytes().to_vec()),
            Self::F32 => {
                let value = finite_number(value, "float")?;
                let narrowed = value as f32;
                if !narrowed.is_finite() {
                    return Err(lua_error("float memory value is out of range"));
                }
                Ok(narrowed.to_le_bytes().to_vec())
            }
            Self::F64 => Ok(finite_number(value, "double")?.to_le_bytes().to_vec()),
        }
    }
}

pub(super) fn install_memory(
    lua: &Lua,
    globals: &mlua::Table,
    host: LuaVmHost,
) -> mlua::Result<()> {
    let read_host = host.clone();
    globals.set(
        "memory_read",
        lua.create_function(move |_, (kind, address): (String, i64)| {
            let kind = MemoryKind::parse(&kind)?;
            let address = memory_address(address, kind.width())?;
            read_host.check()?;
            read_host
                .target
                .process
                .check_private_data(address, kind.width(), false)
                .map_err(lua_error)?;
            let mut bytes = vec![0_u8; kind.width()];
            read_host
                .target
                .process
                .read_bytes(address, &mut bytes)
                .map_err(lua_error)?;
            read_host.check()?;
            kind.decode(&bytes)
        })?,
    )?;

    globals.set(
        "memory_write",
        lua.create_function(move |_, (kind, address, value): (String, i64, Value)| {
            let kind = MemoryKind::parse(&kind)?;
            let address = memory_address(address, kind.width())?;
            let bytes = kind.encode(value)?;
            host.check()?;
            if !host.target.process.can_write() {
                return Err(lua_error(
                    "external LuaVM memory write access is unavailable",
                ));
            }
            host.target
                .process
                .write_private_data(address, &bytes)
                .map_err(lua_error)?;
            host.check()?;
            Ok(())
        })?,
    )?;

    Ok(())
}

fn memory_address(address: i64, width: usize) -> mlua::Result<usize> {
    let address = usize::try_from(address)
        .ok()
        .filter(|address| *address >= 0x10000)
        .ok_or_else(|| lua_error("memory address must be a positive user-mode address"))?;
    address
        .checked_add(width)
        .ok_or_else(|| lua_error("memory address range overflow"))?;

    Ok(address)
}

fn signed(value: Value, minimum: i64, maximum: i64) -> mlua::Result<i64> {
    let value = exact_integer(value)?;
    if !(minimum..=maximum).contains(&value) {
        return Err(lua_error("signed memory value is out of range"));
    }

    Ok(value)
}

fn unsigned(value: Value, maximum: u64) -> mlua::Result<u64> {
    let value = exact_integer(value)?;
    let value = u64::try_from(value).map_err(|_| lua_error("unsigned memory value is negative"))?;
    if value > maximum {
        return Err(lua_error("unsigned memory value is out of range"));
    }

    Ok(value)
}

fn exact_integer(value: Value) -> mlua::Result<i64> {
    match value {
        Value::Integer(value) => Ok(value),
        Value::Number(value)
            if value.is_finite()
                && value.fract() == 0.0
                && value >= i64::MIN as f64
                && value <= i64::MAX as f64 =>
        {
            Ok(value as i64)
        }
        _ => Err(lua_error(
            "integer memory writes require an exact integer value",
        )),
    }
}

fn finite_number(value: Value, kind: &str) -> mlua::Result<f64> {
    let value = match value {
        Value::Integer(value) => value as f64,
        Value::Number(value) => value,
        _ => return Err(lua_error(format!("{kind} memory writes require a number"))),
    };
    if !value.is_finite() {
        return Err(lua_error(format!("{kind} memory value must be finite")));
    }

    Ok(value)
}

fn copy_bytes<const N: usize>(bytes: &[u8]) -> [u8; N] {
    bytes.try_into().expect("memory width was checked")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_types_encode_exact_bounded_values() {
        assert_eq!(MemoryKind::parse("float").unwrap().width(), 4);
        assert_eq!(
            MemoryKind::parse("int")
                .unwrap()
                .encode(Value::Integer(-42))
                .unwrap(),
            (-42_i32).to_le_bytes()
        );
        assert!(
            MemoryKind::parse("byte")
                .unwrap()
                .encode(Value::Integer(256))
                .is_err()
        );
        assert!(MemoryKind::parse("string").is_err());
    }

    #[test]
    fn memory_addresses_reject_null_and_overflow() {
        assert!(memory_address(0, 4).is_err());
        assert!(memory_address(-1, 4).is_err());
        assert!(memory_address(0x10000, 8).is_ok());
    }
}
