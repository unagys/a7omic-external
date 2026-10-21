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
    let frame = LuaCFrame { position: LuaVector3 { x: 4.0, y: -2.0, z: 9.0 }, ..frame };
    let point = LuaVector3 { x: -1.0, y: 3.0, z: 5.0 };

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

    let position = LuaVector3 { x: 2.0, y: 3.0, z: 4.0 };
    let frame = look_at(position, LuaVector3 { x: 2.0, y: 3.0, z: -6.0 }).unwrap();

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
    let position = LuaVector3 { x: 2.0, y: 3.0, z: 4.0 };
    let target = LuaVector3 { x: 2.0, y: 3.0, z: -6.0 };
    let vector_frame =
        cframe_new(Variadic::from_iter([position.into_lua(&lua).unwrap(), target.into_lua(&lua).unwrap()])).unwrap();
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
