use serde_json::{Map, Value};
use std::collections::BTreeSet;
use tokio::sync::watch;

use super::appearance::{check_asset, check_description, is_accessory, is_wearable, slot, unsupported_types};
use super::types::{
    AvatarAsset, AvatarDescription, AvatarEdit, AvatarError, AvatarMetadata, AvatarPhase, AvatarSource, AvatarState,
};

struct Pending {
    ticket: u64,
    source: Option<AvatarSource>,
    cancel: watch::Sender<bool>,
}

#[derive(Default)]
pub(super) struct Draft {
    revision: u64,
    source: Option<AvatarSource>,
    original: Option<AvatarDescription>,
    current: Option<AvatarDescription>,
    pending: Option<Pending>,
    error: Option<AvatarError>,
}

impl Draft {
    pub(super) fn state(&self) -> AvatarState {

        let phase = if self.pending.is_some() {
            AvatarPhase::Loading
        } else if self.error.is_some() {
            AvatarPhase::Error
        } else if self.current.is_some() {
            AvatarPhase::Ready
        } else {
            AvatarPhase::Empty
        };
        AvatarState {
            revision: self.revision.to_string(),
            phase,
            source: self.source.clone(),
            pending_source: self.pending.as_ref().and_then(|pending| pending.source.clone()),
            draft: self.current.clone(),
            unsupported_asset_types: self.current.as_ref().map(unsupported_types).unwrap_or_default(),
            last_error: self.error.as_ref().map(ToString::to_string),
            character_apply_available: false,
            character_apply_reason: "Full avatar apply requires a verified client asset and rig mutation path",
        }

    }

    pub(super) fn check_revision(&self, expected: &str) -> Result<(), AvatarError> {

        if expected != self.revision.to_string() {
            return Err(AvatarError::StaleRevision);
        }
        Ok(())

    }

    fn advance(&mut self) -> Result<(), AvatarError> {

        let revision = self.revision.checked_add(1).ok_or(AvatarError::Unavailable)?;
        if let Some(pending) = self.pending.take() {
            let _ = pending.cancel.send(true);
        }
        self.revision = revision;
        self.error = None;
        Ok(())

    }

    pub(super) fn begin(&mut self, source: Option<AvatarSource>) -> Result<(u64, watch::Receiver<bool>), AvatarError> {

        self.advance()?;
        let (cancel, receiver) = watch::channel(false);
        let ticket = self.revision;
        self.pending = Some(Pending { ticket, source, cancel });
        Ok((ticket, receiver))

    }

    pub(super) fn finish(
        &mut self,
        ticket: u64,
        result: Result<AvatarDescription, AvatarError>,
    ) -> Result<AvatarState, AvatarError> {

        if self.pending.as_ref().map(|pending| pending.ticket) != Some(ticket) {
            return Err(AvatarError::Cancelled);
        }
        let source = self.pending.as_ref().and_then(|pending| pending.source.clone());
        self.advance()?;
        match result.and_then(|description| {

            check_description(&description)?;
            Ok(description)

        }) {

            Ok(description) => {

                if let Some(source) = source {

                    self.source = Some(source);
                    self.original = Some(description.clone());

                }
                self.current = Some(description);
                Ok(self.state())

            }
            Err(error) => {

                self.error = Some(error.clone());
                Err(error)

            }

        }

    }

    pub(super) fn current(&self) -> Result<&AvatarDescription, AvatarError> {

        self.current.as_ref().ok_or(AvatarError::NotLoaded)

    }

    pub(super) fn cancel(&mut self, expected: &str) -> Result<AvatarState, AvatarError> {

        self.check_revision(expected)?;
        self.advance()?;
        Ok(self.state())

    }

    pub(super) fn abandon(&mut self, ticket: u64) {

        if self.pending.as_ref().map(|pending| pending.ticket) == Some(ticket) {
            let _ = self.advance();
        }

    }

    pub(super) fn edit(&mut self, expected: &str, edit: AvatarEdit) -> Result<AvatarState, AvatarError> {

        self.check_revision(expected)?;
        if matches!(edit, AvatarEdit::Clear {}) {

            self.advance()?;
            self.source = None;
            self.current = None;
            self.original = None;
            return Ok(self.state());

        }
        let mut next = if matches!(edit, AvatarEdit::Reset {}) {
            self.original.as_ref().ok_or(AvatarError::NotLoaded)?.clone()
        } else {
            self.current()?.clone()
        };
        match edit {

            AvatarEdit::RemoveAsset { asset_id } => {

                if !next.assets.iter().any(|asset| asset.id == asset_id) {
                    return Err(AvatarError::InvalidInput("Asset is not equipped".to_string()));
                }
                next.assets.retain(|asset| asset.id != asset_id);

            }
            AvatarEdit::ClearType { asset_type } => {

                let target = slot(asset_type);
                next.assets.retain(|asset| if let Some(target) = target {
                    slot(asset.asset_type.id) != Some(target)
                } else { asset.asset_type.id != asset_type });

            }
            AvatarEdit::SetRig { rig } => next.player_avatar_type = rig,
            AvatarEdit::SetScales { mut scales } => {

                let mut extra = next.scales.extra;
                extra.append(&mut scales.extra);
                scales.extra = extra;
                next.scales = scales;

            }
            AvatarEdit::SetColors { mut colors } => {

                let mut extra = next.body_color3s.extra;
                extra.append(&mut colors.extra);
                colors.extra = extra;
                next.body_color3s = colors;

            }
            AvatarEdit::SetMetadata { asset_id, metadata } => {
                set_metadata(&mut next, asset_id, metadata)?;
            }
            AvatarEdit::Reset {} => {}
            _ => return Err(AvatarError::InvalidInput("This edit requires catalog resolution".to_string())),

        }
        check_description(&next)?;
        self.advance()?;
        self.current = Some(next);
        Ok(self.state())

    }
}

pub(super) fn equip(
    mut description: AvatarDescription,
    assets: Vec<AvatarAsset>,
) -> Result<AvatarDescription, AvatarError> {

    let mut slots = BTreeSet::new();
    for asset in assets {

        check_asset(&asset)?;
        if !is_wearable(asset.asset_type.id) {
            return Err(AvatarError::InvalidInput(
                "Catalog item is not a supported avatar appearance asset".to_string(),
            ));
        }
        if let Some(target) = slot(asset.asset_type.id) {
            if !slots.insert(target) {
                return Err(AvatarError::InvalidResponse("Bundle contains conflicting replacement slots".to_string()));
            }
        }
        if let Some(existing) = description.assets.iter().find(|existing| existing.id == asset.id) {

            if existing.asset_type.id != asset.asset_type.id {
                return Err(AvatarError::InvalidResponse("Equipped asset type changed".to_string()));
            }
            continue;

        }
        if let Some(target) = slot(asset.asset_type.id) {
            description.assets.retain(|existing| slot(existing.asset_type.id) != Some(target));
        } else {
            description.assets.retain(|existing| existing.id != asset.id);
        }
        description.assets.push(asset);

    }
    check_description(&description)?;
    Ok(description)

}

fn set_metadata(
    description: &mut AvatarDescription,
    asset_id: u64,
    metadata: AvatarMetadata,
) -> Result<(), AvatarError> {

    if metadata.order.is_some_and(|order| order > i32::MAX as u32)
        || metadata.puffiness.is_some_and(|value| !value.is_finite() || !(0.0..=1.0).contains(&value))
        || metadata.head_shape.is_some_and(|shape| shape > 29)
    {
        return Err(AvatarError::InvalidInput("Avatar metadata is invalid".to_string()));
    }
    for vector in [&metadata.position, &metadata.rotation, &metadata.scale].into_iter().flatten() {
        if [vector.x, vector.y, vector.z].iter().any(|value| !value.is_finite()) {
            return Err(AvatarError::InvalidInput("Accessory transforms must be finite".to_string()));
        }
    }
    if metadata.scale.as_ref().is_some_and(|scale| scale.x <= 0.0 || scale.y <= 0.0 || scale.z <= 0.0) {
        return Err(AvatarError::InvalidInput("Accessory scale must be positive".to_string()));
    }
    let asset = description
        .assets
        .iter_mut()
        .find(|asset| asset.id == asset_id)
        .ok_or_else(|| AvatarError::InvalidInput("Accessory is not equipped".to_string()))?;
    if !is_accessory(asset.asset_type.id) && asset.asset_type.id != 79 {
        return Err(AvatarError::InvalidInput("Asset does not support appearance metadata".to_string()));
    }
    if asset.asset_type.id != 79 && (metadata.head_shape.is_some() || metadata.static_facial_animation.is_some()) {
        return Err(AvatarError::InvalidInput("Facial metadata requires a dynamic head".to_string()));
    }
    let meta = asset.extra.entry("meta".to_string()).or_insert_with(|| Value::Object(Map::new()));
    if meta.is_null() {
        *meta = Value::Object(Map::new());
    }
    let meta = meta
        .as_object_mut()
        .ok_or_else(|| AvatarError::InvalidInput("Accessory metadata is invalid".to_string()))?;
    let patch =
        serde_json::to_value(metadata).map_err(|_| AvatarError::InvalidInput("Invalid metadata".to_string()))?;
    let patch = patch.as_object().ok_or(AvatarError::Unavailable)?;
    meta.extend(patch.iter().map(|(key, value)| (key.clone(), value.clone())));
    meta.entry("version".to_string()).or_insert(Value::from(1));
    Ok(())

}

#[cfg(test)]
#[path = "../../../../tests/unit/games/universal/avatar/draft.rs"]
mod tests;
