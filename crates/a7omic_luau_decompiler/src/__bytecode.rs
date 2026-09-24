use std::fmt;

const __max_items: usize = 1_000_000;

#[derive(Clone, Debug)]
pub(crate) enum Constant {
    Nil,
    Boolean(bool),
    Number(f64),
    String(String),
    Import(u32),
    Table(Vec<usize>),
    Closure(usize),
    Vector([f64; 4]),
    TableWithConstants(Vec<(usize, i32)>),
    Integer(i64),
    ClassShape {
        name: usize,
        properties: usize,
        members: Vec<usize>,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct Local {
    pub(crate) name: String,
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) register: u8,
}

#[derive(Clone, Debug)]
pub(crate) struct Proto {
    pub(crate) max_stack: u8,
    pub(crate) params: u8,
    pub(crate) upvalues: u8,
    pub(crate) vararg: bool,
    pub(crate) code: Vec<u32>,
    pub(crate) constants: Vec<Constant>,
    pub(crate) children: Vec<usize>,
    pub(crate) name: Option<String>,
    pub(crate) locals: Vec<Local>,
    pub(crate) upvalue_names: Vec<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct Chunk {
    pub(crate) version: u8,
    pub(crate) protos: Vec<Proto>,
    pub(crate) main: usize,
}

struct Cursor<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    fn take(&mut self, count: usize, field: &str) -> Result<&'a [u8], String> {
        let end = self
            .offset
            .checked_add(count)
            .ok_or_else(|| format!("{field} size overflow"))?;
        let value = self
            .bytes
            .get(self.offset..end)
            .ok_or_else(|| format!("truncated Luau bytecode while reading {field}"))?;
        self.offset = end;
        Ok(value)
    }

    fn u8(&mut self, field: &str) -> Result<u8, String> {
        Ok(self.take(1, field)?[0])
    }

    fn u32(&mut self, field: &str) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4, field)?.try_into().unwrap()))
    }

    fn i32(&mut self, field: &str) -> Result<i32, String> {
        Ok(i32::from_le_bytes(self.take(4, field)?.try_into().unwrap()))
    }

    fn f32(&mut self, field: &str) -> Result<f32, String> {
        Ok(f32::from_le_bytes(self.take(4, field)?.try_into().unwrap()))
    }

    fn f64(&mut self, field: &str) -> Result<f64, String> {
        Ok(f64::from_le_bytes(self.take(8, field)?.try_into().unwrap()))
    }

    fn var_u32(&mut self, field: &str) -> Result<u32, String> {
        let mut value = 0_u32;
        for shift in (0..35).step_by(7) {
            let byte = self.u8(field)?;
            if shift == 28 && byte > 0x0f {
                return Err(format!("{field} varint overflow"));
            }
            value |= u32::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(format!("{field} varint overflow"))
    }

    fn var_u64(&mut self, field: &str) -> Result<u64, String> {
        let mut value = 0_u64;
        for shift in (0..70).step_by(7) {
            let byte = self.u8(field)?;
            if shift == 63 && byte > 1 {
                return Err(format!("{field} varint overflow"));
            }
            value |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(format!("{field} varint overflow"))
    }

    fn count(&mut self, field: &str) -> Result<usize, String> {
        let count = usize::try_from(self.var_u32(field)?)
            .map_err(|_| format!("{field} does not fit this process"))?;
        if count > __max_items {
            return Err(format!("{field} exceeds {__max_items} items"));
        }
        Ok(count)
    }
}

fn read_string(
    cursor: &mut Cursor<'_>,
    strings: &[String],
    field: &str,
) -> Result<Option<String>, String> {
    let index = cursor.var_u32(field)? as usize;
    if index == 0 {
        return Ok(None);
    }
    strings
        .get(index - 1)
        .cloned()
        .map(Some)
        .ok_or_else(|| format!("{field} string index {index} is out of range"))
}

fn read_constant(cursor: &mut Cursor<'_>, strings: &[String]) -> Result<Constant, String> {
    Ok(match cursor.u8("constant tag")? {
        0 => Constant::Nil,
        1 => Constant::Boolean(cursor.u8("boolean constant")? != 0),
        2 => Constant::Number(cursor.f64("number constant")?),
        3 => Constant::String(
            read_string(cursor, strings, "string constant")?
                .ok_or_else(|| "string constant is null".to_string())?,
        ),
        4 => Constant::Import(cursor.u32("import constant")?),
        5 => {
            let count = cursor.count("table key count")?;
            let mut keys = Vec::with_capacity(count);
            for _ in 0..count {
                keys.push(cursor.var_u32("table key")? as usize);
            }
            Constant::Table(keys)
        }
        6 => Constant::Closure(cursor.var_u32("closure proto")? as usize),
        7 => Constant::Vector([
            f64::from(cursor.f32("vector x")?),
            f64::from(cursor.f32("vector y")?),
            f64::from(cursor.f32("vector z")?),
            f64::from(cursor.f32("vector w")?),
        ]),
        8 => {
            let count = cursor.count("constant table key count")?;
            let mut values = Vec::with_capacity(count);
            for _ in 0..count {
                values.push((
                    cursor.var_u32("constant table key")? as usize,
                    cursor.i32("constant table value")?,
                ));
            }
            Constant::TableWithConstants(values)
        }
        9 => {
            let negative = cursor.u8("integer sign")? != 0;
            let magnitude = cursor.var_u64("integer magnitude")?;
            let value = if negative {
                0_i64.wrapping_sub(magnitude as i64)
            } else {
                magnitude as i64
            };
            Constant::Integer(value)
        }
        10 => {
            let name = cursor.var_u32("class name")? as usize;
            let properties = cursor.var_u32("class property count")? as usize;
            let methods = cursor.var_u32("class method count")? as usize;
            let count = properties
                .checked_add(methods)
                .ok_or_else(|| "class member count overflow".to_string())?;
            if count > __max_items {
                return Err(format!("class member count exceeds {__max_items} items"));
            }
            let mut members = Vec::with_capacity(count);
            for _ in 0..count {
                members.push(cursor.var_u32("class member")? as usize);
            }
            Constant::ClassShape {
                name,
                properties,
                members,
            }
        }
        11 => Constant::Vector([
            cursor.f64("vector x")?,
            cursor.f64("vector y")?,
            cursor.f64("vector z")?,
            cursor.f64("vector w")?,
        ]),
        tag => return Err(format!("unknown Luau constant tag {tag}")),
    })
}

/**BEGIN parse */
pub(crate) fn parse(bytes: &[u8]) -> Result<Chunk, String> {
    let mut cursor = Cursor::new(bytes);
    let version = cursor.u8("bytecode version")?;
    if version == 0 {
        return Err(String::from_utf8_lossy(&bytes[1..]).into_owned());
    }
    if !(3..=14).contains(&version) && version != 100 {
        return Err(format!("unsupported Luau bytecode version {version}"));
    }
    let type_version = if version >= 4 {
        let value = cursor.u8("type version")?;
        if !(1..=3).contains(&value) {
            return Err(format!("unsupported Luau type version {value}"));
        }
        value
    } else {
        0
    };

    let string_count = cursor.count("string count")?;
    let mut strings = Vec::with_capacity(string_count);
    for _ in 0..string_count {
        let length = cursor.count("string length")?;
        let value = cursor.take(length, "string bytes")?;
        strings.push(String::from_utf8_lossy(value).into_owned());
    }

    if type_version == 3 {
        loop {
            let index = cursor.u8("userdata remap index")?;
            if index == 0 {
                break;
            }
            read_string(&mut cursor, &strings, "userdata remap name")?
                .ok_or_else(|| "userdata remap name is null".to_string())?;
        }
    }

    let proto_count = cursor.count("proto count")?;
    let mut protos = Vec::with_capacity(proto_count);
    for proto_index in 0..proto_count {
        let proto_size = if version >= 12 {
            Some(cursor.count("proto size")?)
        } else {
            None
        };
        let proto_start = cursor.offset;
        let max_stack = cursor.u8("max stack")?;
        let params = cursor.u8("parameter count")?;
        let upvalues = cursor.u8("upvalue count")?;
        let vararg = cursor.u8("vararg flag")? != 0;
        let flags = if version >= 4 {
            cursor.u8("proto flags")?
        } else {
            0
        };
        if version >= 4 {
            let type_size = cursor.count("proto type info size")?;
            cursor.take(type_size, "proto type info")?;
        }

        let code_count = cursor.count("instruction count")?;
        let mut code = Vec::with_capacity(code_count);
        for _ in 0..code_count {
            code.push(cursor.u32("instruction")?);
        }

        let constant_count = cursor.count("constant count")?;
        let mut constants = Vec::with_capacity(constant_count);
        for _ in 0..constant_count {
            constants.push(read_constant(&mut cursor, &strings)?);
        }

        let child_count = cursor.count("child proto count")?;
        let mut children = Vec::with_capacity(child_count);
        for _ in 0..child_count {
            let child = cursor.var_u32("child proto")? as usize;
            if child >= proto_count {
                return Err(format!("proto {proto_index} child {child} is out of range"));
            }
            children.push(child);
        }
        cursor.var_u32("line defined")?;
        let name = read_string(&mut cursor, &strings, "debug name")?;

        if cursor.u8("line info flag")? != 0 {
            let gap = cursor.u8("line gap")?;
            cursor.take(code_count, "line deltas")?;
            let intervals = if code_count == 0 {
                0
            } else {
                ((code_count - 1) >> gap) + 1
            };
            cursor.take(
                intervals
                    .checked_mul(4)
                    .ok_or_else(|| "line info overflow".to_string())?,
                "absolute line info",
            )?;
        }

        let mut locals = Vec::new();
        let mut upvalue_names = Vec::new();
        if cursor.u8("debug info flag")? != 0 {
            let local_count = cursor.count("local count")?;
            locals.reserve(local_count);
            for _ in 0..local_count {
                locals.push(Local {
                    name: read_string(&mut cursor, &strings, "local name")?
                        .unwrap_or_else(|| "local".to_string()),
                    start: cursor.var_u32("local start")? as usize,
                    end: cursor.var_u32("local end")? as usize,
                    register: cursor.u8("local register")?,
                });
            }
            let upvalue_count = cursor.count("upvalue debug count")?;
            if upvalue_count != usize::from(upvalues) {
                return Err(format!(
                    "proto {proto_index} has inconsistent upvalue debug info"
                ));
            }
            upvalue_names.reserve(upvalue_count);
            for _ in 0..upvalue_count {
                upvalue_names.push(
                    read_string(&mut cursor, &strings, "upvalue name")?
                        .unwrap_or_else(|| "upvalue".to_string()),
                );
            }
        }

        if version >= 11 {
            let feedback_count = cursor.count("feedback count")?;
            for _ in 0..feedback_count {
                cursor.u8("feedback type")?;
                cursor.var_u32("feedback pc")?;
            }
        }
        if version >= 12 && flags & 1 != 0 {
            cursor.var_u64("proto cost")?;
        }
        if let Some(proto_size) = proto_size {
            let end = proto_start
                .checked_add(proto_size)
                .ok_or_else(|| "proto size overflow".to_string())?;
            if end < cursor.offset || end > bytes.len() {
                return Err(format!("proto {proto_index} size is invalid"));
            }
            cursor.offset = end;
        }

        protos.push(Proto {
            max_stack,
            params,
            upvalues,
            vararg,
            code,
            constants,
            children,
            name,
            locals,
            upvalue_names,
        });
    }

    let main = cursor.var_u32("main proto")? as usize;
    if main >= protos.len() {
        return Err(format!("main proto {main} is out of range"));
    }
    // Roblox may append loader-private metadata after the main proto id.
    // Luau's loader deliberately stops at the main id as well.
    Ok(Chunk {
        version,
        protos,
        main,
    })
}

impl fmt::Display for Constant {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{self:?}")
    }
}
