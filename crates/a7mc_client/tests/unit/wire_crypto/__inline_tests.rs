use super::*;

const __key: &str = "0123456789ABCDEF0123456789ABCDEF";
const __fixture: &[u8] = b"QkG101Q0Q1Q3Q7Q9QEQGQI000000107JJa0OI7OOl3E7OQb1OkEkETQTaIa7EJT30E";

#[test]
fn matches_the_loader_fixed_salt_vector() {

    let wire =
        encrypt_with_salt(b"[1,\"init\",\"c2s\"]", __key.as_bytes(), [0xa0, 0xa1, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7])
            .unwrap();

    assert_eq!(wire, __fixture);
    assert_eq!(
        decrypt(&wire, __key).unwrap().as_slice(),
        b"[1,\"init\",\"c2s\"]"
    );

}

#[test]
fn randomized_round_trip_preserves_exact_bytes() {

    let plaintext = [0, 1, 2, 0x7f, 0x80, 0xfe, 0xff];
    let wire = encrypt(&plaintext, __key).unwrap();

    assert_eq!(decrypt(&wire, __key).unwrap().as_slice(), plaintext);

}

#[test]
fn rejects_tampering_noncanonical_frames_and_bad_keys() {

    let mut wire = __fixture.to_vec();
    wire[30] = if wire[30] == b'0' { b'1' } else { b'0' };

    assert!(decrypt(&wire, __key).is_err());
    assert!(decrypt(&__fixture[..__fixture.len() - 1], __key).is_err());
    assert!(decrypt(&[__fixture, b"00"].concat(), __key).is_err());
    assert!(decrypt(__fixture, "").is_err());
    assert!(encrypt(&vec![0; __max_plaintext + 1], __key).is_err());

}
