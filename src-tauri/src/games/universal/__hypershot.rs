use std::collections::{HashMap, HashSet};

use crate::offsets;
use crate::process::{ProcessIo, read_value};
use crate::sdk::{AttributeValue, Instance};

pub(crate) const __universe_id: u64 = 5_995_470_825;

pub(crate) struct Characters<'a> {
    live: HashMap<String, Option<Instance<'a>>>,
    models: Vec<(String, Instance<'a>)>,
}

impl<'a> Characters<'a> {
    pub(crate) fn read(
        process: &'a dyn ProcessIo,
        data_model: usize,
        workspace: usize,
    ) -> Result<Option<Self>, String> {
        if read_value::<u64>(process, data_model + offsets::data_model::__game_id).ok()
            != Some(__universe_id)
        {
            return Ok(None);
        }
        let workspace = Instance::new(process, workspace);
        let children = workspace
            .children_complete(4096)
            .map_err(|error| error.to_string())?;
        let mut live = HashMap::new();
        let mut models = Vec::new();
        for model in children.iter().copied() {
            if model.class().ok().as_deref() != Some("Model")
                || model.parent().ok().flatten().map(|parent| parent.address)
                    != Some(workspace.address)
                || !flag(model, "GameNormalized")
                || flag(model, "CorpseClone")
                || flag(model, "LobbyCharacter")
            {
                continue;
            }
            let Ok(name) = model.name() else { continue };
            if name.is_empty() {
                continue;
            }
            models.push((name.clone(), model));
            live.entry(name)
                .and_modify(|entry| *entry = None)
                .or_insert(Some(model));
        }
        let mobs = children.into_iter().find(|child| {
            child.name().ok().as_deref() == Some("Mobs")
                && child.class().ok().as_deref() == Some("Folder")
        });
        if let Some(mobs) = mobs {
            for model in mobs
                .children_complete(4096)
                .map_err(|error| error.to_string())?
            {
                let Ok(name) = model.name() else { continue };
                if model.class().ok().as_deref() != Some("Model")
                    || model.parent().ok().flatten().map(|parent| parent.address)
                        != Some(mobs.address)
                    || !name.ends_with("__Bot")
                    || !flag(model, "Bot")
                    || model.find_class("Humanoid").ok().flatten().is_none()
                    || model
                        .find_child("HumanoidRootPart")
                        .ok()
                        .flatten()
                        .is_none()
                {
                    continue;
                }
                models.push((name, model));
            }
        }
        models.sort_unstable_by_key(|(_, model)| model.address);
        Ok(Some(Self { live, models }))
    }

    pub(crate) fn resolve(
        &self,
        player: Instance<'a>,
        current: Option<Instance<'a>>,
    ) -> Option<Instance<'a>> {
        let name = player.name().ok()?;
        if let Some(current) = current {
            if current.name().ok().as_deref() != Some(name.as_str()) {
                return None;
            }
            if !flag(current, "CorpseClone") {
                return Some(current);
            }
        }
        // hypershot leaves player.character pointing at the corpse after replacing the rig.
        self.live.get(&name).copied().flatten()
    }

    pub(crate) fn unclaimed(
        &self,
        claimed: &HashSet<usize>,
        claimed_names: &HashSet<String>,
    ) -> Vec<Instance<'a>> {
        self.models
            .iter()
            .filter(|(name, model)| {
                !claimed.contains(&model.address) && !claimed_names.contains(name)
            })
            .map(|(_, model)| *model)
            .collect()
    }
}

pub(crate) fn flag(instance: Instance<'_>, name: &str) -> bool {
    (0..3)
        .any(|_| instance.typed_attribute(name).ok().flatten() == Some(AttributeValue::Bool(true)))
}

#[cfg(test)]
#[path = "__hypershot_tests.rs"]
mod tests;
