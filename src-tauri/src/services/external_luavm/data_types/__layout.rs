use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LuaRay {
    origin: LuaVector3,
    direction: LuaVector3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LuaUDim {
    scale: f32,
    offset: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LuaUDim2 {
    x: LuaUDim,
    y: LuaUDim,
}

impl UserData for LuaRay {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_meta_field(MetaMethod::Type.name(), "Ray");
        fields.add_field_method_get("Origin", |_, this| Ok(this.origin));
        fields.add_field_method_get("Direction", |_, this| Ok(this.direction));
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| {
            Ok(format!(
                "Ray({:.4}, {:.4}, {:.4}, {:.4}, {:.4}, {:.4})",
                this.origin.x,
                this.origin.y,
                this.origin.z,
                this.direction.x,
                this.direction.y,
                this.direction.z
            ))
        });
    }
}

impl UserData for LuaUDim {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_meta_field(MetaMethod::Type.name(), "UDim");
        fields.add_field_method_get("Scale", |_, this| Ok(this.scale));
        fields.add_field_method_get("Offset", |_, this| Ok(this.offset));
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| {
            Ok(format!("{{{}, {}}}", this.scale, this.offset))
        });
        methods.add_meta_function(
            MetaMethod::Eq,
            |_, (left, right): (UserDataRef<Self>, UserDataRef<Self>)| Ok(*left == *right),
        );
    }
}

impl UserData for LuaUDim2 {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_meta_field(MetaMethod::Type.name(), "UDim2");
        fields.add_field_method_get("X", |_, this| Ok(this.x));
        fields.add_field_method_get("Y", |_, this| Ok(this.y));
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| {
            Ok(format!(
                "{{{}, {}}}, {{{}, {}}}",
                this.x.scale, this.x.offset, this.y.scale, this.y.offset
            ))
        });
        methods.add_meta_function(
            MetaMethod::Eq,
            |_, (left, right): (UserDataRef<Self>, UserDataRef<Self>)| Ok(*left == *right),
        );
    }
}

fn number(value: &Value, name: &str) -> mlua::Result<f32> {
    match value {
        Value::Integer(value) => Ok(*value as f32),
        Value::Number(value) => Ok(*value as f32),
        _ => Err(lua_error(format!("{name} expects numbers"))),
    }
}

fn offset(value: &Value, name: &str) -> mlua::Result<i32> {
    let value = match value {
        Value::Integer(value) => *value as f64,
        Value::Number(value) => *value,
        _ => return Err(lua_error(format!("{name} offset expects a number"))),
    };
    if !value.is_finite()
        || value.fract() != 0.0
        || value < i32::MIN as f64
        || value > i32::MAX as f64
    {
        return Err(lua_error(format!("{name} offset must be a 32-bit integer")));
    }

    Ok(value as i32)
}

fn udim(value: &Value, name: &str) -> mlua::Result<LuaUDim> {
    let Value::UserData(value) = value else {
        return Err(lua_error(format!("{name} expects UDim values")));
    };
    if !value.is::<LuaUDim>() {
        return Err(lua_error(format!("{name} expects UDim values")));
    }

    Ok(*value.borrow::<LuaUDim>()?)
}

fn udim2_new(arguments: Variadic<Value>) -> mlua::Result<LuaUDim2> {
    match arguments.as_slice() {
        [x, y] => Ok(LuaUDim2 {
            x: udim(x, "UDim2.new")?,
            y: udim(y, "UDim2.new")?,
        }),
        [x_scale, x_offset, y_scale, y_offset] => Ok(LuaUDim2 {
            x: LuaUDim {
                scale: number(x_scale, "UDim2.new")?,
                offset: offset(x_offset, "UDim2.new")?,
            },
            y: LuaUDim {
                scale: number(y_scale, "UDim2.new")?,
                offset: offset(y_offset, "UDim2.new")?,
            },
        }),
        _ => Err(lua_error(
            "UDim2.new expects two UDim values or four numbers",
        )),
    }
}

pub(super) fn install_layout_types(lua: &Lua, globals: &mlua::Table) -> mlua::Result<()> {
    let ray = lua.create_table()?;
    ray.set(
        "new",
        lua.create_function(
            |_, (origin, direction): (UserDataRef<LuaVector3>, UserDataRef<LuaVector3>)| {
                Ok(LuaRay {
                    origin: *origin,
                    direction: *direction,
                })
            },
        )?,
    )?;
    globals.set("Ray", ray)?;

    let udim = lua.create_table()?;
    udim.set(
        "new",
        lua.create_function(|_, (scale, offset): (f32, i32)| Ok(LuaUDim { scale, offset }))?,
    )?;
    globals.set("UDim", udim)?;

    let udim2 = lua.create_table()?;
    udim2.set(
        "new",
        lua.create_function(|_, arguments: Variadic<Value>| udim2_new(arguments))?,
    )?;
    udim2.set(
        "fromOffset",
        lua.create_function(|_, (x, y): (i32, i32)| {
            Ok(LuaUDim2 {
                x: LuaUDim {
                    scale: 0.0,
                    offset: x,
                },
                y: LuaUDim {
                    scale: 0.0,
                    offset: y,
                },
            })
        })?,
    )?;
    udim2.set(
        "fromScale",
        lua.create_function(|_, (x, y): (f32, f32)| {
            Ok(LuaUDim2 {
                x: LuaUDim {
                    scale: x,
                    offset: 0,
                },
                y: LuaUDim {
                    scale: y,
                    offset: 0,
                },
            })
        })?,
    )?;
    globals.set("UDim2", udim2)?;

    Ok(())
}
