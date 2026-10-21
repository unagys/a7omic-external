use super::*;

#[test]
fn notification_arguments_are_bounded_before_submission() {

    assert_eq!(duration_ms(4.5).unwrap(), 4_500);
    assert!(duration_ms(0.0).is_err());
    assert!(duration_ms(60.1).is_err());
    assert!(duration_ms(f64::NAN).is_err());
    assert_eq!(
        bounded_text("  hello  ".to_string(), 5, "message").unwrap(),
        "hello"
    );
    assert!(bounded_text(" ".to_string(), 5, "message").is_err());

}
