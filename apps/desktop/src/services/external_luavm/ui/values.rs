use super::*;

pub(super) fn widget_dto(id: String, kind: &str, label: String, value: JsonValue) -> UiWidgetDto {

    UiWidgetDto {
        id,
        scope: String::new(),
        kind: kind.to_string(),
        label,
        value,
        minimum: None,
        maximum: None,
        format: None,
        options: Vec::new(),
        key: None,
        mode: None,
        tip: None,
        parent_id: None,
        hotkey_label: None,
        width: None,
        height: None,
    }

}

pub(super) fn normalize_value(widget: &UiWidgetDto, value: JsonValue) -> mlua::Result<JsonValue> {

    match widget.kind.as_str() {

        "toggle" | "keybind" => value
            .as_bool()
            .map(JsonValue::Bool)
            .ok_or_else(|| lua_error("UI value must be a boolean")),
        "slider" | "integer" | "combo" => {

            let value = value
                .as_f64()
                .filter(|value| value.is_finite())
                .ok_or_else(|| lua_error("UI value must be a finite number"))?;
            if widget.kind == "combo" {
                return Ok(json!(
                    (value.round().max(0.0) as usize).min(widget.options.len().saturating_sub(1))
                ));
            }
            let value = value.clamp(widget.minimum.unwrap_or(-1e12), widget.maximum.unwrap_or(1e12));
            Ok(if widget.kind == "integer" {
                json!(value.round() as i64)
            } else {
                json!(value)
            })

        }
        "input" => {

            let value = value.as_str().ok_or_else(|| lua_error("UI input value must be a string"))?;
            if value.len() > __text_limit {
                return Err(lua_error("UI input text is too long"));
            }
            Ok(json!(value))

        }
        "color" => Ok(json!(color_array(&value)?)),
        "button" if value.is_null() => Ok(JsonValue::Null),
        _ => Err(lua_error("UI widget does not accept this value")),

    }

}

pub(super) fn color_array(value: &JsonValue) -> mlua::Result<[f64; 4]> {

    let values = value
        .as_array()
        .filter(|values| values.len() == 4)
        .ok_or_else(|| lua_error("UI color expects four RGBA values"))?;
    let mut rgba = [0.0; 4];
    for (index, value) in values.iter().enumerate() {
        rgba[index] = value
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or_else(|| lua_error("UI color values must be finite numbers"))?
            .clamp(0.0, 1.0);
    }

    Ok(rgba)

}

pub(super) fn input_value(values: &[Value]) -> mlua::Result<JsonValue> {

    if values.len() == 4 {
        return Ok(JsonValue::Array(values.iter().map(scalar_value).collect::<mlua::Result<_>>()?));
    }
    if values.len() == 2 {
        if let Value::UserData(color) = &values[0] {
            if let Ok(color) = color.borrow::<LuaColor3>() {
                return Ok(json!([
                    color.r as f64,
                    color.g as f64,
                    color.b as f64,
                    number_value(&values[1])?
                ]));
            }
        }
    }
    if values.len() != 1 {
        return Err(lua_error("UI.SetValue expects one value or an RGBA color"));
    }
    if let Value::Table(table) = &values[0] {
        return Ok(JsonValue::Array(
            (1..=4).map(|index| scalar_value(&table.raw_get::<Value>(index)?)).collect::<mlua::Result<_>>()?,
        ));
    }
    scalar_value(&values[0])

}

fn scalar_value(value: &Value) -> mlua::Result<JsonValue> {

    match value {

        Value::Nil => Ok(JsonValue::Null),
        Value::Boolean(value) => Ok(json!(value)),
        Value::Integer(value) => Ok(json!(value)),
        Value::Number(value) if value.is_finite() => Ok(json!(value)),
        Value::String(value) if value.as_bytes().len() <= __text_limit => {
            Ok(json!(value.to_str()?.as_ref()))
        }
        _ => Err(lua_error("UI values must be finite numbers, booleans, text, or RGBA colors")),

    }

}

pub(super) fn json_value(lua: &Lua, value: &JsonValue) -> mlua::Result<Value> {

    match value {

        JsonValue::Null => Ok(Value::Nil),
        JsonValue::Bool(value) => Ok(Value::Boolean(*value)),
        JsonValue::Number(value) => Ok(value
            .as_i64()
            .map(Value::Integer)
            .unwrap_or_else(|| Value::Number(value.as_f64().unwrap_or(0.0)))),
        JsonValue::String(value) => Ok(Value::String(lua.create_string(value)?)),
        JsonValue::Array(values) => {

            let table = lua.create_table_with_capacity(values.len(), 0)?;
            for (index, value) in values.iter().enumerate() {
                table.raw_set(index + 1, json_value(lua, value)?)?;
            }
            Ok(Value::Table(table))

        }
        JsonValue::Object(_) => Err(lua_error("UI object values are unsupported")),

    }

}

pub(super) fn value_results(lua: &Lua, value: &JsonValue) -> mlua::Result<MultiValue> {

    if let JsonValue::Array(values) = value {
        return Ok(MultiValue::from_vec(
            values.iter().map(|value| json_value(lua, value)).collect::<mlua::Result<_>>()?,
        ));
    }
    Ok(MultiValue::from_vec(vec![json_value(lua, value)?]))

}

pub(super) fn arguments(args: Variadic<Value>) -> (Vec<Value>, Option<mlua::Function>) {

    let mut args = args.to_vec();
    let callback = match args.last() {

        Some(Value::Function(_)) => match args.pop() {

            Some(Value::Function(callback)) => Some(callback),
            _ => None,

        },
        _ => None,

    };

    (args, callback)

}

pub(super) fn check_text(value: &str, limit: usize, name: &str) -> mlua::Result<()> {

    if value.trim().is_empty() || value.len() > limit || value.contains('\0') {
        return Err(lua_error(format!(
            "UI {name} must contain 1 to {limit} bytes"
        )));
    }

    Ok(())

}

pub(super) fn optional_string(args: &[Value], index: usize) -> mlua::Result<Option<String>> {

    match args.get(index) {

        None | Some(Value::Nil) => Ok(None),
        Some(Value::String(value)) if value.as_bytes().len() <= __text_limit => {
            Ok(Some(value.to_str()?.to_string()))
        }
        _ => Err(lua_error("UI argument must be text")),

    }

}

pub(super) fn string_arg(args: &[Value], index: usize, name: &str) -> mlua::Result<String> {

    optional_string(args, index)?.ok_or_else(|| lua_error(format!("UI {name} is required")))

}

fn number_value(value: &Value) -> mlua::Result<f64> {

    match value {

        Value::Integer(value) => Ok(*value as f64),
        Value::Number(value) if value.is_finite() => Ok(*value),
        _ => Err(lua_error("UI argument must be a finite number")),

    }

}

pub(super) fn number_arg(args: &[Value], index: usize, default: Option<f64>) -> mlua::Result<f64> {

    match args.get(index) {

        None | Some(Value::Nil) => {
            default.ok_or_else(|| lua_error("UI numeric argument is missing"))
        }
        Some(value) => number_value(value),

    }

}

pub(super) fn string_list(table: mlua::Table) -> mlua::Result<Vec<String>> {

    if table.raw_len() > __option_limit {
        return Err(lua_error("UI item limit was reached"));
    }
    let mut items = Vec::new();
    for value in table.sequence_values::<String>() {

        let value = value?;
        check_text(&value, __text_limit, "item")?;
        items.push(value);
        if items.len() > __option_limit {
            return Err(lua_error("UI item limit was reached"));
        }

    }

    Ok(items)

}

pub(super) fn check_key(key: u16) -> mlua::Result<()> {

    if key > 255 {
        return Err(lua_error("UI key must be a virtual-key code from 0 to 255"));
    }

    Ok(())

}

pub(super) fn check_mode(mode: &str) -> mlua::Result<()> {

    if !matches!(mode, "toggle" | "hold" | "always" | "click") {
        return Err(lua_error("UI keybind mode must be toggle, hold, always, or click"));
    }

    Ok(())

}

pub(super) fn key_name(key: u16) -> String {

    match key {

        0 => "none".to_string(),
        1 => "lmb".to_string(),
        2 => "rmb".to_string(),
        4 => "mmb".to_string(),
        5 => "x1".to_string(),
        6 => "x2".to_string(),
        8 => "backspace".to_string(),
        9 => "tab".to_string(),
        13 => "enter".to_string(),
        16 => "shift".to_string(),
        17 => "ctrl".to_string(),
        18 => "alt".to_string(),
        27 => "esc".to_string(),
        32 => "space".to_string(),
        45 => "insert".to_string(),
        46 => "delete".to_string(),
        48..=57 | 65..=90 => char::from_u32(key as u32).unwrap_or('?').to_ascii_lowercase().to_string(),
        112..=135 => format!("f{}", key - 111),
        _ => format!("vk_{key:02x}"),

    }

}
