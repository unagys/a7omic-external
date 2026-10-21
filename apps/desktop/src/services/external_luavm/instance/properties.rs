use super::*;

impl LuaInstance {
    pub(super) fn register_properties<F: UserDataFields<Self>>(fields: &mut F) {

        fields.add_field_method_get("Position", |_, this| {

            let class = this.class()?;
            if class == "Camera" {
                return this.read_vec3(offsets::camera::position());
            }
            if !class_is_a(&class, "BasePart") {
                return Err(lua_error(format!("Position is unavailable on {class}")));
            }
            this.sdk()
                .position()
                .map_err(lua_error)?
                .map(LuaVector3::from)
                .ok_or_else(|| lua_error("Position is unavailable for this instance"))

        });
        fields.add_field_method_set("Position", |_, this, value: Value| {
            this.set_position(lua_vector3(value, "Position")?)
        });
        fields.add_field_method_get("CFrame", |_, this| {

            this.check()?;
            let (position_address, rotation_address) = this.cframe_addresses()?;
            let position = crate::process::read_value::<Vec3>(this.host.target.process.as_ref(), position_address)
                .map_err(lua_error)?;
            let rotation = crate::process::read_value::<Mat3>(this.host.target.process.as_ref(), rotation_address)
                .map_err(lua_error)?;

            Ok(LuaCFrame::from_position_rotation(position.into(), rotation.data))

        });
        fields.add_field_method_set("CFrame", |_, this, value: Value| {
            this.set_cframe(lua_cframe(value, "CFrame")?)
        });
        fields.add_field_method_get("Velocity", |_, this| {

            this.require_class("BasePart", "Velocity")?;
            this.sdk()
                .velocity()
                .map_err(lua_error)?
                .map(LuaVector3::from)
                .ok_or_else(|| lua_error("Velocity is unavailable for this instance"))

        });
        fields.add_field_method_set("Velocity", |_, this, value: Value| {

            let value = checked_vector(lua_vector3(value, "Velocity")?, "Velocity", false)?;
            this.write_primitive(offsets::primitive::assembly_linear_velocity(), &value, "Velocity")

        });
        fields.add_field_method_get("AssemblyLinearVelocity", |_, this| {

            this.require_class("BasePart", "AssemblyLinearVelocity")?;
            this.sdk()
                .velocity()
                .map_err(lua_error)?
                .map(LuaVector3::from)
                .ok_or_else(|| lua_error("AssemblyLinearVelocity is unavailable for this instance"))

        });
        fields.add_field_method_set("AssemblyLinearVelocity", |_, this, value: Value| {

            let value = checked_vector(lua_vector3(value, "AssemblyLinearVelocity")?, "AssemblyLinearVelocity", false)?;
            this.write_primitive(offsets::primitive::assembly_linear_velocity(), &value, "AssemblyLinearVelocity")

        });
        fields.add_field_method_get("Size", |_, this| {

            this.require_class("BasePart", "Size")?;
            this.sdk()
                .size()
                .map_err(lua_error)?
                .map(LuaVector3::from)
                .ok_or_else(|| lua_error("Size is unavailable for this instance"))

        });
        fields.add_field_method_set("Size", |_, this, value: Value| {

            let value = checked_vector(lua_vector3(value, "Size")?, "Size", true)?;
            this.write_primitive(offsets::primitive::size(), &value, "Size")

        });
        fields.add_field_method_get("Transparency", |_, this| {

            this.require_class("BasePart", "Transparency")?;
            this.sdk().transparency().map_err(lua_error)

        });
        fields.add_field_method_set("Transparency", |_, this, value: Value| {

            this.require_class("BasePart", "Transparency")?;
            let value = bounded_number(value, "Transparency", 0.0, 1.0)? as f32;
            this.write_direct(offsets::base_part::transparency(), &value, "Transparency")

        });
        fields.add_field_method_get("Color", |_, this| {

            this.require_class("BasePart", "Color")?;
            this.read_color(offsets::base_part::color3())

        });
        fields.add_field_method_set("Color", |_, this, value: Value| {

            this.require_class("BasePart", "Color")?;
            let value = checked_color(lua_color3(value, "Color")?, "Color")?;
            this.write_direct(offsets::base_part::color3(), &value, "Color")

        });
        fields.add_field_method_get("CanCollide", |_, this| {

            this.require_class("BasePart", "CanCollide")?;
            let primitive = this
                .sdk()
                .primitive()
                .map_err(lua_error)?
                .ok_or_else(|| lua_error("CanCollide is unavailable for this instance"))?;
            let flags = crate::process::read_value::<u8>(
                this.host.target.process.as_ref(),
                primitive
                    .checked_add(offsets::primitive::flags())
                    .ok_or_else(|| lua_error("external address overflow"))?,
            )
            .map_err(lua_error)?;
            Ok(flags & offsets::primitive_flags::can_collide() as u8 != 0)

        });
        fields.add_field_method_set("CanCollide", |_, this, value: bool| {
            this.set_can_collide(value)
        });
        fields.add_field_method_get("MeshId", |_, this| {

            this.require_class("MeshPart", "MeshId")?;
            read_string(this.host.target.process.as_ref(), this.checked_address(offsets::mesh_part::mesh_id())?)
                .map_err(lua_error)

        });
        fields.add_field_method_set("MeshId", |_, this, value: String| {

            this.require_class("MeshPart", "MeshId")?;
            this.write_string_in_place(this.checked_address(offsets::mesh_part::mesh_id())?, &value, "MeshId")

        });
        fields.add_field_method_get("TextureID", |_, this| {

            this.require_class("MeshPart", "TextureID")?;
            read_string(this.host.target.process.as_ref(), this.checked_address(offsets::mesh_part::texture())?)
                .map_err(lua_error)

        });
        fields.add_field_method_set("TextureID", |_, this, value: String| {

            this.require_class("MeshPart", "TextureID")?;
            this.write_string_in_place(this.checked_address(offsets::mesh_part::texture())?, &value, "TextureID")

        });
        fields.add_field_method_get("TextureId", |_, this| {

            this.require_class("MeshPart", "TextureId")?;
            read_string(this.host.target.process.as_ref(), this.checked_address(offsets::mesh_part::texture())?)
                .map_err(lua_error)

        });
        fields.add_field_method_set("TextureId", |_, this, value: String| {

            this.require_class("MeshPart", "TextureId")?;
            this.write_string_in_place(this.checked_address(offsets::mesh_part::texture())?, &value, "TextureId")

        });
        fields.add_field_method_get("FieldOfView", |_, this| {

            this.require_class("Camera", "FieldOfView")?;
            crate::process::read_value::<f32>(
                this.host.target.process.as_ref(),
                this.checked_address(offsets::camera::field_of_view())?,
            )
            .map_err(lua_error)

        });
        fields.add_field_method_set("FieldOfView", |_, this, value: Value| {

            this.require_class("Camera", "FieldOfView")?;
            let value = bounded_number(value, "FieldOfView", 1.0, 120.0)? as f32;
            this.write_direct(offsets::camera::field_of_view(), &value, "FieldOfView")

        });
        fields.add_field_method_get("ViewportSize", |_, this| {

            this.require_class("Camera", "ViewportSize")?;
            this.host
                .target
                .process
                .client_size()
                .map(|(width, height)| LuaVector2 { x: width as f32, y: height as f32 })
                .ok_or_else(|| lua_error("Roblox viewport is unavailable"))

        });
        fields.add_field_method_get("Health", |_, this| {

            this.require_class("Humanoid", "Health")?;
            crate::process::read_value::<f32>(
                this.host.target.process.as_ref(),
                this.checked_address(offsets::humanoid::health())?,
            )
            .map_err(lua_error)

        });
        fields.add_field_method_set("Health", |_, this, value: Value| {

            this.require_class("Humanoid", "Health")?;
            let value = bounded_number(value, "Health", 0.0, 1_000_000_000.0)? as f32;
            this.write_direct(offsets::humanoid::health(), &value, "Health")

        });
        fields.add_field_method_get("MaxHealth", |_, this| {

            this.require_class("Humanoid", "MaxHealth")?;
            crate::process::read_value::<f32>(
                this.host.target.process.as_ref(),
                this.checked_address(offsets::humanoid::max_health())?,
            )
            .map_err(lua_error)

        });
        fields.add_field_method_set("MaxHealth", |_, this, value: Value| {

            this.require_class("Humanoid", "MaxHealth")?;
            let value = bounded_number(value, "MaxHealth", 0.0, 1_000_000_000.0)? as f32;
            this.write_direct(offsets::humanoid::max_health(), &value, "MaxHealth")

        });
        fields.add_field_method_get("Ambient", |_, this| {

            this.require_named_service("Lighting", "Ambient")?;
            this.read_color(offsets::lighting::ambient())

        });
        fields.add_field_method_set("Ambient", |_, this, value: Value| {

            this.require_named_service("Lighting", "Ambient")?;
            let value = checked_color(lua_color3(value, "Ambient")?, "Ambient")?;
            this.write_direct(offsets::lighting::ambient(), &value, "Ambient")

        });
        fields.add_field_method_get("ClockTime", |_, this| {

            this.require_named_service("Lighting", "ClockTime")?;
            crate::process::read_value::<f32>(
                this.host.target.process.as_ref(),
                this.checked_address(offsets::lighting::clock_time())?,
            )
            .map_err(lua_error)

        });
        fields.add_field_method_set("ClockTime", |_, this, value: Value| {

            this.require_named_service("Lighting", "ClockTime")?;
            let value = bounded_number(value, "ClockTime", 0.0, 24.0)? as f32;
            this.write_direct(offsets::lighting::clock_time(), &value, "ClockTime")

        });
        fields.add_field_method_get("ExposureCompensation", |_, this| {

            this.require_named_service("Lighting", "ExposureCompensation")?;
            crate::process::read_value::<f32>(
                this.host.target.process.as_ref(),
                this.checked_address(offsets::lighting::exposure_compensation())?,
            )
            .map_err(lua_error)

        });
        fields.add_field_method_set("ExposureCompensation", |_, this, value: Value| {

            this.require_named_service("Lighting", "ExposureCompensation")?;
            let value = bounded_number(value, "ExposureCompensation", -5.0, 5.0)? as f32;
            this.write_direct(offsets::lighting::exposure_compensation(), &value, "ExposureCompensation")

        });
        fields.add_field_method_get("AbsolutePosition", |_, this| {

            this.require_class("GuiObject", "AbsolutePosition")?;
            this.read_vec2(offsets::gui_base_2d::absolute_position())

        });
        fields.add_field_method_get("AbsoluteSize", |_, this| {

            this.require_class("GuiObject", "AbsoluteSize")?;
            this.read_vec2(offsets::gui_base_2d::absolute_size())

        });
        fields.add_field_method_get("Text", |_, this| {

            let class = this.class()?;
            if !matches!(class.as_str(), "TextLabel" | "TextButton" | "TextBox") {
                return Err(lua_error(format!("Text is unavailable on {class}")));
            }
            read_string(this.host.target.process.as_ref(), this.checked_address(offsets::gui_object::text())?)
                .map_err(lua_error)

        });
        fields.add_field_method_set("Text", |_, this, value: String| {

            let class = this.class()?;
            if !matches!(class.as_str(), "TextLabel" | "TextButton" | "TextBox") {
                return Err(lua_error(format!("Text is unavailable on {class}")));
            }
            this.write_string_in_place(this.checked_address(offsets::gui_object::text())?, &value, "Text")

        });
        fields.add_field_method_get("Value", |lua, this| this.value(lua));
        fields.add_field_method_set("Value", |_, this, value: Value| {
            this.set_instance_value(value)
        });

    }
}
