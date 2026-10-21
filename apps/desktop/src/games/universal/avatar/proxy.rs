use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::Deserialize;

use super::pack::{Body, Pack, Role};
use crate::shared::asset_proxy::{AssetKind, AssetReplacement};

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AssetBinding {
    asset_id: u64,
    role: String,
}

pub(super) fn replacements(pack: Pack, bindings: Vec<AssetBinding>) -> Result<Vec<AssetReplacement>, String> {

    let bindings = resolve(&pack, bindings)?;
    let mut payloads = BTreeMap::new();
    for (role, payload) in pack.assets {
        payloads.insert(role, (Arc::<[u8]>::from(payload.bytes), payload.sha256));
    }
    let mut replacements = Vec::new();
    for (asset_id, role) in bindings {

        let (bytes, sha256) = payloads.get(&role).ok_or("Avatar proxy asset role is missing")?;
        replacements.push(AssetReplacement::new(
            asset_id,
            if role.mesh() { AssetKind::Mesh } else { AssetKind::Image },
            bytes.clone(),
            sha256,
        )?);

    }
    Ok(replacements)

}

fn resolve(pack: &Pack, bindings: Vec<AssetBinding>) -> Result<Vec<(u64, Role)>, String> {

    let full_body = pack.body == Body::Target;
    let limit = pack.assets.len() + usize::from(full_body);
    if bindings.is_empty() || bindings.len() > limit {
        return Err("Avatar proxy asset coverage is invalid".into());
    }
    let mut ids = BTreeMap::new();
    let mut roles = BTreeSet::new();
    let mut atlas = false;
    let mut resolved = Vec::with_capacity(bindings.len());
    for binding in bindings {

        if !(1..=9_007_199_254_740_991).contains(&binding.asset_id) {
            return Err("Avatar proxy source identity is invalid".into());
        }
        let role = if binding.role == "body_texture" {

            if !full_body || atlas {
                return Err("Avatar body atlas binding is incompatible or duplicated".into());
            }
            atlas = true;
            pack.body_texture.ok_or("Avatar body atlas is missing")?

        } else {

            let role: Role = serde_json::from_value(serde_json::Value::String(binding.role))
                .map_err(|_| "Avatar proxy asset role is invalid")?;
            if !roles.insert(role) {
                return Err("Avatar proxy payload role is duplicated".into());
            }
            role

        };
        if !pack.assets.contains_key(&role) {
            return Err("Avatar proxy asset role is missing".into());
        }
        if let Some(previous) = ids.insert(binding.asset_id, role) {

            if previous != role {
                return Err("Avatar proxy source identity has conflicting payload roles".into());
            }
            continue;

        }
        resolved.push((binding.asset_id, role));

    }
    if full_body && (!atlas || roles.len() != pack.assets.len()) {
        return Err("Avatar target body requires every payload and its texture atlas binding".into());
    }
    Ok(resolved)

}

#[cfg(test)]
#[path = "../../../../tests/unit/games/universal/avatar/proxy.rs"]
mod tests;
