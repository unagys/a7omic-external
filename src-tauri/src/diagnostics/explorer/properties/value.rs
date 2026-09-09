use std::sync::OnceLock;

use serde_json::Value;

use crate::process::{ProcessIo, read_value};
use crate::sdk::{Instance, read_string};
use crate::shared::shared_math::{Mat3, Vec2, Vec3};

use super::{PropertyKind, PropertySource, PropertySpec};
use crate::diagnostics::explorer::ExplorerPropertyDto;

pub(super) fn read_property(
    process: &dyn ProcessIo,
    instance: usize,
    primitive: Option<usize>,
    spec: PropertySpec,
) -> ExplorerPropertyDto {
    let base = match spec.source {
        PropertySource::Direct => Some(instance),
        PropertySource::Primitive => primitive,
    };
    let Some(offset) = property_offset(spec.group, spec.key) else {
        return unreadable_property(
            spec.category,
            spec.name,
            "Unavailable",
            kind_name(spec.kind),
        );
    };
    let Some(address) = base.and_then(|base| base.checked_add(offset)) else {
        return unreadable_property(
            spec.category,
            spec.name,
            "Unavailable",
            kind_name(spec.kind),
        );
    };
    match read_property_value(process, address, spec.kind) {
        Ok(value) => readable_property(spec.category, spec.name, &value, kind_name(spec.kind)),
        Err(_) => unreadable_property(spec.category, spec.name, "Unreadable", kind_name(spec.kind)),
    }
}

fn read_property_value(
    process: &dyn ProcessIo,
    address: usize,
    kind: PropertyKind,
) -> Result<String, String> {
    let result = match kind {
        PropertyKind::Bool => {
            (read_value::<u8>(process, address).map_err(string_error)? != 0).to_string()
        }
        PropertyKind::F32 => {
            format_number(read_value::<f32>(process, address).map_err(string_error)? as f64)?
        }
        PropertyKind::F64 => {
            format_number(read_value::<f64>(process, address).map_err(string_error)?)?
        }
        PropertyKind::I32 => read_value::<i32>(process, address)
            .map_err(string_error)?
            .to_string(),
        PropertyKind::I64 => read_value::<i64>(process, address)
            .map_err(string_error)?
            .to_string(),
        PropertyKind::U32 => read_value::<u32>(process, address)
            .map_err(string_error)?
            .to_string(),
        PropertyKind::U64 => read_value::<u64>(process, address)
            .map_err(string_error)?
            .to_string(),
        PropertyKind::String => read_string(process, address).map_err(string_error)?,
        PropertyKind::Vec2 => format_vec2(read_value(process, address).map_err(string_error)?)?,
        PropertyKind::Vec3 | PropertyKind::Color3 => {
            format_vec3(read_value(process, address).map_err(string_error)?)?
        }
        PropertyKind::Mat3 => format_mat3(read_value(process, address).map_err(string_error)?)?,
        PropertyKind::Pointer => {
            let pointer = read_value::<usize>(process, address).map_err(string_error)?;
            format_pointer(process, pointer)
        }
        PropertyKind::Range2 => {
            let value = read_value::<[f32; 2]>(process, address).map_err(string_error)?;
            format_floats(&value)?
        }
        PropertyKind::CFrame => {
            let value = read_value::<[f32; 12]>(process, address).map_err(string_error)?;
            format_floats(&value)?
        }
        PropertyKind::UDim2 => {
            let value = read_value::<[f32; 4]>(process, address).map_err(string_error)?;
            format_floats(&value)?
        }
    };
    Ok(result)
}

pub(super) fn read_primitive_flag(
    process: &dyn ProcessIo,
    primitive: Option<usize>,
    name: &'static str,
    key: &'static str,
) -> ExplorerPropertyDto {
    let Some(address) = primitive
        .zip(property_offset("Primitive", "Flags"))
        .and_then(|(base, offset)| base.checked_add(offset))
    else {
        return unreadable_property("Behavior", name, "Unavailable", "boolean");
    };
    let Some(mask) = property_offset("PrimitiveFlags", key).map(|value| value as u8) else {
        return unreadable_property("Behavior", name, "Unavailable", "boolean");
    };
    match read_value::<u8>(process, address) {
        Ok(flags) => readable_property(
            "Behavior",
            name,
            &(flags & mask != 0).to_string(),
            "boolean",
        ),
        Err(_) => unreadable_property("Behavior", name, "Unreadable", "boolean"),
    }
}

pub(super) fn readable_property(
    category: &str,
    name: &str,
    value: &str,
    value_type: &str,
) -> ExplorerPropertyDto {
    ExplorerPropertyDto {
        category: category.to_string(),
        name: name.to_string(),
        value: value.to_string(),
        value_type: value_type.to_string(),
        readable: true,
    }
}

pub(super) fn unreadable_property(
    category: &str,
    name: &str,
    value: &str,
    value_type: &str,
) -> ExplorerPropertyDto {
    ExplorerPropertyDto {
        category: category.to_string(),
        name: name.to_string(),
        value: value.to_string(),
        value_type: value_type.to_string(),
        readable: false,
    }
}

pub(super) fn property_offset(group: &str, key: &str) -> Option<usize> {
    static __offsets: OnceLock<Value> = OnceLock::new();
    let offsets = __offsets.get_or_init(|| {
        serde_json::from_str(include_str!("../../../../offsets/__offsets.json"))
            .expect("embedded offsets JSON must be valid")
    });
    offsets
        .get("Offsets")?
        .get(group)?
        .get(key)?
        .as_u64()
        .filter(|value| *value != 0)
        .map(|value| value as usize)
}

fn kind_name(kind: PropertyKind) -> &'static str {
    match kind {
        PropertyKind::Bool => "boolean",
        PropertyKind::CFrame => "CFrame",
        PropertyKind::Color3 => "Color3",
        PropertyKind::F32 | PropertyKind::F64 => "number",
        PropertyKind::I32 | PropertyKind::I64 | PropertyKind::U32 | PropertyKind::U64 => "integer",
        PropertyKind::Mat3 => "Rotation",
        PropertyKind::Pointer => "Instance",
        PropertyKind::Range2 => "NumberRange",
        PropertyKind::String => "string",
        PropertyKind::UDim2 => "UDim2",
        PropertyKind::Vec2 => "Vector2",
        PropertyKind::Vec3 => "Vector3",
    }
}

fn format_number(value: f64) -> Result<String, String> {
    if !value.is_finite() {
        return Err("number is not finite".to_string());
    }
    if value == 0.0 {
        return Ok("0".to_string());
    }
    if value.fract().abs() < 0.000_01 {
        return Ok(format!("{value:.0}"));
    }
    Ok(format!("{value:.4}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string())
}

fn format_vec2(value: Vec2) -> Result<String, String> {
    Ok(format!(
        "{}, {}",
        format_number(value.x as f64)?,
        format_number(value.y as f64)?
    ))
}

fn format_vec3(value: Vec3) -> Result<String, String> {
    Ok(format!(
        "{}, {}, {}",
        format_number(value.x as f64)?,
        format_number(value.y as f64)?,
        format_number(value.z as f64)?
    ))
}

fn format_mat3(value: Mat3) -> Result<String, String> {
    format_floats(&value.data)
}

fn format_floats(values: &[f32]) -> Result<String, String> {
    values
        .iter()
        .map(|value| format_number(*value as f64))
        .collect::<Result<Vec<_>, _>>()
        .map(|values| values.join(", "))
}

fn format_pointer(process: &dyn ProcessIo, pointer: usize) -> String {
    if pointer == 0 {
        return "nil".to_string();
    }
    let instance = Instance::new(process, pointer);
    let name = instance.name().unwrap_or_default();
    let class_name = instance.class().unwrap_or_default();
    match (name.is_empty(), class_name.is_empty()) {
        (false, false) => format!("{name} ({class_name})"),
        (false, true) => name,
        _ => format!("0x{pointer:x}"),
    }
}

fn string_error(error: impl ToString) -> String {
    error.to_string()
}
