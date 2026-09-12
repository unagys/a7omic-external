use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct LuaVector3 {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) z: f32,
}

impl LuaVector3 {
    fn magnitude(self) -> f32 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    fn scale(self, value: f32) -> Self {
        Self {
            x: self.x * value,
            y: self.y * value,
            z: self.z * value,
        }
    }
}

impl From<Vec3> for LuaVector3 {
    fn from(value: Vec3) -> Self {
        Self {
            x: value.x,
            y: value.y,
            z: value.z,
        }
    }
}

impl From<LuaVector3> for Vec3 {
    fn from(value: LuaVector3) -> Self {
        Self {
            x: value.x,
            y: value.y,
            z: value.z,
        }
    }
}

impl UserData for LuaVector3 {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_meta_field(MetaMethod::Type.name(), "Vector3");
        fields.add_field_method_get("X", |_, this| Ok(this.x));
        fields.add_field_method_get("Y", |_, this| Ok(this.y));
        fields.add_field_method_get("Z", |_, this| Ok(this.z));
        fields.add_field_method_get("Magnitude", |_, this| Ok(this.magnitude()));
        fields.add_field_method_get("Unit", |_, this| {
            let magnitude = this.magnitude();

            Ok(if magnitude > 0.0 && magnitude.is_finite() {
                this.scale(magnitude.recip())
            } else {
                Self::default()
            })
        });
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| {
            Ok(format!("{}, {}, {}", this.x, this.y, this.z))
        });
        methods.add_meta_function(
            MetaMethod::Add,
            |_, (left, right): (UserDataRef<Self>, UserDataRef<Self>)| {
                Ok(Self {
                    x: left.x + right.x,
                    y: left.y + right.y,
                    z: left.z + right.z,
                })
            },
        );
        methods.add_meta_function(
            MetaMethod::Sub,
            |_, (left, right): (UserDataRef<Self>, UserDataRef<Self>)| {
                Ok(Self {
                    x: left.x - right.x,
                    y: left.y - right.y,
                    z: left.z - right.z,
                })
            },
        );
        methods.add_meta_function(MetaMethod::Mul, |_, (left, right): (Value, Value)| {
            vector_product(left, right)
        });
        methods.add_meta_function(MetaMethod::Div, |_, (left, right): (Value, Value)| {
            vector_quotient(left, right)
        });
        methods.add_meta_method(MetaMethod::Unm, |_, this, ()| Ok(this.scale(-1.0)));
        methods.add_meta_function(
            MetaMethod::Eq,
            |_, (left, right): (UserDataRef<Self>, UserDataRef<Self>)| Ok(*left == *right),
        );

        methods.add_method("Abs", |_, this, ()| {
            Ok(Self {
                x: this.x.abs(),
                y: this.y.abs(),
                z: this.z.abs(),
            })
        });
        methods.add_method("Angle", |_, this, other: UserDataRef<Self>| {
            let denominator = this.magnitude() * other.magnitude();

            if denominator == 0.0 || !denominator.is_finite() {
                return Ok(f32::NAN);
            }

            Ok((this.dot(*other) / denominator).clamp(-1.0, 1.0).acos())
        });
        methods.add_method("Ceil", |_, this, ()| {
            Ok(Self {
                x: this.x.ceil(),
                y: this.y.ceil(),
                z: this.z.ceil(),
            })
        });
        methods.add_method("Cross", |_, this, other: UserDataRef<Self>| {
            Ok(Self {
                x: this.y * other.z - this.z * other.y,
                y: this.z * other.x - this.x * other.z,
                z: this.x * other.y - this.y * other.x,
            })
        });
        methods.add_method("Dot", |_, this, other: UserDataRef<Self>| {
            Ok(this.dot(*other))
        });
        methods.add_method("Floor", |_, this, ()| {
            Ok(Self {
                x: this.x.floor(),
                y: this.y.floor(),
                z: this.z.floor(),
            })
        });
        methods.add_method(
            "FuzzyEq",
            |_, this, (other, epsilon): (UserDataRef<Self>, f32)| {
                let epsilon = epsilon.abs();

                Ok((this.x - other.x).abs() <= epsilon
                    && (this.y - other.y).abs() <= epsilon
                    && (this.z - other.z).abs() <= epsilon)
            },
        );
        methods.add_method(
            "Lerp",
            |_, this, (target, alpha): (UserDataRef<Self>, f32)| {
                Ok(Self {
                    x: this.x + (target.x - this.x) * alpha,
                    y: this.y + (target.y - this.y) * alpha,
                    z: this.z + (target.z - this.z) * alpha,
                })
            },
        );
        methods.add_method("Max", |_, this, other: UserDataRef<Self>| {
            Ok(Self {
                x: this.x.max(other.x),
                y: this.y.max(other.y),
                z: this.z.max(other.z),
            })
        });
        methods.add_method("Min", |_, this, other: UserDataRef<Self>| {
            Ok(Self {
                x: this.x.min(other.x),
                y: this.y.min(other.y),
                z: this.z.min(other.z),
            })
        });
        methods.add_method("Sign", |_, this, ()| {
            Ok(Self {
                x: sign(this.x),
                y: sign(this.y),
                z: sign(this.z),
            })
        });
    }
}

fn number(value: &Value) -> Option<f32> {
    match value {
        Value::Integer(value) => Some(*value as f32),
        Value::Number(value) => Some(*value as f32),
        _ => None,
    }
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

fn vector_product(left: Value, right: Value) -> mlua::Result<LuaVector3> {
    match (
        vector(&left)?,
        vector(&right)?,
        number(&left),
        number(&right),
    ) {
        (Some(left), Some(right), _, _) => Ok(LuaVector3 {
            x: left.x * right.x,
            y: left.y * right.y,
            z: left.z * right.z,
        }),
        (Some(vector), None, _, Some(number)) | (None, Some(vector), Some(number), _) => {
            Ok(vector.scale(number))
        }
        _ => Err(lua_error(
            "Vector3 multiplication expects Vector3 and Vector3 or number",
        )),
    }
}

fn vector_quotient(left: Value, right: Value) -> mlua::Result<LuaVector3> {
    let Some(left) = vector(&left)? else {
        return Err(lua_error("Vector3 division requires Vector3 on the left"));
    };

    if let Some(right) = vector(&right)? {
        return Ok(LuaVector3 {
            x: left.x / right.x,
            y: left.y / right.y,
            z: left.z / right.z,
        });
    }
    if let Some(right) = number(&right) {
        return Ok(left.scale(right.recip()));
    }

    Err(lua_error(
        "Vector3 division expects Vector3 or number on the right",
    ))
}

fn sign(value: f32) -> f32 {
    if value > 0.0 {
        1.0
    } else if value < 0.0 {
        -1.0
    } else {
        0.0
    }
}

pub(super) fn install_vector3(lua: &Lua, globals: &mlua::Table) -> mlua::Result<()> {
    let vector3 = lua.create_table()?;
    vector3.set(
        "new",
        lua.create_function(|_, (x, y, z): (f32, f32, f32)| Ok(LuaVector3 { x, y, z }))?,
    )?;
    vector3.set("zero", LuaVector3::default())?;
    vector3.set(
        "one",
        LuaVector3 {
            x: 1.0,
            y: 1.0,
            z: 1.0,
        },
    )?;
    vector3.set(
        "xAxis",
        LuaVector3 {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        },
    )?;
    vector3.set(
        "yAxis",
        LuaVector3 {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        },
    )?;
    vector3.set(
        "zAxis",
        LuaVector3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        },
    )?;
    globals.set("Vector3", vector3)?;

    Ok(())
}
