use super::*;

#[test]
fn dimensions_reject_empty_signed_overflow_and_oversized_images() {

    for (width, height) in [(0, 1), (1, 0), (u32::MAX, 1), (1, u32::MAX), (16384, 16384)] {
        assert!(pixel_len(width, height).is_err());
    }
    assert_eq!(pixel_len(7680, 4320).unwrap(), 132_710_400);

}

#[test]
fn encoder_rejects_mismatched_pixels() {

    assert!(encode(2, 1, &[0; 4]).is_err());

}

#[test]
fn encoder_preserves_top_down_bgra_pixels() {

    let pixels = [1, 2, 3, 255, 5, 6, 7, 255];
    let encoded = encode(2, 1, &pixels).unwrap();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded.strip_prefix("data:image/bmp;base64,").unwrap())
        .unwrap();
    assert_eq!(&bytes[..2], b"BM");
    assert_eq!(i32::from_le_bytes(bytes[22..26].try_into().unwrap()), -1);
    assert_eq!(&bytes[54..], &pixels);

}
