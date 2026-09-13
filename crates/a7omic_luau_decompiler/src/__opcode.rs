use std::collections::HashSet;

use crate::__bytecode::{Chunk, Constant, Proto};

pub(crate) const __opcode_count: u8 = 91;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub(crate) enum Opcode {
    Nop = 0,
    Break,
    LoadNil,
    LoadB,
    LoadN,
    LoadK,
    Move,
    GetGlobal,
    SetGlobal,
    GetUpval,
    SetUpval,
    CloseUpvals,
    GetImport,
    GetTable,
    SetTable,
    GetTableKs,
    SetTableKs,
    GetTableN,
    SetTableN,
    NewClosure,
    NameCall,
    Call,
    Return,
    Jump,
    JumpBack,
    JumpIf,
    JumpIfNot,
    JumpIfEq,
    JumpIfLe,
    JumpIfLt,
    JumpIfNotEq,
    JumpIfNotLe,
    JumpIfNotLt,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    AddK,
    SubK,
    MulK,
    DivK,
    ModK,
    PowK,
    And,
    Or,
    AndK,
    OrK,
    Concat,
    Not,
    Minus,
    Length,
    NewTable,
    DupTable,
    SetList,
    ForNPrep,
    ForNLoop,
    ForGLoop,
    ForGPrepInext,
    FastCall3,
    ForGPrepNext,
    NativeCall,
    GetVarargs,
    DupClosure,
    PrepVarargs,
    LoadKx,
    JumpX,
    FastCall,
    Coverage,
    Capture,
    SubRk,
    DivRk,
    FastCall1,
    FastCall2,
    FastCall2K,
    ForGPrep,
    JumpXEqKNil,
    JumpXEqKB,
    JumpXEqKN,
    JumpXEqKS,
    IDiv,
    IDivK,
    GetUdataKs,
    SetUdataKs,
    NameCallUdata,
    NewClassMember,
    CallFb,
    CmpProto,
    FastPCall,
    NewClass,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Map {
    inverse: u8,
    pub(crate) multiplier: u8,
}

impl Map {

    pub(crate) fn decode_key(self) -> u8 {

        self.inverse

    }

    pub(crate) fn decode(self, encoded: u8) -> Result<Opcode, String> {
        let value = encoded.wrapping_mul(self.inverse);
        Opcode::from_byte(value)
    }
}

impl Opcode {
    pub(crate) fn from_byte(value: u8) -> Result<Self, String> {
        Ok(match value {
            0 => Self::Nop,
            1 => Self::Break,
            2 => Self::LoadNil,
            3 => Self::LoadB,
            4 => Self::LoadN,
            5 => Self::LoadK,
            6 => Self::Move,
            7 => Self::GetGlobal,
            8 => Self::SetGlobal,
            9 => Self::GetUpval,
            10 => Self::SetUpval,
            11 => Self::CloseUpvals,
            12 => Self::GetImport,
            13 => Self::GetTable,
            14 => Self::SetTable,
            15 => Self::GetTableKs,
            16 => Self::SetTableKs,
            17 => Self::GetTableN,
            18 => Self::SetTableN,
            19 => Self::NewClosure,
            20 => Self::NameCall,
            21 => Self::Call,
            22 => Self::Return,
            23 => Self::Jump,
            24 => Self::JumpBack,
            25 => Self::JumpIf,
            26 => Self::JumpIfNot,
            27 => Self::JumpIfEq,
            28 => Self::JumpIfLe,
            29 => Self::JumpIfLt,
            30 => Self::JumpIfNotEq,
            31 => Self::JumpIfNotLe,
            32 => Self::JumpIfNotLt,
            33 => Self::Add,
            34 => Self::Sub,
            35 => Self::Mul,
            36 => Self::Div,
            37 => Self::Mod,
            38 => Self::Pow,
            39 => Self::AddK,
            40 => Self::SubK,
            41 => Self::MulK,
            42 => Self::DivK,
            43 => Self::ModK,
            44 => Self::PowK,
            45 => Self::And,
            46 => Self::Or,
            47 => Self::AndK,
            48 => Self::OrK,
            49 => Self::Concat,
            50 => Self::Not,
            51 => Self::Minus,
            52 => Self::Length,
            53 => Self::NewTable,
            54 => Self::DupTable,
            55 => Self::SetList,
            56 => Self::ForNPrep,
            57 => Self::ForNLoop,
            58 => Self::ForGLoop,
            59 => Self::ForGPrepInext,
            60 => Self::FastCall3,
            61 => Self::ForGPrepNext,
            62 => Self::NativeCall,
            63 => Self::GetVarargs,
            64 => Self::DupClosure,
            65 => Self::PrepVarargs,
            66 => Self::LoadKx,
            67 => Self::JumpX,
            68 => Self::FastCall,
            69 => Self::Coverage,
            70 => Self::Capture,
            71 => Self::SubRk,
            72 => Self::DivRk,
            73 => Self::FastCall1,
            74 => Self::FastCall2,
            75 => Self::FastCall2K,
            76 => Self::ForGPrep,
            77 => Self::JumpXEqKNil,
            78 => Self::JumpXEqKB,
            79 => Self::JumpXEqKN,
            80 => Self::JumpXEqKS,
            81 => Self::IDiv,
            82 => Self::IDivK,
            83 => Self::GetUdataKs,
            84 => Self::SetUdataKs,
            85 => Self::NameCallUdata,
            86 => Self::NewClassMember,
            87 => Self::CallFb,
            88 => Self::CmpProto,
            89 => Self::FastPCall,
            90 => Self::NewClass,
            _ => return Err(format!("unknown Luau opcode {value}")),
        })
    }

    pub(crate) fn length(self) -> usize {
        match self {
            Self::GetGlobal
            | Self::SetGlobal
            | Self::GetImport
            | Self::GetTableKs
            | Self::SetTableKs
            | Self::NameCall
            | Self::JumpIfEq
            | Self::JumpIfLe
            | Self::JumpIfLt
            | Self::JumpIfNotEq
            | Self::JumpIfNotLe
            | Self::JumpIfNotLt
            | Self::NewTable
            | Self::SetList
            | Self::ForGLoop
            | Self::LoadKx
            | Self::FastCall2
            | Self::FastCall2K
            | Self::FastCall3
            | Self::JumpXEqKNil
            | Self::JumpXEqKB
            | Self::JumpXEqKN
            | Self::JumpXEqKS
            | Self::GetUdataKs
            | Self::SetUdataKs
            | Self::NameCallUdata
            | Self::NewClassMember
            | Self::CallFb
            | Self::CmpProto
            | Self::NewClass => 2,
            _ => 1,
        }
    }
}

fn inverse(value: u8) -> Option<u8> {
    (1_u16..=255)
        .find(|candidate| u16::from(value) * candidate % 256 == 1)
        .map(|candidate| candidate as u8)
}

fn target(pc: usize, offset: i16, code_len: usize) -> bool {
    let target = pc as isize + isize::from(offset) + 1;
    target >= 0 && target < code_len as isize
}

fn constant(proto: &Proto, index: usize) -> bool {
    index < proto.constants.len()
}

fn validate_operands(proto: &Proto, pc: usize, opcode: Opcode, word: u32) -> i32 {
    let a = ((word >> 8) & 0xff) as usize;
    let b = ((word >> 16) & 0xff) as usize;
    let c = ((word >> 24) & 0xff) as usize;
    let d = ((word >> 16) as u16) as i16;
    let stack = usize::from(proto.max_stack);
    let aux = proto.code.get(pc + 1).copied().unwrap_or(0);
    let mut score = 1;

    let check_a = !matches!(
        opcode,
        Opcode::Nop
            | Opcode::Break
            | Opcode::Jump
            | Opcode::JumpBack
            | Opcode::JumpX
            | Opcode::FastCall
            | Opcode::FastCall1
            | Opcode::FastCall2
            | Opcode::FastCall2K
            | Opcode::FastCall3
            | Opcode::FastPCall
            | Opcode::Coverage
            | Opcode::NativeCall
    );
    if check_a {
        if a >= stack {
            return -100;
        }
        score += 1;
    }

    match opcode {
        Opcode::LoadK | Opcode::DupTable => {
            if !constant(proto, d as u16 as usize) {
                return -100;
            }
            score += 2;
        }
        Opcode::LoadKx
        | Opcode::GetGlobal
        | Opcode::SetGlobal
        | Opcode::GetTableKs
        | Opcode::SetTableKs
        | Opcode::NameCall
        | Opcode::GetUdataKs
        | Opcode::SetUdataKs
        | Opcode::NameCallUdata => {
            if !constant(proto, aux as usize) {
                return -100;
            }
            score += 2;
        }
        Opcode::GetImport => {
            if !constant(proto, d as u16 as usize) {
                return -100;
            }
            score += 2;
        }
        Opcode::NewClosure => {
            if d < 0 || d as usize >= proto.children.len() {
                return -100;
            }
            score += 3;
        }
        Opcode::DupClosure => {
            let index = d as u16 as usize;
            if !matches!(proto.constants.get(index), Some(Constant::Closure(_))) {
                return -100;
            }
            score += 3;
        }
        Opcode::Jump
        | Opcode::JumpBack
        | Opcode::JumpIf
        | Opcode::JumpIfNot
        | Opcode::JumpIfEq
        | Opcode::JumpIfLe
        | Opcode::JumpIfLt
        | Opcode::JumpIfNotEq
        | Opcode::JumpIfNotLe
        | Opcode::JumpIfNotLt
        | Opcode::ForNPrep
        | Opcode::ForNLoop
        | Opcode::ForGLoop
        | Opcode::ForGPrep
        | Opcode::ForGPrepInext
        | Opcode::ForGPrepNext
        | Opcode::JumpXEqKNil
        | Opcode::JumpXEqKB
        | Opcode::JumpXEqKN
        | Opcode::JumpXEqKS
        | Opcode::CmpProto => {
            if !target(pc, d, proto.code.len()) {
                return -100;
            }
            score += 2;
        }
        Opcode::AddK
        | Opcode::SubK
        | Opcode::MulK
        | Opcode::DivK
        | Opcode::ModK
        | Opcode::PowK
        | Opcode::AndK
        | Opcode::OrK
        | Opcode::IDivK => {
            if !constant(proto, c) {
                return -100;
            }
            score += 1;
        }
        Opcode::SubRk | Opcode::DivRk => {
            if !constant(proto, b) {
                return -100;
            }
            score += 1;
        }
        _ => {}
    }
    score
}

fn score(chunk: &Chunk, map: Map) -> Option<i64> {
    let mut total = 0_i64;
    for proto in &chunk.protos {
        if proto.code.is_empty() {
            return None;
        }
        let mut starts = HashSet::new();
        let mut pc = 0;
        let mut last = None;
        while pc < proto.code.len() {
            starts.insert(pc);
            let word = proto.code[pc];
            let opcode = map.decode(word as u8).ok()?;
            let length = opcode.length();
            if pc + length > proto.code.len() {
                return None;
            }
            total += i64::from(validate_operands(proto, pc, opcode, word));
            last = Some(opcode);
            pc += length;
        }
        if pc != proto.code.len() {
            return None;
        }
        if last == Some(Opcode::Return) {
            total += 20;
        }
        for &start in &starts {
            let word = proto.code[start];
            let opcode = map.decode(word as u8).ok()?;
            let d = ((word >> 16) as u16) as i16;
            if matches!(
                opcode,
                Opcode::Jump
                    | Opcode::JumpBack
                    | Opcode::JumpIf
                    | Opcode::JumpIfNot
                    | Opcode::JumpIfEq
                    | Opcode::JumpIfLe
                    | Opcode::JumpIfLt
                    | Opcode::JumpIfNotEq
                    | Opcode::JumpIfNotLe
                    | Opcode::JumpIfNotLt
                    | Opcode::ForNPrep
                    | Opcode::ForNLoop
                    | Opcode::ForGLoop
                    | Opcode::ForGPrep
                    | Opcode::ForGPrepInext
                    | Opcode::ForGPrepNext
                    | Opcode::JumpXEqKNil
                    | Opcode::JumpXEqKB
                    | Opcode::JumpXEqKN
                    | Opcode::JumpXEqKS
                    | Opcode::CmpProto
            ) {
                let destination = (start as isize + isize::from(d) + 1) as usize;
                if !starts.contains(&destination) {
                    return None;
                }
                total += 2;
            }
        }
    }
    Some(total)
}

/**BEGIN detect opcode map */
pub(crate) fn detect(chunk: &Chunk) -> Result<Map, String> {
    let mut candidates = Vec::new();
    for multiplier in (1_u16..=255).step_by(2) {
        let multiplier = multiplier as u8;
        let Some(inverse) = inverse(multiplier) else {
            continue;
        };
        let map = Map {
            inverse,
            multiplier,
        };
        if let Some(score) = score(chunk, map) {
            candidates.push((score, map));
        }
    }
    candidates.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    let Some((best_score, best)) = candidates.first().copied() else {
        return Err("Luau opcode encoding could not be identified".to_string());
    };
    if candidates
        .get(1)
        .is_some_and(|(score, _)| *score == best_score)
    {
        return Err("Luau opcode encoding is ambiguous".to_string());
    }
    Ok(best)
}
