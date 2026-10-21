use super::*;

#[test]
fn state_pointer_decode_uses_both_address_relative_halves() {

    let slot = 0x0000_01ef_1234_5678_usize;
    let state = 0x0000_0260_89ab_cdf0_usize;
    let low = slot as u32;
    let mut encoded = [0_u8; 8];
    encoded[..4].copy_from_slice(&low.wrapping_sub(state as u32).to_le_bytes());
    encoded[4..].copy_from_slice(&low.wrapping_sub((state as u64 >> 32) as u32).to_le_bytes());

    assert_eq!(decode_state_pointer(slot, encoded), state);

}

#[test]
fn table_parser_accepts_the_verified_shuffled_layout() {

    let mut table = [0_u8; 48];
    table[0] = 1;
    table[offsets::universal_runtime::lua_gc::object_type] = __lua_table;
    table[offsets::universal_runtime::lua_gc::table_node_mask] = 7;
    table[offsets::universal_runtime::lua_gc::table_lsize_node] = 3;
    table[offsets::universal_runtime::lua_gc::table_node..offsets::universal_runtime::lua_gc::table_node + 8]
        .copy_from_slice(&0x0000_0260_1234_5000_usize.to_le_bytes());

    let parsed = parse_table(0x0000_0260_1234_0000, &table).unwrap();
    assert_eq!(parsed.node_count, 8);
    assert_eq!(parsed.node, 0x0000_0260_1234_5000);

    table[offsets::universal_runtime::lua_gc::table_node_mask] = 3;
    assert!(parse_table(0x0000_0260_1234_0000, &table).is_none());

}

#[test]
fn scalar_encoder_preserves_boolean_payload_padding() {

    let original = [9, 8, 7, 6, 5, 4, 3, 2];
    let changed = encode_value(&GcInput::Boolean(true), __lua_boolean, original).unwrap().unwrap();

    assert_eq!(&changed[..4], &1_i32.to_le_bytes());
    assert_eq!(&changed[4..], &original[4..]);
    assert!(
        encode_value(&GcInput::Boolean(true), __lua_number, original)
            .unwrap()
            .is_none()
    );

}
