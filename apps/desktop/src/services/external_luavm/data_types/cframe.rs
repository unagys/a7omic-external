use super::*;
use geometry::{
    add, angles_xyz, euler_xyz, euler_yxz, lerp_vector, look_at, matrix_from_quaternion, multiply,
    normalize_quaternion, orientation_yxz, quaternion_from_matrix, scale, slerp, transform, transpose,
};

#[path = "cframe/geometry.rs"]
mod geometry;

const __identity: [f32; 9] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];

#[derive(Clone, Copy, Debug)]
pub(super) struct LuaCFrame {
    pub(super) position: LuaVector3,
    pub(super) rotation: [f32; 9],
}

#[derive(Clone, Copy)]
struct Quaternion {
    x: f32,
    y: f32,
    z: f32,
    w: f32,
}

impl Default for LuaCFrame {
    fn default() -> Self {

        Self { position: LuaVector3::default(), rotation: __identity }

    }
}

impl LuaCFrame {
    pub(super) fn from_position_rotation(position: LuaVector3, rotation: [f32; 9]) -> Self {

        Self { position, rotation }

    }

    fn transform_vector(self, value: LuaVector3) -> LuaVector3 {

        transform(self.rotation, value)

    }

    fn transform_point(self, value: LuaVector3) -> LuaVector3 {

        add(self.position, self.transform_vector(value))

    }

    fn inverse(self) -> Self {

        let rotation = transpose(self.rotation);

        Self {
            position: transform(rotation, scale(self.position, -1.0)),
            rotation,
        }

    }
}

impl UserData for LuaCFrame {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {

        fields.add_meta_field(MetaMethod::Type.name(), "CFrame");
        fields.add_field_method_get("X", |_, this| Ok(this.position.x));
        fields.add_field_method_get("Y", |_, this| Ok(this.position.y));
        fields.add_field_method_get("Z", |_, this| Ok(this.position.z));
        fields.add_field_method_get("Position", |_, this| Ok(this.position));
        fields.add_field_method_get("RightVector", |_, this| {
            Ok(LuaVector3 {
                x: this.rotation[0],
                y: this.rotation[3],
                z: this.rotation[6],
            })
        });
        fields.add_field_method_get("UpVector", |_, this| {
            Ok(LuaVector3 {
                x: this.rotation[1],
                y: this.rotation[4],
                z: this.rotation[7],
            })
        });
        fields.add_field_method_get("LookVector", |_, this| {
            Ok(LuaVector3 {
                x: -this.rotation[2],
                y: -this.rotation[5],
                z: -this.rotation[8],
            })
        });

    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {

        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| {
            Ok(format!(
                "{}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}",
                this.position.x,
                this.position.y,
                this.position.z,
                this.rotation[0],
                this.rotation[1],
                this.rotation[2],
                this.rotation[3],
                this.rotation[4],
                this.rotation[5],
                this.rotation[6],
                this.rotation[7],
                this.rotation[8]
            ))
        });
        methods
            .add_meta_function(MetaMethod::Mul, |lua, (left, right): (Value, Value)| {
                cframe_product(lua, left, right)
            });

        methods.add_method("GetComponents", |_, this, ()| {

            let mut values = Vec::with_capacity(12);
            values.extend([
                Value::Number(this.position.x as f64),
                Value::Number(this.position.y as f64),
                Value::Number(this.position.z as f64),
            ]);
            values.extend(this.rotation.iter().map(|value| Value::Number(*value as f64)));

            Ok(MultiValue::from_vec(values))

        });
        methods.add_method("Inverse", |_, this, ()| Ok(this.inverse()));
        methods.add_method("Lerp", |_, this, (target, alpha): (UserDataRef<Self>, f32)| {

            let left = quaternion_from_matrix(this.rotation);
            let right = quaternion_from_matrix(target.rotation);

            Ok(Self {
                position: lerp_vector(this.position, target.position, alpha),
                rotation: matrix_from_quaternion(slerp(left, right, alpha)),
            })

        });
        methods.add_method("PointToObjectSpace", |_, this, value: UserDataRef<LuaVector3>| Ok(this.inverse().transform_point(*value)));
        methods.add_method("PointToWorldSpace", |_, this, value: UserDataRef<LuaVector3>| Ok(this.transform_point(*value)));
        methods.add_method("ToEulerAnglesXYZ", |_, this, ()| {
            Ok(euler_xyz(this.rotation))
        });
        methods.add_method("ToOrientation", |_, this, ()| Ok(euler_yxz(this.rotation)));
        methods.add_method("VectorToObjectSpace", |_, this, value: UserDataRef<LuaVector3>| Ok(this.inverse().transform_vector(*value)));
        methods.add_method("VectorToWorldSpace", |_, this, value: UserDataRef<LuaVector3>| Ok(this.transform_vector(*value)));

    }
}

fn cframe_new(arguments: Variadic<Value>) -> mlua::Result<LuaCFrame> {

    if let [position] = arguments.as_slice()
        && let Some(position) = vector(position)?
    {
        return Ok(LuaCFrame { position, ..LuaCFrame::default() });
    }
    if let [position, target] = arguments.as_slice()
        && let (Some(position), Some(target)) = (vector(position)?, vector(target)?)
    {
        return look_at(position, target);
    }
    let numbers = arguments.iter().map(cframe_number).collect::<mlua::Result<Vec<_>>>()?;
    match numbers.as_slice() {

        [] => Ok(LuaCFrame::default()),
        [x, y, z] => Ok(LuaCFrame {
            position: LuaVector3 { x: *x, y: *y, z: *z },
            ..LuaCFrame::default()
        }),
        [x, y, z, look_x, look_y, look_z] => look_at(
            LuaVector3 {
                x: *x,
                y: *y,
                z: *z,
            },
            LuaVector3 {
                x: *look_x,
                y: *look_y,
                z: *look_z,
            },
        ),
        [x, y, z, qx, qy, qz, qw] => Ok(LuaCFrame {
            position: LuaVector3 { x: *x, y: *y, z: *z },
            rotation: matrix_from_quaternion(normalize_quaternion(Quaternion { x: *qx, y: *qy, z: *qz, w: *qw })),
        }),
        [x, y, z, r00, r01, r02, r10, r11, r12, r20, r21, r22] => Ok(LuaCFrame {
            position: LuaVector3 { x: *x, y: *y, z: *z },
            rotation: [*r00, *r01, *r02, *r10, *r11, *r12, *r20, *r21, *r22],
        }),
        _ => Err(lua_error("CFrame.new expects 0, 3, 6, 7, or 12 numbers, one Vector3, or two Vector3 values")),

    }

}

fn cframe_number(value: &Value) -> mlua::Result<f32> {

    match value {

        Value::Integer(value) => Ok(*value as f32),
        Value::Number(value) => Ok(*value as f32),
        _ => Err(lua_error("CFrame.new numeric overload expects numbers")),

    }

}

fn cframe(value: &Value) -> mlua::Result<Option<LuaCFrame>> {

    let Value::UserData(value) = value else {
        return Ok(None);
    };
    if !value.is::<LuaCFrame>() {
        return Ok(None);
    }

    Ok(Some(*value.borrow::<LuaCFrame>()?))

}

fn vector(value: &Value) -> mlua::Result<Option<LuaVector3>> {

    let Value::UserData(value) = value else {
        return Ok(None);
    };
    if !value.is::<LuaVector3>() {
        return Ok(None);
    }

    Ok(Some(*value.borrow::<LuaVector3>()?))

}

fn cframe_product(lua: &Lua, left: Value, right: Value) -> mlua::Result<Value> {

    let Some(left) = cframe(&left)? else {
        return Err(lua_error("CFrame multiplication requires CFrame on the left"));
    };
    if let Some(right) = cframe(&right)? {

        let value = LuaCFrame {
            position: left.transform_point(right.position),
            rotation: multiply(left.rotation, right.rotation),
        };

        return value.into_lua(lua);

    }
    if let Some(right) = vector(&right)? {
        return left.transform_point(right).into_lua(lua);
    }

    Err(lua_error("CFrame multiplication expects CFrame or Vector3 on the right"))

}

pub(super) fn install_cframe(lua: &Lua, globals: &mlua::Table) -> mlua::Result<()> {

    let cframe = lua.create_table()?;
    cframe.set("new", lua.create_function(|_, arguments: Variadic<Value>| cframe_new(arguments))?)?;
    cframe.set("Angles", lua.create_function(|_, (x, y, z): (f32, f32, f32)| Ok(angles_xyz(x, y, z)))?)?;
    cframe
        .set("fromOrientation", lua.create_function(|_, (x, y, z): (f32, f32, f32)| Ok(orientation_yxz(x, y, z)))?)?;
    let look_at =
        lua.create_function(|_, (position, target): (UserDataRef<LuaVector3>, UserDataRef<LuaVector3>)| {
            look_at(*position, *target)
        })?;
    cframe.set("lookAt", look_at.clone())?;
    globals.set("CFrame", cframe)?;
    let camera = lua.create_table()?;
    camera.set("lookAt", look_at)?;
    globals.set("Camera", camera)?;

    Ok(())

}

#[cfg(test)]
#[path = "../../../../tests/unit/services/external_luavm/data_types/cframe/inline_tests.rs"]
mod tests;
