use super::*;

impl LuaInstance {
    pub(super) fn name_address(&self) -> mlua::Result<usize> {

        self.check()?;
        let container = crate::process::read_value::<usize>(
            self.host.target.process.as_ref(),
            self.checked_address(offsets::instance::name_container())?,
        )
        .map_err(lua_error)?;
        if container == 0 {
            return Err(lua_error("Name string storage is unavailable"));
        }

        container
            .checked_add(offsets::instance::name())
            .ok_or_else(|| lua_error("external address overflow"))

    }

    pub(super) fn read_pointer(&self, offset: usize) -> mlua::Result<Option<Self>> {

        self.check()?;
        let address: usize = crate::process::read_value(
            self.host.target.process.as_ref(),
            self.address.checked_add(offset).ok_or_else(|| lua_error("external address overflow"))?,
        )
        .map_err(lua_error)?;

        Ok((address != 0).then(|| self.host.instance(address)))

    }

    pub(super) fn read_vec3(&self, offset: usize) -> mlua::Result<LuaVector3> {

        self.check()?;
        crate::process::read_value::<Vec3>(
            self.host.target.process.as_ref(),
            self.address.checked_add(offset).ok_or_else(|| lua_error("external address overflow"))?,
        )
        .map(LuaVector3::from)
        .map_err(lua_error)

    }

    pub(super) fn read_vec2(&self, offset: usize) -> mlua::Result<LuaVector2> {

        self.check()?;
        crate::process::read_value::<Vec2>(self.host.target.process.as_ref(), self.checked_address(offset)?)
            .map(|value| LuaVector2 { x: value.x, y: value.y })
            .map_err(lua_error)

    }

    pub(super) fn read_color(&self, offset: usize) -> mlua::Result<LuaColor3> {

        self.read_vec3(offset).map(|value| LuaColor3 { r: value.x, g: value.y, b: value.z })

    }

    pub(super) fn value(&self, lua: &Lua) -> mlua::Result<Value> {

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
            offsets::stats_item::value()
        } else {
            offsets::misc::value()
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
            "StringValue" => Ok(Value::String(lua.create_string(read_string(process, address).map_err(lua_error)?)?)),
            "ObjectValue" => {

                let value = crate::process::read_value::<usize>(process, address).map_err(lua_error)?;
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

                let value = crate::process::read_value::<Vec3>(process, address).map_err(lua_error)?;
                LuaColor3 { r: value.x, g: value.y, b: value.z }.into_lua(lua)

            }
            "CFrameValue" => {

                let value = crate::process::read_value::<[f32; 12]>(process, address).map_err(lua_error)?;
                LuaCFrame::from_position_rotation(
                    LuaVector3 { x: value[0], y: value[1], z: value[2] },
                    value[3..].try_into().map_err(|_| lua_error("CFrameValue has an invalid memory layout"))?,
                )
                .into_lua(lua)

            }
            "BrickColorValue" => Ok(Value::Integer(i64::from(
                crate::process::read_value::<u32>(process, address).map_err(lua_error)?,
            ))),
            _ => Err(lua_error(format!("Value is unavailable on {class}"))),

        }

    }

    pub(super) fn attribute(&self, name: &str) -> mlua::Result<Option<AttributeValue>> {

        self.check()?;
        self.sdk().typed_attribute(name).map_err(lua_error)

    }
}

pub(super) fn lua_vector3(value: Value, property: &str) -> mlua::Result<LuaVector3> {

    let Value::UserData(value) = value else {
        return Err(lua_error(format!("{property} requires Vector3")));
    };
    if !value.is::<LuaVector3>() {
        return Err(lua_error(format!("{property} requires Vector3")));
    }

    Ok(*value.borrow::<LuaVector3>()?)

}

pub(super) fn lua_color3(value: Value, property: &str) -> mlua::Result<LuaColor3> {

    let Value::UserData(value) = value else {
        return Err(lua_error(format!("{property} requires Color3")));
    };
    if !value.is::<LuaColor3>() {
        return Err(lua_error(format!("{property} requires Color3")));
    }

    Ok(*value.borrow::<LuaColor3>()?)

}

pub(super) fn lua_cframe(value: Value, property: &str) -> mlua::Result<LuaCFrame> {

    let Value::UserData(value) = value else {
        return Err(lua_error(format!("{property} requires CFrame")));
    };
    if !value.is::<LuaCFrame>() {
        return Err(lua_error(format!("{property} requires CFrame")));
    }

    Ok(*value.borrow::<LuaCFrame>()?)

}

pub(super) fn checked_vector(value: LuaVector3, property: &str, positive: bool) -> mlua::Result<Vec3> {

    let components = [value.x, value.y, value.z];
    let valid = if positive {
        components.iter().all(|value| value.is_finite() && (0.001..=1_000_000.0).contains(value))
    } else {
        components.iter().all(|value| value.is_finite() && value.abs() <= 10_000_000.0)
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

pub(super) fn checked_color(value: LuaColor3, property: &str) -> mlua::Result<Vec3> {

    if ![value.r, value.g, value.b].iter().all(|value| value.is_finite() && (0.0..=1.0).contains(value)) {
        return Err(lua_error(format!(
            "{property} components must be between 0 and 1"
        )));
    }

    Ok(Vec3 { x: value.r, y: value.g, z: value.b })

}

pub(super) fn checked_rotation(value: [f32; 9]) -> mlua::Result<[f32; 9]> {

    if !value.iter().all(|component| component.is_finite() && component.abs() <= 1.001) {
        return Err(lua_error("CFrame rotation is invalid"));
    }
    let rows = [
        [value[0], value[1], value[2]],
        [value[3], value[4], value[5]],
        [value[6], value[7], value[8]],
    ];
    let unit = rows.iter().all(|row| (dot3(*row, *row) - 1.0).abs() <= 0.01);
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

pub(super) fn bounded_number(value: Value, property: &str, minimum: f64, maximum: f64) -> mlua::Result<f64> {

    let value = finite_number(value, property)?;
    if !(minimum..=maximum).contains(&value) {
        return Err(lua_error(format!(
            "{property} must be between {minimum} and {maximum}"
        )));
    }

    Ok(value)

}

pub(super) fn finite_number(value: Value, property: &str) -> mlua::Result<f64> {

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

pub(super) fn integer(value: Value, property: &str) -> mlua::Result<i64> {

    match value {

        Value::Integer(value) => Ok(value),
        Value::Number(value)
            if value.is_finite() && value.fract() == 0.0 && value >= i64::MIN as f64 && value <= i64::MAX as f64 =>
        {
            Ok(value as i64)
        }
        _ => Err(lua_error(format!("{property} requires integer"))),

    }

}

pub(super) fn read_u64_field(instance: &LuaInstance, offset: usize) -> mlua::Result<i64> {

    let value = crate::process::read_value::<u64>(
        instance.host.target.process.as_ref(),
        instance.address.checked_add(offset).ok_or_else(|| lua_error("external address overflow"))?,
    )
    .map_err(lua_error)?;

    i64::try_from(value).map_err(lua_error)

}

pub(super) fn attribute_to_lua(lua: &Lua, value: Option<AttributeValue>) -> mlua::Result<Value> {

    Ok(match value {

        Some(AttributeValue::Bool(value)) => Value::Boolean(value),
        Some(AttributeValue::Number(value)) => Value::Number(value),
        Some(AttributeValue::String(value)) => Value::String(lua.create_string(value)?),
        Some(AttributeValue::Unsupported) | None => Value::Nil,

    })

}
