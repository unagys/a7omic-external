use super::values::*;
use super::*;

impl UserData for LuaWidget {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {

        fields.add_field_method_get("value", |lua, this| {

            let value = this.state.lock().widget(&this.id)?.dto.value.clone();
            json_value(lua, &value)

        });
        fields.add_field_method_set("value", |_, this, value: Value| {
            this.state.lock().set_value(&this.id, input_value(&[value])?)
        });

    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {

        methods.add_method("GetValue", |lua, this, ()| {

            let value = this.state.lock().widget(&this.id)?.dto.value.clone();
            value_results(lua, &value)

        });
        methods.add_method("SetValue", |_, this, values: Variadic<Value>| {
            this.state.lock().set_value(&this.id, input_value(&values)?)
        });
        methods.add_method("IsEnabled", |_, this, ()| {
            Ok(this.state.lock().widget(&this.id)?.dto.value.as_bool().unwrap_or(false))
        });
        methods.add_method("GetKey", |_, this, ()| {
            Ok(this.state.lock().widget(&this.id)?.dto.key.unwrap_or(0))
        });
        methods.add_method("SetKey", |_, this, key: u16| {

            check_key(key)?;
            let mut state = this.state.lock();
            let widget = state.widget_mut(&this.id)?;
            if widget.dto.kind != "keybind" {
                return Err(lua_error("SetKey expects a keybind widget"));
            }
            widget.dto.key = Some(key);
            widget.key_down = true;
            widget.latched = false;
            Ok(())

        });
        methods.add_method("GetKeyName", |_, this, ()| {
            Ok(key_name(this.state.lock().widget(&this.id)?.dto.key.unwrap_or(0)))
        });
        methods.add_method("GetType", |_, this, ()| {
            Ok(this.state.lock().widget(&this.id)?.dto.mode.clone().unwrap_or_default())
        });
        methods.add_method("SetType", |_, this, mode: String| {

            check_mode(&mode)?;
            let mut state = this.state.lock();
            let widget = state.widget_mut(&this.id)?;
            if widget.dto.kind != "keybind" {
                return Err(lua_error("SetType expects a keybind widget"));
            }
            widget.dto.mode = Some(mode);
            widget.key_down = true;
            widget.latched = false;
            Ok(())

        });
        methods.add_method("AddToHotkey", |_, this, (label, toggle): (String, String)| {

            check_text(&label, __text_limit, "hotkey label")?;
            check_text(&toggle, __id_limit, "toggle id")?;
            let mut state = this.state.lock();
            let widget = state.widget_mut(&this.id)?;
            if widget.dto.kind != "keybind" {
                return Err(lua_error("AddToHotkey expects a keybind widget"));
            }
            widget.dto.hotkey_label = Some(label);
            widget.hotkey_toggle = Some(toggle);
            Ok(())

        });
        methods.add_method("RemoveFromHotkey", |_, this, ()| {

            let mut state = this.state.lock();
            let widget = state.widget_mut(&this.id)?;
            widget.dto.hotkey_label = None;
            widget.hotkey_toggle = None;
            Ok(())

        });
        methods.add_method("GetItems", |lua, this, ()| {

            let options = this.state.lock().widget(&this.id)?.dto.options.clone();
            lua.create_sequence_from(options)

        });
        methods.add_method("GetText", |_, this, ()| {

            let state = this.state.lock();
            let widget = state.widget(&this.id)?;
            Ok(widget.dto.options.get(widget.dto.value.as_u64().unwrap_or(0) as usize).cloned().unwrap_or_default())

        });
        methods.add_method("Add", |_, this, value: String| {

            check_text(&value, __text_limit, "combo item")?;
            let mut state = this.state.lock();
            let widget = state.widget_mut(&this.id)?;
            if widget.dto.kind != "combo" || widget.dto.options.len() >= __option_limit {
                return Err(lua_error("UI combo cannot add another item"));
            }
            widget.dto.options.push(value);
            Ok(())

        });
        methods.add_method("Remove", |_, this, value: String| {

            let mut state = this.state.lock();
            let widget = state.widget_mut(&this.id)?;
            if widget.dto.kind != "combo" {
                return Err(lua_error("Remove expects a combo widget"));
            }
            if let Some(index) = widget.dto.options.iter().position(|item| *item == value) {

                widget.dto.options.remove(index);
                let selected = widget.dto.value.as_u64().unwrap_or(0) as usize;
                let next = selected
                    .saturating_sub(usize::from(index < selected))
                    .min(widget.dto.options.len().saturating_sub(1));
                state.set_value(&this.id, json!(next))?;

            }
            Ok(())

        });
        methods.add_method("Clear", |_, this, ()| {

            let mut state = this.state.lock();
            let widget = state.widget_mut(&this.id)?;
            if widget.dto.kind != "combo" {
                return Err(lua_error("Clear expects a combo widget"));
            }
            widget.dto.options.clear();
            state.set_value(&this.id, json!(0))

        });

    }
}
