use super::{
    Arc, AvatarImage, Cursor, DrawingKind, LuaDrawingObject, LuaString, UserDataFields,
    __drawing_image_dimension_limit, __drawing_image_limit, __drawing_image_memory_limit, __drawing_text_limit,
    lua_error, next_image_key, unavailable,
};

pub(super) fn add_content_fields<F: UserDataFields<LuaDrawingObject>>(fields: &mut F) {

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
            return Err(lua_error("Drawing Font must be a Drawing.Fonts value from 0 through 7"));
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

            DrawingKind::Image { encoded: target, image: target_image, .. } => {

                *target = encoded;
                *target_image = Some(image);
                Ok(())

            }
            kind => Err(unavailable("Data", kind)),

        })

    });

}

fn decode_image(bytes: &[u8]) -> mlua::Result<AvatarImage> {

    if bytes.is_empty() || bytes.len() > __drawing_image_limit {
        return Err(lua_error(format!(
            "Drawing Image data must be between 1 and {__drawing_image_limit} bytes"
        )));
    }
    let mut reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(lua_error)?;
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
