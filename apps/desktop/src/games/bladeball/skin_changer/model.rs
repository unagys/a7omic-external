use std::collections::BTreeMap;
use std::io::Read;

use base64::Engine;
use serde::Deserialize;

const max_bytes: usize = 4 * 1024 * 1024;
const max_values: usize = 100_000;
const max_entries: usize = 10_000;
const max_depth: usize = 64;

#[derive(Debug, PartialEq)]
pub(crate) enum Value {
    Nil,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Value>),
    Dictionary(BTreeMap<String, Value>),
    Table(Vec<(Value, Value)>),
    Buffer(Vec<u8>),
    BrickColor(u16),
    Color3([f32; 3]),
    ColorSequence(Vec<[f32; 4]>),
    Content(Option<String>),
    EnumItem { name: String, value: u32 },
    NumberRange([f32; 2]),
    NumberSequence(Vec<[f32; 3]>),
    PhysicalProperties([f32; 5]),
    Vector2([f32; 2]),
    Vector3([f32; 3]),
    // position followed by XYZ Euler angles in radians, not a 3x3 matrix.
    CFrame([f32; 6]),
}

#[derive(Debug, PartialEq)]
pub(crate) enum Issue {
    Bound,
    Truncated,
    Unsupported(u8),
    InvalidString,
    InvalidNumber,
    DuplicateKey,
    TrailingData,
    InvalidEnvelope,
    InvalidCompression,
}

#[derive(Debug, PartialEq)]
pub(crate) struct DecodeError {
    pub(crate) offset: usize,
    pub(crate) issue: Issue,
}

pub(crate) struct Decoded {
    pub(crate) value: Value,
    pub(crate) used_bytes: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    #[serde(rename = "m")]
    _metadata: (),
    t: String,
    zbase64: String,
}

/// decodes the captured StringValue transport on a worker; this does not create game instances.
pub(crate) fn decode_input(bytes: &[u8]) -> Result<Decoded, DecodeError> {

    if bytes.is_empty() || bytes.len() > max_bytes {
        return Err(DecodeError { offset: 0, issue: Issue::Bound });
    }
    let input: Input =
        serde_json::from_slice(bytes).map_err(|_| DecodeError { offset: 0, issue: Issue::InvalidEnvelope })?;
    if input.t != "buffer" || input.zbase64.is_empty() {
        return Err(DecodeError { offset: 0, issue: Issue::InvalidEnvelope });
    }
    let compressed = base64::engine::general_purpose::STANDARD
        .decode(input.zbase64.as_bytes())
        .map_err(|_| DecodeError { offset: 0, issue: Issue::InvalidEnvelope })?;
    if !compressed.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]) {
        return Err(DecodeError { offset: 0, issue: Issue::InvalidCompression });
    }
    let mut decoder = zstd::stream::read::Decoder::with_buffer(compressed.as_slice())
        .map_err(|_| DecodeError { offset: 0, issue: Issue::InvalidCompression })?
        .single_frame();
    decoder
        .window_log_max(22)
        .map_err(|_| DecodeError { offset: 0, issue: Issue::InvalidCompression })?;
    let mut packed = Vec::new();
    decoder
        .by_ref()
        .take((max_bytes + 1) as u64)
        .read_to_end(&mut packed)
        .map_err(|_| DecodeError { offset: 0, issue: Issue::InvalidCompression })?;
    if packed.len() > max_bytes {
        return Err(DecodeError { offset: 0, issue: Issue::Bound });
    }
    if !decoder.finish().is_empty() {
        return Err(DecodeError { offset: 0, issue: Issue::TrailingData });
    }
    decode(&packed)

}

/// reads data only; it does not instantiate, mount, or execute captured game objects.
pub(crate) fn decode(bytes: &[u8]) -> Result<Decoded, DecodeError> {

    let mut reader = Reader { bytes, offset: 0, values: 0 };
    if bytes.len() > max_bytes {
        return Err(reader.error(Issue::Bound));
    }
    let value = reader.value(0)?;
    // the captured encoder returns buffer capacity, leaving zero-filled allocation slack.
    if bytes[reader.offset..].iter().any(|byte| *byte != 0) {
        return Err(reader.error(Issue::TrailingData));
    }
    Ok(Decoded { value, used_bytes: reader.offset })

}

struct Reader<'a> {
    bytes: &'a [u8],
    offset: usize,
    values: usize,
}

impl Reader<'_> {
    fn error(&self, issue: Issue) -> DecodeError {

        DecodeError { offset: self.offset, issue }

    }

    fn raw(&mut self, count: usize) -> Result<&[u8], DecodeError> {

        let end = self.offset.checked_add(count).ok_or_else(|| self.error(Issue::Bound))?;
        let data = self.bytes.get(self.offset..end).ok_or_else(|| self.error(Issue::Truncated))?;
        self.offset = end;
        Ok(data)

    }

    fn fixed<const size: usize>(&mut self) -> Result<[u8; size], DecodeError> {

        Ok(self.raw(size)?.try_into().expect("fixed-width slice"))

    }

    fn byte(&mut self) -> Result<u8, DecodeError> {

        Ok(self.fixed::<1>()?[0])

    }

    fn u32(&mut self) -> Result<u32, DecodeError> {

        Ok(u32::from_le_bytes(self.fixed()?))

    }

    fn string(&mut self) -> Result<String, DecodeError> {

        let count = self.u32()? as usize;
        if count > 1024 * 1024 {
            return Err(self.error(Issue::Bound));
        }
        let data = self.raw(count)?;
        String::from_utf8(data.to_vec()).map_err(|_| self.error(Issue::InvalidString))

    }

    fn floats<const count: usize>(&mut self) -> Result<[f32; count], DecodeError> {

        let mut values = [0.; count];
        for value in &mut values {

            *value = f32::from_le_bytes(self.fixed()?);
            if !value.is_finite() {
                return Err(self.error(Issue::InvalidNumber));
            }

        }
        Ok(values)

    }

    fn count(&mut self) -> Result<usize, DecodeError> {

        let count = self.u32()? as usize;
        if count > max_entries || count > max_values.saturating_sub(self.values) {
            return Err(self.error(Issue::Bound));
        }
        Ok(count)

    }

    fn sequence<const width: usize>(&mut self) -> Result<Vec<[f32; width]>, DecodeError> {

        let count = self.count()?;
        self.values += count;
        let mut result = Vec::new();
        for _ in 0..count {
            result.push(self.floats()?);
        }
        Ok(result)

    }

    fn value(&mut self, depth: usize) -> Result<Value, DecodeError> {

        let tag = self.byte()?;
        self.tagged(tag, depth)

    }

    fn tagged(&mut self, tag: u8, depth: usize) -> Result<Value, DecodeError> {

        if depth > max_depth || self.values >= max_values {
            return Err(self.error(Issue::Bound));
        }
        self.values += 1;
        let value = match tag {

            0 => Value::Nil,
            1 => Value::Bool(false),
            2 => Value::Bool(true),
            3 => Value::String(self.string()?),
            4 => Value::Number(i8::from_le_bytes(self.fixed()?) as f64),
            5 => Value::Number(self.byte()? as f64),
            6 => Value::Number(i16::from_le_bytes(self.fixed()?) as f64),
            7 => Value::Number(u16::from_le_bytes(self.fixed()?) as f64),
            8 => Value::Number(i32::from_le_bytes(self.fixed()?) as f64),
            9 => Value::Number(self.u32()? as f64),
            10 => Value::Number(self.floats::<1>()?[0] as f64),
            11 => {

                let number = f64::from_le_bytes(self.fixed()?);
                if !number.is_finite() {
                    return Err(self.error(Issue::InvalidNumber));
                }
                Value::Number(number)

            }
            21 | 22 => {

                let count = self.count()?;
                let fixed = if tag == 22 { Some(self.byte()?) } else { None };
                let mut values = Vec::new();
                for _ in 0..count {
                    values.push(match fixed {

                        Some(tag) => self.tagged(tag, depth + 1)?,
                        None => self.value(depth + 1)?,

                    });
                }
                Value::Array(values)

            }
            23 | 24 => {

                let count = self.count()?;
                let fixed = if tag == 24 { Some(self.byte()?) } else { None };
                let mut values = BTreeMap::new();
                for _ in 0..count {

                    let key = self.string()?;
                    let value = match fixed {

                        Some(tag) => self.tagged(tag, depth + 1)?,
                        None => self.value(depth + 1)?,

                    };
                    if values.insert(key, value).is_some() {
                        return Err(self.error(Issue::DuplicateKey));
                    }

                }
                Value::Dictionary(values)

            }
            25 => {

                let count = self.count()?;
                let mut values = Vec::new();
                for _ in 0..count {
                    values.push((self.value(depth + 1)?, self.value(depth + 1)?));
                }
                Value::Table(values)

            }
            31 => {

                let count = self.u32()? as usize;
                Value::Buffer(self.raw(count)?.to_vec())

            }
            102 => Value::BrickColor(u16::from_le_bytes(self.fixed()?)),
            104 => Value::Color3(self.floats()?),
            106 => Value::ColorSequence(self.sequence()?),
            107 => match self.byte()? {

                0 => Value::Content(None),
                1 => Value::Content(Some(self.string()?)),
                source => return Err(self.error(Issue::Unsupported(source))),

            },
            111 => Value::EnumItem { name: self.string()?, value: self.u32()? },
            116 => Value::NumberRange(self.floats()?),
            118 => Value::NumberSequence(self.sequence()?),
            122 => Value::PhysicalProperties(self.floats()?),
            133 => Value::Vector2(self.floats()?),
            136 => Value::Vector3(self.floats()?),
            137 => Value::CFrame(self.floats()?),
            _ => return Err(self.error(Issue::Unsupported(tag))),

        };
        Ok(value)

    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/skin_changer/model.rs"]
mod tests;
