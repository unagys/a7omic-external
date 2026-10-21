use super::*;

#[test]
fn json_round_trip_preserves_nested_luau_values() {

    let lua = Lua::new();
    let value: Value = lua.load("return {name = 'a7omic', enabled = true, values = {1, 2, 3}}").eval().unwrap();
    let encoded = json_encode(value).unwrap();
    let decoded = json_decode(&lua, lua.create_string(&encoded).unwrap()).unwrap();
    let Value::Table(decoded) = decoded else {
        panic!("decoded JSON must be a table");
    };

    assert_eq!(decoded.get::<String>("name").unwrap(), "a7omic");
    assert!(decoded.get::<bool>("enabled").unwrap());
    assert_eq!(decoded.get::<mlua::Table>("values").unwrap().raw_len(), 3);

}

#[test]
fn json_rejects_cycles_and_non_finite_numbers() {

    let lua = Lua::new();
    let cyclic = lua.create_table().unwrap();
    cyclic.set("self", cyclic.clone()).unwrap();
    assert!(json_encode(Value::Table(cyclic)).is_err());
    assert!(json_encode(Value::Number(f64::NAN)).is_err());

}
