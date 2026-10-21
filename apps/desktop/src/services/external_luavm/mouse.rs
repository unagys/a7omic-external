use super::*;

#[derive(Clone)]
pub(super) struct LuaMouse {
    pub(super) host: LuaVmHost,
}

impl LuaMouse {
    fn position(&self) -> mlua::Result<Vec2> {

        self.host.check()?;
        self.host
            .target
            .process
            .cursor_position()
            .ok_or_else(|| lua_error("Roblox cursor position is unavailable"))

    }
}

impl UserData for LuaMouse {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {

        fields.add_meta_field(MetaMethod::Type.name(), "Mouse");
        fields.add_field_method_get("X", |_, this| Ok(this.position()?.x));
        fields.add_field_method_get("Y", |_, this| Ok(this.position()?.y));

    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {

        methods.add_meta_method(MetaMethod::ToString, |_, _, ()| Ok("Mouse"));

    }
}
