use super::*;

#[test]
fn clipboard_text_is_unicode_bounded_and_null_free() {

    assert_eq!(clipboard_wide("héllo").unwrap().last(), Some(&0));
    assert!(clipboard_wide("bad\0text").is_err());
    assert!(clipboard_wide(&"x".repeat(__clipboard_limit + 1)).is_err());
    assert_eq!(
        clipboard_wide(&"x".repeat(__clipboard_limit))
            .unwrap()
            .len(),
        __clipboard_limit + 1
    );

}
