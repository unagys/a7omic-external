use serde_json::{Map, Value};

use crate::games::registry;
use crate::services::fastflags;
use crate::settings::{AppSettings, FastFlagSettings};
use crate::state::GameProfile;
use crate::state::SharedState;

fn effective_settings(settings: &AppSettings, selected: Option<GameProfile>) -> Result<FastFlagSettings, String> {

    let profile = match selected {

        Some(profile) => registry::create(profile)?.fastflags(settings),
        None => settings.universal.fastflags.as_fastflags(),

    };

    Ok(fastflags::merge_global(profile, &settings.universal.fastflags))

}

pub(crate) fn configured_fastflag_values(state: &SharedState) -> Result<Map<String, Value>, String> {

    let settings = state.read(|current| effective_settings(&current.settings, current.selected_game))?;
    fastflags::configured_values(&settings)

}

#[cfg(test)]
#[path = "../../tests/unit/runtime/fastflags.rs"]
mod tests;
