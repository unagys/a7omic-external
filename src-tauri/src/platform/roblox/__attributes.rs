use std::collections::HashSet;

use crate::process::{ProcessError, ProcessIo, read_value};

use super::{add, read_string};

const __layout_version: &str = "version-c5aecda2245e4fae";
const __component_map: usize = 0x38;
const __attribute_component: usize = 13;
const __stride: usize = 0x58;
const __max_components: usize = 64;
const __max_attributes: usize = 128;

#[derive(Clone, Debug, PartialEq)]
pub enum AttributeValue {
    Bool(bool),
    Number(f64),
    String(String),
    Unsupported,
}

#[derive(Clone, Debug, Default)]
pub struct Attributes {
    values: Vec<(String, AttributeValue)>,
}

impl Attributes {
    pub fn get(&self, name: &str) -> Option<&AttributeValue> {
        self.values
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
    }

    pub fn boolean(&self, name: &str) -> Option<bool> {
        match self.get(name)? {
            AttributeValue::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn number(&self, name: &str) -> Option<f64> {
        match self.get(name)? {
            AttributeValue::Number(value) => Some(*value),
            _ => None,
        }
    }

    pub fn string(&self, name: &str) -> Option<&str> {
        match self.get(name)? {
            AttributeValue::String(value) => Some(value),
            _ => None,
        }
    }
}

pub(super) fn read(
    process: &dyn ProcessIo,
    instance: usize,
) -> Result<Option<Attributes>, ProcessError> {
    if crate::offsets::__client_version != __layout_version || !pointer(instance) {
        return Ok(None);
    }
    let map: usize = read_value(process, add(instance, __component_map)?)?;
    if map == 0 {
        return Ok(
            (read_value::<usize>(process, add(instance, __component_map)?)? == 0)
                .then(Attributes::default),
        );
    }
    if !pointer(map) {
        return Ok(None);
    }
    let bounds: [usize; 2] = read_value(process, map)?;
    if bounds == [0, 0] {
        return Ok((read_value::<[usize; 2]>(process, map)? == bounds
            && read_value::<usize>(process, add(instance, __component_map)?)? == map)
            .then(Attributes::default));
    }
    let Some(span) = bounds[1].checked_sub(bounds[0]) else {
        return Ok(None);
    };
    if !pointer(bounds[0]) || span % 16 != 0 || span / 16 > __max_components {
        return Ok(None);
    }
    let mut component = None;
    for index in 0..span / 16 {
        let slot_address = add(bounds[0], index * 16)?;
        let slot: [usize; 2] = read_value(process, slot_address)?;
        if slot[1] & 0xffff != __attribute_component {
            continue;
        }
        if !pointer(slot[0]) || component.is_some() {
            return Ok(None);
        }
        component = Some((slot_address, slot));
    }
    let Some((slot_address, slot)) = component else {
        return Ok(None);
    };
    let header: [u64; 6] = read_value(process, slot[0])?;
    // these two layouts are tied to the supported client, not serialized attribute tags.
    let (data, counts) = match header[0] {
        0 => (header[1] as usize, header[2]),
        1 => (header[3] as usize, header[1]),
        _ => return Ok(None),
    };
    let count = (counts & 0xffff_ffff) as usize;
    let capacity = (counts >> 32) as usize;
    if count > capacity || capacity > __max_attributes || (capacity != 0 && !pointer(data)) {
        return Ok(None);
    }
    let mut result = Attributes {
        values: Vec::with_capacity(count),
    };
    let mut names = HashSet::with_capacity(count);
    for index in 0..count {
        let address = add(data, index * __stride)?;
        let record: [usize; 3] = read_value(process, address)?;
        if !pointer(record[0]) || !pointer(record[1]) {
            return Ok(None);
        }
        let name = read_string(process, add(record[0], 8)?)?;
        if name.is_empty() || !names.insert(name.clone()) {
            return Ok(None);
        }
        let type_name: usize = read_value(process, add(record[1], 8)?)?;
        if !pointer(type_name) {
            return Ok(None);
        }
        let kind = read_string(process, type_name)?;
        let payload = add(address, 0x18)?;
        let raw: [u8; 8] = read_value(process, payload)?;
        let string_header = if kind == "string" {
            Some(read_value::<[u8; 32]>(process, payload)?)
        } else {
            None
        };
        let value = match kind.as_str() {
            "bool" => match raw[0] {
                0 => AttributeValue::Bool(false),
                1 => AttributeValue::Bool(true),
                _ => AttributeValue::Unsupported,
            },
            "double" => {
                let number = f64::from_le_bytes(raw);
                if number.is_finite() {
                    AttributeValue::Number(number)
                } else {
                    AttributeValue::Unsupported
                }
            }
            "string" => read_string(process, payload)
                .map(AttributeValue::String)
                .unwrap_or(AttributeValue::Unsupported),
            _ => AttributeValue::Unsupported,
        };
        if read_value::<[usize; 3]>(process, address)? != record
            || read_value::<usize>(process, add(record[1], 8)?)? != type_name
            || read_value::<[u8; 8]>(process, payload)? != raw
        {
            return Ok(None);
        }
        if let Some(header) = string_header {
            if read_value::<[u8; 32]>(process, payload)? != header {
                return Ok(None);
            }
            if let AttributeValue::String(value) = &value
                && read_string(process, payload).ok().as_ref() != Some(value)
            {
                return Ok(None);
            }
        }
        result.values.push((name, value));
    }
    if read_value::<[u64; 6]>(process, slot[0])? != header
        || read_value::<[usize; 2]>(process, slot_address)? != slot
        || read_value::<[usize; 2]>(process, map)? != bounds
        || read_value::<usize>(process, add(instance, __component_map)?)? != map
    {
        return Ok(None);
    }
    Ok(Some(result))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AttributeWriteTarget {
    Bool(usize),
    Number(usize),
    String(usize),
}

pub(super) fn read_one(
    process: &dyn ProcessIo,
    instance: usize,
    wanted: &str,
) -> Result<Option<AttributeValue>, ProcessError> {
    locate_one(process, instance, wanted).map(|entry| entry.map(|(value, _)| value))
}

pub(super) fn write_target(
    process: &dyn ProcessIo,
    instance: usize,
    wanted: &str,
) -> Result<Option<AttributeWriteTarget>, ProcessError> {
    locate_one(process, instance, wanted).map(|entry| entry.and_then(|(_, target)| target))
}

fn locate_one(
    process: &dyn ProcessIo,
    instance: usize,
    wanted: &str,
) -> Result<Option<(AttributeValue, Option<AttributeWriteTarget>)>, ProcessError> {
    if crate::offsets::__client_version != __layout_version || !pointer(instance) {
        return Ok(None);
    }
    let map: usize = read_value(process, add(instance, __component_map)?)?;
    if !pointer(map) {
        return Ok(None);
    }
    let bounds: [usize; 2] = read_value(process, map)?;
    let Some(span) = bounds[1].checked_sub(bounds[0]) else {
        return Ok(None);
    };
    if !pointer(bounds[0]) || span % 16 != 0 || span / 16 > __max_components {
        return Ok(None);
    }
    let mut component = None;
    for index in 0..span / 16 {
        let slot_address = add(bounds[0], index * 16)?;
        let slot: [usize; 2] = read_value(process, slot_address)?;
        if slot[1] & 0xffff != __attribute_component {
            continue;
        }
        if !pointer(slot[0]) || component.is_some() {
            return Ok(None);
        }
        component = Some((slot_address, slot));
    }
    let Some((slot_address, slot)) = component else {
        return Ok(None);
    };
    let header: [u64; 6] = read_value(process, slot[0])?;
    let (data, counts) = match header[0] {
        0 => (header[1] as usize, header[2]),
        1 => (header[3] as usize, header[1]),
        _ => return Ok(None),
    };
    let count = (counts & 0xffff_ffff) as usize;
    let capacity = (counts >> 32) as usize;
    if count > capacity || capacity > __max_attributes || (capacity != 0 && !pointer(data)) {
        return Ok(None);
    }
    for index in 0..count {
        let address = add(data, index * __stride)?;
        let record: [usize; 3] = read_value(process, address)?;
        if !pointer(record[0]) || !pointer(record[1]) {
            return Ok(None);
        }
        if read_string(process, add(record[0], 8)?)? != wanted {
            continue;
        }
        let type_name: usize = read_value(process, add(record[1], 8)?)?;
        if !pointer(type_name) {
            return Ok(None);
        }
        let kind = read_string(process, type_name)?;
        let payload = add(address, 0x18)?;
        let raw: [u8; 8] = read_value(process, payload)?;
        let value = match kind.as_str() {
            "bool" => match raw[0] {
                0 => AttributeValue::Bool(false),
                1 => AttributeValue::Bool(true),
                _ => AttributeValue::Unsupported,
            },
            "double" => {
                let number = f64::from_le_bytes(raw);
                if number.is_finite() {
                    AttributeValue::Number(number)
                } else {
                    AttributeValue::Unsupported
                }
            }
            "string" => read_string(process, payload)
                .map(AttributeValue::String)
                .unwrap_or(AttributeValue::Unsupported),
            _ => AttributeValue::Unsupported,
        };
        let target = match kind.as_str() {
            "bool" => Some(AttributeWriteTarget::Bool(payload)),
            "double" => Some(AttributeWriteTarget::Number(payload)),
            "string" => Some(AttributeWriteTarget::String(payload)),
            _ => None,
        };
        if read_value::<[usize; 3]>(process, address)? != record
            || read_value::<usize>(process, add(record[1], 8)?)? != type_name
            || read_value::<[u8; 8]>(process, payload)? != raw
            || read_value::<[u64; 6]>(process, slot[0])? != header
            || read_value::<[usize; 2]>(process, slot_address)? != slot
            || read_value::<[usize; 2]>(process, map)? != bounds
            || read_value::<usize>(process, add(instance, __component_map)?)? != map
        {
            return Ok(None);
        }
        return Ok(Some((value, target)));
    }
    if read_value::<[u64; 6]>(process, slot[0])? != header
        || read_value::<[usize; 2]>(process, slot_address)? != slot
        || read_value::<[usize; 2]>(process, map)? != bounds
        || read_value::<usize>(process, add(instance, __component_map)?)? != map
    {
        return Ok(None);
    }
    Ok(None)
}

fn pointer(address: usize) -> bool {
    (0x1000..0x0000_8000_0000_0000).contains(&address) && address % 8 == 0
}
