use super::*;
use content::add_content_fields;
use geometry::add_geometry_fields;

#[path = "userdata/content.rs"]
mod content;
#[path = "userdata/geometry.rs"]
mod geometry;

#[derive(Clone)]
pub(in crate::services::external_luavm) struct LuaDrawingObject {
    host: LuaVmHost,
    id: u64,
}

impl LuaDrawingObject {
    fn object(&self) -> mlua::Result<DrawingObjectState> {

        self.host.check()?;
        self.host
            .drawings
            .lock()
            .objects
            .get(&self.id)
            .cloned()
            .ok_or_else(|| lua_error("DrawingObject was removed"))

    }

    fn update(&self, update: impl FnOnce(&mut DrawingObjectState) -> mlua::Result<()>) -> mlua::Result<()> {

        self.host.check()?;
        let mut state = self.host.drawings.lock();
        let object = state.objects.get_mut(&self.id).ok_or_else(|| lua_error("DrawingObject was removed"))?;
        update(object)

    }

    fn remove(&self) -> mlua::Result<()> {

        self.host.check()?;
        self.host.drawings.lock().objects.remove(&self.id);

        Ok(())

    }
}

impl UserData for LuaDrawingObject {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {

        fields.add_meta_field(MetaMethod::Type.name(), "DrawingObject");
        fields.add_field_method_get("Type", |_, this| Ok(this.object()?.kind.name()));
        fields.add_field_method_get("Removed", |_, this| {
            Ok(!this.host.drawings.lock().objects.contains_key(&this.id))
        });
        fields.add_field_method_get("Color", |_, this| Ok(this.object()?.color));
        fields.add_field_method_set("Color", |_, this, value: Value| {

            let value = color3(value)?;
            this.update(|object| {

                object.color = value;
                Ok(())

            })

        });
        fields.add_field_method_get("Transparency", |_, this| Ok(this.object()?.transparency));
        fields.add_field_method_set("Transparency", |_, this, value: f32| {

            let value = unit(value, "Transparency")?;
            this.update(|object| {

                object.transparency = value;
                Ok(())

            })

        });
        fields.add_field_method_get("Visible", |_, this| Ok(this.object()?.visible));
        fields.add_field_method_set("Visible", |_, this, value: bool| {
            this.update(|object| {

                object.visible = value;
                Ok(())

            })
        });
        fields.add_field_method_get("Position", |_, this| Ok(this.object()?.position));
        fields.add_field_method_set("Position", |_, this, value: Value| {

            let value = vector2(value, "Position")?;
            this.update(|object| {

                object.position = value;
                Ok(())

            })

        });
        fields.add_field_method_get("ZIndex", |_, this| Ok(this.object()?.z_index));
        fields.add_field_method_set("ZIndex", |_, this, value: f64| {

            if !value.is_finite()
                || value.fract() != 0.0
                || !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&value)
            {
                return Err(lua_error("ZIndex must be a signed 32-bit integer"));
            }
            this.update(|object| {

                object.z_index = value as i32;
                Ok(())

            })

        });

        add_geometry_fields(fields);

        add_content_fields(fields);

    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {

        methods.add_method("Remove", |_, this, ()| this.remove());
        methods.add_method("Destroy", |_, this, ()| this.remove());
        methods.add_method("remove", |_, this, ()| this.remove());
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| {
            Ok(match this.object() {

                Ok(object) => format!("DrawingObject({})", object.kind.name()),
                Err(_) => "DrawingObject(removed)".to_string(),

            })
        });

    }
}

pub(in crate::services::external_luavm) fn install_drawing(
    lua: &Lua,
    globals: &mlua::Table,
    host: LuaVmHost,
) -> mlua::Result<()> {

    let drawing = lua.create_table()?;
    let new_host = host.clone();
    drawing.set(
        "new",
        lua.create_function(move |_, kind: String| {

            new_host.check()?;
            let kind = DrawingKind::new(&kind)?;
            let mut state = new_host.drawings.lock();
            if state.objects.len() >= __drawing_object_limit {
                return Err(lua_error(format!(
                    "Drawing object limit is {__drawing_object_limit}"
                )));
            }
            let id = state.next_id;
            state.next_id = state.next_id.wrapping_add(1).max(1);
            state.objects.insert(
                id,
                DrawingObjectState {
                    id,
                    kind,
                    color: LuaColor3 { r: 1.0, g: 1.0, b: 1.0 },
                    transparency: 1.0,
                    visible: false,
                    position: LuaVector2::default(),
                    z_index: 0,
                },
            );

            Ok(LuaDrawingObject { host: new_host.clone(), id })

        })?,
    )?;
    drawing.set(
        "clear",
        lua.create_function(move |_, ()| {

            host.check()?;
            host.drawings.lock().objects.clear();
            Ok(())

        })?,
    )?;
    let fonts = lua.create_table()?;
    for (name, value) in [
        ("UI", 0_u8),
        ("System", 1),
        ("SystemBold", 2),
        ("Monospace", 3),
        ("Minecraft", 4),
        ("Pixel", 5),
        ("Fortnite", 6),
        ("ProximaSoftBold", 7),
    ] {
        fonts.set(name, value)?;
    }
    drawing.set("Fonts", fonts)?;
    globals.set("Drawing", drawing)?;

    Ok(())

}

fn vector2(value: Value, property: &str) -> mlua::Result<LuaVector2> {

    let Value::UserData(value) = value else {
        return Err(lua_error(format!("{property} requires Vector2")));
    };
    let value = *value.borrow::<LuaVector2>()?;
    if !value.x.is_finite()
        || !value.y.is_finite()
        || value.x.abs() > __drawing_coordinate_limit
        || value.y.abs() > __drawing_coordinate_limit
    {
        return Err(lua_error(format!(
            "{property} components must be finite and within {__drawing_coordinate_limit}"
        )));
    }

    Ok(value)

}

fn color3(value: Value) -> mlua::Result<LuaColor3> {

    let Value::UserData(value) = value else {
        return Err(lua_error("Color requires Color3"));
    };
    let value = *value.borrow::<LuaColor3>()?;
    if ![value.r, value.g, value.b]
        .iter()
        .all(|component| component.is_finite() && (0.0..=1.0).contains(component))
    {
        return Err(lua_error("Color components must be between 0 and 1"));
    }

    Ok(value)

}

fn bounded_number(value: Value, property: &str, minimum: f32, maximum: f32) -> mlua::Result<f32> {

    let value = match value {

        Value::Integer(value) => value as f64,
        Value::Number(value) => value,
        _ => return Err(lua_error(format!("{property} requires a number"))),

    };
    finite(value as f32, property, minimum, maximum)

}

fn finite(value: f32, property: &str, minimum: f32, maximum: f32) -> mlua::Result<f32> {

    if !value.is_finite() || !(minimum..=maximum).contains(&value) {
        return Err(lua_error(format!(
            "{property} must be finite and between {minimum} and {maximum}"
        )));
    }

    Ok(value)

}

fn unit(value: f32, property: &str) -> mlua::Result<f32> {

    finite(value, property, 0.0, 1.0)

}

fn unavailable(property: &str, kind: &DrawingKind) -> LuaError {

    lua_error(format!(
        "{property} is unavailable on Drawing {}",
        kind.name()
    ))

}
