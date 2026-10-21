use super::*;
use crate::games::universal::avatar::appearance::check_description;
use crate::games::universal::avatar::types::{AvatarAssetType, AvatarColors, AvatarRig};
use std::collections::BTreeMap;
use serde_json::json;

fn description() -> AvatarDescription {

    serde_json::from_str(include_str!("fixtures/user_v2.json")).unwrap()

}

fn asset(id: u64, kind: u32) -> AvatarAsset {

    AvatarAsset {
        id,
        name: "Fixture asset".to_string(),
        asset_type: AvatarAssetType {
            id: kind,
            name: "Fixture type".to_string(),
            extra: BTreeMap::new(),
        },
        extra: BTreeMap::new(),
    }

}

fn loaded() -> Draft {

    let mut draft = Draft::default();
    let (ticket, _) = draft.begin(Some(AvatarSource::User(1))).unwrap();
    draft.finish(ticket, Ok(description())).unwrap();
    draft

}

#[test]
fn empty_edits_reject_unexpected_fields() {

    for kind in ["clear", "reset"] {

        assert!(serde_json::from_value::<AvatarEdit>(json!({ "kind": kind })).is_ok());
        assert!(serde_json::from_value::<AvatarEdit>(json!({ "kind": kind, "unknown": true })).is_err());

    }

}

#[test]
fn import_keeps_all_asset_versions_emotes_and_unknown_fields() {

    let mut source = description();
    source.extra.insert("futureField".to_string(), json!({"value": true}));
    source.emotes = vec![json!({"assetId": 1234, "assetName": "Fixture emote", "position": 1})];
    source.assets[0]
        .extra
        .insert("meta".to_string(), json!({"version": 1, "order": 2, "future": [1, 2]}));
    let mut draft = Draft::default();
    let (ticket, _) = draft.begin(Some(AvatarSource::User(1))).unwrap();
    assert_eq!(draft.finish(ticket, Ok(source.clone())).unwrap().draft, Some(source));

}

#[test]
fn replaced_request_cannot_publish_into_newer_draft() {

    let mut draft = Draft::default();
    let (old, receiver) = draft.begin(Some(AvatarSource::User(1))).unwrap();
    let (new, _) = draft.begin(Some(AvatarSource::User(2))).unwrap();
    assert!(*receiver.borrow());
    assert!(matches!(draft.finish(old, Ok(description())), Err(AvatarError::Cancelled)));
    let state = draft.finish(new, Ok(description())).unwrap();
    assert_eq!(state.source, Some(AvatarSource::User(2)));

}

#[test]
fn network_failure_retains_last_valid_draft_and_source() {

    let mut draft = loaded();
    let previous = draft.current().unwrap().clone();
    let (ticket, _) = draft.begin(Some(AvatarSource::User(2))).unwrap();
    assert!(matches!(draft.finish(ticket, Err(AvatarError::Network)), Err(AvatarError::Network)));
    let state = draft.state();
    assert_eq!(state.phase, AvatarPhase::Error);
    assert_eq!(state.draft, Some(previous));
    assert_eq!(state.source, Some(AvatarSource::User(1)));

}

#[test]
fn stale_edits_do_not_cancel_or_mutate_current_work() {

    let mut draft = loaded();
    let (ticket, receiver) = draft.begin(Some(AvatarSource::User(2))).unwrap();
    assert!(matches!(draft.edit("0", AvatarEdit::Clear {}), Err(AvatarError::StaleRevision)));
    assert!(!*receiver.borrow());
    assert_eq!(draft.pending.as_ref().unwrap().ticket, ticket);

}

#[test]
fn current_edit_cancels_import_and_rejects_late_result() {

    let mut draft = loaded();
    let (ticket, receiver) = draft.begin(Some(AvatarSource::User(2))).unwrap();
    let revision = draft.state().revision;
    draft.edit(&revision, AvatarEdit::SetRig { rig: AvatarRig::R6 }).unwrap();
    assert!(*receiver.borrow());
    assert!(matches!(draft.finish(ticket, Ok(description())), Err(AvatarError::Cancelled)));
    assert_eq!(draft.current().unwrap().player_avatar_type, AvatarRig::R6);

}

#[test]
fn hats_stack_and_duplicate_ids_do_not_stack() {

    let source = description();
    let original = source.assets.iter().filter(|asset| asset.asset_type.id == 8).count();
    let added = equip(source, vec![asset(1234, 8)]).unwrap();
    let repeated = equip(added, vec![asset(1234, 8)]).unwrap();
    assert_eq!(repeated.assets.iter().filter(|asset| asset.asset_type.id == 8).count(), original + 1);

}

#[test]
fn body_animation_and_dynamic_head_replace_only_their_slots() {

    let source = description();
    let original_hats = source.assets.iter().filter(|asset| asset.asset_type.id == 8).count();
    let replaced = equip(source, vec![asset(1234, 17), asset(1235, 28), asset(1236, 51)]).unwrap();
    assert_eq!(replaced.assets.iter().filter(|asset| slot(asset.asset_type.id) == Some(17)).map(|asset| asset.id).collect::<Vec<_>>(), vec![1234]);
    assert_eq!(replaced.assets.iter().filter(|asset| asset.asset_type.id == 28).map(|asset| asset.id).collect::<Vec<_>>(), vec![1235]);
    assert_eq!(replaced.assets.iter().filter(|asset| asset.asset_type.id == 51).map(|asset| asset.id).collect::<Vec<_>>(), vec![1236]);
    assert_eq!(replaced.assets.iter().filter(|asset| asset.asset_type.id == 8).count(), original_hats);

}

#[test]
fn unsupported_bundle_member_rejects_entire_composition() {

    assert!(equip(description(), vec![asset(1234, 8), asset(1235, 19)]).is_err());

}

#[test]
fn equipping_existing_asset_keeps_layer_order_refinements_and_version() {

    let mut source = description();
    let hat = source.assets.iter_mut().find(|asset| asset.asset_type.id == 8).unwrap();
    let id = hat.id;
    hat.extra
        .insert("meta".to_string(), json!({"order": 2, "version": 1, "scale": {"X": 1, "Y": 1, "Z": 1}}));
    let previous = hat.clone();
    let equipped = equip(source, vec![asset(id, 8)]).unwrap();
    assert_eq!(equipped.assets.iter().find(|asset| asset.id == id).unwrap(), &previous);

}

#[test]
fn bundle_does_not_silently_drop_conflicting_head_assets() {

    assert!(matches!(equip(description(), vec![asset(1234, 17), asset(1235, 79)]), Err(AvatarError::InvalidResponse(_))));

}

#[test]
fn metadata_patch_preserves_existing_refinements_and_extensions() {

    let mut draft = loaded();
    let hat = draft.current.as_mut().unwrap().assets.iter_mut().find(|asset| asset.asset_type.id == 8).unwrap();
    let id = hat.id;
    hat.extra
        .insert("meta".to_string(), json!({"version": 1, "future": true, "position": {"X": 1, "Y": 2, "Z": 3}}));
    let revision = draft.state().revision;
    draft
        .edit(
            &revision,
            AvatarEdit::SetMetadata {
                asset_id: id,
                metadata: AvatarMetadata { order: Some(2), ..Default::default() },
            },
        )
        .unwrap();
    let hat = draft.current().unwrap().assets.iter().find(|asset| asset.id == id).unwrap();
    assert_eq!(hat.extra["meta"], json!({"version": 1, "future": true, "order": 2, "position": {"X": 1, "Y": 2, "Z": 3}}));

}

#[test]
fn invalid_metadata_is_atomic() {

    let mut draft = loaded();
    let previous = draft.state();
    let id = previous.draft.as_ref().unwrap().assets.iter().find(|asset| asset.asset_type.id == 8).unwrap().id;
    let edit = AvatarEdit::SetMetadata {
        asset_id: id,
        metadata: AvatarMetadata { puffiness: Some(f64::NAN), ..Default::default() },
    };
    assert!(draft.edit(&previous.revision, edit).is_err());
    assert_eq!(draft.state().revision, previous.revision);
    assert_eq!(draft.state().draft, previous.draft);

}

#[test]
fn bad_colors_and_scales_do_not_replace_valid_draft() {

    let mut draft = loaded();
    let previous = draft.state();
    let mut colors: AvatarColors = previous.draft.as_ref().unwrap().body_color3s.clone();
    colors.head_color3 = "#FFFFFF".to_string();
    assert!(draft.edit(&previous.revision, AvatarEdit::SetColors { colors }).is_err());
    let mut scales = previous.draft.as_ref().unwrap().scales.clone();
    scales.width = f64::INFINITY;
    assert!(draft.edit(&previous.revision, AvatarEdit::SetScales { scales }).is_err());
    assert_eq!(draft.state().revision, previous.revision);
    assert_eq!(draft.state().draft, previous.draft);

}

#[test]
fn editing_known_scale_and_color_fields_preserves_source_extensions() {

    let mut draft = loaded();
    let source = draft.current.as_mut().unwrap();
    source.scales.extra.insert("futureScale".to_string(), json!(1));
    source.body_color3s.extra.insert("futureColor".to_string(), json!(true));
    let mut scales = source.scales.clone();
    let mut colors = source.body_color3s.clone();
    scales.extra.clear();
    colors.extra.clear();
    scales.height = 0.95;
    colors.head_color3 = "FFFFFF".to_string();
    let revision = draft.state().revision;
    let state = draft.edit(&revision, AvatarEdit::SetScales { scales }).unwrap();
    draft.edit(&state.revision, AvatarEdit::SetColors { colors }).unwrap();
    assert_eq!(draft.current().unwrap().scales.extra["futureScale"], json!(1));
    assert_eq!(draft.current().unwrap().body_color3s.extra["futureColor"], json!(true));

}

#[test]
fn reset_restores_imported_description_including_metadata() {

    let mut draft = loaded();
    let original = draft.state().draft;
    let revision = draft.state().revision;
    draft.edit(&revision, AvatarEdit::ClearType { asset_type: 79 }).unwrap();
    let revision = draft.state().revision;
    assert_eq!(draft.edit(&revision, AvatarEdit::Reset {}).unwrap().draft, original);

}

#[test]
fn clear_invalidates_import_and_releases_all_draft_data() {

    let mut draft = loaded();
    let (ticket, receiver) = draft.begin(Some(AvatarSource::User(2))).unwrap();
    let revision = draft.state().revision;
    let state = draft.edit(&revision, AvatarEdit::Clear {}).unwrap();
    assert!(*receiver.borrow());
    assert!(matches!(draft.finish(ticket, Ok(description())), Err(AvatarError::Cancelled)));
    assert_eq!(state.phase, AvatarPhase::Empty);
    assert!(state.draft.is_none() && state.source.is_none() && draft.original.is_none());

}

#[test]
fn new_asset_types_are_preserved_and_reported() {

    let mut source = description();
    source.assets.push(asset(1234, 999));
    let mut draft = Draft::default();
    let (ticket, _) = draft.begin(Some(AvatarSource::User(1))).unwrap();
    let state = draft.finish(ticket, Ok(source.clone())).unwrap();
    assert_eq!(state.unsupported_asset_types, vec![999]);
    assert_eq!(state.draft, Some(source));
    assert!(!state.character_apply_available);

}

#[test]
fn oversized_duplicate_or_inexact_asset_ids_are_rejected() {

    let mut source = description();
    source.assets.push(source.assets[0].clone());
    assert!(check_description(&source).is_err());
    source.assets = (1..=129).map(|id| asset(id, 8)).collect();
    assert!(matches!(check_description(&source), Err(AvatarError::TooLarge)));
    source.assets = vec![asset(1_u64 << 53, 8)];
    assert!(check_description(&source).is_err());

}
