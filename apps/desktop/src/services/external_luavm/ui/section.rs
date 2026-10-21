use super::values::*;
use super::*;

impl LuaSection {
    fn section<'a>(&self, state: &'a mut UiState) -> mlua::Result<&'a mut UiSectionDto> {

        self.tab
            .current(state)?
            .draft
            .iter_mut()
            .find(|section| section.id == self.id)
            .ok_or_else(|| lua_error("UI section was not found in this menu frame"))

    }

    fn previous(&self) -> mlua::Result<Option<UiWidgetDto>> {

        let mut state = self.tab.state.lock();
        Ok(self.section(&mut state)?.widgets.last().cloned())

    }

    fn add(&self, mut dto: UiWidgetDto, callback: Option<mlua::Function>) -> mlua::Result<LuaWidget> {

        check_text(&dto.id, __id_limit, "widget id")?;
        check_text(&dto.label, __text_limit, "widget label")?;
        let id = dto.id.clone();
        let mut state = self.tab.state.lock();
        state.check_layout()?;
        let section = self.section(&mut state)?;
        let scope = serde_json::to_string(&(&section.scope, section.page, &dto.id, &dto.kind, &dto.label))
            .map_err(lua_error)?;
        dto.scope = self_key(&scope);
        let scope = dto.scope.clone();
        if let Some(existing) = state.widgets.get_mut(&dto.id) {

            if existing.tab_epoch != self.tab.epoch {
                return Err(lua_error("UI widget ids must be unique across tabs"));
            }
            if existing.dto.kind != dto.kind {
                return Err(lua_error("UI widget id cannot change its type"));
            }
            existing.dto.label = dto.label;
            existing.dto.minimum = dto.minimum;
            existing.dto.maximum = dto.maximum;
            existing.dto.format = dto.format;
            existing.dto.parent_id = dto.parent_id;
            existing.dto.width = dto.width;
            existing.dto.height = dto.height;
            if existing.declared_options != dto.options {

                existing.declared_options = dto.options.clone();
                existing.dto.options = dto.options;

            }
            existing.dto.value = normalize_value(&existing.dto, existing.dto.value.clone())?;
            existing.callback = callback;

        } else {

            if state.widgets.len() >= __widget_limit {
                return Err(lua_error("UI widget limit was reached"));
            }
            let mut dto = dto;
            dto.value = normalize_value(&dto, dto.value.clone())?;
            state.widgets.insert(
                dto.id.clone(),
                Widget {
                    tab_epoch: self.tab.epoch,
                    declared_options: dto.options.clone(),
                    dto,
                    callback,
                    color_pair: None,
                    key_down: true,
                    latched: false,
                    hotkey_toggle: None,
                    callback_busy: false,
                },
            );

        }
        let mut value = state.widgets.get(&id).expect("registered UI widget").dto.clone();
        value.scope = scope;
        let section = self.section(&mut state)?;
        if section.widgets.len() >= __widget_limit {
            return Err(lua_error("UI section widget limit was reached"));
        }
        section.widgets.push(value);

        Ok(LuaWidget { state: Arc::clone(&self.tab.state), id })

    }

    fn decorative(&self, kind: &str, text: String) -> mlua::Result<()> {

        if text.len() > __text_limit {
            return Err(lua_error("UI text is too long"));
        }
        let mut state = self.tab.state.lock();
        state.check_layout()?;
        let section = self.section(&mut state)?;
        if section.widgets.len() >= __widget_limit {
            return Err(lua_error("UI section widget limit was reached"));
        }
        let id = format!("{}:{}:{}", self.id, kind, section.widgets.len());
        section.widgets.push(widget_dto(id, kind, text, JsonValue::Null));

        Ok(())

    }
}

impl UserData for LuaSection {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {

        fields.add_field_method_get("page", |_, this| {

            let mut state = this.tab.state.lock();
            Ok(this.section(&mut state)?.page)

        });

    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {

        methods.add_method("Toggle", |_, this, args: Variadic<Value>| {

            let (args, callback) = arguments(args);
            let id = string_arg(&args, 0, "toggle id")?;
            let label = string_arg(&args, 1, "toggle label")?;
            let value = match args.get(2) {

                None | Some(Value::Nil) => false,
                Some(Value::Boolean(value)) => *value,
                _ => return Err(lua_error("UI toggle default must be a boolean")),

            };
            this.add(widget_dto(id, "toggle", label, json!(value)), callback)

        });
        methods.add_method("Keybind", |_, this, args: Variadic<Value>| {

            let (args, callback) = arguments(args);
            let id = string_arg(&args, 0, "keybind id")?;
            let key = number_arg(&args, 1, Some(0.0))?;
            if key.fract() != 0.0 || !(0.0..=255.0).contains(&key) {
                return Err(lua_error("UI key must be a virtual-key code from 0 to 255"));
            }
            let mode = optional_string(&args, 2)?.unwrap_or_else(|| "toggle".to_string());
            check_mode(&mode)?;
            let parent = this.previous()?.filter(|widget| widget.kind == "toggle");
            let label = parent.as_ref().map(|widget| widget.label.clone()).unwrap_or_else(|| id.clone());
            let mut dto = widget_dto(id, "keybind", label, json!(false));
            dto.key = Some(key as u16);
            dto.mode = Some(mode);
            dto.parent_id = parent.map(|widget| widget.id);
            this.add(dto, callback)

        });
        methods.add_method("SliderInt", |_, this, args: Variadic<Value>| {
            slider(this, args, true)
        });
        methods.add_method("SliderFloat", |_, this, args: Variadic<Value>| {
            slider(this, args, false)
        });
        methods.add_method("Combo", |_, this, args: Variadic<Value>| {

            let (args, callback) = arguments(args);
            let id = string_arg(&args, 0, "combo id")?;
            let label = string_arg(&args, 1, "combo label")?;
            let options = match args.get(2) {

                Some(Value::Table(table)) => string_list(table.clone())?,
                _ => return Err(lua_error("UI combo items must be a table")),

            };
            let value = number_arg(&args, 3, Some(0.0))?;
            let mut dto = widget_dto(id, "combo", label, json!(value));
            dto.options = options;
            this.add(dto, callback)

        });
        methods.add_method("Button", |_, this, args: Variadic<Value>| {

            let (args, callback) = arguments(args);
            let label = string_arg(&args, 0, "button label")?;
            let index = this
                .previous()?
                .map(|_| {

                    let mut state = this.tab.state.lock();
                    this.section(&mut state).map(|section| section.widgets.len())

                })
                .transpose()?
                .unwrap_or(0);
            let page = {

                let mut state = this.tab.state.lock();
                this.section(&mut state)?.page

            };
            let identity =
                serde_json::to_string(&(&this.id, this.tab.epoch, page, &label, index)).map_err(lua_error)?;
            let id = format!("button:{}", self_key(&identity));
            let width = number_arg(&args, 1, Some(0.0))?;
            let height = number_arg(&args, 2, Some(0.0))?;
            if width.abs() > 10_000.0 || height.abs() > 10_000.0 {
                return Err(lua_error("UI button size is out of range"));
            }
            let mut dto = widget_dto(id, "button", label, JsonValue::Null);
            dto.width = (width != 0.0).then_some(width);
            dto.height = (height > 0.0).then_some(height);
            this.add(dto, callback)

        });
        methods.add_method("InputText", |_, this, args: Variadic<Value>| {

            let (args, callback) = arguments(args);
            let id = string_arg(&args, 0, "input id")?;
            let label = string_arg(&args, 1, "input label")?;
            let value = optional_string(&args, 2)?.unwrap_or_default();
            this.add(widget_dto(id, "input", label, json!(value)), callback)

        });
        methods.add_method("Text", |_, this, text: String| {
            this.decorative("text", text)
        });
        methods.add_method("Spacing", |_, this, ()| {
            this.decorative("spacing", String::new())
        });
        methods.add_method("Tip", |_, this, text: String| {

            if text.len() > __text_limit {
                return Err(lua_error("UI tip is too long"));
            }
            let mut state = this.tab.state.lock();
            if let Some(widget) = this.section(&mut state)?.widgets.last_mut() {
                widget.tip = Some(text);
            }
            Ok(())

        });
        methods.add_method("ColorPicker", |_, this, args: Variadic<Value>| {

            let (args, callback) = arguments(args);
            let id = string_arg(&args, 0, "color id")?;
            let rgba = (1..=4).map(|index| number_arg(&args, index, Some(1.0))).collect::<mlua::Result<Vec<_>>>()?;
            color_widget(this, id, json!(rgba), callback)

        });
        methods.add_method("ColorPicker2", |_, this, args: Variadic<Value>| {

            let (args, callback) = arguments(args);
            let left = string_arg(&args, 0, "first color id")?;
            let right = string_arg(&args, 2, "second color id")?;
            let first = args.get(1).cloned().ok_or_else(|| lua_error("first color is missing"))?;
            let second = args.get(3).cloned().ok_or_else(|| lua_error("second color is missing"))?;
            let first = color_widget(this, left.clone(), input_value(&[first])?, callback.clone())?;
            color_widget(this, right.clone(), input_value(&[second])?, callback)?;
            let mut state = this.tab.state.lock();
            state.widget_mut(&left)?.color_pair = Some((left.clone(), right.clone()));
            let widget = state.widget_mut(&right)?;
            widget.color_pair = Some((left, right));
            Ok(first)

        });

    }
}

pub(super) fn self_key(id: &str) -> String {

    // generated button ids stay stable across menu frames.
    luau_decompiler::fnv1a64_decimal(id.as_bytes())

}

fn slider(section: &LuaSection, args: Variadic<Value>, integer: bool) -> mlua::Result<LuaWidget> {

    let (args, callback) = arguments(args);
    let id = string_arg(&args, 0, "slider id")?;
    let label = string_arg(&args, 1, "slider label")?;
    let minimum = number_arg(&args, 2, None)?;
    let maximum = number_arg(&args, 3, None)?;
    if minimum > maximum || minimum.abs() > 1e12 || maximum.abs() > 1e12 {
        return Err(lua_error("UI slider range is invalid"));
    }
    let value = number_arg(&args, 4, Some(minimum))?;
    let mut dto = widget_dto(id, if integer { "integer" } else { "slider" }, label, json!(value));
    dto.minimum = Some(minimum);
    dto.maximum = Some(maximum);
    dto.format = optional_string(&args, 5)?;
    section.add(dto, callback)

}

fn color_widget(
    section: &LuaSection,
    id: String,
    value: JsonValue,
    callback: Option<mlua::Function>,
) -> mlua::Result<LuaWidget> {

    let parent = section.previous()?.filter(|widget| widget.kind != "spacing");
    let label = parent.as_ref().map(|widget| widget.label.clone()).unwrap_or_else(|| id.clone());
    let mut dto = widget_dto(id, "color", label, value);
    dto.parent_id = parent.map(|widget| widget.id);
    section.add(dto, callback)

}
