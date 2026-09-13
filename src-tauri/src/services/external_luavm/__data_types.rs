use super::*;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct LuaVector2 {
    pub(super) x: f32,
    pub(super) y: f32,
}

impl UserData for LuaVector2 {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_meta_field(MetaMethod::Type.name(), "Vector2");
        fields.add_field_method_get("X", |_, this| Ok(this.x));
        fields.add_field_method_get("Y", |_, this| Ok(this.y));
        fields.add_field_method_get("Magnitude", |_, this| Ok(this.x.hypot(this.y)));
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| {
            Ok(format!("{}, {}", this.x, this.y))
        });
        methods.add_meta_method(
            MetaMethod::Add,
            |_, this, other: UserDataRef<LuaVector2>| {
                Ok(Self {
                    x: this.x + other.x,
                    y: this.y + other.y,
                })
            },
        );
        methods.add_meta_method(
            MetaMethod::Sub,
            |_, this, other: UserDataRef<LuaVector2>| {
                Ok(Self {
                    x: this.x - other.x,
                    y: this.y - other.y,
                })
            },
        );
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct LuaColor3 {
    pub(super) r: f32,
    pub(super) g: f32,
    pub(super) b: f32,
}

impl UserData for LuaColor3 {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_meta_field(MetaMethod::Type.name(), "Color3");
        fields.add_field_method_get("R", |_, this| Ok(this.r));
        fields.add_field_method_get("G", |_, this| Ok(this.g));
        fields.add_field_method_get("B", |_, this| Ok(this.b));
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| {
            Ok(format!("{}, {}, {}", this.r, this.g, this.b))
        });
    }
}
pub(super) fn color_from_hsv(h: f32, s: f32, v: f32) -> LuaColor3 {
    let h = h.rem_euclid(1.0) * 6.0;
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let chroma = v * s;
    let x = chroma * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match h as u8 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let offset = v - chroma;

    LuaColor3 {
        r: r + offset,
        g: g + offset,
        b: b + offset,
    }
}

pub(super) fn color_from_hex(value: &str) -> mlua::Result<LuaColor3> {
    let value = value.trim().trim_start_matches('#');
    if value.len() != 6 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(lua_error("Color3.fromHex expects six hexadecimal digits"));
    }
    let parse = |range| u8::from_str_radix(&value[range], 16).map_err(lua_error);

    Ok(LuaColor3 {
        r: f32::from(parse(0..2)?) / 255.0,
        g: f32::from(parse(2..4)?) / 255.0,
        b: f32::from(parse(4..6)?) / 255.0,
    })
}

pub(super) fn install_data_types(lua: &Lua, globals: &mlua::Table) -> mlua::Result<()> {
    super::__input::install_input_enums(lua, globals)?;
    let vector2 = lua.create_table()?;
    vector2.set(
        "new",
        lua.create_function(|_, (x, y): (f32, f32)| Ok(LuaVector2 { x, y }))?,
    )?;
    vector2.set("zero", LuaVector2::default())?;
    globals.set("Vector2", vector2)?;

    super::__vector3::install_vector3(lua, globals)?;
    super::__cframe::install_cframe(lua, globals)?;
    super::__layout::install_layout_types(lua, globals)?;

    let color3 = lua.create_table()?;
    color3.set(
        "new",
        lua.create_function(|_, (r, g, b): (f32, f32, f32)| Ok(LuaColor3 { r, g, b }))?,
    )?;
    color3.set(
        "fromRGB",
        lua.create_function(|_, (r, g, b): (u8, u8, u8)| {
            Ok(LuaColor3 {
                r: f32::from(r) / 255.0,
                g: f32::from(g) / 255.0,
                b: f32::from(b) / 255.0,
            })
        })?,
    )?;
    color3.set(
        "fromHSV",
        lua.create_function(|_, (h, s, v): (f32, f32, f32)| Ok(color_from_hsv(h, s, v)))?,
    )?;
    color3.set(
        "fromHex",
        lua.create_function(|_, value: String| color_from_hex(&value))?,
    )?;
    globals.set("Color3", color3)?;

    Ok(())
}
