use std::collections::{BTreeMap, BTreeSet};
use std::sync::{OnceLock, Weak};

use serde_json::{Value as JsonValue, json};

use super::*;

const __tab_limit: usize = 12;
const __section_limit: usize = 48;
const __widget_limit: usize = 256;
const __text_limit: usize = 2_048;
const __id_limit: usize = 128;
const __option_limit: usize = 128;
const __action_limit: usize = 256;
const __layout_limit: usize = 1_024;

static __sessions: OnceLock<Mutex<BTreeMap<String, Weak<Mutex<UiState>>>>> = OnceLock::new();
static __updates: OnceLock<tokio::sync::watch::Sender<u64>> = OnceLock::new();

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExternalLuaVmUiSnapshot {
    pub(crate) revision: u64,
    pub(crate) menus: Vec<ExternalLuaVmUiDto>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ExternalLuaVmUiPoll {
    pub(crate) target_generation: String,
    pub(crate) after_revision: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExternalLuaVmUiDto {
    pub(crate) run_id: String,
    pub(crate) name: String,
    pub(crate) target_generation: String,
    pub(crate) revision: u64,
    pub(crate) closed: bool,
    pub(crate) tabs: Vec<UiTabDto>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UiTabDto {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) sections: Vec<UiSectionDto>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UiSectionDto {
    pub(crate) id: String,
    pub(crate) scope: String,
    pub(crate) label: String,
    pub(crate) side: String,
    pub(crate) pages: Vec<String>,
    pub(crate) page: usize,
    pub(crate) max_height: Option<f64>,
    pub(crate) widgets: Vec<UiWidgetDto>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UiWidgetDto {
    pub(crate) id: String,
    pub(crate) scope: String,
    pub(crate) kind: String,
    pub(crate) label: String,
    pub(crate) value: JsonValue,
    pub(crate) minimum: Option<f64>,
    pub(crate) maximum: Option<f64>,
    pub(crate) format: Option<String>,
    pub(crate) options: Vec<String>,
    pub(crate) key: Option<u16>,
    pub(crate) mode: Option<String>,
    pub(crate) tip: Option<String>,
    pub(crate) parent_id: Option<String>,
    pub(crate) hotkey_label: Option<String>,
    pub(crate) width: Option<f64>,
    pub(crate) height: Option<f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ExternalLuaVmUiRequest {
    pub(crate) run_id: String,
    pub(crate) target_generation: String,
    pub(crate) action: UiAction,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum UiAction {
    Value {
        id: String,
        scope: String,
        value: JsonValue,
    },
    Click {
        id: String,
        scope: String,
    },
    Page {
        id: String,
        scope: String,
        value: usize,
    },
    Keybind {
        id: String,
        scope: String,
        key: u16,
        mode: String,
    },
}

impl UiAction {
    fn key(&self) -> &str {
        match self {
            Self::Value { id, .. }
            | Self::Click { id, .. }
            | Self::Page { id, .. }
            | Self::Keybind { id, .. } => id,
        }
    }
}

struct Widget {
    tab_epoch: u64,
    dto: UiWidgetDto,
    callback: Option<mlua::Function>,
    color_pair: Option<(String, String)>,
    declared_options: Vec<String>,
    key_down: bool,
    latched: bool,
    hotkey_toggle: Option<String>,
    callback_busy: bool,
}

struct Tab {
    name: String,
    epoch: u64,
    callback: mlua::Function,
    busy: bool,
    frame: u64,
    draft: Vec<UiSectionDto>,
    sections: Vec<UiSectionDto>,
}

pub(super) struct UiState {
    run_id: String,
    name: String,
    generation: String,
    guard: Weak<RunGuard>,
    app: Option<AppHandle>,
    drawings: Weak<Mutex<DrawingState>>,
    closed: bool,
    revision: u64,
    next_tab: u64,
    tabs: Vec<Tab>,
    widgets: BTreeMap<String, Widget>,
    pages: BTreeMap<String, usize>,
    pending: VecDeque<UiAction>,
    changed: BTreeSet<String>,
    focused: bool,
    published: Option<ExternalLuaVmUiDto>,
    hotkeys: Vec<(String, bool)>,
    build_menu: Option<mlua::Function>,
    run_callback: Option<mlua::Function>,
}

pub(super) struct UiLease {
    pub(super) state: Arc<Mutex<UiState>>,
}

impl Drop for UiLease {
    fn drop(&mut self) {
        {
            let mut state = self.state.lock();
            state.closed = true;
            state.tabs.clear();
            state.widgets.clear();
            state.pending.clear();
            state.changed.clear();
            state.build_menu = None;
            state.run_callback = None;
        }
        publish(&self.state);
        let mut sessions = sessions().lock();
        let run_id = self.state.lock().run_id.clone();
        if sessions
            .get(&run_id)
            .and_then(Weak::upgrade)
            .is_some_and(|current| Arc::ptr_eq(&current, &self.state))
        {
            sessions.remove(&run_id);
        }
    }
}

#[derive(Clone)]
struct LuaTab {
    state: Arc<Mutex<UiState>>,
    name: String,
    epoch: u64,
    frame: u64,
}

#[derive(Clone)]
struct LuaSection {
    tab: LuaTab,
    id: String,
}

#[derive(Clone)]
struct LuaWidget {
    state: Arc<Mutex<UiState>>,
    id: String,
}

fn sessions() -> &'static Mutex<BTreeMap<String, Weak<Mutex<UiState>>>> {
    __sessions.get_or_init(Mutex::default)
}

fn updates() -> &'static tokio::sync::watch::Sender<u64> {
    __updates.get_or_init(|| tokio::sync::watch::channel(0).0)
}

pub(crate) async fn wait_external_luavm_ui(
    request: &ExternalLuaVmUiPoll,
) -> ExternalLuaVmUiSnapshot {
    let mut receiver = updates().subscribe();
    let revision = *receiver.borrow_and_update();
    if request.after_revision == Some(revision) {
        let _ = tokio::time::timeout(Duration::from_secs(25), receiver.changed()).await;
    }
    let revision = *receiver.borrow_and_update();
    ExternalLuaVmUiSnapshot {
        revision,
        menus: external_luavm_ui(&request.target_generation),
    }
}

pub(super) fn begin_ui(
    run_id: &str,
    name: &str,
    target: &ExternalLuaVmTarget,
    guard: &Arc<RunGuard>,
    drawings: &Arc<Mutex<DrawingState>>,
) -> UiLease {
    let state = Arc::new(Mutex::new(UiState {
        run_id: run_id.to_string(),
        name: name.to_string(),
        generation: target.generation.clone(),
        guard: Arc::downgrade(guard),
        app: target.app.clone(),
        drawings: Arc::downgrade(drawings),
        closed: false,
        revision: 0,
        next_tab: 0,
        tabs: Vec::new(),
        widgets: BTreeMap::new(),
        pages: BTreeMap::new(),
        pending: VecDeque::new(),
        changed: BTreeSet::new(),
        focused: false,
        published: None,
        hotkeys: Vec::new(),
        build_menu: None,
        run_callback: None,
    }));
    let mut active = sessions().lock();
    active.retain(|_, value| value.strong_count() > 0);
    active.insert(run_id.to_string(), Arc::downgrade(&state));

    UiLease { state }
}

pub(crate) fn external_luavm_ui(generation: &str) -> Vec<ExternalLuaVmUiDto> {
    let states: Vec<_> = sessions()
        .lock()
        .values()
        .filter_map(Weak::upgrade)
        .collect();
    states
        .into_iter()
        .filter_map(|state| {
            let state = state.lock();
            if state.generation != generation || state.check().is_err() {
                return None;
            }
            state.published.clone()
        })
        .collect()
}

pub(crate) fn set_external_luavm_ui(request: ExternalLuaVmUiRequest) -> Result<(), String> {
    let state = sessions()
        .lock()
        .get(&request.run_id)
        .and_then(Weak::upgrade)
        .ok_or_else(|| "script controls are no longer active".to_string())?;
    let mut state = state.lock();
    state.check().map_err(|error| error.to_string())?;
    if state.generation != request.target_generation {
        return Err("script controls belong to a different target session".to_string());
    }
    state
        .validate_action(&request.action)
        .map_err(|error| error.to_string())?;
    if !matches!(request.action, UiAction::Click { .. }) {
        state
            .pending
            .retain(|old| old.key() != request.action.key());
    }
    if state.pending.len() >= __action_limit {
        return Err("script controls have too many pending actions".to_string());
    }
    state.pending.push_back(request.action);

    Ok(())
}

impl UiState {
    fn check(&self) -> mlua::Result<()> {
        if self.closed {
            return Err(lua_error("script controls are closed"));
        }
        self.guard
            .upgrade()
            .ok_or_else(|| lua_error("script controls are no longer active"))?
            .check()
    }

    fn widget(&self, id: &str) -> mlua::Result<&Widget> {
        self.check()?;
        self.widgets
            .get(id)
            .ok_or_else(|| lua_error(format!("UI widget {id} was not found")))
    }

    fn widget_mut(&mut self, id: &str) -> mlua::Result<&mut Widget> {
        self.check()?;
        self.widgets
            .get_mut(id)
            .ok_or_else(|| lua_error(format!("UI widget {id} was not found")))
    }

    fn validate_action(&self, action: &UiAction) -> mlua::Result<()> {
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
            UiAction::Keybind {
                id,
                scope,
                key,
                mode,
            } => {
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

    fn set_value(&mut self, id: &str, value: JsonValue) -> mlua::Result<()> {
        let widget = self.widget_mut(id)?;
        let value = normalize_value(&widget.dto, value)?;
        if widget.dto.value != value {
            widget.dto.value = value;
            self.changed.insert(id.to_string());
        }

        Ok(())
    }

    fn snapshot(&self) -> ExternalLuaVmUiDto {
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

    fn check_layout(&self) -> mlua::Result<()> {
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

pub(super) fn publish(state: &Mutex<UiState>) {
    let update = {
        let mut state = state.lock();
        let hotkeys = state
            .widgets
            .values()
            .filter_map(|widget| {
                let label = widget.dto.hotkey_label.as_ref()?;
                let toggle = widget.hotkey_toggle.as_ref()?;
                if state.widgets.get(toggle)?.dto.value != JsonValue::Bool(true) {
                    return None;
                }
                let text = format!(
                    "{}  [{} · {}]",
                    label.chars().take(160).collect::<String>(),
                    key_name(widget.dto.key.unwrap_or(0)),
                    widget.dto.mode.as_deref().unwrap_or("toggle")
                );
                Some((text, widget.dto.value == JsonValue::Bool(true)))
            })
            .collect::<Vec<_>>();
        if hotkeys != state.hotkeys {
            if let Some(drawings) = state.drawings.upgrade() {
                __drawing::set_hotkeys(&drawings, hotkeys.clone());
            }
            state.hotkeys = hotkeys;
        }
        let mut next = state.snapshot();
        if state.published.as_ref() == Some(&next) {
            return;
        }
        state.revision = state.revision.saturating_add(1);
        next.revision = state.revision;
        state.published = Some(next.clone());
        state.app.clone().map(|app| (app, next))
    };
    updates().send_modify(|revision| *revision = revision.wrapping_add(1));
    if let Some((app, snapshot)) = update {
        let _ = app.emit("app://external-luavm-ui", snapshot);
    }
}

pub(super) fn has_ui(host: &LuaVmHost) -> bool {
    !host.ui.lock().tabs.is_empty()
}

pub(super) fn install_ui(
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
                let sections = tab
                    .sections
                    .iter()
                    .chain(&tab.draft)
                    .map(|section| section.id.clone())
                    .collect::<Vec<_>>();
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
            let value = state
                .widgets
                .get(&id)
                .map(|widget| widget.dto.value.clone());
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

pub(super) fn dispatch_ui(lua: &Lua, host: &LuaVmHost) -> mlua::Result<()> {
    if !has_ui(host) {
        return Ok(());
    }
    let focused = host.target.process.foreground();
    let keys = __signals::sample_keys(focused);
    let callbacks = apply_actions(&host.ui, focused, |key| keys[usize::from(key)])?;
    for (id, callback, values) in callbacks {
        let values = callback_values(lua, values)?;
        let state = Arc::clone(&host.ui);
        let epoch = state.lock().widget(&id)?.tab_epoch;
        let check_state = state.clone();
        let check_id = id.clone();
        let valid = lua.create_function(move |_, ()| {
            Ok(check_state
                .lock()
                .widgets
                .get(&check_id)
                .is_some_and(|widget| widget.tab_epoch == epoch))
        })?;
        let finish = lua.create_function(move |_, ()| {
            if let Some(widget) = state
                .lock()
                .widgets
                .get_mut(&id)
                .filter(|widget| widget.tab_epoch == epoch)
            {
                widget.callback_busy = false;
            }
            Ok(())
        })?;
        let runner = host
            .ui
            .lock()
            .run_callback
            .clone()
            .ok_or_else(|| lua_error("script controls are closed"))?;
        let callback: mlua::Function = runner.call((callback, finish, valid))?;
        __scheduler::schedule_callback(host, lua.create_thread(callback)?, values)?;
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
            Ok(check_state
                .lock()
                .tabs
                .iter()
                .any(|tab| tab.epoch == epoch && tab.frame == frame && tab.busy))
        })?;
        let finish = lua.create_function(move |_, success: bool| {
            let mut state = state.lock();
            if let Some(tab) = state
                .tabs
                .iter_mut()
                .find(|tab| tab.name == name && tab.epoch == epoch && tab.frame == frame)
            {
                tab.busy = false;
                if success {
                    tab.sections = std::mem::take(&mut tab.draft);
                }
            }
            Ok(())
        })?;
        let runner = host
            .ui
            .lock()
            .build_menu
            .clone()
            .ok_or_else(|| lua_error("script controls are closed"))?;
        let builder: mlua::Function = runner.call((callback, tab, finish, valid))?;
        __scheduler::schedule_callback(host, lua.create_thread(builder)?, MultiValue::new())?;
    }

    Ok(())
}

enum CallbackValues {
    Empty,
    Value(JsonValue),
    Combo(JsonValue, String),
    Colors(Vec<JsonValue>),
}

fn apply_actions(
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
        let enabled = focused
            && widget
                .dto
                .parent_id
                .as_ref()
                .and_then(|id| parent_values.get(id))
                .copied()
                .unwrap_or(true);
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
        let id = widget
            .color_pair
            .as_ref()
            .map(|(left, _)| left.clone())
            .unwrap_or(id);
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
            let text = widget
                .dto
                .options
                .get(widget.dto.value.as_u64().unwrap_or(0) as usize)
                .cloned()
                .unwrap_or_default();
            CallbackValues::Combo(widget.dto.value.clone(), text)
        } else {
            CallbackValues::Value(widget.dto.value.clone())
        };
        state.widget_mut(&id)?.callback_busy = true;
        callbacks.push((id, callback, values));
    }

    Ok(callbacks)
}

fn callback_values(lua: &Lua, values: CallbackValues) -> mlua::Result<MultiValue> {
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
                values.push(
                    LuaColor3 {
                        r: rgba[0] as f32,
                        g: rgba[1] as f32,
                        b: rgba[2] as f32,
                    }
                    .into_lua(lua)?,
                );
                values.push(Value::Number(rgba[3]));
            }
            Ok(MultiValue::from_vec(values))
        }
    }
}

impl LuaTab {
    fn current<'a>(&self, state: &'a mut UiState) -> mlua::Result<&'a mut Tab> {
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
        methods.add_method("Section", |_, this, (name, side, pages, height): (String, String, Option<mlua::Table>, Option<f64>)| {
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
            tab.draft.push(UiSectionDto { id: id.clone(), scope, label: name, side, pages, page, max_height: height, widgets: Vec::new() });
            Ok(LuaSection { tab: this.clone(), id })
        });
    }
}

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

    fn add(
        &self,
        mut dto: UiWidgetDto,
        callback: Option<mlua::Function>,
    ) -> mlua::Result<LuaWidget> {
        check_text(&dto.id, __id_limit, "widget id")?;
        check_text(&dto.label, __text_limit, "widget label")?;
        let id = dto.id.clone();
        let mut state = self.tab.state.lock();
        state.check_layout()?;
        let section = self.section(&mut state)?;
        let scope =
            serde_json::to_string(&(&section.scope, section.page, &dto.id, &dto.kind, &dto.label))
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
        let mut value = state
            .widgets
            .get(&id)
            .expect("registered UI widget")
            .dto
            .clone();
        value.scope = scope;
        let section = self.section(&mut state)?;
        if section.widgets.len() >= __widget_limit {
            return Err(lua_error("UI section widget limit was reached"));
        }
        section.widgets.push(value);

        Ok(LuaWidget {
            state: Arc::clone(&self.tab.state),
            id,
        })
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
        section
            .widgets
            .push(widget_dto(id, kind, text, JsonValue::Null));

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
            let label = parent
                .as_ref()
                .map(|widget| widget.label.clone())
                .unwrap_or_else(|| id.clone());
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
                    this.section(&mut state)
                        .map(|section| section.widgets.len())
                })
                .transpose()?
                .unwrap_or(0);
            let page = {
                let mut state = this.tab.state.lock();
                this.section(&mut state)?.page
            };
            let identity = serde_json::to_string(&(&this.id, this.tab.epoch, page, &label, index))
                .map_err(lua_error)?;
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
            let rgba = (1..=4)
                .map(|index| number_arg(&args, index, Some(1.0)))
                .collect::<mlua::Result<Vec<_>>>()?;
            color_widget(this, id, json!(rgba), callback)
        });
        methods.add_method("ColorPicker2", |_, this, args: Variadic<Value>| {
            let (args, callback) = arguments(args);
            let left = string_arg(&args, 0, "first color id")?;
            let right = string_arg(&args, 2, "second color id")?;
            let first = args
                .get(1)
                .cloned()
                .ok_or_else(|| lua_error("first color is missing"))?;
            let second = args
                .get(3)
                .cloned()
                .ok_or_else(|| lua_error("second color is missing"))?;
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

fn self_key(id: &str) -> String {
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
    let mut dto = widget_dto(
        id,
        if integer { "integer" } else { "slider" },
        label,
        json!(value),
    );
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
    let parent = section
        .previous()?
        .filter(|widget| widget.kind != "spacing");
    let label = parent
        .as_ref()
        .map(|widget| widget.label.clone())
        .unwrap_or_else(|| id.clone());
    let mut dto = widget_dto(id, "color", label, value);
    dto.parent_id = parent.map(|widget| widget.id);
    section.add(dto, callback)
}

impl UserData for LuaWidget {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("value", |lua, this| {
            let value = this.state.lock().widget(&this.id)?.dto.value.clone();
            json_value(lua, &value)
        });
        fields.add_field_method_set("value", |_, this, value: Value| {
            this.state
                .lock()
                .set_value(&this.id, input_value(&[value])?)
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
            Ok(this
                .state
                .lock()
                .widget(&this.id)?
                .dto
                .value
                .as_bool()
                .unwrap_or(false))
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
            Ok(key_name(
                this.state.lock().widget(&this.id)?.dto.key.unwrap_or(0),
            ))
        });
        methods.add_method("GetType", |_, this, ()| {
            Ok(this
                .state
                .lock()
                .widget(&this.id)?
                .dto
                .mode
                .clone()
                .unwrap_or_default())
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
        methods.add_method(
            "AddToHotkey",
            |_, this, (label, toggle): (String, String)| {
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
            },
        );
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
            Ok(widget
                .dto
                .options
                .get(widget.dto.value.as_u64().unwrap_or(0) as usize)
                .cloned()
                .unwrap_or_default())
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

fn widget_dto(id: String, kind: &str, label: String, value: JsonValue) -> UiWidgetDto {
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

fn normalize_value(widget: &UiWidgetDto, value: JsonValue) -> mlua::Result<JsonValue> {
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
            let value = value.clamp(
                widget.minimum.unwrap_or(-1e12),
                widget.maximum.unwrap_or(1e12),
            );
            Ok(if widget.kind == "integer" {
                json!(value.round() as i64)
            } else {
                json!(value)
            })
        }
        "input" => {
            let value = value
                .as_str()
                .ok_or_else(|| lua_error("UI input value must be a string"))?;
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

fn color_array(value: &JsonValue) -> mlua::Result<[f64; 4]> {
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

fn input_value(values: &[Value]) -> mlua::Result<JsonValue> {
    if values.len() == 4 {
        return Ok(JsonValue::Array(
            values
                .iter()
                .map(scalar_value)
                .collect::<mlua::Result<_>>()?,
        ));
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
            (1..=4)
                .map(|index| scalar_value(&table.raw_get::<Value>(index)?))
                .collect::<mlua::Result<_>>()?,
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
        _ => Err(lua_error(
            "UI values must be finite numbers, booleans, text, or RGBA colors",
        )),
    }
}

fn json_value(lua: &Lua, value: &JsonValue) -> mlua::Result<Value> {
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

fn value_results(lua: &Lua, value: &JsonValue) -> mlua::Result<MultiValue> {
    if let JsonValue::Array(values) = value {
        return Ok(MultiValue::from_vec(
            values
                .iter()
                .map(|value| json_value(lua, value))
                .collect::<mlua::Result<_>>()?,
        ));
    }
    Ok(MultiValue::from_vec(vec![json_value(lua, value)?]))
}

fn arguments(args: Variadic<Value>) -> (Vec<Value>, Option<mlua::Function>) {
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

fn check_text(value: &str, limit: usize, name: &str) -> mlua::Result<()> {
    if value.trim().is_empty() || value.len() > limit || value.contains('\0') {
        return Err(lua_error(format!(
            "UI {name} must contain 1 to {limit} bytes"
        )));
    }

    Ok(())
}

fn optional_string(args: &[Value], index: usize) -> mlua::Result<Option<String>> {
    match args.get(index) {
        None | Some(Value::Nil) => Ok(None),
        Some(Value::String(value)) if value.as_bytes().len() <= __text_limit => {
            Ok(Some(value.to_str()?.to_string()))
        }
        _ => Err(lua_error("UI argument must be text")),
    }
}

fn string_arg(args: &[Value], index: usize, name: &str) -> mlua::Result<String> {
    optional_string(args, index)?.ok_or_else(|| lua_error(format!("UI {name} is required")))
}

fn number_value(value: &Value) -> mlua::Result<f64> {
    match value {
        Value::Integer(value) => Ok(*value as f64),
        Value::Number(value) if value.is_finite() => Ok(*value),
        _ => Err(lua_error("UI argument must be a finite number")),
    }
}

fn number_arg(args: &[Value], index: usize, default: Option<f64>) -> mlua::Result<f64> {
    match args.get(index) {
        None | Some(Value::Nil) => {
            default.ok_or_else(|| lua_error("UI numeric argument is missing"))
        }
        Some(value) => number_value(value),
    }
}

fn string_list(table: mlua::Table) -> mlua::Result<Vec<String>> {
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

fn check_key(key: u16) -> mlua::Result<()> {
    if key > 255 {
        return Err(lua_error("UI key must be a virtual-key code from 0 to 255"));
    }

    Ok(())
}

fn check_mode(mode: &str) -> mlua::Result<()> {
    if !matches!(mode, "toggle" | "hold" | "always" | "click") {
        return Err(lua_error(
            "UI keybind mode must be toggle, hold, always, or click",
        ));
    }

    Ok(())
}

fn key_name(key: u16) -> String {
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
        48..=57 | 65..=90 => char::from_u32(key as u32)
            .unwrap_or('?')
            .to_ascii_lowercase()
            .to_string(),
        112..=135 => format!("f{}", key - 111),
        _ => format!("vk_{key:02x}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture {
        lua: Lua,
        lease: UiLease,
        guard: Arc<RunGuard>,
        drawings: Arc<Mutex<DrawingState>>,
    }

    impl Fixture {
        fn new(source: &str) -> Self {
            let lua = Lua::new();
            let guard = Arc::new(RunGuard::new(Arc::new(AtomicBool::new(false)), None));
            let mut target = super::super::tests::fake_target();
            target.generation = uuid::Uuid::new_v4().to_string();
            let drawings = begin_drawing_state(target.generation.clone());
            let lease = begin_ui(
                &uuid::Uuid::new_v4().to_string(),
                "ui fixture",
                &target,
                &guard,
                &drawings,
            );
            install_data_types(&lua, &lua.globals()).unwrap();
            install_ui(&lua, &lua.globals(), &lease.state).unwrap();
            lua.load(source).exec().unwrap();
            let fixture = Self {
                lua,
                lease,
                guard,
                drawings,
            };
            fixture.frame();
            fixture
        }

        fn frame(&self) {
            let builders = {
                let mut state = self.lease.state.lock();
                state
                    .tabs
                    .iter_mut()
                    .map(|tab| {
                        tab.frame += 1;
                        tab.busy = true;
                        tab.draft.clear();
                        (
                            LuaTab {
                                state: self.lease.state.clone(),
                                name: tab.name.clone(),
                                epoch: tab.epoch,
                                frame: tab.frame,
                            },
                            tab.callback.clone(),
                        )
                    })
                    .collect::<Vec<_>>()
            };
            for (tab, callback) in builders {
                callback.call::<()>(tab.clone()).unwrap();
                let mut state = self.lease.state.lock();
                if let Some(current) = state
                    .tabs
                    .iter_mut()
                    .find(|current| current.epoch == tab.epoch)
                {
                    current.busy = false;
                    current.sections = std::mem::take(&mut current.draft);
                }
            }
            publish(&self.lease.state);
        }

        fn dto(&self, id: &str) -> UiWidgetDto {
            self.lease
                .state
                .lock()
                .snapshot()
                .tabs
                .into_iter()
                .flat_map(|tab| tab.sections)
                .flat_map(|section| section.widgets)
                .find(|widget| widget.id == id)
                .unwrap()
        }

        fn value(&self, id: &str) -> JsonValue {
            self.lease
                .state
                .lock()
                .widget(id)
                .unwrap()
                .dto
                .value
                .clone()
        }

        fn request(&self, action: UiAction) -> ExternalLuaVmUiRequest {
            let state = self.lease.state.lock();
            ExternalLuaVmUiRequest {
                run_id: state.run_id.clone(),
                target_generation: state.generation.clone(),
                action,
            }
        }

        fn change(&self, id: &str, value: JsonValue) {
            let widget = self.dto(id);
            set_external_luavm_ui(self.request(UiAction::Value {
                id: id.to_string(),
                scope: widget.scope,
                value,
            }))
            .unwrap();
        }

        fn apply(&self) {
            for (id, callback, values) in
                apply_actions(&self.lease.state, false, |_| false).unwrap()
            {
                callback
                    .call::<()>(callback_values(&self.lua, values).unwrap())
                    .unwrap();
                self.lease
                    .state
                    .lock()
                    .widget_mut(&id)
                    .unwrap()
                    .callback_busy = false;
            }
        }
    }

    #[test]
    fn public_widget_calls_preserve_values_and_callback_arguments() {
        let fixture = Fixture::new(
            r#"
            calls = {}
            UI.AddTab("Tools", function(tab)
                local section = tab:Section("Options", "Left", {"One", "Two"}, 350)
                local enabled = section:Toggle("enabled", "Enabled", true, function(value) calls.enabled = value end)
                local binding = section:Keybind("binding", Enum.KeyCode.F, "hold")
                binding:SetKey(Enum.KeyCode.MouseButton5)
                assert(binding:GetKey() == 6 and binding:GetKeyName() == "x2")
                binding:SetKey(Enum.KeyCode.F)
                binding:AddToHotkey("Tool", "enabled")
                section:SliderInt("count", "Count", 1, 20, 4)
                section:SliderFloat("scale", "Scale", 0, 1, 0.25, "%.2f")
                local choice = section:Combo("choice", "Choice", {"North", "South"}, 0, function(index, text) calls.index = index calls.text = text end)
                section:Button("Apply", 90, 30, function() calls.button = true end)
                section:InputText("name", "Name", "starter", function(value) calls.name = value end)
                section:Text("Details")
                section:Tip("Read these settings")
                section:Spacing()
                section:ColorPicker("color", 0.1, 0.2, 0.3, 0.4, function(color, alpha) calls.red = color.R calls.alpha = alpha end)
                section:ColorPicker2("front", {1, 0, 0, 1}, "back", {0, 0, 1, 0.5}, function(front, a, back, b) calls.front = front.G calls.back = back.R calls.a = a calls.b = b end)
                if not initialized then
                    choice:Add("East")
                    choice:Remove("North")
                    assert(#choice:GetItems() == 2 and choice:GetText() == "South")
                    enabled:SetValue(false)
                    UI.SetValue("scale", 0.75)
                    initialized = true
                end
                assert(enabled.value == false and enabled:GetValue() == false)
                assert(UI.GetValue("scale") == 0.75)
            end)
        "#,
        );
        fixture.apply();
        fixture.frame();
        assert_eq!(fixture.value("enabled"), json!(false));
        assert_eq!(fixture.dto("choice").options, vec!["South", "East"]);
        fixture.change("choice", json!(1));
        fixture.change("color", json!([0.6, 0.4, 0.2, 0.8]));
        fixture.change("front", json!([0.0, 0.75, 0.0, 0.4]));
        fixture.change("back", json!([0.5, 0.0, 1.0, 0.6]));
        fixture.change("name", json!("changed"));
        fixture.change("count", json!(100));
        fixture.apply();
        fixture
            .lua
            .load(
                r#"
            assert(calls.enabled == false)
            assert(calls.index == 1 and calls.text == "East")
            assert(calls.name == "changed")
            assert(math.abs(calls.red - 0.6) < 0.00001 and calls.alpha == 0.8)
            assert(calls.front == 0.75 and calls.back == 0.5 and calls.a == 0.4 and calls.b == 0.6)
            local r, g, b, a = UI.GetValue("color")
            assert(r == 0.6 and g == 0.4 and b == 0.2 and a == 0.8)
            assert(UI.GetValue("count") == 20)
        "#,
            )
            .exec()
            .unwrap();
        let button = fixture.lease.state.lock().snapshot().tabs[0].sections[0]
            .widgets
            .iter()
            .find(|widget| widget.kind == "button")
            .unwrap()
            .clone();
        assert_eq!(button.width, Some(90.0));
        assert_eq!(button.height, Some(30.0));
        set_external_luavm_ui(fixture.request(UiAction::Click {
            id: button.id,
            scope: button.scope,
        }))
        .unwrap();
        fixture.apply();
        fixture
            .lua
            .load("assert(calls.button == true)")
            .exec()
            .unwrap();
    }

    #[test]
    fn stale_pages_and_recreated_tabs_reject_old_controls() {
        let fixture = Fixture::new(
            r#"
            function menu(tab)
                local section = tab:Section("Pages", "Left", {"First", "Second"})
                if section.page == 0 then section:Toggle("first", "First")
                else section:Toggle("second", "Second") end
                section:Button("Press", function() end)
            end
            UI.AddTab("Tools", menu)
        "#,
        );
        let first = fixture.dto("first");
        let snapshot = fixture.lease.state.lock().snapshot();
        let section = &snapshot.tabs[0].sections[0];
        let old_button = section.widgets.last().unwrap().clone();
        let page_action = UiAction::Page {
            id: section.id.clone(),
            scope: section.scope.clone(),
            value: 1,
        };
        set_external_luavm_ui(fixture.request(page_action.clone())).unwrap();
        fixture.apply();
        assert!(
            set_external_luavm_ui(fixture.request(UiAction::Value {
                id: first.id,
                scope: first.scope,
                value: json!(true)
            }))
            .is_err()
        );
        fixture.frame();
        assert_eq!(fixture.dto("second").value, json!(false));
        assert!(
            set_external_luavm_ui(fixture.request(UiAction::Click {
                id: old_button.id,
                scope: old_button.scope
            }))
            .is_err()
        );
        fixture
            .lua
            .load("UI.RemoveTab('Tools'); UI.AddTab('Tools', menu)")
            .exec()
            .unwrap();
        fixture.frame();
        assert!(set_external_luavm_ui(fixture.request(page_action)).is_err());
    }

    #[test]
    fn runs_and_targets_cannot_share_inputs_and_closed_menus_release_hotkeys() {
        let first = Fixture::new(
            "UI.AddTab('Tab', function(t) local s = t:Section('Options', 'Left'); s:Toggle('same', 'Same', true); s:Keybind('key', 70, 'always'):AddToHotkey('Action', 'same') end)",
        );
        let second = Fixture::new(
            "UI.AddTab('Tab', function(t) t:Section('Options', 'Left'):Toggle('same', 'Same', true) end)",
        );
        first.change("same", json!(false));
        first.apply();
        assert_eq!(second.value("same"), json!(true));
        let mut request = first.request(UiAction::Value {
            id: "same".to_string(),
            scope: first.dto("same").scope,
            value: json!(true),
        });
        request.target_generation = "another target".to_string();
        assert!(set_external_luavm_ui(request.clone()).is_err());
        let generation = first.lease.state.lock().generation.clone();
        request.target_generation = generation.clone();
        first.guard.cancel.store(true, Ordering::Release);
        assert!(set_external_luavm_ui(request.clone()).is_err());
        let drawings = first.drawings.clone();
        drop(first);
        assert!(set_external_luavm_ui(request).is_err());
        let mut frame = crate::shared::frame::RenderFrame::default();
        __drawing::append_external_drawings(
            &mut frame,
            &generation,
            WindowBounds {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
        );
        assert!(frame.commands.is_empty());
        drop(drawings);
    }

    #[test]
    fn keybind_modes_suppress_focus_return_edges_and_publish_hotkeys() {
        let fixture = Fixture::new(
            r#"
            UI.AddTab("Keys", function(tab)
                local s = tab:Section("Modes", "Left")
                s:Toggle("on", "Enabled", true)
                s:Keybind("toggle", 70, "toggle"):AddToHotkey("Action", "on")
                s:Keybind("hold", 70, "hold")
                s:Keybind("click", 70, "click")
                s:Keybind("always", 0, "always")
            end)
        "#,
        );
        apply_actions(&fixture.lease.state, true, |_| true).unwrap();
        assert_eq!(fixture.value("toggle"), json!(false));
        assert_eq!(fixture.value("click"), json!(false));
        assert_eq!(fixture.value("hold"), json!(true));
        assert_eq!(fixture.value("always"), json!(true));
        apply_actions(&fixture.lease.state, true, |_| false).unwrap();
        apply_actions(&fixture.lease.state, true, |_| true).unwrap();
        assert_eq!(fixture.value("toggle"), json!(true));
        assert_eq!(fixture.value("click"), json!(true));
        apply_actions(&fixture.lease.state, true, |_| true).unwrap();
        assert_eq!(fixture.value("click"), json!(false));
        apply_actions(&fixture.lease.state, false, |_| false).unwrap();
        assert_eq!(fixture.value("hold"), json!(false));
        apply_actions(&fixture.lease.state, true, |_| true).unwrap();
        assert_eq!(fixture.value("toggle"), json!(true));
        assert_eq!(fixture.value("click"), json!(false));
        publish(&fixture.lease.state);
        assert_eq!(
            fixture.lease.state.lock().hotkeys,
            vec![("Action  [f · toggle]".to_string(), true)]
        );
        fixture.lua.load("UI.SetValue('on', false)").exec().unwrap();
        publish(&fixture.lease.state);
        assert!(fixture.lease.state.lock().hotkeys.is_empty());
    }
}
