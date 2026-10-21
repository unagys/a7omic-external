use super::*;

#[test]
fn typed_names_strip_only_supported_scalar_prefixes() {

    assert!(matches!(
        flag_name("FFlagDebugDisplayFPS"),
        Ok(("DebugDisplayFPS", FastFlagKind::Bool))
    ));
    assert!(matches!(
        flag_name("DFIntClientPacketMaxFrameMicroseconds"),
        Ok(("ClientPacketMaxFrameMicroseconds", FastFlagKind::Int))
    ));
    assert!(flag_name("FStringCrashUploadToBacktraceBaseUrl").is_err());
    assert!(flag_name("DebugDisplayFPS").is_err());

}

#[test]
fn values_follow_the_declared_flag_type() {

    let lua = Lua::new();
    assert_eq!(
        parse_value(
            Value::String(lua.create_string("true").unwrap()),
            FastFlagKind::Bool
        )
        .unwrap(),
        1
    );
    assert!(parse_value(Value::Integer(2), FastFlagKind::Bool).is_err());
    assert_eq!(
        parse_value(
            Value::String(lua.create_string("-42").unwrap()),
            FastFlagKind::Int
        )
        .unwrap(),
        -42
    );

}
