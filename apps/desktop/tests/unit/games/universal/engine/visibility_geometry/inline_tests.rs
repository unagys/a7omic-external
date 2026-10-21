use super::*;

#[test]
fn field_address_rejects_overflow() {

    assert_eq!(field_address(usize::MAX, 1), None);

}
