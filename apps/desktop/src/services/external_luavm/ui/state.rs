use super::values::*;
use super::*;

impl UiState {
    pub(super) fn check(&self) -> mlua::Result<()> {

        if self.closed {
            return Err(lua_error("script controls are closed"));
        }
        self.guard.upgrade().ok_or_else(|| lua_error("script controls are no longer active"))?.check()

    }

    pub(super) fn widget(&self, id: &str) -> mlua::Result<&Widget> {

        self.check()?;
        self.widgets.get(id).ok_or_else(|| lua_error(format!("UI widget {id} was not found")))

    }

    pub(super) fn widget_mut(&mut self, id: &str) -> mlua::Result<&mut Widget> {

        self.check()?;
        self.widgets.get_mut(id).ok_or_else(|| lua_error(format!("UI widget {id} was not found")))

    }

    pub(super) fn validate_action(&self, action: &UiAction) -> mlua::Result<()> {

        match action {

            UiAction::Value { id, scope, value } => {

                let widget = self.visible_widget(id, scope)?;
                if matches!(
                    widget.kind.as_str(),
                    "button" | "keybind" | "text" | "spacing"
                ) {
                    return Err(lua_error("UI widget does not accept a direct value"));
                }
                normalize_value(&self.widget(id)?.dto, value.clone())?;

            }
            UiAction::Click { id, scope } => {
                if self.visible_widget(id, scope)?.kind != "button" {
                    return Err(lua_error("UI click expects a button"));
                }
            }
            UiAction::Keybind { id, scope, key, mode } => {

                if self.visible_widget(id, scope)?.kind != "keybind" {
                    return Err(lua_error("UI key binding expects a keybind widget"));
                }
                check_key(*key)?;
                check_mode(mode)?;

            }
            UiAction::Page { id, scope, value } => {

                let section = self
                    .tabs
                    .iter()
                    .flat_map(|tab| &tab.sections)
                    .find(|section| section.id == *id && section.scope == *scope)
                    .ok_or_else(|| lua_error("UI section was not found"))?;
                if *value >= section.pages.len() {
                    return Err(lua_error("UI section page is out of range"));
                }

            }

        }

        Ok(())

    }

    fn visible_widget(&self, id: &str, scope: &str) -> mlua::Result<&UiWidgetDto> {

        self.tabs
            .iter()
            .flat_map(|tab| &tab.sections)
            .filter(|section| section.page == self.pages.get(&section.id).copied().unwrap_or(0))
            .flat_map(|section| &section.widgets)
            .find(|widget| widget.id == id && widget.scope == scope)
            .ok_or_else(|| lua_error("UI control is no longer visible in this page"))

    }

    pub(super) fn set_value(&mut self, id: &str, value: JsonValue) -> mlua::Result<()> {

        let widget = self.widget_mut(id)?;
        let value = normalize_value(&widget.dto, value)?;
        if widget.dto.value != value {

            widget.dto.value = value;
            self.changed.insert(id.to_string());

        }

        Ok(())

    }

    pub(super) fn snapshot(&self) -> ExternalLuaVmUiDto {

        ExternalLuaVmUiDto {
            run_id: self.run_id.clone(),
            name: self.name.clone(),
            target_generation: self.generation.clone(),
            revision: self.revision,
            closed: self.closed,
            tabs: self
                .tabs
                .iter()
                .map(|tab| UiTabDto {
                    id: tab.name.clone(),
                    label: tab.name.clone(),
                    sections: tab
                        .sections
                        .iter()
                        .map(|section| {

                            let mut section = section.clone();
                            section.page = self.pages.get(&section.id).copied().unwrap_or(0);
                            for element in &mut section.widgets {
                                if let Some(widget) = self.widgets.get(&element.id) {

                                    let tip = element.tip.clone();
                                    let scope = element.scope.clone();
                                    *element = widget.dto.clone();
                                    element.tip = tip;
                                    element.scope = scope;

                                }
                            }
                            section

                        })
                        .collect(),
                })
                .collect(),
        }

    }

    pub(super) fn matches_snapshot(&self, published: &ExternalLuaVmUiDto) -> bool {

        let ExternalLuaVmUiDto { run_id, name, target_generation, revision, closed, tabs } = published;
        run_id == &self.run_id
            && name == &self.name
            && target_generation == &self.generation
            && *revision == self.revision
            && *closed == self.closed
            && tabs.len() == self.tabs.len()
            && self.tabs.iter().zip(tabs).all(|(tab, published)| {

                let UiTabDto { id, label, sections } = published;
                id == &tab.name
                    && label == &tab.name
                    && sections.len() == tab.sections.len()
                    && tab.sections.iter().zip(sections).all(|(section, published)| {

                        let UiSectionDto { id, scope, label, side, pages, page, max_height, widgets } = published;
                        id == &section.id
                            && scope == &section.scope
                            && label == &section.label
                            && side == &section.side
                            && pages == &section.pages
                            && *page == self.pages.get(&section.id).copied().unwrap_or(0)
                            && max_height == &section.max_height
                            && widgets.len() == section.widgets.len()
                            && section.widgets.iter().zip(widgets).all(|(element, published)| {

                                let current = self.widgets.get(&element.id).map_or(element, |widget| &widget.dto);
                                matches_widget(current, element, published)

                            })

                    })

            })

    }

    pub(super) fn check_layout(&self) -> mlua::Result<()> {

        let count: usize = self
            .tabs
            .iter()
            .flat_map(|tab| if tab.busy { &tab.draft } else { &tab.sections })
            .map(|section| section.widgets.len())
            .sum();
        if count >= __layout_limit {
            return Err(lua_error("UI layout element limit was reached"));
        }
        Ok(())

    }
}

fn matches_widget(current: &UiWidgetDto, template: &UiWidgetDto, published: &UiWidgetDto) -> bool {

    let UiWidgetDto {
        id,
        scope,
        kind,
        label,
        value,
        minimum,
        maximum,
        format,
        options,
        key,
        mode,
        tip,
        parent_id,
        hotkey_label,
        width,
        height,
    } = published;

    id == &current.id
        && scope == &template.scope
        && kind == &current.kind
        && label == &current.label
        && value == &current.value
        && minimum == &current.minimum
        && maximum == &current.maximum
        && format == &current.format
        && options == &current.options
        && key == &current.key
        && mode == &current.mode
        && tip == &template.tip
        && parent_id == &current.parent_id
        && hotkey_label == &current.hotkey_label
        && width == &current.width
        && height == &current.height

}
