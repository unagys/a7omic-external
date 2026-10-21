use std::fmt::Write;

use crate::__bytecode::{Chunk, Constant, Proto};
use crate::__opcode::{Map, Opcode};

#[cfg(test)]
#[path = "../tests/unit/emit.rs"]
mod tests;

struct Writer {
    source: String,
    indent: usize,
}

impl Writer {
    fn new() -> Self {

        Self { source: String::new(), indent: 0 }

    }

    fn line(&mut self, value: impl AsRef<str>) {

        for _ in 0..self.indent {
            self.source.push_str("    ");
        }
        self.source.push_str(value.as_ref());
        self.source.push('\n');

    }

    fn open(&mut self, value: impl AsRef<str>) {

        self.line(value);
        self.indent += 1;

    }

    fn close(&mut self, value: impl AsRef<str>) {

        self.indent = self.indent.saturating_sub(1);
        self.line(value);

    }
}

fn a(word: u32) -> usize {

    ((word >> 8) & 0xff) as usize

}

fn b(word: u32) -> usize {

    ((word >> 16) & 0xff) as usize

}

fn c(word: u32) -> usize {

    ((word >> 24) & 0xff) as usize

}

fn d(word: u32) -> i16 {

    (word >> 16) as u16 as i16

}

fn e(word: u32) -> i32 {

    let value = ((word >> 8) & 0x00ff_ffff) as i32;
    if value & 0x0080_0000 != 0 {
        value | !0x00ff_ffff
    } else {
        value
    }

}

fn register(index: usize) -> String {

    format!("__r[{index}].value")

}

fn string(value: &str) -> String {

    let mut result = String::with_capacity(value.len() + 2);
    result.push('"');
    for character in value.chars() {
        match character {

            '\\' => result.push_str("\\\\"),
            '"' => result.push_str("\\\""),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            '\t' => result.push_str("\\t"),
            character if character.is_control() => {
                write!(result, "\\u{{{:x}}}", character as u32).unwrap();
            }
            character => result.push(character),

        }
    }
    result.push('"');
    result

}

fn number(value: f64) -> String {

    if value.is_nan() {
        "(0 / 0)".to_string()
    } else if value == f64::INFINITY {
        "math.huge".to_string()
    } else if value == f64::NEG_INFINITY {
        "-math.huge".to_string()
    } else {
        format!("{value:?}")
    }

}

fn constant(proto: &Proto, index: usize) -> Result<String, String> {

    let value = proto.constants.get(index).ok_or_else(|| format!("constant {index} is out of range"))?;
    Ok(match value {

        Constant::Nil => "nil".to_string(),
        Constant::Boolean(value) => value.to_string(),
        Constant::Number(value) => number(*value),
        Constant::String(value) => string(value),
        Constant::Import(value) => import(proto, *value)?,
        Constant::Table(keys) => {

            let mut values = Vec::with_capacity(keys.len());
            for &key in keys {
                values.push(format!("[{}] = 0", constant(proto, key)?));
            }
            format!("{{ {} }}", values.join(", "))

        }
        Constant::Closure(_) => "nil".to_string(),
        Constant::Vector(value) => format!(
            "vector.create({}, {}, {})",
            number(value[0]),
            number(value[1]),
            number(value[2])
        ),
        Constant::TableWithConstants(values) => {

            let mut entries = Vec::with_capacity(values.len());
            for &(key, value) in values {

                let value = if value < 0 {
                    "0".to_string()
                } else {
                    constant(proto, value as usize)?
                };
                entries.push(format!("[{}] = {value}", constant(proto, key)?));

            }
            format!("{{ {} }}", entries.join(", "))

        }
        Constant::Integer(value) => value.to_string(),
        Constant::ClassShape { name, properties, members } => {

            let mut entries = vec![
                format!("__name = {}", constant(proto, *name)?),
                format!("__properties = {properties}"),
            ];
            for &member in members {
                entries.push(format!("[{}] = false", constant(proto, member)?));
            }
            format!("{{ {} }}", entries.join(", "))

        }

    })

}

fn import(proto: &Proto, aux: u32) -> Result<String, String> {

    let count = (aux >> 30) as usize;
    if !(1..=3).contains(&count) {
        return Err(format!("invalid import path length {count}"));
    }
    let indices = [
        ((aux >> 20) & 0x3ff) as usize,
        ((aux >> 10) & 0x3ff) as usize,
        (aux & 0x3ff) as usize,
    ];
    let mut parts = Vec::with_capacity(count);
    for &index in &indices[..count] {
        match proto.constants.get(index) {

            Some(Constant::String(value)) => parts.push(string(value)),
            _ => return Err(format!("import path constant {index} is not a string")),

        }
    }
    Ok(format!("__a7_import({})", parts.join(", ")))

}

fn next(pc: usize, opcode: Opcode) -> usize {

    pc + opcode.length()

}

fn jump(pc: usize, offset: i16) -> Result<usize, String> {

    let target = pc as isize + isize::from(offset) + 1;
    usize::try_from(target).map_err(|_| format!("jump from {pc} leaves the function"))

}

fn jump_x(pc: usize, offset: i32) -> Result<usize, String> {

    let target = pc as i64 + i64::from(offset) + 1;
    usize::try_from(target).map_err(|_| format!("jump from {pc} leaves the function"))

}

fn values(proto: &Proto, start: usize, count: usize) -> Result<String, String> {

    let end = start.checked_add(count).ok_or_else(|| "register range overflow".to_string())?;
    if end > usize::from(proto.max_stack) {
        return Err("register range leaves the function stack".to_string());
    }
    Ok((start..end).map(register).collect::<Vec<_>>().join(", "))

}

fn write_call(writer: &mut Writer, proto: &Proto, pc: usize, opcode: Opcode, word: u32) -> Result<(), String> {

    let function = a(word);
    let argument_count = b(word);
    let result_count = c(word);
    let arguments = if argument_count == 0 {
        format!("__a7_unpack(__a7_values(__r, {}, __top))", function + 1)
    } else {
        values(proto, function + 1, argument_count - 1)?
    };
    writer.line(format!(
        "local __result = __a7_pack({}({arguments}))",
        register(function)
    ));
    if result_count == 0 {

        writer.line(format!(
            "for __i = 1, __result.n do __r[{} + __i - 1].value = __result[__i] end",
            function
        ));
        writer.line(format!("__top = {} + __result.n - 1", function));

    } else {
        for index in 0..result_count - 1 {
            writer.line(format!(
                "{} = __result[{}]",
                register(function + index),
                index + 1
            ));
        }
    }
    writer.line(format!("__pc = {}", next(pc, opcode)));
    Ok(())

}

fn write_closure(
    writer: &mut Writer,
    chunk: &Chunk,
    proto: &Proto,
    map: Map,
    pc: usize,
    word: u32,
    child: usize,
) -> Result<usize, String> {

    let child_proto = chunk.protos.get(child).ok_or_else(|| format!("child proto {child} is out of range"))?;
    let mut captures = Vec::with_capacity(usize::from(child_proto.upvalues));
    for index in 0..usize::from(child_proto.upvalues) {

        let capture_pc = pc + 1 + index;
        let capture =
            *proto.code.get(capture_pc).ok_or_else(|| format!("closure at {pc} is missing capture {index}"))?;
        if map.decode(capture as u8)? != Opcode::Capture {
            return Err(format!("closure at {pc} has an invalid capture sequence"));
        }
        let value = match a(capture) {

            0 => format!("{{ value = {} }}", register(b(capture))),
            1 => format!("__r[{}]", b(capture)),
            2 => format!("__up[{}]", b(capture) + 1),
            kind => return Err(format!("closure at {pc} uses unknown capture kind {kind}")),

        };
        captures.push(value);

    }
    let register = a(word);
    writer.line(format!("local __captures = {{ {} }}", captures.join(", ")));
    writer.open(format!("{} = function(...)", self::register(register)));
    writer.line(format!("return __a7_proto_{child}(__captures, ...)"));
    writer.close("end");
    writer.line(format!(
        "__a7_proto_ids[{}] = {child}",
        self::register(register)
    ));
    let after = pc + 1 + captures.len();
    writer.line(format!("__pc = {after}"));
    Ok(after)

}

fn write_case(
    writer: &mut Writer,
    chunk: &Chunk,
    proto: &Proto,
    map: Map,
    pc: usize,
    opcode: Opcode,
    word: u32,
) -> Result<usize, String> {

    let next = next(pc, opcode);
    let aux = proto.code.get(pc + 1).copied().unwrap_or(0);
    match opcode {

        Opcode::Nop
        | Opcode::CloseUpvals
        | Opcode::PrepVarargs
        | Opcode::Coverage
        | Opcode::NativeCall
        | Opcode::FastCall
        | Opcode::FastCall1
        | Opcode::FastCall2
        | Opcode::FastCall2K
        | Opcode::FastCall3
        | Opcode::FastPCall => {
            writer.line(format!("__pc = {next}"));
        }
        Opcode::Break => writer.line(format!(
            "error({})",
            string("debug break reached in decompiled bytecode")
        )),
        Opcode::LoadNil => {

            writer.line(format!("{} = nil", register(a(word))));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::LoadB => {

            writer.line(format!("{} = {}", register(a(word)), b(word) != 0));
            writer.line(format!(
                "__pc = {}",
                if c(word) == 0 { next } else { pc + c(word) + 1 }
            ));

        }
        Opcode::LoadN => {

            writer.line(format!("{} = {}", register(a(word)), d(word)));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::LoadK => {

            writer.line(format!(
                "{} = {}",
                register(a(word)),
                constant(proto, d(word) as u16 as usize)?
            ));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::LoadKx => {

            writer.line(format!(
                "{} = {}",
                register(a(word)),
                constant(proto, aux as usize)?
            ));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::Move => {

            writer.line(format!("{} = {}", register(a(word)), register(b(word))));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::GetGlobal => {

            writer.line(format!(
                "{} = _G[{}]",
                register(a(word)),
                constant(proto, aux as usize)?
            ));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::SetGlobal => {

            writer.line(format!(
                "_G[{}] = {}",
                constant(proto, aux as usize)?,
                register(a(word))
            ));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::GetUpval => {

            writer.line(format!(
                "{} = __up[{}].value",
                register(a(word)),
                b(word) + 1
            ));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::SetUpval => {

            writer.line(format!(
                "__up[{}].value = {}",
                b(word) + 1,
                register(a(word))
            ));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::GetImport => {

            writer.line(format!("{} = {}", register(a(word)), import(proto, aux)?));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::GetTable => {

            writer.line(format!(
                "{} = {}[{}]",
                register(a(word)),
                register(b(word)),
                register(c(word))
            ));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::SetTable => {

            writer.line(format!(
                "{}[{}] = {}",
                register(b(word)),
                register(c(word)),
                register(a(word))
            ));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::GetTableKs | Opcode::GetUdataKs => {

            writer.line(format!(
                "{} = {}[{}]",
                register(a(word)),
                register(b(word)),
                constant(proto, (aux & 0xffff) as usize)?
            ));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::SetTableKs | Opcode::SetUdataKs => {

            writer.line(format!(
                "{}[{}] = {}",
                register(b(word)),
                constant(proto, (aux & 0xffff) as usize)?,
                register(a(word))
            ));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::GetTableN => {

            writer.line(format!(
                "{} = {}[{}]",
                register(a(word)),
                register(b(word)),
                c(word) + 1
            ));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::SetTableN => {

            writer.line(format!(
                "{}[{}] = {}",
                register(b(word)),
                c(word) + 1,
                register(a(word))
            ));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::NewClosure => {

            let child_index = d(word);
            if child_index < 0 {
                return Err(format!("closure at {pc} has a negative child index"));
            }
            let child = *proto
                .children
                .get(child_index as usize)
                .ok_or_else(|| format!("closure child {child_index} is out of range"))?;
            return write_closure(writer, chunk, proto, map, pc, word, child);

        }
        Opcode::DupClosure => {

            let child = match proto.constants.get(d(word) as u16 as usize) {

                Some(Constant::Closure(child)) => *child,
                _ => return Err(format!("closure constant at {pc} is invalid")),

            };
            return write_closure(writer, chunk, proto, map, pc, word, child);

        }
        Opcode::NameCall | Opcode::NameCallUdata => {

            writer.line(format!("local __receiver = {}", register(b(word))));
            writer.line(format!(
                "{} = __receiver[{}]",
                register(a(word)),
                constant(proto, (aux & 0xffff) as usize)?
            ));
            writer.line(format!("{} = __receiver", register(a(word) + 1)));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::Call | Opcode::CallFb => write_call(writer, proto, pc, opcode, word)?,
        Opcode::Return => {
            if b(word) == 0 {
                writer.line(format!(
                    "return __a7_unpack(__a7_values(__r, {}, __top))",
                    a(word)
                ));
            } else {
                writer.line(format!("return {}", values(proto, a(word), b(word) - 1)?));
            }
        }
        Opcode::Jump | Opcode::JumpBack => writer.line(format!("__pc = {}", jump(pc, d(word))?)),
        Opcode::JumpX => writer.line(format!("__pc = {}", jump_x(pc, e(word))?)),
        Opcode::JumpIf | Opcode::JumpIfNot => {

            let condition = if opcode == Opcode::JumpIf {
                register(a(word))
            } else {
                format!("not {}", register(a(word)))
            };
            writer.line(format!(
                "if {condition} then __pc = {} else __pc = {next} end",
                jump(pc, d(word))?
            ));

        }
        Opcode::JumpIfEq
        | Opcode::JumpIfLe
        | Opcode::JumpIfLt
        | Opcode::JumpIfNotEq
        | Opcode::JumpIfNotLe
        | Opcode::JumpIfNotLt => {

            let operator = match opcode {

                Opcode::JumpIfEq => "==",
                Opcode::JumpIfLe => "<=",
                Opcode::JumpIfLt => "<",
                Opcode::JumpIfNotEq => "~=",
                Opcode::JumpIfNotLe => ">",
                Opcode::JumpIfNotLt => ">=",
                _ => unreachable!(),

            };
            writer.line(format!(
                "if {} {operator} {} then __pc = {} else __pc = {next} end",
                register(a(word)),
                register((aux & 0xff) as usize),
                jump(pc, d(word))?
            ));

        }
        Opcode::Add | Opcode::Sub | Opcode::Mul | Opcode::Div | Opcode::Mod | Opcode::Pow | Opcode::IDiv => {

            let operator = match opcode {

                Opcode::Add => "+",
                Opcode::Sub => "-",
                Opcode::Mul => "*",
                Opcode::Div => "/",
                Opcode::Mod => "%",
                Opcode::Pow => "^",
                Opcode::IDiv => "//",
                _ => unreachable!(),

            };
            writer.line(format!(
                "{} = {} {operator} {}",
                register(a(word)),
                register(b(word)),
                register(c(word))
            ));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::AddK | Opcode::SubK | Opcode::MulK | Opcode::DivK | Opcode::ModK | Opcode::PowK | Opcode::IDivK => {

            let operator = match opcode {

                Opcode::AddK => "+",
                Opcode::SubK => "-",
                Opcode::MulK => "*",
                Opcode::DivK => "/",
                Opcode::ModK => "%",
                Opcode::PowK => "^",
                Opcode::IDivK => "//",
                _ => unreachable!(),

            };
            writer.line(format!(
                "{} = {} {operator} {}",
                register(a(word)),
                register(b(word)),
                constant(proto, c(word))?
            ));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::SubRk | Opcode::DivRk => {

            let operator = if opcode == Opcode::SubRk { "-" } else { "/" };
            writer.line(format!(
                "{} = {} {operator} {}",
                register(a(word)),
                constant(proto, b(word))?,
                register(c(word))
            ));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::And | Opcode::Or => {

            let operator = if opcode == Opcode::And { "and" } else { "or" };
            writer.line(format!(
                "{} = {} {operator} {}",
                register(a(word)),
                register(b(word)),
                register(c(word))
            ));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::AndK | Opcode::OrK => {

            let operator = if opcode == Opcode::AndK { "and" } else { "or" };
            writer.line(format!(
                "{} = {} {operator} {}",
                register(a(word)),
                register(b(word)),
                constant(proto, c(word))?
            ));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::Concat => {

            let expression = (b(word)..=c(word)).map(register).collect::<Vec<_>>().join(" .. ");
            writer.line(format!("{} = {expression}", register(a(word))));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::Not | Opcode::Minus | Opcode::Length => {

            let operator = match opcode {

                Opcode::Not => "not ",
                Opcode::Minus => "-",
                Opcode::Length => "#",
                _ => unreachable!(),

            };
            writer.line(format!(
                "{} = {operator}{}",
                register(a(word)),
                register(b(word))
            ));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::NewTable => {

            writer.line(format!("{} = {{}}", register(a(word))));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::DupTable => {

            writer.line(format!(
                "{} = {}",
                register(a(word)),
                constant(proto, d(word) as u16 as usize)?
            ));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::SetList => {

            let count = c(word).saturating_sub(1);
            if c(word) == 0 {
                writer.line(format!(
                    "for __i = {}, __top do {}[{} + __i - {}] = __r[__i].value end",
                    b(word),
                    register(a(word)),
                    aux,
                    b(word)
                ));
            } else {
                for index in 0..count {
                    writer.line(format!(
                        "{}[{}] = {}",
                        register(a(word)),
                        aux as usize + index,
                        register(b(word) + index)
                    ));
                }
            }
            writer.line(format!("__pc = {next}"));

        }
        Opcode::ForNPrep => {

            let condition = format!(
                "({} > 0 and {} <= {}) or ({} <= 0 and {} <= {})",
                register(a(word) + 1),
                register(a(word) + 2),
                register(a(word)),
                register(a(word) + 1),
                register(a(word)),
                register(a(word) + 2)
            );
            writer.line(format!(
                "if {condition} then __pc = {next} else __pc = {} end",
                jump(pc, d(word))?
            ));

        }
        Opcode::ForNLoop => {

            writer.line(format!(
                "{} = {} + {}",
                register(a(word) + 2),
                register(a(word) + 2),
                register(a(word) + 1)
            ));
            let condition = format!(
                "({} > 0 and {} <= {}) or ({} <= 0 and {} <= {})",
                register(a(word) + 1),
                register(a(word) + 2),
                register(a(word)),
                register(a(word) + 1),
                register(a(word)),
                register(a(word) + 2)
            );
            writer.line(format!(
                "if {condition} then __pc = {} else __pc = {next} end",
                jump(pc, d(word))?
            ));

        }
        Opcode::ForGPrep | Opcode::ForGPrepInext | Opcode::ForGPrepNext => {

            if opcode == Opcode::ForGPrep {
                writer.line(format!(
                    "{}, {}, {} = __a7_iterator({}, {}, {})",
                    register(a(word)), register(a(word) + 1), register(a(word) + 2),
                    register(a(word)), register(a(word) + 1), register(a(word) + 2)
                ));
            }
            writer.line(format!("__pc = {}", jump(pc, d(word))?));

        }
        Opcode::ForGLoop => {

            let count = (aux & 0xff) as usize;
            writer.line(format!(
                "local __result = __a7_pack({}({}, {}))",
                register(a(word)),
                register(a(word) + 1),
                register(a(word) + 2)
            ));
            for index in 0..count {
                writer.line(format!(
                    "{} = __result[{}]",
                    register(a(word) + 3 + index),
                    index + 1
                ));
            }
            writer.line(format!("{} = __result[1]", register(a(word) + 2)));
            writer.line(format!(
                "if __result[1] ~= nil then __pc = {} else __pc = {next} end",
                jump(pc, d(word))?
            ));

        }
        Opcode::GetVarargs => {

            if b(word) == 0 {

                writer
                    .line(format!(
                    "for __i = 1, __varargs.n do __r[{} + __i - 1].value = __varargs[__i] end",
                    a(word)
                ));
                writer.line(format!("__top = {} + __varargs.n - 1", a(word)));

            } else {
                for index in 0..b(word) - 1 {
                    writer.line(format!(
                        "{} = __varargs[{}]",
                        register(a(word) + index),
                        index + 1
                    ));
                }
            }
            writer.line(format!("__pc = {next}"));

        }
        Opcode::Capture => return Err(format!("orphan capture instruction at {pc}")),
        Opcode::JumpXEqKNil | Opcode::JumpXEqKB | Opcode::JumpXEqKN | Opcode::JumpXEqKS => {

            let value = match opcode {

                Opcode::JumpXEqKNil => "nil".to_string(),
                Opcode::JumpXEqKB => ((aux & 1) != 0).to_string(),
                Opcode::JumpXEqKN | Opcode::JumpXEqKS => {
                    constant(proto, (aux & 0x00ff_ffff) as usize)?
                }
                _ => unreachable!(),

            };
            let operator = if aux & 0x8000_0000 == 0 { "==" } else { "~=" };
            writer.line(format!(
                "if {} {operator} {value} then __pc = {} else __pc = {next} end",
                register(a(word)),
                jump(pc, d(word))?
            ));

        }
        Opcode::NewClassMember => {

            writer.line(format!(
                "{}[{}] = {}",
                register(a(word)),
                constant(proto, aux as usize)?,
                register(c(word))
            ));
            writer.line(format!("__pc = {next}"));

        }
        Opcode::CmpProto => {
            writer.line(format!(
                "if __a7_proto_ids[{}] ~= {} then __pc = {} else __pc = {next} end",
                register(a(word)),
                aux,
                jump(pc, d(word))?
            ));
        }
        Opcode::NewClass => {
            writer.line(format!(
                "error({})",
                string("Luau class bytecode is not supported by this A7OMIC decompiler build")
            ));
        }

    }
    Ok(next)

}

fn write_proto(writer: &mut Writer, chunk: &Chunk, map: Map, index: usize) -> Result<(), String> {

    let proto = &chunk.protos[index];
    writer.open(format!("__a7_proto_{index} = function(__up, ...)"));
    if let Some(name) = &proto.name {
        writer.line(format!("-- function {}", name.replace(['\r', '\n'], " ")));
    }
    if !proto.locals.is_empty() {

        let names = proto
            .locals
            .iter()
            .take(24)
            .map(|local| {
                format!(
                    "r{}={}@{}..{}",
                    local.register,
                    local.name.replace(['\r', '\n'], " "),
                    local.start,
                    local.end
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        writer.line(format!("-- debug locals: {names}"));

    }
    if !proto.upvalue_names.is_empty() {
        writer.line(format!(
            "-- upvalues: {}",
            proto.upvalue_names.join(", ").replace(['\r', '\n'], " ")
        ));
    }
    writer.line("local __r = {}");
    writer.open(format!("for __i = 0, {} do", proto.max_stack));
    writer.line("__r[__i] = { value = nil }");
    writer.close("end");
    writer.line("local __args = __a7_pack(...)");
    writer.line("local __varargs = { n = 0 }");
    for index in 0..usize::from(proto.params) {
        writer.line(format!("{} = __args[{}]", register(index), index + 1));
    }
    if proto.vararg {

        writer.line(format!(
            "__varargs.n = math.max(0, __args.n - {})",
            proto.params
        ));
        writer.open("for __i = 1, __varargs.n do");
        writer.line(format!("__varargs[__i] = __args[{} + __i]", proto.params));
        writer.close("end");

    }
    writer.line(format!("local __top = {}", i32::from(proto.params) - 1));
    writer.line("local __pc = 0");
    writer.open("while true do");

    let mut pc = 0;
    let mut first = true;
    while pc < proto.code.len() {

        let word = proto.code[pc];
        let opcode = map.decode(word as u8)?;
        writer.open(format!(
            "{} __pc == {pc} then",
            if first { "if" } else { "elseif" }
        ));
        let after = write_case(writer, chunk, proto, map, pc, opcode, word)?;
        writer.close("");
        first = false;
        pc = after.max(pc + opcode.length());

    }
    writer.open("else");
    writer.line(format!(
        "error(\"invalid program counter \" .. tostring(__pc) .. \" in proto {index}\")"
    ));
    writer.close("end");
    writer.close("end");
    writer.close("end");
    writer.line("");
    Ok(())

}

/**begin emit */
pub(crate) fn emit(chunk: &Chunk, map: Map) -> Result<String, String> {

    let mut writer = Writer::new();
    writer.line("-- A7OMIC Luau Decompiler");
    writer.line(format!(
        "-- bytecode version {}, opcode multiplier {}",
        chunk.version, map.multiplier
    ));
    writer.line("-- register-level source preserves bytecode control flow without a third-party decompiler");
    writer.line("");
    writer.line("local __a7_proto_ids = setmetatable({}, { __mode = \"k\" })");
    writer.line("local function __a7_pack(...) return { n = select(\"#\", ...), ... } end");
    writer.line("local function __a7_unpack(values) return table.unpack(values, 1, values.n) end");
    writer.open("local function __a7_values(registers, first, last)");
    writer.line("local values = { n = math.max(0, last - first + 1) }");
    writer.line("for index = 1, values.n do values[index] = registers[first + index - 1].value end");
    writer.line("return values");
    writer.close("end");
    writer.open("local function __a7_import(...)");
    writer.line("local value = _G");
    writer.line("for index = 1, select(\"#\", ...) do value = value[select(index, ...)] end");
    writer.line("return value");
    writer.close("end");
    writer.open("local function __a7_iterator(generator, state, index)");
    writer.line("if type(generator) == \"function\" then return generator, state, index end");
    writer.line("local meta = getmetatable(generator)");
    writer.line(
        "if meta ~= nil and type(meta) ~= \"table\" then error(\"protected generalized iteration is unsupported\") end",
    );
    writer.line("local iterator = meta and rawget(meta, \"__iter\")");
    writer.open("if iterator ~= nil then");
    writer.line("local next_value, next_state, next_index = iterator(generator)");
    writer.line("if next_value == nil then error(\"generalized iterator returned nil\") end");
    writer.line("return next_value, next_state, next_index");
    writer.close("end");
    writer.line("if meta and rawget(meta, \"__call\") ~= nil then return generator, state, index end");
    writer.line("if type(generator) == \"table\" then return next, generator, nil end");
    writer.line("error(\"invalid generalized iterator\")");
    writer.close("end");
    writer.line("");
    writer.line(format!(
        "local {}",
        (0..chunk.protos.len())
            .map(|index| format!("__a7_proto_{index}"))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    writer.line("");
    for index in 0..chunk.protos.len() {
        write_proto(&mut writer, chunk, map, index)?;
    }
    writer.line(format!("return __a7_proto_{}({{}}, ...)", chunk.main));
    Ok(writer.source)

}
