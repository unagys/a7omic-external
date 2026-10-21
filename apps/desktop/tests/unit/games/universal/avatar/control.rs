use super::*;
use std::future::pending;

#[test]
fn dropped_request_clears_loading_without_touching_replacement() {

    let control = AvatarControl::default();
    let (ticket, _) = control.draft().unwrap().begin(Some(AvatarSource::User(1))).unwrap();
    let request = Request { control: &control, ticket };
    let (new, _) = control.draft().unwrap().begin(Some(AvatarSource::User(2))).unwrap();
    drop(request);
    assert_eq!(control.draft().unwrap().state().pending_source, Some(AvatarSource::User(2)));
    drop(Request { control: &control, ticket: new });
    assert_eq!(control.state().unwrap().phase, super::super::types::AvatarPhase::Empty);

}

#[test]
fn cancelled_network_future_finishes_without_waiting_for_response() {

    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let (cancel, receiver) = watch::channel(false);
    cancel.send(true).unwrap();
    let result = runtime.block_on(run_request(receiver, pending::<Result<(), AvatarError>>()));
    assert!(matches!(result, Err(AvatarError::Cancelled)));

}

#[test]
fn invalid_source_returns_before_creating_pending_state() {

    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let control = AvatarControl::default();
    assert!(runtime.block_on(control.load(AvatarSource::User(0))).is_err());
    let state = control.state().unwrap();
    assert_eq!(state.revision, "0");
    assert!(state.pending_source.is_none());

}

#[test]
fn command_futures_are_send_without_holding_draft_lock() {

    fn check_send(_: impl Future + Send) {}

    let control = AvatarControl::default();
    check_send(control.load(AvatarSource::User(1)));
    check_send(control.edit("0".to_string(), AvatarEdit::Clear {}));

}

#[test]
fn public_cancel_requires_current_revision_and_stops_pending_work() {

    let control = AvatarControl::default();
    let (_, receiver) = control.draft().unwrap().begin(Some(AvatarSource::User(1))).unwrap();
    assert!(control.cancel("0").is_err());
    assert!(!*receiver.borrow());
    let revision = control.state().unwrap().revision;
    let state = control.cancel(&revision).unwrap();
    assert!(*receiver.borrow());
    assert!(state.pending_source.is_none());

}

#[test]
#[ignore = "owned R15 cold launch, bundle trust and cache restoration; requires explicit native control directory"]
fn native_r15_cold_session_closes_when_avatar_revision_changes() {

    use std::path::PathBuf;
    use std::time::{Duration, Instant};
    let directory =
        PathBuf::from(std::env::var_os("A7MC_AVATAR_SESSION_DIR").expect("Native session directory is required"));
    assert!(directory.is_absolute());
    let input_bytes = std::fs::read(directory.join("input.json")).unwrap();
    assert!(input_bytes.len() < 64 * 1024);
    let proof: serde_json::Value = serde_json::from_slice(&input_bytes).unwrap();
    assert_eq!(proof["playerSha256"], "11a30ada177d15a9ec1c1dc30957b28b46839c9c6407e53be6138d2f12f6f2fe");
    assert_eq!(proof["placeId"], 7041939546u64);
    assert_eq!(PathBuf::from(proof["recovery"].as_str().unwrap()), directory.join("recovery"));
    assert_eq!(proof["redirects"], serde_json::json!([
        {"sourceId":115222697710464u64,"targetId":138824543245265u64},
        {"sourceId":96037266319483u64,"targetId":126378654724785u64},
        {"sourceId":114302219876492u64,"targetId":118353868620351u64}
    ]));
    std::fs::create_dir(directory.join("recovery")).unwrap();
    let mut input: AvatarSessionInput = serde_json::from_slice(&input_bytes).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let control = AvatarControl::default();
    let imported = runtime.block_on(control.load(AvatarSource::User(2584360064))).unwrap();
    assert_eq!(imported.draft.as_ref().unwrap().player_avatar_type, AvatarRig::R15);
    assert!(!imported.character_apply_available);
    input.expected_revision = imported.revision.clone();
    let queued = control.start_session(input, Arc::new(|| Ok(()))).unwrap();
    std::fs::write(directory.join("queued.json"), serde_json::to_vec_pretty(&queued).unwrap()).unwrap();
    let started = Instant::now();
    let running = loop {

        let state = serde_json::to_value(control.session_state().unwrap().unwrap()).unwrap();
        if state["status"] == "running" {
            break state;
        }
        assert_eq!(state["status"], "starting", "{state}");
        assert!(started.elapsed() < Duration::from_secs(90));
        std::thread::sleep(Duration::from_millis(100));

    };
    std::fs::write(directory.join("running.json"), serde_json::to_vec_pretty(&running).unwrap()).unwrap();
    assert!(running["pid"].as_u64().unwrap() > 0);
    assert_eq!(running["userId"], 2584360064u64);
    std::thread::sleep(Duration::from_secs(15));
    control.cancel(&imported.revision).unwrap();
    let closing = Instant::now();
    let finished = loop {

        let state = serde_json::to_value(control.session_state().unwrap().unwrap()).unwrap();
        if state["status"] == "stopped" || state["status"] == "recovery_required" {
            break state;
        }
        assert!(closing.elapsed() < Duration::from_secs(90));
        std::thread::sleep(Duration::from_millis(100));

    };
    assert_eq!(finished["status"], "stopped", "{finished}");
    assert_eq!(finished["trust"]["installed"], false);
    assert_eq!(finished["cache"]["restored"], true);
    assert_eq!(finished["fullAvatarVerified"], false);
    assert!(finished["error"].as_str().unwrap().contains("revision"));
    std::fs::write(directory.join("finished.json"), serde_json::to_vec_pretty(&finished).unwrap()).unwrap();

}

#[test]
#[ignore = "owned appearance session with automatic source discovery; requires explicit native control directory"]
fn native_appearance_session_discovers_source_and_controls_phase() {

    use std::path::PathBuf;
    use std::time::{Duration, Instant};
    let directory = PathBuf::from(std::env::var_os("A7MC_AVATAR_SESSION_DIR").expect("Native directory is required"));
    assert!(directory.is_absolute());
    let input_bytes = std::fs::read(directory.join("input.json")).unwrap();
    assert!(input_bytes.len() < 64 * 1024);
    let proof: serde_json::Value = serde_json::from_slice(&input_bytes).unwrap();
    assert_eq!(proof["playerSha256"], "11a30ada177d15a9ec1c1dc30957b28b46839c9c6407e53be6138d2f12f6f2fe");
    assert_eq!(proof["placeId"], 7041939546u64);
    assert_eq!(proof["appearance"], true);
    assert_eq!(proof["redirects"], serde_json::json!([]));
    assert_eq!(PathBuf::from(proof["recovery"].as_str().unwrap()), directory.join("recovery"));
    std::fs::create_dir(directory.join("recovery")).unwrap();
    let mut input: AvatarSessionInput = serde_json::from_slice(&input_bytes).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let control = AvatarControl::default();
    let imported = runtime.block_on(control.load(AvatarSource::User(2584360064))).unwrap();
    assert_eq!(imported.draft.as_ref().unwrap().player_avatar_type, AvatarRig::R15);
    input.expected_revision = imported.revision;
    let queued = control.start_session(input, Arc::new(|| Ok(()))).unwrap();
    std::fs::write(directory.join("queued.json"), serde_json::to_vec_pretty(&queued).unwrap()).unwrap();
    let started = Instant::now();
    let running = loop {

        let state = serde_json::to_value(control.session_state().unwrap().unwrap()).unwrap();
        std::fs::write(directory.join("state.json"), serde_json::to_vec_pretty(&state).unwrap()).unwrap();
        if state["status"] == "running" {
            break state;
        }
        assert!(matches!(state["status"].as_str(), Some("starting" | "waiting_source" | "waiting_avatar_request")), "{state}");
        assert!(started.elapsed() < Duration::from_secs(150), "{state}");
        std::thread::sleep(Duration::from_millis(250));

    };
    std::fs::write(directory.join("running.json"), serde_json::to_vec_pretty(&running).unwrap()).unwrap();
    assert!(running["pid"].as_u64().unwrap() > 0);
    assert_eq!(running["sourceUserId"], 8577118279u64);
    assert_eq!(running["appearance"]["phase"], "target");
    assert_eq!(running["fullAvatarVerified"], false);
    let revision = running["revision"].as_str().unwrap().to_string();
    assert!(control.set_session_appearance("stale", false).is_err());
    let mut restored = false;
    let mut reapplied = false;
    let mut last = running;
    loop {

        if directory.join("restore_source").exists() && !restored {

            let state = control.set_session_appearance(&revision, false).unwrap();
            std::fs::write(directory.join("original_enabled.json"), serde_json::to_vec_pretty(&state).unwrap())
                .unwrap();
            restored = true;

        }
        if directory.join("apply_target").exists() && restored && !reapplied {

            let state = control.set_session_appearance(&revision, true).unwrap();
            std::fs::write(directory.join("target_reapplied.json"), serde_json::to_vec_pretty(&state).unwrap())
                .unwrap();
            reapplied = true;

        }
        let state = serde_json::to_value(control.session_state().unwrap().unwrap()).unwrap();
        if state != last {

            std::fs::write(directory.join("state.json"), serde_json::to_vec_pretty(&state).unwrap()).unwrap();
            last = state.clone();

        }
        assert_eq!(state["status"], "running", "{state}");
        if directory.join("stop").exists() || started.elapsed() >= Duration::from_secs(1200) {

            control.stop_session(&revision).unwrap();
            break;

        }
        std::thread::sleep(Duration::from_millis(250));

    }
    let closing = Instant::now();
    let finished = loop {

        let state = serde_json::to_value(control.session_state().unwrap().unwrap()).unwrap();
        if matches!(state["status"].as_str(), Some("stopped" | "recovery_required")) {
            break state;
        }
        assert!(closing.elapsed() < Duration::from_secs(90), "{state}");
        std::thread::sleep(Duration::from_millis(100));

    };
    std::fs::write(directory.join("finished.json"), serde_json::to_vec_pretty(&finished).unwrap()).unwrap();
    assert_eq!(finished["status"], "stopped", "{finished}");
    assert_eq!(finished["trust"]["installed"], false);
    assert_eq!(finished["cache"]["restored"], true);
    assert_eq!(finished["fullAvatarVerified"], false);
    assert!(finished["error"].is_null(), "{finished}");
    assert!(finished["appearance"]["targetResponses"].as_u64().unwrap() > 0, "{finished}");

}

#[test]
#[ignore = "explicit complete backend smoke check; requires public API network"]
fn live_load_edit_and_reset_use_authoritative_revision() {

    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {

        let control = AvatarControl::default();
        let imported = control.load(AvatarSource::User(1)).await.unwrap();
        let original = imported.draft.clone();
        let changed =
            control.edit(imported.revision.clone(), AvatarEdit::EquipAsset { asset_id: 1029025 }).await.unwrap();
        assert!(changed.draft.as_ref().unwrap().assets.iter().any(|asset| asset.id == 1029025));
        assert!(control.edit(imported.revision, AvatarEdit::Clear {}).await.is_err());
        assert_eq!(control.state().unwrap().revision, changed.revision);
        let reset = control.edit(changed.revision, AvatarEdit::Reset {}).await.unwrap();
        assert_eq!(reset.draft, original);
        assert!(!reset.character_apply_available);

    });

}

#[test]
#[ignore = "explicit full draft smoke check; requires public API network"]
fn live_all_draft_edits_and_cancel_preserve_the_import() {

    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {

        let control = AvatarControl::default();
        let imported = control.load(AvatarSource::User(1)).await.unwrap();
        let imported_revision = imported.revision.clone();
        let baseline = imported.draft.unwrap();
        let mut state = control.edit(imported.revision, AvatarEdit::EquipAsset { asset_id: 1029025 }).await.unwrap();
        let metadata = serde_json::from_value(serde_json::json!({
            "kind": "set_metadata", "asset_id": 1029025,
            "metadata": { "order": 1, "position": { "X": 0.25, "Y": 0.5, "Z": 0.75 } }
        }))
        .unwrap();
        state = control.edit(state.revision, metadata).await.unwrap();
        let hat = state.draft.as_ref().unwrap().assets.iter().find(|asset| asset.id == 1029025).unwrap();
        assert_eq!(hat.extra["meta"]["position"]["X"], 0.25);
        state = control.edit(state.revision, AvatarEdit::RemoveAsset { asset_id: 1029025 }).await.unwrap();
        assert!(!state.draft.as_ref().unwrap().assets.iter().any(|asset| asset.id == 1029025));
        state = control.edit(state.revision, AvatarEdit::EquipBundle { bundle_id: 17 }).await.unwrap();
        assert!(state.draft.as_ref().unwrap().assets.iter().any(|asset| asset.asset_type.id == 27));
        state = control.edit(state.revision, AvatarEdit::ClearType { asset_type: 27 }).await.unwrap();
        assert!(!state.draft.as_ref().unwrap().assets.iter().any(|asset| asset.asset_type.id == 27));

        let next_rig = match baseline.player_avatar_type {

            super::super::types::AvatarRig::R6 => super::super::types::AvatarRig::R15,
            super::super::types::AvatarRig::R15 => super::super::types::AvatarRig::R6,

        };
        state = control.edit(state.revision, AvatarEdit::SetRig { rig: next_rig }).await.unwrap();
        assert_eq!(state.draft.as_ref().unwrap().player_avatar_type, next_rig);
        let mut scales = baseline.scales.clone();
        scales.height = 1.05;
        state = control.edit(state.revision, AvatarEdit::SetScales { scales }).await.unwrap();
        assert_eq!(state.draft.as_ref().unwrap().scales.height, 1.05);
        let mut colors = baseline.body_color3s.clone();
        colors.head_color3 = "123456".to_string();
        state = control.edit(state.revision, AvatarEdit::SetColors { colors }).await.unwrap();
        assert_eq!(state.draft.as_ref().unwrap().body_color3s.head_color3, "123456");
        let changed = state.draft.clone();
        let revision = state.revision.clone();
        assert!(control.edit(imported_revision, AvatarEdit::Clear {}).await.is_err());
        assert_eq!(control.state().unwrap().revision, revision);
        let mut invalid_scales = baseline.scales.clone();
        invalid_scales.height = 0.0;
        assert!(control.edit(revision.clone(), AvatarEdit::SetScales { scales: invalid_scales }).await.is_err());
        assert!(control.load(AvatarSource::User(0)).await.is_err());
        assert_eq!(control.state().unwrap().revision, revision);
        assert_eq!(control.state().unwrap().draft, changed);

        let mut pending = Box::pin(control.load(AvatarSource::User(1)));
        poll_fn(|cx| {

            assert!(pending.as_mut().poll(cx).is_pending());
            Poll::Ready(())

        })
        .await;
        let loading = control.state().unwrap();
        assert_eq!(loading.phase, super::super::types::AvatarPhase::Loading);
        assert!(control.cancel(&revision).is_err());
        let cancelled = control.cancel(&loading.revision).unwrap();
        assert!(pending.await.unwrap_err().contains("cancelled"));
        assert_eq!(control.state().unwrap().revision, cancelled.revision);
        assert_eq!(cancelled.draft, changed);
        let reset = control.edit(cancelled.revision, AvatarEdit::Reset {}).await.unwrap();
        assert_eq!(reset.draft.as_ref().unwrap(), &baseline);
        assert!(!reset.character_apply_available);

        let outfit = control.load(AvatarSource::Outfit(132923185)).await.unwrap();
        assert_eq!(outfit.source, Some(AvatarSource::Outfit(132923185)));
        assert_eq!(outfit.draft.as_ref().unwrap().assets.len(), 6);
        let cleared = control.edit(outfit.revision, AvatarEdit::Clear {}).await.unwrap();
        assert_eq!(cleared.phase, super::super::types::AvatarPhase::Empty);
        assert!(cleared.draft.is_none());
        assert!(cleared.source.is_none());
        assert!(cleared.pending_source.is_none());

    });

}
