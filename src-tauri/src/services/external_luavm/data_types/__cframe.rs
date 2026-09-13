use super::*;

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
        Self {
            position: LuaVector3::default(),
            rotation: __identity,
        }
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
        methods.add_meta_function(MetaMethod::Mul, |lua, (left, right): (Value, Value)| {
            cframe_product(lua, left, right)
        });

        methods.add_method("GetComponents", |_, this, ()| {
            let mut values = Vec::with_capacity(12);
            values.extend([
                Value::Number(this.position.x as f64),
                Value::Number(this.position.y as f64),
                Value::Number(this.position.z as f64),
            ]);
            values.extend(
                this.rotation
                    .iter()
                    .map(|value| Value::Number(*value as f64)),
            );

            Ok(MultiValue::from_vec(values))
        });
        methods.add_method("Inverse", |_, this, ()| Ok(this.inverse()));
        methods.add_method(
            "Lerp",
            |_, this, (target, alpha): (UserDataRef<Self>, f32)| {
                let left = quaternion_from_matrix(this.rotation);
                let right = quaternion_from_matrix(target.rotation);

                Ok(Self {
                    position: lerp_vector(this.position, target.position, alpha),
                    rotation: matrix_from_quaternion(slerp(left, right, alpha)),
                })
            },
        );
        methods.add_method(
            "PointToObjectSpace",
            |_, this, value: UserDataRef<LuaVector3>| Ok(this.inverse().transform_point(*value)),
        );
        methods.add_method(
            "PointToWorldSpace",
            |_, this, value: UserDataRef<LuaVector3>| Ok(this.transform_point(*value)),
        );
        methods.add_method("ToEulerAnglesXYZ", |_, this, ()| {
            Ok(euler_xyz(this.rotation))
        });
        methods.add_method("ToOrientation", |_, this, ()| Ok(euler_yxz(this.rotation)));
        methods.add_method(
            "VectorToObjectSpace",
            |_, this, value: UserDataRef<LuaVector3>| Ok(this.inverse().transform_vector(*value)),
        );
        methods.add_method(
            "VectorToWorldSpace",
            |_, this, value: UserDataRef<LuaVector3>| Ok(this.transform_vector(*value)),
        );
    }
}

fn cframe_new(arguments: Variadic<Value>) -> mlua::Result<LuaCFrame> {
    if let [position] = arguments.as_slice()
        && let Some(position) = vector(position)?
    {
        return Ok(LuaCFrame {
            position,
            ..LuaCFrame::default()
        });
    }
    if let [position, target] = arguments.as_slice()
        && let (Some(position), Some(target)) = (vector(position)?, vector(target)?)
    {
        return look_at(position, target);
    }
    let numbers = arguments
        .iter()
        .map(cframe_number)
        .collect::<mlua::Result<Vec<_>>>()?;
    match numbers.as_slice() {
        [] => Ok(LuaCFrame::default()),
        [x, y, z] => Ok(LuaCFrame {
            position: LuaVector3 {
                x: *x,
                y: *y,
                z: *z,
            },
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
            position: LuaVector3 {
                x: *x,
                y: *y,
                z: *z,
            },
            rotation: matrix_from_quaternion(normalize_quaternion(Quaternion {
                x: *qx,
                y: *qy,
                z: *qz,
                w: *qw,
            })),
        }),
        [x, y, z, r00, r01, r02, r10, r11, r12, r20, r21, r22] => Ok(LuaCFrame {
            position: LuaVector3 {
                x: *x,
                y: *y,
                z: *z,
            },
            rotation: [*r00, *r01, *r02, *r10, *r11, *r12, *r20, *r21, *r22],
        }),
        _ => Err(lua_error(
            "CFrame.new expects 0, 3, 6, 7, or 12 numbers, one Vector3, or two Vector3 values",
        )),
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
        return Err(lua_error(
            "CFrame multiplication requires CFrame on the left",
        ));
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

    Err(lua_error(
        "CFrame multiplication expects CFrame or Vector3 on the right",
    ))
}

fn rotation_x(angle: f32) -> [f32; 9] {
    let (sin, cos) = angle.sin_cos();

    [1.0, 0.0, 0.0, 0.0, cos, -sin, 0.0, sin, cos]
}

fn rotation_y(angle: f32) -> [f32; 9] {
    let (sin, cos) = angle.sin_cos();

    [cos, 0.0, sin, 0.0, 1.0, 0.0, -sin, 0.0, cos]
}

fn rotation_z(angle: f32) -> [f32; 9] {
    let (sin, cos) = angle.sin_cos();

    [cos, -sin, 0.0, sin, cos, 0.0, 0.0, 0.0, 1.0]
}

fn angles_xyz(x: f32, y: f32, z: f32) -> LuaCFrame {
    LuaCFrame {
        rotation: multiply(multiply(rotation_x(x), rotation_y(y)), rotation_z(z)),
        ..LuaCFrame::default()
    }
}

fn orientation_yxz(x: f32, y: f32, z: f32) -> LuaCFrame {
    LuaCFrame {
        rotation: multiply(multiply(rotation_y(y), rotation_x(x)), rotation_z(z)),
        ..LuaCFrame::default()
    }
}

fn look_at(position: LuaVector3, target: LuaVector3) -> mlua::Result<LuaCFrame> {
    let direction = subtract(target, position);
    let Some(look) = unit(direction) else {
        return Err(lua_error("CFrame.lookAt points must be different"));
    };
    let mut up = LuaVector3 {
        x: 0.0,
        y: 1.0,
        z: 0.0,
    };
    if dot(look, up).abs() > 0.999 {
        up = LuaVector3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        };
    }
    let right = unit(cross(look, up)).ok_or_else(|| lua_error("invalid CFrame.lookAt"))?;
    let up = cross(right, look);
    let back = scale(look, -1.0);

    Ok(LuaCFrame {
        position,
        rotation: [
            right.x, up.x, back.x, right.y, up.y, back.y, right.z, up.z, back.z,
        ],
    })
}

fn transform(matrix: [f32; 9], value: LuaVector3) -> LuaVector3 {
    LuaVector3 {
        x: matrix[0] * value.x + matrix[1] * value.y + matrix[2] * value.z,
        y: matrix[3] * value.x + matrix[4] * value.y + matrix[5] * value.z,
        z: matrix[6] * value.x + matrix[7] * value.y + matrix[8] * value.z,
    }
}

fn multiply(left: [f32; 9], right: [f32; 9]) -> [f32; 9] {
    let mut result = [0.0; 9];
    for row in 0..3 {
        for column in 0..3 {
            result[row * 3 + column] = left[row * 3] * right[column]
                + left[row * 3 + 1] * right[3 + column]
                + left[row * 3 + 2] * right[6 + column];
        }
    }

    result
}

fn transpose(matrix: [f32; 9]) -> [f32; 9] {
    [
        matrix[0], matrix[3], matrix[6], matrix[1], matrix[4], matrix[7], matrix[2], matrix[5],
        matrix[8],
    ]
}

fn add(left: LuaVector3, right: LuaVector3) -> LuaVector3 {
    LuaVector3 {
        x: left.x + right.x,
        y: left.y + right.y,
        z: left.z + right.z,
    }
}

fn subtract(left: LuaVector3, right: LuaVector3) -> LuaVector3 {
    LuaVector3 {
        x: left.x - right.x,
        y: left.y - right.y,
        z: left.z - right.z,
    }
}

fn scale(value: LuaVector3, amount: f32) -> LuaVector3 {
    LuaVector3 {
        x: value.x * amount,
        y: value.y * amount,
        z: value.z * amount,
    }
}

fn dot(left: LuaVector3, right: LuaVector3) -> f32 {
    left.x * right.x + left.y * right.y + left.z * right.z
}

fn cross(left: LuaVector3, right: LuaVector3) -> LuaVector3 {
    LuaVector3 {
        x: left.y * right.z - left.z * right.y,
        y: left.z * right.x - left.x * right.z,
        z: left.x * right.y - left.y * right.x,
    }
}

fn unit(value: LuaVector3) -> Option<LuaVector3> {
    let magnitude = dot(value, value).sqrt();
    (magnitude > 0.0 && magnitude.is_finite()).then(|| scale(value, magnitude.recip()))
}

fn lerp_vector(left: LuaVector3, right: LuaVector3, alpha: f32) -> LuaVector3 {
    add(left, scale(subtract(right, left), alpha))
}

fn normalize_quaternion(value: Quaternion) -> Quaternion {
    let magnitude =
        (value.x * value.x + value.y * value.y + value.z * value.z + value.w * value.w).sqrt();
    if magnitude == 0.0 || !magnitude.is_finite() {
        return Quaternion {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
        };
    }
    let inverse = magnitude.recip();

    Quaternion {
        x: value.x * inverse,
        y: value.y * inverse,
        z: value.z * inverse,
        w: value.w * inverse,
    }
}

fn matrix_from_quaternion(value: Quaternion) -> [f32; 9] {
    let value = normalize_quaternion(value);
    let xx = value.x * value.x;
    let yy = value.y * value.y;
    let zz = value.z * value.z;
    let xy = value.x * value.y;
    let xz = value.x * value.z;
    let yz = value.y * value.z;
    let wx = value.w * value.x;
    let wy = value.w * value.y;
    let wz = value.w * value.z;

    [
        1.0 - 2.0 * (yy + zz),
        2.0 * (xy - wz),
        2.0 * (xz + wy),
        2.0 * (xy + wz),
        1.0 - 2.0 * (xx + zz),
        2.0 * (yz - wx),
        2.0 * (xz - wy),
        2.0 * (yz + wx),
        1.0 - 2.0 * (xx + yy),
    ]
}

fn quaternion_from_matrix(matrix: [f32; 9]) -> Quaternion {
    let trace = matrix[0] + matrix[4] + matrix[8];
    let value = if trace > 0.0 {
        let scale = (trace + 1.0).sqrt() * 2.0;
        Quaternion {
            x: (matrix[7] - matrix[5]) / scale,
            y: (matrix[2] - matrix[6]) / scale,
            z: (matrix[3] - matrix[1]) / scale,
            w: scale * 0.25,
        }
    } else if matrix[0] > matrix[4] && matrix[0] > matrix[8] {
        let scale = (1.0 + matrix[0] - matrix[4] - matrix[8]).sqrt() * 2.0;
        Quaternion {
            x: scale * 0.25,
            y: (matrix[1] + matrix[3]) / scale,
            z: (matrix[2] + matrix[6]) / scale,
            w: (matrix[7] - matrix[5]) / scale,
        }
    } else if matrix[4] > matrix[8] {
        let scale = (1.0 + matrix[4] - matrix[0] - matrix[8]).sqrt() * 2.0;
        Quaternion {
            x: (matrix[1] + matrix[3]) / scale,
            y: scale * 0.25,
            z: (matrix[5] + matrix[7]) / scale,
            w: (matrix[2] - matrix[6]) / scale,
        }
    } else {
        let scale = (1.0 + matrix[8] - matrix[0] - matrix[4]).sqrt() * 2.0;
        Quaternion {
            x: (matrix[2] + matrix[6]) / scale,
            y: (matrix[5] + matrix[7]) / scale,
            z: scale * 0.25,
            w: (matrix[3] - matrix[1]) / scale,
        }
    };

    normalize_quaternion(value)
}

fn slerp(left: Quaternion, mut right: Quaternion, alpha: f32) -> Quaternion {
    let left = normalize_quaternion(left);
    right = normalize_quaternion(right);
    let mut cosine = left.x * right.x + left.y * right.y + left.z * right.z + left.w * right.w;
    if cosine < 0.0 {
        cosine = -cosine;
        right = Quaternion {
            x: -right.x,
            y: -right.y,
            z: -right.z,
            w: -right.w,
        };
    }
    if cosine > 0.9995 {
        return normalize_quaternion(Quaternion {
            x: left.x + (right.x - left.x) * alpha,
            y: left.y + (right.y - left.y) * alpha,
            z: left.z + (right.z - left.z) * alpha,
            w: left.w + (right.w - left.w) * alpha,
        });
    }
    let angle = cosine.clamp(-1.0, 1.0).acos();
    let sine = angle.sin();
    if sine.abs() <= f32::EPSILON {
        return left;
    }
    let left_weight = ((1.0 - alpha) * angle).sin() / sine;
    let right_weight = (alpha * angle).sin() / sine;

    normalize_quaternion(Quaternion {
        x: left.x * left_weight + right.x * right_weight,
        y: left.y * left_weight + right.y * right_weight,
        z: left.z * left_weight + right.z * right_weight,
        w: left.w * left_weight + right.w * right_weight,
    })
}

fn euler_xyz(matrix: [f32; 9]) -> (f32, f32, f32) {
    let sine_y = matrix[2].clamp(-1.0, 1.0);
    let y = sine_y.asin();
    let cosine_y = y.cos();
    if cosine_y.abs() > 1.0e-6 {
        return (
            (-matrix[5]).atan2(matrix[8]),
            y,
            (-matrix[1]).atan2(matrix[0]),
        );
    }
    let combined = matrix[3].atan2(matrix[4]);
    let x = if sine_y >= 0.0 { combined } else { -combined };

    (x, y, 0.0)
}

fn euler_yxz(matrix: [f32; 9]) -> (f32, f32, f32) {
    let sine_x = (-matrix[5]).clamp(-1.0, 1.0);
    let x = sine_x.asin();
    let cosine_x = x.cos();
    if cosine_x.abs() > 1.0e-6 {
        return (x, matrix[2].atan2(matrix[8]), matrix[3].atan2(matrix[4]));
    }
    let y = if sine_x >= 0.0 {
        matrix[1].atan2(matrix[0])
    } else {
        (-matrix[1]).atan2(matrix[0])
    };

    (x, y, 0.0)
}

pub(super) fn install_cframe(lua: &Lua, globals: &mlua::Table) -> mlua::Result<()> {
    let cframe = lua.create_table()?;
    cframe.set(
        "new",
        lua.create_function(|_, arguments: Variadic<Value>| cframe_new(arguments))?,
    )?;
    cframe.set(
        "Angles",
        lua.create_function(|_, (x, y, z): (f32, f32, f32)| Ok(angles_xyz(x, y, z)))?,
    )?;
    cframe.set(
        "fromOrientation",
        lua.create_function(|_, (x, y, z): (f32, f32, f32)| Ok(orientation_yxz(x, y, z)))?,
    )?;
    let look_at = lua.create_function(
        |_, (position, target): (UserDataRef<LuaVector3>, UserDataRef<LuaVector3>)| {
            look_at(*position, *target)
        },
    )?;
    cframe.set("lookAt", look_at.clone())?;
    globals.set("CFrame", cframe)?;
    let camera = lua.create_table()?;
    camera.set("lookAt", look_at)?;
    globals.set("Camera", camera)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(left: f32, right: f32) -> bool {
        (left - right).abs() < 1.0e-5
    }

    fn vector_close(left: LuaVector3, right: LuaVector3) -> bool {
        close(left.x, right.x) && close(left.y, right.y) && close(left.z, right.z)
    }

    #[test]
    fn inverse_round_trips_points() {
        let frame = angles_xyz(0.3, -0.6, 1.2);
        let frame = LuaCFrame {
            position: LuaVector3 {
                x: 4.0,
                y: -2.0,
                z: 9.0,
            },
            ..frame
        };
        let point = LuaVector3 {
            x: -1.0,
            y: 3.0,
            z: 5.0,
        };

        assert!(vector_close(
            frame
                .inverse()
                .transform_point(frame.transform_point(point)),
            point
        ));
    }

    #[test]
    fn euler_constructors_round_trip() {
        let xyz = (0.31, -0.42, 0.73);
        let xyz_result = euler_xyz(angles_xyz(xyz.0, xyz.1, xyz.2).rotation);
        assert!(close(xyz.0, xyz_result.0));
        assert!(close(xyz.1, xyz_result.1));
        assert!(close(xyz.2, xyz_result.2));

        let yxz = (-0.27, 0.61, -0.44);
        let yxz_result = euler_yxz(orientation_yxz(yxz.0, yxz.1, yxz.2).rotation);
        assert!(close(yxz.0, yxz_result.0));
        assert!(close(yxz.1, yxz_result.1));
        assert!(close(yxz.2, yxz_result.2));
    }

    #[test]
    fn look_at_uses_negative_z_as_forward() {
        let position = LuaVector3 {
            x: 2.0,
            y: 3.0,
            z: 4.0,
        };
        let frame = look_at(
            position,
            LuaVector3 {
                x: 2.0,
                y: 3.0,
                z: -6.0,
            },
        )
        .unwrap();

        assert_eq!(frame.position, position);
        assert!(vector_close(
            frame.transform_vector(LuaVector3 {
                x: 0.0,
                y: 0.0,
                z: -1.0,
            }),
            LuaVector3 {
                x: 0.0,
                y: 0.0,
                z: -1.0,
            }
        ));
    }

    #[test]
    fn constructors_accept_vector_and_numeric_look_at_overloads() {
        let lua = Lua::new();
        let position = LuaVector3 {
            x: 2.0,
            y: 3.0,
            z: 4.0,
        };
        let target = LuaVector3 {
            x: 2.0,
            y: 3.0,
            z: -6.0,
        };
        let vector_frame = cframe_new(Variadic::from_iter([
            position.into_lua(&lua).unwrap(),
            target.into_lua(&lua).unwrap(),
        ]))
        .unwrap();
        let numeric_frame = cframe_new(Variadic::from_iter([
            2.0.into_lua(&lua).unwrap(),
            3.0.into_lua(&lua).unwrap(),
            4.0.into_lua(&lua).unwrap(),
            2.0.into_lua(&lua).unwrap(),
            3.0.into_lua(&lua).unwrap(),
            (-6.0).into_lua(&lua).unwrap(),
        ]))
        .unwrap();

        assert_eq!(vector_frame.position, position);
        assert!(vector_close(
            vector_frame.transform_vector(LuaVector3 {
                x: 0.0,
                y: 0.0,
                z: -1.0,
            }),
            numeric_frame.transform_vector(LuaVector3 {
                x: 0.0,
                y: 0.0,
                z: -1.0,
            })
        ));
    }
}
