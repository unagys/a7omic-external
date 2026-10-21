use super::{Deserialize, JsonValue, Serialize};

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
    pub(super) fn key(&self) -> &str {

        match self {
            Self::Value { id, .. } | Self::Click { id, .. } | Self::Page { id, .. } | Self::Keybind { id, .. } => id,
        }

    }
}
