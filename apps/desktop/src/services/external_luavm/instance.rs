use super::*;
use super::http;
use values::{
    attribute_to_lua, bounded_number, checked_color, checked_rotation, checked_vector, finite_number, integer,
    lua_cframe, lua_color3, lua_vector3, read_u64_field,
};

#[path = "instance/hierarchy.rs"]
mod hierarchy;
#[path = "instance/identity.rs"]
mod identity;
#[path = "instance/methods.rs"]
mod methods;
#[path = "instance/properties.rs"]
mod properties;
#[path = "instance/values.rs"]
mod values;
#[path = "instance/writes.rs"]
mod writes;

#[derive(Clone)]
pub(super) struct LuaInstance {
    pub(super) host: LuaVmHost,
    pub(super) address: usize,
}

impl LuaInstance {
    fn sdk(&self) -> Instance<'_> {

        Instance::new(self.host.target.process.as_ref(), self.address)

    }

    fn check(&self) -> mlua::Result<()> {

        self.host.check()

    }

    fn checked_address(&self, offset: usize) -> mlua::Result<usize> {

        self.address.checked_add(offset).ok_or_else(|| lua_error("external address overflow"))

    }

    fn require_class(&self, expected: &str, property: &str) -> mlua::Result<()> {

        let class = self.class()?;
        if !class_is_a(&class, expected) {
            return Err(lua_error(format!("{property} is unavailable on {class}")));
        }

        Ok(())

    }

    pub(super) fn require_service(&self, address: usize, service: &str, property: &str) -> mlua::Result<()> {

        self.check()?;
        if address == 0 || self.address != address {
            return Err(lua_error(format!(
                "{property} is only available on {service}"
            )));
        }

        Ok(())

    }

    fn require_http_service(&self, method: &str) -> mlua::Result<()> {

        let class = self.class()?;
        let name = self.name()?;
        if class != "HttpService" && name != "HttpService" {
            return Err(lua_error(format!(
                "{method} is only available on HttpService"
            )));
        }

        Ok(())

    }

    fn require_named_service(&self, service: &str, property: &str) -> mlua::Result<()> {

        let class = self.class()?;
        if class == service || self.name()? == service {
            return Ok(());
        }

        Err(lua_error(format!(
            "{property} is only available on {service}"
        )))

    }

    pub(super) fn name(&self) -> mlua::Result<String> {

        self.check()?;
        self.sdk().name().map_err(lua_error)

    }

    fn class(&self) -> mlua::Result<String> {

        self.check()?;
        self.sdk().class().map_err(lua_error)

    }
}

impl UserData for LuaInstance {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {

        Self::register_identity(fields);
        Self::register_properties(fields);

    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {

        Self::register_methods(methods);

    }
}

pub(super) fn instance_table(lua: &Lua, instances: Vec<LuaInstance>) -> mlua::Result<mlua::Table> {

    let table = lua.create_table_with_capacity(instances.len(), 0)?;
    for (index, instance) in instances.into_iter().enumerate() {
        table.set(index + 1, instance)?;
    }

    Ok(table)

}

pub(super) fn class_is_a(class: &str, requested: &str) -> bool {

    if class == requested || requested == "Instance" {
        return true;
    }
    match requested {

        "BasePart" => matches!(
            class,
            "Part"
                | "MeshPart"
                | "UnionOperation"
                | "WedgePart"
                | "CornerWedgePart"
                | "TrussPart"
                | "SpawnLocation"
                | "NegateOperation"
                | "IntersectOperation"
                | "Seat"
                | "VehicleSeat"
        ),
        "GuiObject" => matches!(
            class,
            "Frame"
                | "ScrollingFrame"
                | "TextLabel"
                | "TextButton"
                | "TextBox"
                | "ImageLabel"
                | "ImageButton"
                | "ViewportFrame"
                | "VideoFrame"
                | "CanvasGroup"
        ),
        "ValueBase" => matches!(
            class,
            "BoolValue"
                | "BrickColorValue"
                | "CFrameValue"
                | "Color3Value"
                | "IntValue"
                | "NumberValue"
                | "ObjectValue"
                | "RayValue"
                | "StringValue"
                | "Vector3Value"
        ),
        "LuaSourceContainer" => matches!(class, "Script" | "LocalScript" | "ModuleScript"),
        _ => false,

    }

}

#[cfg(test)]
#[path = "../../../tests/unit/services/external_luavm/instance/inline_traversal_tests.rs"]
mod tests;
