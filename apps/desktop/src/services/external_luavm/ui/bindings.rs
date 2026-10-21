use super::section::self_key;
use super::values::*;
use super::*;

pub(in super::super) fn install_ui(
    lua: &Lua,
    globals: &mlua::Table,
    ui_state: &Arc<Mutex<UiState>>,
) -> mlua::Result<()> {

    let build_menu = lua
        .load(
            r#"
        local callback, tab, finish, valid = ...
        return function()
            if not valid() then return end
            local ok, message = pcall(callback, tab)
            local current = valid()
            finish(ok and current)
            if current then assert(ok, message) end
        end
    "#,
        )
        .set_name("script_menu")
        .into_function()?;
    let run_callback = lua
        .load(
            r#"
        local callback, finish, valid = ...
        return function(...)
            if not valid() then return end
            local ok, message = pcall(callback, ...)
            local current = valid()
            finish()
            if current then assert(ok, message) end
        end
    "#,
        )
        .set_name("script_control")
        .into_function()?;
    {

        let mut state = ui_state.lock();
        state.build_menu = Some(build_menu);
        state.run_callback = Some(run_callback);

    }
    let ui = lua.create_table()?;
    let state = Arc::clone(ui_state);
    ui.set(
        "AddTab",
        lua.create_function(move |_, (name, callback): (String, mlua::Function)| {

            check_text(&name, __id_limit, "tab name")?;
            let mut state = state.lock();
            state.check()?;
            if let Some(tab) = state.tabs.iter_mut().find(|tab| tab.name == name) {

                tab.callback = callback;
                return Ok(());

            }
            if state.tabs.len() >= __tab_limit {
                return Err(lua_error("UI tab limit was reached"));
            }
            state.next_tab = state.next_tab.wrapping_add(1);
            let epoch = state.next_tab;
            state.tabs.push(Tab {
                name,
                epoch,
                callback,
                busy: false,
                frame: 0,
                draft: Vec::new(),
                sections: Vec::new(),
            });
            Ok(())

        })?,
    )?;
    let state = Arc::clone(ui_state);
    ui.set(
        "RemoveTab",
        lua.create_function(move |_, name: String| {

            let mut state = state.lock();
            state.check()?;
            if let Some(tab) = state.tabs.iter().find(|tab| tab.name == name) {

                let epoch = tab.epoch;
                let sections =
                    tab.sections.iter().chain(&tab.draft).map(|section| section.id.clone()).collect::<Vec<_>>();
                state.widgets.retain(|_, widget| widget.tab_epoch != epoch);
                for section in sections {
                    state.pages.remove(&section);
                }
                let remaining = state.widgets.keys().cloned().collect::<BTreeSet<_>>();
                state.changed.retain(|id| remaining.contains(id));

            }
            state.tabs.retain(|tab| tab.name != name);
            Ok(())

        })?,
    )?;
    let state = Arc::clone(ui_state);
    ui.set(
        "GetValue",
        lua.create_function(move |lua, id: String| {

            let state = state.lock();
            state.check()?;
            let value = state.widgets.get(&id).map(|widget| widget.dto.value.clone());
            drop(state);
            match value {

                Some(value) => value_results(lua, &value),
                None => Ok(MultiValue::from_vec(vec![Value::Nil])),

            }

        })?,
    )?;
    let state = Arc::clone(ui_state);
    ui.set(
        "SetValue",
        lua.create_function(move |_, (id, values): (String, Variadic<Value>)| {

            let value = input_value(&values)?;
            state.lock().set_value(&id, value)

        })?,
    )?;
    globals.set("UI", ui)?;

    Ok(())

}

impl LuaTab {
    pub(super) fn current<'a>(&self, state: &'a mut UiState) -> mlua::Result<&'a mut Tab> {

        state.check()?;
        state
            .tabs
            .iter_mut()
            .find(|tab| {
                tab.name == self.name
                    && tab.epoch == self.epoch
                    && tab.frame == self.frame
                    && tab.busy
            })
            .ok_or_else(|| lua_error("UI section belongs to an expired menu frame"))

    }
}

impl UserData for LuaTab {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {

        methods.add_method(
            "Section",
            |_, this, (name, side, pages, height): (String, String, Option<mlua::Table>, Option<f64>)| {

                check_text(&name, __id_limit, "section name")?;
                let side = side.to_ascii_lowercase();
                if side != "left" && side != "right" {
                    return Err(lua_error("UI section side must be Left or Right"));
                }
                let pages = pages.map(string_list).transpose()?.unwrap_or_default();
                if height.is_some_and(|value| !value.is_finite() || value <= 0.0 || value > 10_000.0) {
                    return Err(lua_error("UI section height is out of range"));
                }
                let id = serde_json::to_string(&[&this.name, &name]).map_err(lua_error)?;
                let mut state = this.state.lock();
                let page = state.pages.get(&id).copied().unwrap_or(0).min(pages.len().saturating_sub(1));
                if !state.pages.contains_key(&id) && state.pages.len() >= __section_limit {
                    return Err(lua_error("UI section limit was reached"));
                }
                state.pages.insert(id.clone(), page);
                let tab = this.current(&mut state)?;
                if tab.draft.iter().any(|section| section.id == id) {
                    return Err(lua_error("UI section names must be unique within a tab"));
                }
                let scope = format!("{}:{}", this.epoch, self_key(&id));
                tab.draft.push(UiSectionDto {
                    id: id.clone(),
                    scope,
                    label: name,
                    side,
                    pages,
                    page,
                    max_height: height,
                    widgets: Vec::new(),
                });
                Ok(LuaSection { tab: this.clone(), id })

            },
        );

    }
}
