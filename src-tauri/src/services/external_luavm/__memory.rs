use super::*;

const __memory_value_limit: usize = 8;
const __memory_string_limit: usize = 4 * 1_024;
const __memory_string_chunk: usize = 256;
const __memory_page_size: usize = 4 * 1_024;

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
    String,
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
            "uintptr_t" => Ok(Self::Pointer),
            "float" | "f32" => Ok(Self::F32),
            "double" | "f64" => Ok(Self::F64),
            "string" => Ok(Self::String),
            _ => Err(lua_error(
                "unsupported memory type; use byte, bool, short, ushort, int, uint, long, uintptr_t, float, double, or string",
            )),
        }
    }

    fn width(self) -> Option<usize> {
        Some(match self {
            Self::U8 | Self::Bool => 1,
            Self::I16 | Self::U16 => 2,
            Self::I32 | Self::U32 | Self::F32 => 4,
            Self::I64 | Self::Pointer | Self::F64 => 8,
            Self::String => return None,
        })
    }

    fn decode(self, bytes: &[u8]) -> mlua::Result<Value> {
        if self.width() != Some(bytes.len()) || bytes.len() > __memory_value_limit {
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
            Self::String => return Err(lua_error("string memory values use bounded byte reads")),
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
            Self::String => {
                let Value::String(value) = value else {
                    return Err(lua_error("string memory writes require a string value"));
                };
                let value = value.as_bytes();
                if value.len() > __memory_string_limit || value.contains(&0) {
                    return Err(lua_error(format!(
                        "string memory writes must be null-free and at most {__memory_string_limit} bytes"
                    )));
                }
                let mut bytes = Vec::with_capacity(value.len() + 1);
                bytes.extend_from_slice(value.as_ref());
                bytes.push(0);
                Ok(bytes)
            }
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
        lua.create_function(move |lua, (kind, address): (String, i64)| {
            let kind = MemoryKind::parse(&kind)?;
            read_host.require_unsafe("memory_read")?;
            let address = memory_address(address, kind.width().unwrap_or(1))?;
            if kind == MemoryKind::String {
                return Ok(Value::String(
                    lua.create_string(read_string_bytes(&read_host, address)?)?,
                ));
            }
            let width = kind.width().expect("fixed memory kind");
            read_host
                .target
                .process
                .check_private_data(address, width, false)
                .map_err(lua_error)?;
            let mut bytes = vec![0_u8; width];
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
            host.require_unsafe("memory_write")?;
            let bytes = kind.encode(value)?;
            let address = memory_address(address, bytes.len())?;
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

fn read_string_bytes(host: &LuaVmHost, address: usize) -> mlua::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    while bytes.len() <= __memory_string_limit {
        host.guard.check()?;
        host.target.require_current().map_err(lua_error)?;
        let next = address
            .checked_add(bytes.len())
            .ok_or_else(|| lua_error("memory string address overflow"))?;
        let page_remaining = __memory_page_size - (next & (__memory_page_size - 1));
        let remaining = (__memory_string_limit + 1).saturating_sub(bytes.len());
        let length = __memory_string_chunk.min(page_remaining).min(remaining);
        if length == 0 {
            break;
        }
        host.target
            .process
            .check_private_data(next, length, false)
            .map_err(lua_error)?;
        let mut chunk = vec![0_u8; length];
        host.target
            .process
            .read_bytes(next, &mut chunk)
            .map_err(lua_error)?;
        if let Some(end) = chunk.iter().position(|byte| *byte == 0) {
            bytes.extend_from_slice(&chunk[..end]);
            return Ok(bytes);
        }
        bytes.extend_from_slice(&chunk);
    }

    Err(lua_error(format!(
        "memory string is not null terminated within {__memory_string_limit} bytes"
    )))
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
        assert_eq!(MemoryKind::parse("float").unwrap().width(), Some(4));
        assert_eq!(MemoryKind::parse("uintptr_t").unwrap().width(), Some(8));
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
        assert_eq!(MemoryKind::parse("string").unwrap().width(), None);
        assert_eq!(
            MemoryKind::String
                .encode(Value::String(Lua::new().create_string("probe").unwrap()))
                .unwrap(),
            b"probe\0"
        );
    }

    #[test]
    fn memory_addresses_reject_null_and_overflow() {
        assert!(memory_address(0, 4).is_err());
        assert!(memory_address(-1, 4).is_err());
        assert!(memory_address(0x10000, 8).is_ok());
    }
}
