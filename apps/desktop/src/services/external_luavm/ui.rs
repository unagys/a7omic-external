use std::collections::{BTreeMap, BTreeSet};
use std::sync::{OnceLock, Weak};

use serde_json::{Value as JsonValue, json};

use super::*;

#[path = "ui/bindings.rs"]
mod bindings;
#[path = "ui/dispatch.rs"]
mod dispatch;
#[path = "ui/section.rs"]
mod section;
#[path = "ui/state.rs"]
mod state;
#[path = "ui/types.rs"]
mod types;
#[path = "ui/values.rs"]
mod values;
#[path = "ui/widget.rs"]
mod widget;

pub(super) use bindings::install_ui;
pub(super) use dispatch::dispatch_ui;
pub(crate) use types::*;
use values::key_name;

#[cfg(test)]
use dispatch::{apply_actions, callback_values};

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
    #[cfg(test)]
    publish_snapshots: u64,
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

pub(crate) async fn wait_external_luavm_ui(request: &ExternalLuaVmUiPoll) -> ExternalLuaVmUiSnapshot {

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
        #[cfg(test)]
        publish_snapshots: 0,
    }));

    let mut active = sessions().lock();
    active.retain(|_, value| value.strong_count() > 0);
    active.insert(run_id.to_string(), Arc::downgrade(&state));

    UiLease { state }

}

pub(crate) fn external_luavm_ui(generation: &str) -> Vec<ExternalLuaVmUiDto> {

    let states: Vec<_> = sessions().lock().values().filter_map(Weak::upgrade).collect();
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
    state.validate_action(&request.action).map_err(|error| error.to_string())?;
    if !matches!(request.action, UiAction::Click { .. }) {
        state.pending.retain(|old| old.key() != request.action.key());
    }
    if state.pending.len() >= __action_limit {
        return Err("script controls have too many pending actions".to_string());
    }
    state.pending.push_back(request.action);

    Ok(())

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
                let end = label.char_indices().nth(160).map_or(label.len(), |(end, _)| end);
                let text = format!(
                    "{}  [{} · {}]",
                    &label[..end],
                    key_name(widget.dto.key.unwrap_or(0)),
                    widget.dto.mode.as_deref().unwrap_or("toggle")
                );
                Some((text, widget.dto.value == JsonValue::Bool(true)))

            })
            .collect::<Vec<_>>();
        if hotkeys != state.hotkeys {

            if let Some(drawings) = state.drawings.upgrade() {
                drawing::set_hotkeys(&drawings, hotkeys.clone());
            }
            state.hotkeys = hotkeys;

        }
        if state.published.as_ref().is_some_and(|published| state.matches_snapshot(published)) {
            return;
        }
        #[cfg(test)]
        {
            state.publish_snapshots = state.publish_snapshots.saturating_add(1);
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

#[cfg(test)]
#[path = "../../../tests/unit/services/external_luavm/ui/inline_tests.rs"]
mod tests;
