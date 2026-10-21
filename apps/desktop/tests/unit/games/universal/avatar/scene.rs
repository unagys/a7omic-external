use super::refresh_flags;

fn native_request(flags: u32) -> (u32, bool) {

    if flags & 1 == 0 {
        (flags | 1, true)
    } else {
        (flags, false)
    }

}

#[test]
fn geometry_refresh_keeps_the_native_enqueue_available() {

    assert_eq!(native_request(3), (3, false));
    let flags = u32::from_le_bytes(refresh_flags(0).unwrap().unwrap());
    assert_eq!(flags, 2);
    assert_eq!(native_request(flags), (3, true));

}

#[test]
fn geometry_refresh_preserves_an_existing_native_request() {

    let flags = u32::from_le_bytes(refresh_flags(1).unwrap().unwrap());
    assert_eq!(flags, 3);
    assert_eq!(native_request(flags), (3, false));
    for flags in [2, 3] {
        assert_eq!(refresh_flags(flags).unwrap(), None);
    }

}

#[test]
fn geometry_refresh_rejects_other_renderer_state() {

    for flags in [4, 5, 7, 8, 0x8000_0000, u32::MAX] {
        assert!(refresh_flags(flags).is_err());
    }

}
