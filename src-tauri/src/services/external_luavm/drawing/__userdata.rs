use super::*;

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

    fn update(
        &self,
        update: impl FnOnce(&mut DrawingObjectState) -> mlua::Result<()>,
    ) -> mlua::Result<()> {
        self.host.check()?;
        let mut state = self.host.drawings.lock();
        let object = state
            .objects
            .get_mut(&self.id)
            .ok_or_else(|| lua_error("DrawingObject was removed"))?;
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

        fields.add_field_method_get("Size", |lua, this| match this.object()?.kind {
            DrawingKind::Square { size, .. } | DrawingKind::Image { size, .. } => {
                Ok(Value::UserData(lua.create_userdata(size)?))
            }
            DrawingKind::Text { size, .. } => Ok(Value::Number(f64::from(size))),
            kind => Err(unavailable("Size", &kind)),
        });
        fields.add_field_method_set("Size", |_, this, value: Value| {
            this.update(|object| match &mut object.kind {
                DrawingKind::Square { size, .. } | DrawingKind::Image { size, .. } => {
                    *size = vector2(value, "Size")?;
                    Ok(())
                }
                DrawingKind::Text { size, .. } => {
                    *size = bounded_number(value, "Size", 1.0, 256.0)?;
                    Ok(())
                }
                kind => Err(unavailable("Size", kind)),
            })
        });
        fields.add_field_method_get("FontSize", |_, this| match this.object()?.kind {
            DrawingKind::Text { size, .. } => Ok(size),
            kind => Err(unavailable("FontSize", &kind)),
        });
        fields.add_field_method_set("FontSize", |_, this, value: Value| {
            let value = bounded_number(value, "FontSize", 1.0, 256.0)?;
            this.update(|object| match &mut object.kind {
                DrawingKind::Text { size, .. } => {
                    *size = value;
                    Ok(())
                }
                kind => Err(unavailable("FontSize", kind)),
            })
        });
        fields.add_field_method_get("Rounding", |_, this| match this.object()?.kind {
            DrawingKind::Square { rounding, .. } | DrawingKind::Image { rounding, .. } => {
                Ok(rounding)
            }
            kind => Err(unavailable("Rounding", &kind)),
        });
        fields.add_field_method_set("Rounding", |_, this, value: Value| {
            let value = bounded_number(value, "Rounding", 0.0, __drawing_coordinate_limit)?;
            this.update(|object| match &mut object.kind {
                DrawingKind::Square { rounding, .. } | DrawingKind::Image { rounding, .. } => {
                    *rounding = value;
                    Ok(())
                }
                kind => Err(unavailable("Rounding", kind)),
            })
        });
        fields.add_field_method_get("Corner", |_, this| match this.object()?.kind {
            DrawingKind::Square { rounding, .. } => Ok(rounding),
            kind => Err(unavailable("Corner", &kind)),
        });
        fields.add_field_method_set("Corner", |_, this, value: Value| {
            let value = bounded_number(value, "Corner", 0.0, __drawing_coordinate_limit)?;
            this.update(|object| match &mut object.kind {
                DrawingKind::Square { rounding, .. } => {
                    *rounding = value;
                    Ok(())
                }
                kind => Err(unavailable("Corner", kind)),
            })
        });
        fields.add_field_method_get("Filled", |_, this| match this.object()?.kind {
            DrawingKind::Square { filled, .. }
            | DrawingKind::Circle { filled, .. }
            | DrawingKind::Triangle { filled, .. }
            | DrawingKind::Quad { filled, .. } => Ok(filled),
            kind => Err(unavailable("Filled", &kind)),
        });
        fields.add_field_method_set("Filled", |_, this, value: bool| {
            this.update(|object| match &mut object.kind {
                DrawingKind::Square { filled, .. }
                | DrawingKind::Circle { filled, .. }
                | DrawingKind::Triangle { filled, .. }
                | DrawingKind::Quad { filled, .. } => {
                    *filled = value;
                    Ok(())
                }
                kind => Err(unavailable("Filled", kind)),
            })
        });
        fields.add_field_method_get("Thickness", |_, this| match this.object()?.kind {
            DrawingKind::Square { thickness, .. }
            | DrawingKind::Line { thickness, .. }
            | DrawingKind::Circle { thickness, .. }
            | DrawingKind::Triangle { thickness, .. }
            | DrawingKind::Quad { thickness, .. } => Ok(thickness),
            kind => Err(unavailable("Thickness", &kind)),
        });
        fields.add_field_method_set("Thickness", |_, this, value: f32| {
            let value = finite(value, "Thickness", 0.5, __drawing_thickness_limit)?;
            this.update(|object| match &mut object.kind {
                DrawingKind::Square { thickness, .. }
                | DrawingKind::Line { thickness, .. }
                | DrawingKind::Circle { thickness, .. }
                | DrawingKind::Triangle { thickness, .. }
                | DrawingKind::Quad { thickness, .. } => {
                    *thickness = value;
                    Ok(())
                }
                kind => Err(unavailable("Thickness", kind)),
            })
        });

        vector_field(fields, "From", |kind| match kind {
            DrawingKind::Line { from, .. } => Some(from),
            _ => None,
        });
        vector_field(fields, "To", |kind| match kind {
            DrawingKind::Line { to, .. } => Some(to),
            _ => None,
        });
        vector_field(fields, "PointA", |kind| match kind {
            DrawingKind::Triangle { points, .. } => Some(&mut points[0]),
            DrawingKind::Quad { points, .. } => Some(&mut points[0]),
            _ => None,
        });
        vector_field(fields, "PointB", |kind| match kind {
            DrawingKind::Triangle { points, .. } => Some(&mut points[1]),
            DrawingKind::Quad { points, .. } => Some(&mut points[1]),
            _ => None,
        });
        vector_field(fields, "PointC", |kind| match kind {
            DrawingKind::Triangle { points, .. } => Some(&mut points[2]),
            DrawingKind::Quad { points, .. } => Some(&mut points[2]),
            _ => None,
        });
        vector_field(fields, "PointD", |kind| match kind {
            DrawingKind::Quad { points, .. } => Some(&mut points[3]),
            _ => None,
        });

        fields.add_field_method_get("Radius", |_, this| match this.object()?.kind {
            DrawingKind::Circle { radius, .. } => Ok(radius),
            kind => Err(unavailable("Radius", &kind)),
        });
        fields.add_field_method_set("Radius", |_, this, value: f32| {
            let value = finite(value, "Radius", 0.0, __drawing_coordinate_limit)?;
            this.update(|object| match &mut object.kind {
                DrawingKind::Circle { radius, .. } => {
                    *radius = value;
                    Ok(())
                }
                kind => Err(unavailable("Radius", kind)),
            })
        });
        fields.add_field_method_get("NumSides", |_, this| match this.object()?.kind {
            DrawingKind::Circle { sides, .. } => Ok(sides),
            kind => Err(unavailable("NumSides", &kind)),
        });
        fields.add_field_method_set("NumSides", |_, this, value: u16| {
            if !(3..=256).contains(&value) {
                return Err(lua_error("NumSides must be between 3 and 256"));
            }
            this.update(|object| match &mut object.kind {
                DrawingKind::Circle { sides, .. } => {
                    *sides = value;
                    Ok(())
                }
                kind => Err(unavailable("NumSides", kind)),
            })
        });

        fields.add_field_method_get("Text", |_, this| match this.object()?.kind {
            DrawingKind::Text { text, .. } => Ok(text),
            kind => Err(unavailable("Text", &kind)),
        });
        fields.add_field_method_set("Text", |_, this, value: String| {
            if value.len() > __drawing_text_limit {
                return Err(lua_error(format!(
                    "Drawing Text exceeds {__drawing_text_limit} bytes"
                )));
            }
            this.update(|object| match &mut object.kind {
                DrawingKind::Text { text, .. } => {
                    *text = value;
                    Ok(())
                }
                kind => Err(unavailable("Text", kind)),
            })
        });
        fields.add_field_method_get("Outline", |_, this| match this.object()?.kind {
            DrawingKind::Text { outline, .. } => Ok(outline),
            kind => Err(unavailable("Outline", &kind)),
        });
        fields.add_field_method_set("Outline", |_, this, value: bool| {
            this.update(|object| match &mut object.kind {
                DrawingKind::Text { outline, .. } => {
                    *outline = value;
                    Ok(())
                }
                kind => Err(unavailable("Outline", kind)),
            })
        });
        fields.add_field_method_get("Center", |_, this| match this.object()?.kind {
            DrawingKind::Text { center, .. } => Ok(center),
            kind => Err(unavailable("Center", &kind)),
        });
        fields.add_field_method_set("Center", |_, this, value: bool| {
            this.update(|object| match &mut object.kind {
                DrawingKind::Text { center, .. } => {
                    *center = value;
                    Ok(())
                }
                kind => Err(unavailable("Center", kind)),
            })
        });
        fields.add_field_method_get("Font", |_, this| match this.object()?.kind {
            DrawingKind::Text { font, .. } => Ok(font),
            kind => Err(unavailable("Font", &kind)),
        });
        fields.add_field_method_set("Font", |_, this, value: u8| {
            if value > 7 {
                return Err(lua_error(
                    "Drawing Font must be a Drawing.Fonts value from 0 through 7",
                ));
            }
            this.update(|object| match &mut object.kind {
                DrawingKind::Text { font, .. } => {
                    *font = value;
                    Ok(())
                }
                kind => Err(unavailable("Font", kind)),
            })
        });

        fields.add_field_method_get("Data", |lua, this| match this.object()?.kind {
            DrawingKind::Image { encoded, .. } => lua.create_string(encoded.as_ref()),
            kind => Err(unavailable("Data", &kind)),
        });
        fields.add_field_method_set("Data", |_, this, value: LuaString| {
            let bytes = value.as_bytes();
            if !matches!(this.object()?.kind, DrawingKind::Image { .. }) {
                return Err(lua_error("Data is unavailable on this DrawingObject"));
            }
            let image = decode_image(bytes.as_ref())?;
            let encoded: Arc<[u8]> = Arc::from(bytes.as_ref());
            this.update(|object| match &mut object.kind {
                DrawingKind::Image {
                    encoded: target,
                    image: target_image,
                    ..
                } => {
                    *target = encoded;
                    *target_image = Some(image);
                    Ok(())
                }
                kind => Err(unavailable("Data", kind)),
            })
        });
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
                    color: LuaColor3 {
                        r: 1.0,
                        g: 1.0,
                        b: 1.0,
                    },
                    transparency: 1.0,
                    visible: false,
                    position: LuaVector2::default(),
                    z_index: 0,
                },
            );

            Ok(LuaDrawingObject {
                host: new_host.clone(),
                id,
            })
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

fn vector_field<F, A>(fields: &mut F, name: &'static str, access: A)
where
    F: UserDataFields<LuaDrawingObject>,
    A: Fn(&mut DrawingKind) -> Option<&mut LuaVector2> + Copy + Send + Sync + 'static,
{
    fields.add_field_method_get(name, move |_, this| {
        let mut object = this.object()?;
        let kind_name = object.kind.name();
        access(&mut object.kind)
            .copied()
            .ok_or_else(|| lua_error(format!("{name} is unavailable on Drawing {kind_name}")))
    });
    fields.add_field_method_set(name, move |_, this, value: Value| {
        let value = vector2(value, name)?;
        this.update(|object| {
            let kind_name = object.kind.name();
            let target = access(&mut object.kind).ok_or_else(|| {
                lua_error(format!("{name} is unavailable on Drawing {kind_name}"))
            })?;
            *target = value;
            Ok(())
        })
    });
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

fn decode_image(bytes: &[u8]) -> mlua::Result<AvatarImage> {
    if bytes.is_empty() || bytes.len() > __drawing_image_limit {
        return Err(lua_error(format!(
            "Drawing Image data must be between 1 and {__drawing_image_limit} bytes"
        )));
    }
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(lua_error)?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(__drawing_image_dimension_limit);
    limits.max_image_height = Some(__drawing_image_dimension_limit);
    limits.max_alloc = Some(__drawing_image_memory_limit);
    reader.limits(limits);
    let decoded = reader.decode().map_err(lua_error)?.to_rgba8();
    let (width, height) = decoded.dimensions();
    let pixels = decoded.into_raw();
    if width == 0
        || height == 0
        || pixels.len() as u64 > __drawing_image_memory_limit
        || pixels.len() != width as usize * height as usize * 4
    {
        return Err(lua_error("Drawing Image decoded dimensions are invalid"));
    }

    Ok(AvatarImage {
        key: next_image_key(),
        width,
        height,
        pixels: Arc::from(pixels),
    })
}
