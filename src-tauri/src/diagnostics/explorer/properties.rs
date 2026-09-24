use std::collections::HashSet;

use crate::process::{ProcessIo, read_value};
use crate::sdk::{Instance, read_string};

use super::{__MAX_DEPTH, ExplorerPropertyDto, SelectedNode};

#[derive(Clone, Copy)]
enum PropertySource {
    Direct,
    Primitive,
}

#[derive(Clone, Copy)]
enum PropertyKind {
    Bool,
    CFrame,
    Color3,
    F32,
    F64,
    I32,
    I64,
    Mat3,
    Pointer,
    Range2,
    String,
    U32,
    U64,
    UDim2,
    Vec2,
    Vec3,
}

#[derive(Clone, Copy)]
struct PropertySpec {
    category: &'static str,
    name: &'static str,
    group: &'static str,
    key: &'static str,
    source: PropertySource,
    kind: PropertyKind,
}

macro_rules! property {
    ($category:literal, $name:literal, $group:literal, $key:literal, $source:ident, $kind:ident) => {
        PropertySpec {
            category: $category,
            name: $name,
            group: $group,
            key: $key,
            source: super::PropertySource::$source,
            kind: super::PropertyKind::$kind,
        }
    };
}

mod base;
mod character;
mod class_effects;
mod class_interaction;
mod class_objects;
mod class_values;
mod class_world;
mod gui;
mod value;

use value::{read_primitive_flag, read_property, readable_property, unreadable_property};

pub(super) fn read_properties(
    process: &dyn ProcessIo,
    selected: &SelectedNode,
) -> Vec<ExplorerPropertyDto> {
    let instance = Instance::new(process, selected.address);
    let mut properties = vec![
        readable_property("Data", "Name", &selected.name, "string"),
        readable_property("Data", "ClassName", &selected.class_name, "string"),
        readable_property("Data", "Parent", &selected.parent_name, "Instance"),
        readable_property(
            "Data",
            "Children",
            &selected.child_count.to_string(),
            "number",
        ),
        unreadable_property("Data", "Archivable", "Unavailable", "boolean"),
    ];

    for name in instance.attribute_names().unwrap_or_default() {
        properties.push(unreadable_property(
            "Attributes",
            &name,
            "Value type unavailable",
            "Attribute",
        ));
    }

    let mut specs = Vec::new();
    let class_name = selected.class_name.as_str();
    let base_part =
        class_inherits(process, selected.address, "BasePart") || is_base_part(class_name);
    let gui_object =
        class_inherits(process, selected.address, "GuiObject") || is_gui_object(class_name);
    if base_part {
        specs.extend_from_slice(base::__BASE_PART_PROPERTIES);
    }
    if class_name == "Camera" {
        specs.extend_from_slice(base::__CAMERA_PROPERTIES);
    }
    if class_name == "Lighting" {
        specs.extend_from_slice(base::__LIGHTING_PROPERTIES);
    }
    if class_name == "Humanoid" {
        specs.extend_from_slice(character::__HUMANOID_PROPERTIES);
    }
    if class_name == "Player" {
        specs.extend_from_slice(character::__PLAYER_PROPERTIES);
    }
    if gui_object {
        specs.extend_from_slice(gui::__GUI_PROPERTIES);
    }
    add_class_specs(class_name, &mut specs);

    let primitive = base_part
        .then(|| instance.primitive().ok().flatten())
        .flatten();
    for spec in specs {
        properties.push(read_property(process, selected.address, primitive, spec));
    }
    if base_part {
        for (name, key) in [
            ("Anchored", "Anchored"),
            ("CanCollide", "CanCollide"),
            ("CanTouch", "CanTouch"),
            ("CanQuery", "CanQuery"),
        ] {
            properties.push(read_primitive_flag(process, primitive, name, key));
        }
    }
    properties
}

fn add_class_specs(class_name: &str, specs: &mut Vec<PropertySpec>) {
    class_world::add(class_name, specs);
    class_objects::add(class_name, specs);
    class_interaction::add(class_name, specs);
    class_effects::add(class_name, specs);
    class_values::add(class_name, specs);
}

fn is_base_part(class_name: &str) -> bool {
    class_name.ends_with("Part")
        || matches!(
            class_name,
            "UnionOperation"
                | "NegateOperation"
                | "PartOperation"
                | "SpawnLocation"
                | "Seat"
                | "VehicleSeat"
        )
}

fn is_gui_object(class_name: &str) -> bool {
    matches!(
        class_name,
        "GuiObject"
            | "GuiButton"
            | "GuiLabel"
            | "Frame"
            | "CanvasGroup"
            | "ScrollingFrame"
            | "TextLabel"
            | "TextButton"
            | "TextBox"
            | "ImageLabel"
            | "ImageButton"
            | "ViewportFrame"
            | "VideoFrame"
    )
}

fn class_inherits(process: &dyn ProcessIo, address: usize, expected: &str) -> bool {
    let Some(class_descriptor) = value::property_offset("Instance", "ClassDescriptor") else {
        return false;
    };
    let Some(class_name) = value::property_offset("Instance", "ClassName") else {
        return false;
    };
    let Some(class_base) = value::property_offset("Instance", "ClassBase") else {
        return false;
    };
    let Ok(mut descriptor) = read_value::<usize>(process, address + class_descriptor) else {
        return false;
    };
    let mut seen = HashSet::new();
    for _ in 0..=__MAX_DEPTH {
        if descriptor == 0 || !seen.insert(descriptor) {
            return false;
        }
        let Ok(name_address) = read_value::<usize>(process, descriptor + class_name) else {
            return false;
        };
        if name_address != 0
            && read_string(process, name_address).is_ok_and(|name| name == expected)
        {
            return true;
        }
        let Ok(base) = read_value::<usize>(process, descriptor + class_base) else {
            return false;
        };
        descriptor = base;
    }
    false
}
