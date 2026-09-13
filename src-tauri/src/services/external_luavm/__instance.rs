use super::*;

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
        self.address
            .checked_add(offset)
            .ok_or_else(|| lua_error("external address overflow"))
    }

    fn require_class(&self, expected: &str, property: &str) -> mlua::Result<()> {
        let class = self.class()?;
        if !class_is_a(&class, expected) {
            return Err(lua_error(format!("{property} is unavailable on {class}")));
        }

        Ok(())
    }

    pub(super) fn require_service(
        &self,
        address: usize,
        service: &str,
        property: &str,
    ) -> mlua::Result<()> {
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

    fn parent(&self) -> mlua::Result<Option<Self>> {
        self.check()?;
        self.sdk()
            .parent()
            .map(|parent| parent.map(|parent| self.host.instance(parent.address)))
            .map_err(lua_error)
    }

    fn name_address(&self) -> mlua::Result<usize> {
        self.check()?;
        let container = crate::process::read_value::<usize>(
            self.host.target.process.as_ref(),
            self.checked_address(offsets::instance::__name_container)?,
        )
        .map_err(lua_error)?;
        if container == 0 {
            return Err(lua_error("Name string storage is unavailable"));
        }

        container
            .checked_add(offsets::instance::__name)
            .ok_or_else(|| lua_error("external address overflow"))
    }

    fn children(&self) -> mlua::Result<Vec<Self>> {
        self.check()?;
        self.sdk()
            .children()
            .map(|children| {
                children
                    .into_iter()
                    .map(|child| self.host.instance(child.address))
                    .collect()
            })
            .map_err(lua_error)
    }

    fn descendants(&self) -> mlua::Result<Vec<Self>> {
        self.check()?;
        let mut queue = VecDeque::from([(self.address, 0_u16)]);
        let mut seen = HashSet::new();
        let mut descendants = Vec::new();
        while let Some((address, depth)) = queue.pop_front() {
            self.host.guard.check()?;
            if !seen.insert(address) {
                continue;
            }
            if address != self.address {
                descendants.push(self.host.instance(address));
            }
            if descendants.len() >= __descendant_limit || depth >= __descendant_depth {
                continue;
            }
            let instance = Instance::new(self.host.target.process.as_ref(), address);
            for child in instance.children().map_err(lua_error)? {
                queue.push_back((child.address, depth + 1));
            }
        }

        Ok(descendants)
    }

    fn find_child(&self, name: &str, recursive: bool) -> mlua::Result<Option<Self>> {
        if recursive {
            for child in self.descendants()? {
                if child.name()? == name {
                    return Ok(Some(child));
                }
            }
            return Ok(None);
        }
        self.check()?;
        self.sdk()
            .find_child(name)
            .map(|child| child.map(|child| self.host.instance(child.address)))
            .map_err(lua_error)
    }

    fn find_class(&self, class: &str, recursive: bool) -> mlua::Result<Option<Self>> {
        if recursive {
            for child in self.descendants()? {
                if class_is_a(&child.class()?, class) {
                    return Ok(Some(child));
                }
            }
            return Ok(None);
        }
        for child in self.children()? {
            if class_is_a(&child.class()?, class) {
                return Ok(Some(child));
            }
        }

        Ok(None)
    }

    fn wait_for_child(&self, name: &str, timeout: Option<f64>) -> mlua::Result<Option<Self>> {
        let timeout = match timeout {
            Some(seconds) if seconds.is_finite() && seconds >= 0.0 => {
                Some(Duration::from_secs_f64(seconds))
            }
            Some(_) => {
                return Err(lua_error(
                    "WaitForChild timeout must be a finite non-negative number",
                ));
            }
            None => None,
        };
        let started = Instant::now();
        loop {
            if let Some(child) = self.find_child(name, false)? {
                return Ok(Some(child));
            }
            let wait = match timeout {
                Some(timeout) => {
                    let remaining = timeout.saturating_sub(started.elapsed());
                    if remaining.is_zero() {
                        return Ok(None);
                    }
                    remaining
                }
                None => crate::runtime::display_frame_interval(),
            };
            let wait = self
                .host
                .guard
                .remaining()?
                .map_or(wait, |remaining| wait.min(remaining));
            thread::sleep(crate::runtime::display_frame_interval().min(wait));
        }
    }

    fn full_name(&self) -> mlua::Result<String> {
        self.check()?;
        let mut address = self.address;
        let mut names = Vec::new();
        let mut seen = HashSet::new();
        for _ in 0..=__descendant_depth {
            self.host.guard.check()?;
            if address == 0 || !seen.insert(address) {
                break;
            }
            let instance = Instance::new(self.host.target.process.as_ref(), address);
            let name = instance.name().map_err(lua_error)?;
            if !name.is_empty() {
                names.push(name);
            }
            let Some(parent) = instance.parent().map_err(lua_error)? else {
                break;
            };
            address = parent.address;
        }
        names.reverse();

        Ok(names.join("."))
    }

    fn is_descendant_of(&self, parent: &Self) -> mlua::Result<bool> {
        self.check()?;
        if self.host.target.generation != parent.host.target.generation {
            return Ok(false);
        }
        let mut current = self.parent()?;
        let mut seen = HashSet::new();
        for _ in 0..=__descendant_depth {
            self.host.guard.check()?;
            let Some(instance) = current else {
                return Ok(false);
            };
            if instance.address == parent.address {
                return Ok(true);
            }
            if !seen.insert(instance.address) {
                return Ok(false);
            }
            current = instance.parent()?;
        }

        Ok(false)
    }

    fn get_service(&self, name: &str) -> mlua::Result<Option<Self>> {
        self.check()?;
        if self.address != self.host.target.addresses.data_model {
            return Err(lua_error("GetService is only available on game"));
        }
        let known = match name {
            "Workspace" => self.host.target.addresses.workspace,
            "Players" => self.host.target.addresses.players,
            "UserInputService" => self.host.target.addresses.user_input_service,
            _ => 0,
        };
        if known != 0 {
            return Ok(Some(self.host.instance(known)));
        }
        for child in self.children()? {
            if child.name()? == name || child.class()? == name {
                return Ok(Some(child));
            }
        }

        Ok(None)
    }

    fn get_players(&self) -> mlua::Result<Vec<Self>> {
        if self.address != self.host.target.addresses.players && self.class()? != "Players" {
            return Err(lua_error("GetPlayers is only available on Players"));
        }
        self.children()
    }

    fn read_pointer(&self, offset: usize) -> mlua::Result<Option<Self>> {
        self.check()?;
        let address: usize = crate::process::read_value(
            self.host.target.process.as_ref(),
            self.address
                .checked_add(offset)
                .ok_or_else(|| lua_error("external address overflow"))?,
        )
        .map_err(lua_error)?;

        Ok((address != 0).then(|| self.host.instance(address)))
    }

    fn read_vec3(&self, offset: usize) -> mlua::Result<LuaVector3> {
        self.check()?;
        crate::process::read_value::<Vec3>(
            self.host.target.process.as_ref(),
            self.address
                .checked_add(offset)
                .ok_or_else(|| lua_error("external address overflow"))?,
        )
        .map(LuaVector3::from)
        .map_err(lua_error)
    }

    fn read_vec2(&self, offset: usize) -> mlua::Result<LuaVector2> {
        self.check()?;
        crate::process::read_value::<Vec2>(
            self.host.target.process.as_ref(),
            self.checked_address(offset)?,
        )
        .map(|value| LuaVector2 {
            x: value.x,
            y: value.y,
        })
        .map_err(lua_error)
    }

    fn read_color(&self, offset: usize) -> mlua::Result<LuaColor3> {
        self.read_vec3(offset).map(|value| LuaColor3 {
            r: value.x,
            g: value.y,
            b: value.z,
        })
    }

    fn write_value<T>(&self, address: usize, value: &T, property: &str) -> mlua::Result<()>
    where
        T: bytemuck::Pod + PartialEq,
    {
        self.host.require_unsafe(property)?;
        if !self.host.target.process.can_write() {
            return Err(lua_error(format!("{property} write access is unavailable")));
        }
        let bytes = bytemuck::bytes_of(value);
        self.host
            .target
            .process
            .check_private_data(address, bytes.len(), true)
            .map_err(lua_error)?;
        self.host
            .target
            .process
            .write_private_data(address, bytes)
            .map_err(lua_error)?;
        self.check()?;
        let observed = crate::process::read_value::<T>(self.host.target.process.as_ref(), address)
            .map_err(lua_error)?;
        if observed != *value {
            return Err(lua_error(format!("{property} write did not persist")));
        }

        Ok(())
    }

    fn write_direct<T>(&self, offset: usize, value: &T, property: &str) -> mlua::Result<()>
    where
        T: bytemuck::Pod + PartialEq,
    {
        self.write_value(self.checked_address(offset)?, value, property)
    }

    fn write_string_in_place(
        &self,
        address: usize,
        value: &str,
        property: &str,
    ) -> mlua::Result<()> {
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
            .checked_add(offsets::misc::__string_length)
            .ok_or_else(|| lua_error("external address overflow"))?;
        let current_length =
            crate::process::read_value::<u64>(process, length_address).map_err(lua_error)? as usize;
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
            let capacity = crate::process::read_value::<u64>(process, capacity_address)
                .map_err(lua_error)? as usize;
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
        self.host
            .target
            .process
            .check_private_data(data_address, span, true)
            .map_err(lua_error)?;
        let mut original = vec![0; span];
        process
            .read_bytes(data_address, &mut original)
            .map_err(lua_error)?;
        let mut changed = original.clone();
        changed[..value.len()].copy_from_slice(value.as_bytes());
        changed[value.len()..].fill(0);
        self.host
            .target
            .process
            .write_private_data(data_address, &changed)
            .map_err(lua_error)?;
        if let Err(error) = self.write_value(
            length_address,
            &(value.len() as u64),
            &format!("{property} length"),
        ) {
            let _ = self
                .host
                .target
                .process
                .write_private_data(data_address, &original);
            return Err(error);
        }
        if read_string(process, address).ok().as_deref() != Some(value) {
            let _ = self.write_value(
                length_address,
                &(current_length as u64),
                &format!("{property} rollback length"),
            );
            let _ = self
                .host
                .target
                .process
                .write_private_data(data_address, &original);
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

    fn write_primitive<T>(&self, offset: usize, value: &T, property: &str) -> mlua::Result<()>
    where
        T: bytemuck::Pod + PartialEq,
    {
        self.write_value(self.primitive_address(offset, property)?, value, property)
    }

    fn set_position(&self, value: LuaVector3) -> mlua::Result<()> {
        let value = checked_vector(value, "Position", false)?;
        let class = self.class()?;
        if class == "Camera" {
            return self.write_direct(offsets::camera::__position, &value, "Position");
        }
        self.write_primitive(offsets::primitive::__position, &value, "Position")
    }

    fn cframe_addresses(&self) -> mlua::Result<(usize, usize)> {
        let class = self.class()?;
        if class == "Camera" {
            return Ok((
                self.checked_address(offsets::camera::__position)?,
                self.checked_address(offsets::camera::__rotation)?,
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
                    .checked_add(offsets::primitive::__position)
                    .ok_or_else(|| lua_error("external address overflow"))?,
                primitive
                    .checked_add(offsets::primitive::__rotation)
                    .ok_or_else(|| lua_error("external address overflow"))?,
            ));
        }

        Err(lua_error(format!("CFrame is unavailable on {class}")))
    }

    fn set_cframe(&self, value: LuaCFrame) -> mlua::Result<()> {
        let position = checked_vector(value.position, "CFrame position", false)?;
        let rotation = checked_rotation(value.rotation)?;
        let (position_address, rotation_address) = self.cframe_addresses()?;
        let original_rotation =
            crate::process::read_value::<Mat3>(self.host.target.process.as_ref(), rotation_address)
                .map_err(lua_error)?;
        let rotation = Mat3 { data: rotation };
        self.write_value(rotation_address, &rotation, "CFrame rotation")?;
        if let Err(error) = self.write_value(position_address, &position, "CFrame position") {
            let _ = self.write_value(
                rotation_address,
                &original_rotation,
                "CFrame rotation rollback",
            );
            return Err(error);
        }

        Ok(())
    }

    fn set_can_collide(&self, value: bool) -> mlua::Result<()> {
        let address = self.primitive_address(offsets::primitive::__flags, "CanCollide")?;
        let current = crate::process::read_value::<u8>(self.host.target.process.as_ref(), address)
            .map_err(lua_error)?;
        let mask = offsets::primitive_flags::__can_collide as u8;
        let value = if value {
            current | mask
        } else {
            current & !mask
        };
        self.write_value(address, &value, "CanCollide")
    }

    fn set_instance_value(&self, value: Value) -> mlua::Result<()> {
        let class = self.class()?;
        if !class_is_a(&class, "ValueBase")
            && !matches!(
                class.as_str(),
                "FloatValue" | "IntConstrainedValue" | "DoubleConstrainedValue"
            )
        {
            return Err(lua_error(format!("Value is unavailable on {class}")));
        }
        let address = self.checked_address(offsets::misc::__value)?;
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

    fn value(&self, lua: &Lua) -> mlua::Result<Value> {
        let class = self.class()?;
        if !class_is_a(&class, "ValueBase")
            && !matches!(
                class.as_str(),
                "FloatValue"
                    | "IntConstrainedValue"
                    | "DoubleConstrainedValue"
                    | "StatsItem"
                    | "IntValueInstance"
                    | "DoubleValueInstance"
            )
        {
            return Err(lua_error(format!("Value is unavailable on {class}")));
        }
        let offset = if matches!(
            class.as_str(),
            "StatsItem" | "IntValueInstance" | "DoubleValueInstance"
        ) {
            offsets::stats_item::__value
        } else {
            offsets::misc::__value
        };
        let address = self.checked_address(offset)?;
        let process = self.host.target.process.as_ref();
        match class.as_str() {
            "BoolValue" => Ok(Value::Boolean(
                crate::process::read_value::<u8>(process, address).map_err(lua_error)? != 0,
            )),
            "IntValue" | "IntConstrainedValue" => Ok(Value::Integer(
                crate::process::read_value(process, address).map_err(lua_error)?,
            )),
            "NumberValue"
            | "FloatValue"
            | "DoubleConstrainedValue"
            | "StatsItem"
            | "IntValueInstance"
            | "DoubleValueInstance" => Ok(Value::Number(
                crate::process::read_value(process, address).map_err(lua_error)?,
            )),
            "StringValue" => Ok(Value::String(
                lua.create_string(read_string(process, address).map_err(lua_error)?)?,
            )),
            "ObjectValue" => {
                let value =
                    crate::process::read_value::<usize>(process, address).map_err(lua_error)?;
                if value == 0 {
                    Ok(Value::Nil)
                } else {
                    self.host.instance(value).into_lua(lua)
                }
            }
            "Vector3Value" => crate::process::read_value::<Vec3>(process, address)
                .map(LuaVector3::from)
                .map_err(lua_error)?
                .into_lua(lua),
            "Color3Value" => {
                let value =
                    crate::process::read_value::<Vec3>(process, address).map_err(lua_error)?;
                LuaColor3 {
                    r: value.x,
                    g: value.y,
                    b: value.z,
                }
                .into_lua(lua)
            }
            "CFrameValue" => {
                let value =
                    crate::process::read_value::<[f32; 12]>(process, address).map_err(lua_error)?;
                LuaCFrame::from_position_rotation(
                    LuaVector3 {
                        x: value[0],
                        y: value[1],
                        z: value[2],
                    },
                    value[3..]
                        .try_into()
                        .map_err(|_| lua_error("CFrameValue has an invalid memory layout"))?,
                )
                .into_lua(lua)
            }
            "BrickColorValue" => Ok(Value::Integer(i64::from(
                crate::process::read_value::<u32>(process, address).map_err(lua_error)?,
            ))),
            _ => Err(lua_error(format!("Value is unavailable on {class}"))),
        }
    }

    fn attribute(&self, name: &str) -> mlua::Result<Option<AttributeValue>> {
        self.check()?;
        self.sdk().typed_attribute(name).map_err(lua_error)
    }

    fn set_attribute(&self, name: &str, value: Value) -> mlua::Result<()> {
        let name = name.trim();
        if name.is_empty() || name.len() > 100 {
            return Err(lua_error("SetAttribute name is invalid"));
        }
        let current = self
            .attribute(name)?
            .ok_or_else(|| lua_error("SetAttribute cannot create attributes externally"))?;
        let target = self
            .sdk()
            .attribute_write_target(name)
            .map_err(lua_error)?
            .ok_or_else(|| {
                lua_error("SetAttribute only supports existing boolean and number attributes")
            })?;
        let expected = match (target, current, value) {
            (
                AttributeWriteTarget::Bool(address),
                AttributeValue::Bool(_),
                Value::Boolean(value),
            ) => {
                self.write_value(address, &u8::from(value), "SetAttribute")?;
                AttributeValue::Bool(value)
            }
            (AttributeWriteTarget::Number(address), AttributeValue::Number(_), value) => {
                let value = finite_number(value, "SetAttribute")?;
                self.write_value(address, &value, "SetAttribute")?;
                AttributeValue::Number(value)
            }
            (
                AttributeWriteTarget::String(address),
                AttributeValue::String(_),
                Value::String(value),
            ) => {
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
                return Err(lua_error(
                    "SetAttribute attribute layout changed before the write",
                ));
            }
        };
        if self.attribute(name)? != Some(expected) {
            return Err(lua_error("SetAttribute write did not persist"));
        }

        Ok(())
    }
}

fn lua_vector3(value: Value, property: &str) -> mlua::Result<LuaVector3> {
    let Value::UserData(value) = value else {
        return Err(lua_error(format!("{property} requires Vector3")));
    };
    if !value.is::<LuaVector3>() {
        return Err(lua_error(format!("{property} requires Vector3")));
    }

    Ok(*value.borrow::<LuaVector3>()?)
}

fn lua_color3(value: Value, property: &str) -> mlua::Result<LuaColor3> {
    let Value::UserData(value) = value else {
        return Err(lua_error(format!("{property} requires Color3")));
    };
    if !value.is::<LuaColor3>() {
        return Err(lua_error(format!("{property} requires Color3")));
    }

    Ok(*value.borrow::<LuaColor3>()?)
}

fn lua_cframe(value: Value, property: &str) -> mlua::Result<LuaCFrame> {
    let Value::UserData(value) = value else {
        return Err(lua_error(format!("{property} requires CFrame")));
    };
    if !value.is::<LuaCFrame>() {
        return Err(lua_error(format!("{property} requires CFrame")));
    }

    Ok(*value.borrow::<LuaCFrame>()?)
}

fn checked_vector(value: LuaVector3, property: &str, positive: bool) -> mlua::Result<Vec3> {
    let components = [value.x, value.y, value.z];
    let valid = if positive {
        components
            .iter()
            .all(|value| value.is_finite() && (0.001..=1_000_000.0).contains(value))
    } else {
        components
            .iter()
            .all(|value| value.is_finite() && value.abs() <= 10_000_000.0)
    };
    if !valid {
        let rule = if positive {
            "positive, finite, and at most 1000000"
        } else {
            "finite and within 10000000"
        };
        return Err(lua_error(format!("{property} components must be {rule}")));
    }

    Ok(value.into())
}

fn checked_color(value: LuaColor3, property: &str) -> mlua::Result<Vec3> {
    if ![value.r, value.g, value.b]
        .iter()
        .all(|value| value.is_finite() && (0.0..=1.0).contains(value))
    {
        return Err(lua_error(format!(
            "{property} components must be between 0 and 1"
        )));
    }

    Ok(Vec3 {
        x: value.r,
        y: value.g,
        z: value.b,
    })
}

fn checked_rotation(value: [f32; 9]) -> mlua::Result<[f32; 9]> {
    if !value
        .iter()
        .all(|component| component.is_finite() && component.abs() <= 1.001)
    {
        return Err(lua_error("CFrame rotation is invalid"));
    }
    let rows = [
        [value[0], value[1], value[2]],
        [value[3], value[4], value[5]],
        [value[6], value[7], value[8]],
    ];
    let unit = rows
        .iter()
        .all(|row| (dot3(*row, *row) - 1.0).abs() <= 0.01);
    let orthogonal = dot3(rows[0], rows[1]).abs() <= 0.01
        && dot3(rows[0], rows[2]).abs() <= 0.01
        && dot3(rows[1], rows[2]).abs() <= 0.01;
    let determinant = value[0] * (value[4] * value[8] - value[5] * value[7])
        - value[1] * (value[3] * value[8] - value[5] * value[6])
        + value[2] * (value[3] * value[7] - value[4] * value[6]);
    if !unit || !orthogonal || (determinant - 1.0).abs() > 0.02 {
        return Err(lua_error("CFrame rotation must be orthonormal"));
    }

    Ok(value)
}

fn dot3(left: [f32; 3], right: [f32; 3]) -> f32 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}

fn bounded_number(value: Value, property: &str, minimum: f64, maximum: f64) -> mlua::Result<f64> {
    let value = finite_number(value, property)?;
    if !(minimum..=maximum).contains(&value) {
        return Err(lua_error(format!(
            "{property} must be between {minimum} and {maximum}"
        )));
    }

    Ok(value)
}

fn finite_number(value: Value, property: &str) -> mlua::Result<f64> {
    let value = match value {
        Value::Integer(value) => value as f64,
        Value::Number(value) => value,
        _ => return Err(lua_error(format!("{property} requires number"))),
    };
    if !value.is_finite() || value.abs() > 1.0e15 {
        return Err(lua_error(format!(
            "{property} must be finite and within 1000000000000000"
        )));
    }

    Ok(value)
}

fn integer(value: Value, property: &str) -> mlua::Result<i64> {
    match value {
        Value::Integer(value) => Ok(value),
        Value::Number(value)
            if value.is_finite()
                && value.fract() == 0.0
                && value >= i64::MIN as f64
                && value <= i64::MAX as f64 =>
        {
            Ok(value as i64)
        }
        _ => Err(lua_error(format!("{property} requires integer"))),
    }
}

impl UserData for LuaInstance {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_meta_field(MetaMethod::Type.name(), "Instance");
        fields.add_field_method_get("Address", |_, this| {
            this.check()?;
            i64::try_from(this.address).map_err(lua_error)
        });
        fields.add_field_method_get("Name", |_, this| this.name());
        fields.add_field_method_set("Name", |_, this, value: String| {
            this.write_string_in_place(this.name_address()?, &value, "Name")
        });
        fields.add_field_method_get("ClassName", |_, this| this.class());
        fields.add_field_method_get("Parent", |_, this| this.parent());
        fields.add_field_method_get("PlaceId", |_, this| {
            this.require_service(this.host.target.addresses.data_model, "game", "PlaceId")?;
            read_u64_field(this, offsets::data_model::__place_id)
        });
        fields.add_field_method_get("GameId", |_, this| {
            this.require_service(this.host.target.addresses.data_model, "game", "GameId")?;
            read_u64_field(this, offsets::data_model::__game_id)
        });
        fields.add_field_method_get("JobId", |_, this| {
            this.require_service(this.host.target.addresses.data_model, "game", "JobId")?;
            read_string(
                this.host.target.process.as_ref(),
                this.checked_address(offsets::data_model::__job_id)?,
            )
            .map_err(lua_error)
        });
        fields.add_field_method_get("LocalPlayer", |_, this| {
            this.require_service(this.host.target.addresses.players, "Players", "LocalPlayer")?;
            Ok((this.host.target.addresses.local_player != 0)
                .then(|| this.host.instance(this.host.target.addresses.local_player)))
        });
        fields.add_field_method_get("PlayerAdded", |_, this| {
            this.require_service(this.host.target.addresses.players, "Players", "PlayerAdded")?;
            Ok(LuaPlayerSignal {
                host: this.host.clone(),
                kind: PlayerSignalKind::Added,
            })
        });
        fields.add_field_method_get("PlayerRemoving", |_, this| {
            this.require_service(
                this.host.target.addresses.players,
                "Players",
                "PlayerRemoving",
            )?;
            Ok(LuaPlayerSignal {
                host: this.host.clone(),
                kind: PlayerSignalKind::Removing,
            })
        });
        fields.add_field_method_get("InputBegan", |_, this| {
            this.require_service(
                this.host.target.addresses.user_input_service,
                "UserInputService",
                "InputBegan",
            )?;
            Ok(LuaSignal {
                host: this.host.clone(),
                kind: SignalKind::Began,
            })
        });
        fields.add_field_method_get("InputEnded", |_, this| {
            this.require_service(
                this.host.target.addresses.user_input_service,
                "UserInputService",
                "InputEnded",
            )?;
            Ok(LuaSignal {
                host: this.host.clone(),
                kind: SignalKind::Ended,
            })
        });
        fields.add_field_method_get("RenderStepped", |_, this| {
            this.require_named_service("RunService", "RenderStepped")?;
            Ok(LuaFrameSignal {
                host: this.host.clone(),
                kind: FrameSignalKind::RenderStepped,
            })
        });
        fields.add_field_method_get("Heartbeat", |_, this| {
            this.require_named_service("RunService", "Heartbeat")?;
            Ok(LuaFrameSignal {
                host: this.host.clone(),
                kind: FrameSignalKind::Heartbeat,
            })
        });
        fields.add_field_method_get("Stepped", |_, this| {
            this.require_named_service("RunService", "Stepped")?;
            Ok(LuaFrameSignal {
                host: this.host.clone(),
                kind: FrameSignalKind::Stepped,
            })
        });
        fields.add_field_method_get("CurrentCamera", |_, this| {
            this.require_service(
                this.host.target.addresses.workspace,
                "Workspace",
                "CurrentCamera",
            )?;
            this.read_pointer(offsets::workspace::__current_camera)
        });
        fields.add_field_method_get("Character", |_, this| {
            this.require_class("Player", "Character")?;
            this.read_pointer(offsets::player::__model_instance)
        });
        fields.add_field_method_get("Team", |_, this| {
            this.require_class("Player", "Team")?;
            this.read_pointer(offsets::player::__team)
        });
        fields.add_field_method_get("PrimaryPart", |_, this| {
            this.require_class("Model", "PrimaryPart")?;
            this.sdk()
                .primary_part()
                .map(|part| part.map(|part| this.host.instance(part.address)))
                .map_err(lua_error)
        });
        fields.add_field_method_get("UserId", |_, this| {
            this.require_class("Player", "UserId")?;
            read_u64_field(this, offsets::player::__user_id)
        });
        fields.add_field_method_get("DisplayName", |_, this| {
            this.require_class("Player", "DisplayName")?;
            read_string(
                this.host.target.process.as_ref(),
                this.checked_address(offsets::player::__display_name)?,
            )
            .map_err(lua_error)
        });
        fields.add_field_method_set("DisplayName", |_, this, value: String| {
            this.require_class("Player", "DisplayName")?;
            this.write_string_in_place(
                this.checked_address(offsets::player::__display_name)?,
                &value,
                "DisplayName",
            )
        });
        fields.add_field_method_get("Position", |_, this| {
            let class = this.class()?;
            if class == "Camera" {
                return this.read_vec3(offsets::camera::__position);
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
            let position = crate::process::read_value::<Vec3>(
                this.host.target.process.as_ref(),
                position_address,
            )
            .map_err(lua_error)?;
            let rotation = crate::process::read_value::<Mat3>(
                this.host.target.process.as_ref(),
                rotation_address,
            )
            .map_err(lua_error)?;

            Ok(LuaCFrame::from_position_rotation(
                position.into(),
                rotation.data,
            ))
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
            this.write_primitive(
                offsets::primitive::__assembly_linear_velocity,
                &value,
                "Velocity",
            )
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
            let value = checked_vector(
                lua_vector3(value, "AssemblyLinearVelocity")?,
                "AssemblyLinearVelocity",
                false,
            )?;
            this.write_primitive(
                offsets::primitive::__assembly_linear_velocity,
                &value,
                "AssemblyLinearVelocity",
            )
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
            this.write_primitive(offsets::primitive::__size, &value, "Size")
        });
        fields.add_field_method_get("Transparency", |_, this| {
            this.require_class("BasePart", "Transparency")?;
            this.sdk().transparency().map_err(lua_error)
        });
        fields.add_field_method_set("Transparency", |_, this, value: Value| {
            this.require_class("BasePart", "Transparency")?;
            let value = bounded_number(value, "Transparency", 0.0, 1.0)? as f32;
            this.write_direct(offsets::base_part::__transparency, &value, "Transparency")
        });
        fields.add_field_method_get("Color", |_, this| {
            this.require_class("BasePart", "Color")?;
            this.read_color(offsets::base_part::__color3)
        });
        fields.add_field_method_set("Color", |_, this, value: Value| {
            this.require_class("BasePart", "Color")?;
            let value = checked_color(lua_color3(value, "Color")?, "Color")?;
            this.write_direct(offsets::base_part::__color3, &value, "Color")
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
                    .checked_add(offsets::primitive::__flags)
                    .ok_or_else(|| lua_error("external address overflow"))?,
            )
            .map_err(lua_error)?;
            Ok(flags & offsets::primitive_flags::__can_collide as u8 != 0)
        });
        fields.add_field_method_set("CanCollide", |_, this, value: bool| {
            this.set_can_collide(value)
        });
        fields.add_field_method_get("MeshId", |_, this| {
            this.require_class("MeshPart", "MeshId")?;
            read_string(
                this.host.target.process.as_ref(),
                this.checked_address(offsets::mesh_part::__mesh_id)?,
            )
            .map_err(lua_error)
        });
        fields.add_field_method_set("MeshId", |_, this, value: String| {
            this.require_class("MeshPart", "MeshId")?;
            this.write_string_in_place(
                this.checked_address(offsets::mesh_part::__mesh_id)?,
                &value,
                "MeshId",
            )
        });
        fields.add_field_method_get("TextureID", |_, this| {
            this.require_class("MeshPart", "TextureID")?;
            read_string(
                this.host.target.process.as_ref(),
                this.checked_address(offsets::mesh_part::__texture)?,
            )
            .map_err(lua_error)
        });
        fields.add_field_method_set("TextureID", |_, this, value: String| {
            this.require_class("MeshPart", "TextureID")?;
            this.write_string_in_place(
                this.checked_address(offsets::mesh_part::__texture)?,
                &value,
                "TextureID",
            )
        });
        fields.add_field_method_get("TextureId", |_, this| {
            this.require_class("MeshPart", "TextureId")?;
            read_string(
                this.host.target.process.as_ref(),
                this.checked_address(offsets::mesh_part::__texture)?,
            )
            .map_err(lua_error)
        });
        fields.add_field_method_set("TextureId", |_, this, value: String| {
            this.require_class("MeshPart", "TextureId")?;
            this.write_string_in_place(
                this.checked_address(offsets::mesh_part::__texture)?,
                &value,
                "TextureId",
            )
        });
        fields.add_field_method_get("FieldOfView", |_, this| {
            this.require_class("Camera", "FieldOfView")?;
            crate::process::read_value::<f32>(
                this.host.target.process.as_ref(),
                this.checked_address(offsets::camera::__field_of_view)?,
            )
            .map_err(lua_error)
        });
        fields.add_field_method_set("FieldOfView", |_, this, value: Value| {
            this.require_class("Camera", "FieldOfView")?;
            let value = bounded_number(value, "FieldOfView", 1.0, 120.0)? as f32;
            this.write_direct(offsets::camera::__field_of_view, &value, "FieldOfView")
        });
        fields.add_field_method_get("ViewportSize", |_, this| {
            this.require_class("Camera", "ViewportSize")?;
            this.host
                .target
                .process
                .client_size()
                .map(|(width, height)| LuaVector2 {
                    x: width as f32,
                    y: height as f32,
                })
                .ok_or_else(|| lua_error("Roblox viewport is unavailable"))
        });
        fields.add_field_method_get("Health", |_, this| {
            this.require_class("Humanoid", "Health")?;
            crate::process::read_value::<f32>(
                this.host.target.process.as_ref(),
                this.checked_address(offsets::humanoid::__health)?,
            )
            .map_err(lua_error)
        });
        fields.add_field_method_set("Health", |_, this, value: Value| {
            this.require_class("Humanoid", "Health")?;
            let value = bounded_number(value, "Health", 0.0, 1_000_000_000.0)? as f32;
            this.write_direct(offsets::humanoid::__health, &value, "Health")
        });
        fields.add_field_method_get("MaxHealth", |_, this| {
            this.require_class("Humanoid", "MaxHealth")?;
            crate::process::read_value::<f32>(
                this.host.target.process.as_ref(),
                this.checked_address(offsets::humanoid::__max_health)?,
            )
            .map_err(lua_error)
        });
        fields.add_field_method_set("MaxHealth", |_, this, value: Value| {
            this.require_class("Humanoid", "MaxHealth")?;
            let value = bounded_number(value, "MaxHealth", 0.0, 1_000_000_000.0)? as f32;
            this.write_direct(offsets::humanoid::__max_health, &value, "MaxHealth")
        });
        fields.add_field_method_get("Ambient", |_, this| {
            this.require_named_service("Lighting", "Ambient")?;
            this.read_color(offsets::lighting::__ambient)
        });
        fields.add_field_method_set("Ambient", |_, this, value: Value| {
            this.require_named_service("Lighting", "Ambient")?;
            let value = checked_color(lua_color3(value, "Ambient")?, "Ambient")?;
            this.write_direct(offsets::lighting::__ambient, &value, "Ambient")
        });
        fields.add_field_method_get("ClockTime", |_, this| {
            this.require_named_service("Lighting", "ClockTime")?;
            crate::process::read_value::<f32>(
                this.host.target.process.as_ref(),
                this.checked_address(offsets::lighting::__clock_time)?,
            )
            .map_err(lua_error)
        });
        fields.add_field_method_set("ClockTime", |_, this, value: Value| {
            this.require_named_service("Lighting", "ClockTime")?;
            let value = bounded_number(value, "ClockTime", 0.0, 24.0)? as f32;
            this.write_direct(offsets::lighting::__clock_time, &value, "ClockTime")
        });
        fields.add_field_method_get("ExposureCompensation", |_, this| {
            this.require_named_service("Lighting", "ExposureCompensation")?;
            crate::process::read_value::<f32>(
                this.host.target.process.as_ref(),
                this.checked_address(offsets::lighting::__exposure_compensation)?,
            )
            .map_err(lua_error)
        });
        fields.add_field_method_set("ExposureCompensation", |_, this, value: Value| {
            this.require_named_service("Lighting", "ExposureCompensation")?;
            let value = bounded_number(value, "ExposureCompensation", -5.0, 5.0)? as f32;
            this.write_direct(
                offsets::lighting::__exposure_compensation,
                &value,
                "ExposureCompensation",
            )
        });
        fields.add_field_method_get("AbsolutePosition", |_, this| {
            this.require_class("GuiObject", "AbsolutePosition")?;
            this.read_vec2(offsets::gui_base_2d::__absolute_position)
        });
        fields.add_field_method_get("AbsoluteSize", |_, this| {
            this.require_class("GuiObject", "AbsoluteSize")?;
            this.read_vec2(offsets::gui_base_2d::__absolute_size)
        });
        fields.add_field_method_get("Text", |_, this| {
            let class = this.class()?;
            if !matches!(class.as_str(), "TextLabel" | "TextButton" | "TextBox") {
                return Err(lua_error(format!("Text is unavailable on {class}")));
            }
            read_string(
                this.host.target.process.as_ref(),
                this.checked_address(offsets::gui_object::__text)?,
            )
            .map_err(lua_error)
        });
        fields.add_field_method_set("Text", |_, this, value: String| {
            let class = this.class()?;
            if !matches!(class.as_str(), "TextLabel" | "TextButton" | "TextBox") {
                return Err(lua_error(format!("Text is unavailable on {class}")));
            }
            this.write_string_in_place(
                this.checked_address(offsets::gui_object::__text)?,
                &value,
                "Text",
            )
        });
        fields.add_field_method_get("Value", |lua, this| this.value(lua));
        fields.add_field_method_set("Value", |_, this, value: Value| {
            this.set_instance_value(value)
        });
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("GetService", |_, this, name: String| {
            this.get_service(name.trim())
        });
        methods.add_method("IsLoaded", |_, this, ()| {
            this.require_service(this.host.target.addresses.data_model, "game", "IsLoaded")?;
            crate::process::read_value::<u8>(
                this.host.target.process.as_ref(),
                this.checked_address(offsets::data_model::__game_loaded)?,
            )
            .map(|loaded| loaded != 0)
            .map_err(lua_error)
        });
        methods.add_method("GetChildren", |lua, this, ()| {
            instance_table(lua, this.children()?)
        });
        methods.add_method("GetDescendants", |lua, this, ()| {
            instance_table(lua, this.descendants()?)
        });
        methods.add_method(
            "FindFirstChild",
            |_, this, (name, recursive): (String, Option<bool>)| {
                this.find_child(&name, recursive.unwrap_or(false))
            },
        );
        methods.add_method(
            "WaitForChild",
            |_, this, (name, timeout): (String, Option<f64>)| {
                this.wait_for_child(name.trim(), timeout)
            },
        );
        methods.add_method("FindFirstChildOfClass", |_, this, name: String| {
            this.find_class(&name, false)
        });
        methods.add_method(
            "FindFirstChildWhichIsA",
            |_, this, (name, recursive): (String, Option<bool>)| {
                this.find_class(&name, recursive.unwrap_or(false))
            },
        );
        methods.add_method("IsA", |_, this, name: String| {
            Ok(class_is_a(&this.class()?, name.trim()))
        });
        methods.add_method("GetFullName", |_, this, ()| this.full_name());
        methods.add_method(
            "IsDescendantOf",
            |_, this, parent: UserDataRef<LuaInstance>| this.is_descendant_of(&parent),
        );
        methods.add_method("GetPlayers", |lua, this, ()| {
            instance_table(lua, this.get_players()?)
        });
        methods.add_method("GetMouse", |_, this, ()| {
            this.require_class("Player", "GetMouse")?;
            Ok(LuaMouse {
                host: this.host.clone(),
            })
        });
        methods.add_method("GetExtentsSize", |_, this, ()| model_extents(this));
        methods.add_method(
            "Raycast",
            |_,
             this,
             (origin, direction, params): (
                UserDataRef<LuaVector3>,
                UserDataRef<LuaVector3>,
                Option<UserDataRef<LuaRaycastParams>>,
            )| { raycast_workspace(this, *origin, *direction, params.as_deref()) },
        );
        methods.add_method("GetAttribute", |lua, this, name: String| {
            attribute_to_lua(lua, this.attribute(&name)?)
        });
        methods.add_method("GetAttributes", |lua, this, ()| {
            this.check()?;
            let table = lua.create_table()?;
            for name in this.sdk().attribute_names().map_err(lua_error)? {
                if let Some(value) = this.attribute(&name)? {
                    table.set(name, attribute_to_lua(lua, Some(value))?)?;
                }
            }
            Ok(table)
        });
        methods.add_method("SetAttribute", |_, this, (name, value): (String, Value)| {
            this.set_attribute(&name, value)
        });
        methods.add_method("JSONEncode", |_, this, value: Value| {
            this.require_http_service("JSONEncode")?;
            json_encode(value)
        });
        methods.add_method("JSONDecode", |lua, this, value: LuaString| {
            this.require_http_service("JSONDecode")?;
            json_decode(lua, value)
        });
        methods.add_method(
            "HttpGet",
            |lua, this, (url, options): (String, Option<Value>)| {
                this.require_service(this.host.target.addresses.data_model, "game", "HttpGet")?;
                let headers = super::__http::headers_option(options)?;
                let request = super::__http::compat_request(
                    reqwest::Method::GET,
                    &url,
                    &[],
                    None,
                    headers.as_ref(),
                )?;
                super::__http::response_body(lua, this.host.http_request(request)?)
            },
        );
        methods.add_method(
            "HttpGetAsync",
            |lua, this, (url, options): (String, Option<Value>)| {
                this.require_service(
                    this.host.target.addresses.data_model,
                    "game",
                    "HttpGetAsync",
                )?;
                let headers = super::__http::headers_option(options)?;
                let request = super::__http::compat_request(
                    reqwest::Method::GET,
                    &url,
                    &[],
                    None,
                    headers.as_ref(),
                )?;
                super::__http::response_body(lua, this.host.http_request(request)?)
            },
        );
        methods.add_method(
            "HttpPost",
            |lua,
             this,
             (url, body, content_type, headers): (
                String,
                LuaString,
                Option<String>,
                Option<mlua::Table>,
            )| {
                this.require_service(this.host.target.addresses.data_model, "game", "HttpPost")?;
                let request = super::__http::post_request(
                    &url,
                    &body,
                    content_type.as_deref(),
                    headers.as_ref(),
                )?;
                super::__http::response_body(lua, this.host.http_request(request)?)
            },
        );
        methods.add_method(
            "HttpPostAsync",
            |lua,
             this,
             (url, body, content_type, headers): (
                String,
                LuaString,
                Option<String>,
                Option<mlua::Table>,
            )| {
                this.require_service(
                    this.host.target.addresses.data_model,
                    "game",
                    "HttpPostAsync",
                )?;
                let request = super::__http::post_request(
                    &url,
                    &body,
                    content_type.as_deref(),
                    headers.as_ref(),
                )?;
                super::__http::response_body(lua, this.host.http_request(request)?)
            },
        );
        methods.add_method("GetAsync", |lua, this, url: String| {
            this.require_http_service("GetAsync")?;
            let request = super::__http::simple_request(reqwest::Method::GET, &url, &[])?;
            super::__http::response_body(lua, this.host.http_request(request)?)
        });
        methods.add_method(
            "PostAsync",
            |lua, this, (url, body): (String, LuaString)| {
                this.require_http_service("PostAsync")?;
                let request = super::__http::simple_request(
                    reqwest::Method::POST,
                    &url,
                    body.as_bytes().as_ref(),
                )?;
                super::__http::response_body(lua, this.host.http_request(request)?)
            },
        );
        methods.add_method("RequestAsync", |lua, this, options: mlua::Table| {
            this.require_http_service("RequestAsync")?;
            let request = super::__http::request_from_table(&options)?;
            super::__http::response_table(lua, this.host.http_request(request)?)
        });
        methods.add_method("GenerateGUID", |_, this, braces: Option<bool>| {
            this.require_http_service("GenerateGUID")?;
            let value = uuid::Uuid::new_v4().to_string();
            Ok(if braces.unwrap_or(true) {
                format!("{{{value}}}")
            } else {
                value
            })
        });
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| this.name());
        methods.add_meta_method(
            MetaMethod::Eq,
            |_, this, other: UserDataRef<LuaInstance>| {
                Ok(this.address == other.address
                    && this.host.target.generation == other.host.target.generation)
            },
        );
    }
}

fn read_u64_field(instance: &LuaInstance, offset: usize) -> mlua::Result<i64> {
    let value = crate::process::read_value::<u64>(
        instance.host.target.process.as_ref(),
        instance
            .address
            .checked_add(offset)
            .ok_or_else(|| lua_error("external address overflow"))?,
    )
    .map_err(lua_error)?;

    i64::try_from(value).map_err(lua_error)
}

pub(super) fn instance_table(lua: &Lua, instances: Vec<LuaInstance>) -> mlua::Result<mlua::Table> {
    let table = lua.create_table_with_capacity(instances.len(), 0)?;
    for (index, instance) in instances.into_iter().enumerate() {
        table.set(index + 1, instance)?;
    }

    Ok(table)
}

fn attribute_to_lua(lua: &Lua, value: Option<AttributeValue>) -> mlua::Result<Value> {
    Ok(match value {
        Some(AttributeValue::Bool(value)) => Value::Boolean(value),
        Some(AttributeValue::Number(value)) => Value::Number(value),
        Some(AttributeValue::String(value)) => Value::String(lua.create_string(value)?),
        Some(AttributeValue::Unsupported) | None => Value::Nil,
    })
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
