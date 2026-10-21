use super::values::*;
use super::*;

pub(in super::super) fn dispatch_ui(lua: &Lua, host: &LuaVmHost) -> mlua::Result<()> {

    if !has_ui(host) {
        return Ok(());
    }
    let focused = host.target.process.foreground();
    let keys = signals::sample_keys(focused);
    let callbacks = apply_actions(&host.ui, focused, |key| keys[usize::from(key)])?;
    for (id, callback, values) in callbacks {

        let values = callback_values(lua, values)?;
        let state = Arc::clone(&host.ui);
        let epoch = state.lock().widget(&id)?.tab_epoch;
        let check_state = state.clone();
        let check_id = id.clone();
        let valid = lua.create_function(move |_, ()| {
            Ok(check_state.lock().widgets.get(&check_id).is_some_and(|widget| widget.tab_epoch == epoch))
        })?;
        let finish = lua.create_function(move |_, ()| {

            if let Some(widget) = state.lock().widgets.get_mut(&id).filter(|widget| widget.tab_epoch == epoch) {
                widget.callback_busy = false;
            }
            Ok(())

        })?;
        let runner = host.ui.lock().run_callback.clone().ok_or_else(|| lua_error("script controls are closed"))?;
        let callback: mlua::Function = runner.call((callback, finish, valid))?;
        scheduler::schedule_callback(host, lua.create_thread(callback)?, values)?;

    }
    let builders = {

        let mut state = host.ui.lock();
        state.check()?;
        state
            .tabs
            .iter_mut()
            .filter_map(|tab| {

                if tab.busy {
                    return None;
                }
                tab.busy = true;
                tab.frame = tab.frame.wrapping_add(1);
                tab.draft.clear();
                Some((tab.name.clone(), tab.epoch, tab.frame, tab.callback.clone()))

            })
            .collect::<Vec<_>>()

    };
    for (name, epoch, frame, callback) in builders {

        let tab = LuaTab {
            state: Arc::clone(&host.ui),
            name: name.clone(),
            epoch,
            frame,
        };
        let state = Arc::clone(&host.ui);
        let check_state = state.clone();
        let valid = lua.create_function(move |_, ()| {
            Ok(check_state.lock().tabs.iter().any(|tab| tab.epoch == epoch && tab.frame == frame && tab.busy))
        })?;
        let finish = lua.create_function(move |_, success: bool| {

            let mut state = state.lock();
            if let Some(tab) =
                state.tabs.iter_mut().find(|tab| tab.name == name && tab.epoch == epoch && tab.frame == frame)
            {

                tab.busy = false;
                if success {
                    tab.sections = std::mem::take(&mut tab.draft);
                }

            }
            Ok(())

        })?;
        let runner = host.ui.lock().build_menu.clone().ok_or_else(|| lua_error("script controls are closed"))?;
        let builder: mlua::Function = runner.call((callback, tab, finish, valid))?;
        scheduler::schedule_callback(host, lua.create_thread(builder)?, MultiValue::new())?;

    }

    Ok(())

}

pub(super) enum CallbackValues {
    Empty,
    Value(JsonValue),
    Combo(JsonValue, String),
    Colors(Vec<JsonValue>),
}

pub(super) fn apply_actions(
    state: &Mutex<UiState>,
    focused: bool,
    mut pressed: impl FnMut(u16) -> bool,
) -> mlua::Result<Vec<(String, mlua::Function, CallbackValues)>> {

    let mut state = state.lock();
    state.check()?;
    let actions = std::mem::take(&mut state.pending);
    let mut callbacks = Vec::new();

    for action in actions {

        // a removed page or widget cannot redirect an old input to a new control.
        if state.validate_action(&action).is_err() {
            continue;
        }
        match action {

            UiAction::Value { id, value, .. } => state.set_value(&id, value)?,
            UiAction::Click { ref id, .. } => {

                let widget = state.widget_mut(id)?;
                if widget.callback_busy {
                    state.pending.push_back(action);
                } else if let Some(callback) = widget.callback.clone() {

                    widget.callback_busy = true;
                    callbacks.push((id.clone(), callback, CallbackValues::Empty));

                }

            }
            UiAction::Page { id, value, .. } => {
                state.pages.insert(id, value);
            }
            UiAction::Keybind { id, key, mode, .. } => {

                let widget = state.widget_mut(&id)?;
                widget.dto.key = Some(key);
                widget.dto.mode = Some(mode);
                widget.key_down = true;
                widget.latched = false;

            }

        }

    }
    let parent_values = state
        .widgets
        .iter()
        .filter_map(|(id, widget)| widget.dto.value.as_bool().map(|value| (id.clone(), value)))
        .collect::<BTreeMap<_, _>>();
    let was_focused = state.focused;
    let mut changed_keys = Vec::new();
    for (id, widget) in &mut state.widgets {

        if widget.dto.kind != "keybind" {
            continue;
        }
        let key = widget.dto.key.unwrap_or(0);
        let down = focused && key != 0 && pressed(key);
        let edge = was_focused && down && !widget.key_down;
        widget.key_down = down;
        let mode = widget.dto.mode.as_deref().unwrap_or("toggle");
        if mode == "toggle" && edge {
            widget.latched = !widget.latched;
        }
        let enabled =
            focused && widget.dto.parent_id.as_ref().and_then(|id| parent_values.get(id)).copied().unwrap_or(true);
        let active = enabled
            && match mode {

                "always" => true,
                "hold" => down,
                "click" => edge,
                _ => widget.latched,

            };
        if widget.dto.value != JsonValue::Bool(active) {

            widget.dto.value = JsonValue::Bool(active);
            changed_keys.push(id.clone());

        }

    }
    state.focused = focused;
    state.changed.extend(changed_keys);
    let changed = std::mem::take(&mut state.changed);
    let mut color_pairs = BTreeSet::new();
    for id in changed {

        let widget = state.widget(&id)?;
        let id = widget.color_pair.as_ref().map(|(left, _)| left.clone()).unwrap_or(id);
        let widget = state.widget(&id)?;
        if widget.callback_busy {

            state.changed.insert(id);
            continue;

        }
        let Some(callback) = widget.callback.clone() else {
            continue;
        };
        let values = if let Some((left, right)) = &widget.color_pair {

            if !color_pairs.insert((left.clone(), right.clone())) {
                continue;
            }
            CallbackValues::Colors(vec![
                state.widget(left)?.dto.value.clone(),
                state.widget(right)?.dto.value.clone(),
            ])

        } else if widget.dto.kind == "color" {
            CallbackValues::Colors(vec![widget.dto.value.clone()])
        } else if widget.dto.kind == "combo" {

            let text =
                widget.dto.options.get(widget.dto.value.as_u64().unwrap_or(0) as usize).cloned().unwrap_or_default();
            CallbackValues::Combo(widget.dto.value.clone(), text)

        } else {
            CallbackValues::Value(widget.dto.value.clone())
        };
        state.widget_mut(&id)?.callback_busy = true;
        callbacks.push((id, callback, values));

    }

    Ok(callbacks)

}

pub(super) fn callback_values(lua: &Lua, values: CallbackValues) -> mlua::Result<MultiValue> {

    match values {

        CallbackValues::Empty => Ok(MultiValue::new()),
        CallbackValues::Value(value) => value_results(lua, &value),
        CallbackValues::Combo(value, text) => Ok(MultiValue::from_vec(vec![
            json_value(lua, &value)?,
            Value::String(lua.create_string(text)?),
        ])),
        CallbackValues::Colors(colors) => {

            let mut values = Vec::new();
            for color in colors {

                let rgba = color_array(&color)?;
                values.push(LuaColor3 { r: rgba[0] as f32, g: rgba[1] as f32, b: rgba[2] as f32 }.into_lua(lua)?);
                values.push(Value::Number(rgba[3]));

            }
            Ok(MultiValue::from_vec(values))

        }

    }

}
