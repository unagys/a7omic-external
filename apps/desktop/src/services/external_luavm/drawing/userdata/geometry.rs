use super::{
    DrawingKind, LuaDrawingObject, LuaVector2, UserDataFields, Value, __drawing_coordinate_limit,
    __drawing_thickness_limit, bounded_number, finite, lua_error, unavailable, vector2,
};

pub(super) fn add_geometry_fields<F: UserDataFields<LuaDrawingObject>>(fields: &mut F) {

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
