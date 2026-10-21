use super::*;

impl LuaInstance {
    fn write_value<T>(&self, address: usize, value: &T, property: &str) -> mlua::Result<()>
    where
        T: bytemuck::Pod + PartialEq,
    {

        self.host.require_unsafe(property)?;
        if !self.host.target.process.can_write() {
            return Err(lua_error(format!("{property} write access is unavailable")));
        }

        let bytes = bytemuck::bytes_of(value);
        self.host.target.process.check_private_data(address, bytes.len(), true).map_err(lua_error)?;
        self.host.target.process.write_private_data(address, bytes).map_err(lua_error)?;
        self.check()?;
        let observed =
            crate::process::read_value::<T>(self.host.target.process.as_ref(), address).map_err(lua_error)?;
        if observed != *value {
            return Err(lua_error(format!("{property} write did not persist")));
        }

        Ok(())

    }

    pub(super) fn write_direct<T>(&self, offset: usize, value: &T, property: &str) -> mlua::Result<()>
    where
        T: bytemuck::Pod + PartialEq,
    {

        self.write_value(self.checked_address(offset)?, value, property)

    }

    pub(super) fn write_string_in_place(&self, address: usize, value: &str, property: &str) -> mlua::Result<()> {

        self.host.require_unsafe(property)?;
        if !self.host.target.process.can_write() {
            return Err(lua_error(format!("{property} write access is unavailable")));
        }
        if value.len() > 255 || value.as_bytes().contains(&0) {
            return Err(lua_error(format!(
                "{property} string must be UTF-8, contain no null bytes, and fit within 255 bytes"
            )));
        }
        let process = self.host.target.process.as_ref();
        let length_address = address
            .checked_add(offsets::misc::string_length())
            .ok_or_else(|| lua_error("external address overflow"))?;
        let current_length = crate::process::read_value::<u64>(process, length_address).map_err(lua_error)? as usize;
        if current_length > 255 {
            return Err(lua_error(format!("{property} string layout is invalid")));
        }
        let inline = current_length < 16;
        let capacity = if inline {
            15
        } else {

            let capacity_address = length_address
                .checked_add(std::mem::size_of::<u64>())
                .ok_or_else(|| lua_error("external address overflow"))?;
            let capacity = crate::process::read_value::<u64>(process, capacity_address).map_err(lua_error)? as usize;
            if !(current_length..=4_096).contains(&capacity) {
                return Err(lua_error(format!("{property} string capacity is invalid")));
            }
            capacity

        };
        if value.len() > capacity || (!inline && value.len() < 16) {
            return Err(lua_error(format!(
                "{property} string exceeds the existing allocation; external writes cannot reallocate Roblox strings"
            )));
        }
        let data_address = if inline {
            address
        } else {
            crate::process::read_value::<usize>(process, address).map_err(lua_error)?
        };
        if data_address == 0 {
            return Err(lua_error(format!("{property} string storage is invalid")));
        }
        let span = current_length.max(value.len()) + 1;
        self.host.target.process.check_private_data(data_address, span, true).map_err(lua_error)?;
        let mut original = vec![0; span];
        process.read_bytes(data_address, &mut original).map_err(lua_error)?;
        let mut changed = original.clone();
        changed[..value.len()].copy_from_slice(value.as_bytes());
        changed[value.len()..].fill(0);
        self.host.target.process.write_private_data(data_address, &changed).map_err(lua_error)?;
        if let Err(error) = self.write_value(length_address, &(value.len() as u64), &format!("{property} length")) {

            let _ = self.host.target.process.write_private_data(data_address, &original);
            return Err(error);

        }
        if read_string(process, address).ok().as_deref() != Some(value) {

            let _ = self.write_value(length_address, &(current_length as u64), &format!("{property} rollback length"));
            let _ = self.host.target.process.write_private_data(data_address, &original);
            return Err(lua_error(format!(
                "{property} string write did not persist"
            )));

        }

        Ok(())

    }

    fn primitive_address(&self, offset: usize, property: &str) -> mlua::Result<usize> {

        self.require_class("BasePart", property)?;
        self.sdk()
            .primitive()
            .map_err(lua_error)?
            .ok_or_else(|| lua_error(format!("{property} is unavailable for this instance")))?
            .checked_add(offset)
            .ok_or_else(|| lua_error("external address overflow"))

    }

    pub(super) fn write_primitive<T>(&self, offset: usize, value: &T, property: &str) -> mlua::Result<()>
    where
        T: bytemuck::Pod + PartialEq,
    {

        self.write_value(self.primitive_address(offset, property)?, value, property)

    }

    pub(super) fn set_position(&self, value: LuaVector3) -> mlua::Result<()> {

        let value = checked_vector(value, "Position", false)?;
        let class = self.class()?;
        if class == "Camera" {
            return self.write_direct(offsets::camera::position(), &value, "Position");
        }
        self.write_primitive(offsets::primitive::position(), &value, "Position")

    }

    pub(super) fn cframe_addresses(&self) -> mlua::Result<(usize, usize)> {

        let class = self.class()?;
        if class == "Camera" {
            return Ok((
                self.checked_address(offsets::camera::position())?,
                self.checked_address(offsets::camera::rotation())?,
            ));
        }
        if class_is_a(&class, "BasePart") {

            let primitive = self
                .sdk()
                .primitive()
                .map_err(lua_error)?
                .ok_or_else(|| lua_error("CFrame is unavailable for this instance"))?;

            return Ok((
                primitive
                    .checked_add(offsets::primitive::position())
                    .ok_or_else(|| lua_error("external address overflow"))?,
                primitive
                    .checked_add(offsets::primitive::rotation())
                    .ok_or_else(|| lua_error("external address overflow"))?,
            ));

        }

        Err(lua_error(format!("CFrame is unavailable on {class}")))

    }

    pub(super) fn set_cframe(&self, value: LuaCFrame) -> mlua::Result<()> {

        let position = checked_vector(value.position, "CFrame position", false)?;
        let rotation = checked_rotation(value.rotation)?;
        let (position_address, rotation_address) = self.cframe_addresses()?;
        let original_rotation = crate::process::read_value::<Mat3>(self.host.target.process.as_ref(), rotation_address)
            .map_err(lua_error)?;
        let rotation = Mat3 { data: rotation };
        self.write_value(rotation_address, &rotation, "CFrame rotation")?;
        if let Err(error) = self.write_value(position_address, &position, "CFrame position") {

            let _ = self.write_value(rotation_address, &original_rotation, "CFrame rotation rollback");
            return Err(error);

        }

        Ok(())

    }

    pub(super) fn set_can_collide(&self, value: bool) -> mlua::Result<()> {

        let address = self.primitive_address(offsets::primitive::flags(), "CanCollide")?;
        let current =
            crate::process::read_value::<u8>(self.host.target.process.as_ref(), address).map_err(lua_error)?;
        let mask = offsets::primitive_flags::can_collide() as u8;
        let value = if value { current | mask } else { current & !mask };
        self.write_value(address, &value, "CanCollide")

    }

    pub(super) fn set_instance_value(&self, value: Value) -> mlua::Result<()> {

        let class = self.class()?;
        if !class_is_a(&class, "ValueBase")
            && !matches!(
                class.as_str(),
                "FloatValue" | "IntConstrainedValue" | "DoubleConstrainedValue"
            )
        {
            return Err(lua_error(format!("Value is unavailable on {class}")));
        }
        let address = self.checked_address(offsets::misc::value())?;
        match class.as_str() {

            "BoolValue" => {

                let Value::Boolean(value) = value else {
                    return Err(lua_error("BoolValue.Value requires boolean"));
                };
                self.write_value(address, &u8::from(value), "Value")

            }
            "IntValue" | "IntConstrainedValue" => {

                let value = integer(value, "Value")?;
                self.write_value(address, &value, "Value")

            }
            "NumberValue" | "FloatValue" | "DoubleConstrainedValue" => {

                let value = finite_number(value, "Value")?;
                self.write_value(address, &value, "Value")

            }
            "Vector3Value" => {

                let value = checked_vector(lua_vector3(value, "Value")?, "Value", false)?;
                self.write_value(address, &value, "Value")

            }
            "Color3Value" => {

                let value = checked_color(lua_color3(value, "Value")?, "Value")?;
                self.write_value(address, &value, "Value")

            }
            "CFrameValue" => {

                let value = lua_cframe(value, "Value")?;
                let position = checked_vector(value.position, "Value position", false)?;
                let rotation = checked_rotation(value.rotation)?;
                let value = [
                    position.x,
                    position.y,
                    position.z,
                    rotation[0],
                    rotation[1],
                    rotation[2],
                    rotation[3],
                    rotation[4],
                    rotation[5],
                    rotation[6],
                    rotation[7],
                    rotation[8],
                ];
                self.write_value(address, &value, "Value")

            }
            "BrickColorValue" => {

                let value = u32::try_from(integer(value, "Value")?)
                    .map_err(|_| lua_error("BrickColorValue.Value requires a non-negative u32"))?;
                self.write_value(address, &value, "Value")

            }
            "StringValue" => {

                let Value::String(value) = value else {
                    return Err(lua_error("StringValue.Value requires string"));
                };
                let value = value.to_str()?;
                self.write_string_in_place(address, value.as_ref(), "Value")

            }
            "ObjectValue" => Err(lua_error(
                "ObjectValue.Value writes are unavailable without Roblox pointer ownership",
            )),
            _ => Err(lua_error(format!(
                "Value writes are unavailable on {class}"
            ))),

        }

    }

    pub(super) fn set_attribute(&self, name: &str, value: Value) -> mlua::Result<()> {

        let name = name.trim();
        if name.is_empty() || name.len() > 100 {
            return Err(lua_error("SetAttribute name is invalid"));
        }
        let current =
            self.attribute(name)?.ok_or_else(|| lua_error("SetAttribute cannot create attributes externally"))?;
        let target = self
            .sdk()
            .attribute_write_target(name)
            .map_err(lua_error)?
            .ok_or_else(|| {
                lua_error("SetAttribute only supports existing boolean and number attributes")
            })?;
        let expected = match (target, current, value) {

            (AttributeWriteTarget::Bool(address), AttributeValue::Bool(_), Value::Boolean(value)) => {

                self.write_value(address, &u8::from(value), "SetAttribute")?;
                AttributeValue::Bool(value)

            }
            (AttributeWriteTarget::Number(address), AttributeValue::Number(_), value) => {

                let value = finite_number(value, "SetAttribute")?;
                self.write_value(address, &value, "SetAttribute")?;
                AttributeValue::Number(value)

            }
            (AttributeWriteTarget::String(address), AttributeValue::String(_), Value::String(value)) => {

                let value = value.to_str()?;
                self.write_string_in_place(address, value.as_ref(), "SetAttribute")?;
                AttributeValue::String(value.to_string())

            }
            (AttributeWriteTarget::Bool(_), AttributeValue::Bool(_), _) => {
                return Err(lua_error("SetAttribute boolean value requires boolean"));
            }
            (AttributeWriteTarget::String(_), AttributeValue::String(_), _) => {
                return Err(lua_error("SetAttribute string value requires string"));
            }
            _ => {
                return Err(lua_error("SetAttribute attribute layout changed before the write"));
            }

        };
        if self.attribute(name)? != Some(expected) {
            return Err(lua_error("SetAttribute write did not persist"));
        }

        Ok(())

    }
}
