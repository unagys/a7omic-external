use super::*;

#[test]
fn memory_types_encode_exact_bounded_values() {

    assert_eq!(MemoryKind::parse("float").unwrap().width(), Some(4));
    assert_eq!(MemoryKind::parse("uintptr_t").unwrap().width(), Some(8));
    assert_eq!(
        MemoryKind::parse("int")
            .unwrap()
            .encode(Value::Integer(-42))
            .unwrap(),
        (-42_i32).to_le_bytes()
    );
    assert!(
        MemoryKind::parse("byte")
            .unwrap()
            .encode(Value::Integer(256))
            .is_err()
    );
    assert_eq!(MemoryKind::parse("string").unwrap().width(), None);
    assert_eq!(
        MemoryKind::String
            .encode(Value::String(Lua::new().create_string("probe").unwrap()))
            .unwrap(),
        b"probe\0"
    );

}

#[test]
fn memory_addresses_reject_null_and_overflow() {

    assert!(memory_address(0, 4).is_err());
    assert!(memory_address(-1, 4).is_err());
    assert!(memory_address(0x10000, 8).is_ok());

}
